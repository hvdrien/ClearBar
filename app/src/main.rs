//! ClearBar: makes the Windows 11 taskbar background invisible. Nothing else.
//!
//!   clearbar               opens the small window (status, on/off, start with Windows, uninstall)
//!   clearbar --background  runs in the background, waiting for Explorer restarts
//!   clearbar --install     starts it, now and with Windows
//!   clearbar --uninstall   stops it, and no longer starts with Windows
//!   clearbar --quit        stops it and gives the normal taskbar back
//!
//! The resident part only sleeps in GetMessage. The actual work is done by a short-lived copy of
//! itself (`--apply` / `--restore`), so the heavy XAML library never stays in memory.
#![no_std]
#![no_main]
#![allow(non_snake_case)]

mod panel;
mod shortcut;
mod startup;
mod text;

use core::ffi::c_void;
use core::ptr::{addr_of, addr_of_mut, null, null_mut};

type PTR = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy)]
struct GUID(u32, u16, u16, [u8; 8]);
/// Must match `CLSID_TAP` in the DLL.
const CLSID_TAP: GUID = GUID(0x5C1EA2BA, 0x7C4B, 0x4D0E, [0x9A, 0x51, 0x3E, 0x0B, 0x86, 0xD2, 0x71, 0x4F]);

#[repr(C)]
struct WNDCLASSW {
    style: u32,
    wndproc: unsafe extern "system" fn(PTR, u32, usize, isize) -> isize,
    cls_extra: i32,
    wnd_extra: i32,
    instance: PTR,
    icon: PTR,
    cursor: PTR,
    background: PTR,
    menu: *const u16,
    class: *const u16,
}
#[repr(C)]
struct MSG {
    hwnd: PTR,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    x: i32,
    y: i32,
    private: u32,
}
#[repr(C)]
struct STARTUPINFOW {
    cb: u32,
    _rest: [u64; 12],
}
#[repr(C)]
struct PROCESS_INFORMATION {
    process: PTR,
    thread: PTR,
    pid: u32,
    tid: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn ExitProcess(code: u32) -> !;
    fn GetCommandLineW() -> *const u16;
    fn GetModuleFileNameW(m: PTR, buf: *mut u16, n: u32) -> u32;
    fn CreateMutexW(sa: PTR, owner: i32, name: *const u16) -> PTR;
    fn CreateEventW(sa: PTR, manual: i32, initial: i32, name: *const u16) -> PTR;
    fn ResetEvent(h: PTR) -> i32;
    fn WaitForSingleObject(h: PTR, ms: u32) -> u32;
    fn GetExitCodeProcess(h: PTR, code: *mut u32) -> i32;
    fn GetLastError() -> u32;
    fn Sleep(ms: u32);
    fn GetTickCount64() -> u64;
    fn CloseHandle(h: PTR) -> i32;
    fn LoadLibraryExW(name: *const u16, file: PTR, flags: u32) -> PTR;
    fn GetProcAddress(m: PTR, name: *const u8) -> PTR;
    fn GetCurrentProcess() -> PTR;
    fn SetProcessWorkingSetSize(p: PTR, min: usize, max: usize) -> i32;
    fn CreateProcessW(
        app: *const u16,
        cmd: *mut u16,
        pa: PTR,
        ta: PTR,
        inherit: i32,
        flags: u32,
        env: PTR,
        dir: *const u16,
        si: *const STARTUPINFOW,
        pi: *mut PROCESS_INFORMATION,
    ) -> i32;
}
#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(c: *const WNDCLASSW) -> u16;
    fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: PTR,
        menu: PTR,
        inst: PTR,
        param: PTR,
    ) -> PTR;
    fn DefWindowProcW(h: PTR, m: u32, w: usize, l: isize) -> isize;
    fn GetMessageW(m: *mut MSG, h: PTR, min: u32, max: u32) -> i32;
    fn DispatchMessageW(m: *const MSG) -> isize;
    fn PostQuitMessage(code: i32);
    fn DestroyWindow(h: PTR) -> i32;
    fn SendMessageTimeoutW(h: PTR, m: u32, w: usize, l: isize, flags: u32, ms: u32, r: *mut usize) -> isize;
    fn FindWindowW(class: *const u16, title: *const u16) -> PTR;
    fn GetWindowThreadProcessId(h: PTR, pid: *mut u32) -> u32;
    fn RegisterWindowMessageW(s: *const u16) -> u32;
    fn SetTimer(h: PTR, id: usize, ms: u32, f: PTR) -> usize;
    fn KillTimer(h: PTR, id: usize) -> i32;
}
#[link(name = "ntdll")]
extern "system" {}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    unsafe { ExitProcess(99) }
}

const fn wide<const N: usize>(s: &[u8; N]) -> [u16; N] {
    let mut out = [0u16; N];
    let mut i = 0;
    while i < N {
        out[i] = s[i] as u16;
        i += 1;
    }
    out
}
/// A NUL-terminated UTF-16 constant, from an ASCII byte string that ends with `\0`.
macro_rules! w {
    ($s:literal) => {{
        const W: &[u16] = &$crate::wide($s);
        W.as_ptr()
    }};
}
pub(crate) use w;

const CLASS: *const u16 = {
    const W: &[u16] = &wide(b"ClearBar\0");
    W.as_ptr()
};

#[no_mangle]
pub unsafe extern "system" fn start() -> ! {
    let code = match mode(GetCommandLineW()) {
        b'a' => work(false),
        b'r' => work(true),
        b'b' => resident(),
        b'q' => quit(),
        b'i' => {
            startup::enable();
            shortcut::create();
            resident()
        }
        b'u' => {
            startup::disable();
            shortcut::remove();
            quit()
        }
        // Started with Windows by version 0.1.0: move to the new start-up, stay in the background.
        _ if startup::legacy() => {
            startup::enable();
            shortcut::create();
            resident()
        }
        _ => panel::show(),
    };
    ExitProcess(code)
}

/// First letter of the last `--option` on the command line, or 0.
unsafe fn mode(cmd: *const u16) -> u8 {
    let (mut i, mut found) = (0, 0u8);
    while *cmd.add(i) != 0 {
        if *cmd.add(i) == b' ' as u16 && *cmd.add(i + 1) == b'-' as u16 && *cmd.add(i + 2) == b'-' as u16 {
            found = *cmd.add(i + 3) as u8;
        }
        i += 1;
    }
    found
}

/// The window of the resident copy, if it is running.
unsafe fn resident_window() -> PTR {
    FindWindowW(CLASS, null())
}

/// Stops the resident copy, which gives the normal taskbar back first.
unsafe fn quit() -> u32 {
    let h = resident_window();
    let mut r = 0;
    if !h.is_null() {
        SendMessageTimeoutW(h, WM_CLOSE, 0, 0, 0, 20_000, &mut r);
    }
    0
}

/// Full path of this program, NUL-terminated, or None if it does not fit.
unsafe fn exe_path(buf: &mut [u16; 1024]) -> Option<usize> {
    let n = GetModuleFileNameW(null_mut(), buf.as_mut_ptr(), 1024) as usize;
    if n == 0 || n >= 1024 {
        None
    } else {
        Some(n)
    }
}

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Starts `app` with the command line `cmd` (NUL-terminated, may be modified by Windows).
/// With `wait`, waits for it to end and returns its exit code.
unsafe fn spawn(app: *const u16, cmd: *mut u16, wait: u32, flags: u32) -> Option<u32> {
    let mut si: STARTUPINFOW = core::mem::zeroed();
    si.cb = core::mem::size_of::<STARTUPINFOW>() as u32;
    let mut pi: PROCESS_INFORMATION = core::mem::zeroed();
    if CreateProcessW(app, cmd, null_mut(), null_mut(), 0, flags, null_mut(), null(), &si, &mut pi) == 0 {
        return None;
    }
    let mut code = 0;
    if wait != 0 {
        WaitForSingleObject(pi.process, wait);
        GetExitCodeProcess(pi.process, &mut code);
    }
    CloseHandle(pi.process);
    CloseHandle(pi.thread);
    Some(code)
}

/// Starts a copy of this program with one option, such as `--apply`.
unsafe fn spawn_self(option: &str, wait: u32) -> Option<u32> {
    let mut exe = [0u16; 1024];
    exe_path(&mut exe)?;
    let mut cmd = text::Buf::<32>::new();
    cmd.s("x ").s(option);
    spawn(exe.as_ptr(), cmd.as_mut_ptr(), wait, 0)
}

// ---- Resident part -------------------------------------------------------------------------

const WM_CLOSE: u32 = 0x10;
const WM_ENDSESSION: u32 = 0x16;
const WM_SETTINGCHANGE: u32 = 0x1A;
const WM_DISPLAYCHANGE: u32 = 0x7E;
const WM_TIMER: u32 = 0x113;

static mut TASKBAR_CREATED: u32 = 0;
/// Explorer's process id and the times of its last two restarts: the crash-loop guard.
static mut LAST_PID: u32 = 0;
static mut RESTARTS: [u64; 2] = [0; 2];
static mut STOPPED: bool = false;

unsafe fn resident() -> u32 {
    CreateMutexW(null_mut(), 0, w!(b"Local\\ClearBar.Resident\0"));
    if GetLastError() == 183 {
        return 0; // already running
    }
    TASKBAR_CREATED = RegisterWindowMessageW(w!(b"TaskbarCreated\0"));
    let class = WNDCLASSW {
        style: 0,
        wndproc,
        cls_extra: 0,
        wnd_extra: 0,
        instance: null_mut(),
        icon: null_mut(),
        cursor: null_mut(),
        background: null_mut(),
        menu: null(),
        class: CLASS,
    };
    RegisterClassW(&class);
    // A real (never shown) window: message-only windows do not receive broadcasts.
    let h = CreateWindowExW(0x80, CLASS, CLASS, 0x8000_0000, 0, 0, 0, 0, null_mut(), null_mut(), null_mut(), null_mut());
    if h.is_null() {
        return 1;
    }
    LAST_PID = taskbar_pid();
    spawn_self("--apply", 0);
    SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);

    let mut m: MSG = core::mem::zeroed();
    while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
        DispatchMessageW(&m);
    }
    0
}

unsafe extern "system" fn wndproc(h: PTR, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_TIMER => {
            KillTimer(h, 1);
            if !STOPPED {
                spawn_self("--apply", 0);
            }
            0
        }
        // Screens or colours changed: Windows may have rebuilt a taskbar.
        WM_DISPLAYCHANGE => {
            SetTimer(h, 1, 1500, null_mut());
            0
        }
        WM_SETTINGCHANGE if is_text(lp as *const u16, b"ImmersiveColorSet") => {
            SetTimer(h, 1, 1500, null_mut());
            0
        }
        WM_CLOSE => {
            spawn_self("--restore", 15_000);
            DestroyWindow(h);
            PostQuitMessage(0);
            0
        }
        WM_ENDSESSION => {
            if wp != 0 {
                ExitProcess(0);
            }
            0
        }
        _ if msg == TASKBAR_CREATED && msg != 0 => {
            let pid = taskbar_pid();
            if pid != LAST_PID {
                LAST_PID = pid;
                let now = GetTickCount64();
                // Third Explorer restart within a minute: leave it alone, whoever is to blame.
                if RESTARTS[0] != 0 && now - RESTARTS[0] < 60_000 {
                    STOPPED = true;
                }
                RESTARTS = [RESTARTS[1], now];
            }
            SetTimer(h, 1, 300, null_mut());
            0
        }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}

unsafe fn is_text(s: *const u16, text: &[u8]) -> bool {
    if s.is_null() {
        return false;
    }
    for (i, &c) in text.iter().enumerate() {
        if *s.add(i) != c as u16 {
            return false;
        }
    }
    *s.add(text.len()) == 0
}

unsafe fn taskbar_pid() -> u32 {
    let mut pid = 0;
    let h = FindWindowW(w!(b"Shell_TrayWnd\0"), null());
    if !h.is_null() {
        GetWindowThreadProcessId(h, &mut pid);
    }
    pid
}

// ---- Short-lived part ----------------------------------------------------------------------

type InitXamlDiag = unsafe extern "system" fn(*const u16, u32, *const u16, *const u16, GUID, *const u16) -> i32;
const NOT_FOUND: i32 = 0x8007_0490u32 as i32;

/// Exit code: 0 done, otherwise what went wrong.
unsafe fn work(restore: bool) -> u32 {
    // One at a time.
    let mutex = CreateMutexW(null_mut(), 0, w!(b"Local\\ClearBar.Worker\0"));
    WaitForSingleObject(mutex, 30_000);
    let done = CreateEventW(null_mut(), 1, 0, w!(b"Local\\ClearBar.Done\0"));
    ResetEvent(done);

    // The DLL sits next to the program.
    static mut DLL: [u16; 1100] = [0; 1100];
    let dll = addr_of_mut!(DLL) as *mut u16;
    let n = GetModuleFileNameW(null_mut(), dll, 1024) as usize;
    if n == 0 || n >= 1024 {
        return 2;
    }
    let mut end = n;
    while end > 0 && *dll.add(end - 1) != b'\\' as u16 {
        end -= 1;
    }
    for &c in b"clearbar_tap.dll\0" {
        *dll.add(end) = c as u16;
        end += 1;
    }

    let lib = LoadLibraryExW(w!(b"Windows.UI.Xaml.dll\0"), null_mut(), 0x800); // System32 only
    if lib.is_null() {
        return 3;
    }
    let f = GetProcAddress(lib, c"InitializeXamlDiagnosticsEx".as_ptr() as *const u8);
    if f.is_null() {
        return 4;
    }
    let init: InitXamlDiag = core::mem::transmute(f);
    let data = if restore { w!(b"1\0") } else { w!(b"0\0") };

    // Right after signing in, the taskbar can take a while to appear: wait for it up to 2 minutes,
    // then try 20 times at most.
    let deadline = GetTickCount64() + 120_000;
    let mut hr = 5;
    let mut tries = 0;
    while tries < 20 && GetTickCount64() < deadline {
        let pid = taskbar_pid();
        if pid != 0 {
            tries += 1;
            hr = connect(init, pid, addr_of!(DLL) as *const u16, data);
            if hr >= 0 && WaitForSingleObject(done, 5000) == 0 {
                return 0;
            }
        }
        Sleep(500);
    }
    if hr == 0 {
        6
    } else {
        hr as u32
    }
}

unsafe fn connect(init: InitXamlDiag, pid: u32, dll: *const u16, data: *const u16) -> i32 {
    // "VisualDiagConnection" + number; NOT_FOUND means that this number is not available.
    let mut name = wide(b"VisualDiagConnection00\0");
    let mut hr = NOT_FOUND;
    let mut i = 1u16;
    while i < 30 && hr == NOT_FOUND {
        if i < 10 {
            name[20] = 48 + i;
            name[21] = 0;
        } else {
            name[20] = 48 + i / 10;
            name[21] = 48 + i % 10;
        }
        hr = init(name.as_ptr(), pid, null(), dll, CLSID_TAP, data);
        i += 1;
    }
    hr
}
