//! Starting with Windows, through a task of the Task Scheduler that runs at sign-in.
//!
//! Version 0.1.0 used the `Run` registry key, but Explorer sometimes skipped it without a trace.
//! A per-user logon task needs no administrator rights and does not depend on Explorer.

use crate::text::Buf;
use crate::{exe_path, spawn, w, CREATE_NO_WINDOW, PTR};
use core::ptr::{addr_of_mut, null, null_mut};

#[link(name = "kernel32")]
extern "system" {
    fn GetSystemDirectoryW(buf: *mut u16, n: u32) -> u32;
    fn GetTempPathW(n: u32, buf: *mut u16) -> u32;
    fn GetEnvironmentVariableW(name: *const u16, buf: *mut u16, n: u32) -> u32;
    fn CreateFileW(name: *const u16, access: u32, share: u32, sa: PTR, disposition: u32, flags: u32, template: PTR) -> PTR;
    fn WriteFile(h: PTR, data: *const u8, n: u32, written: *mut u32, overlapped: PTR) -> i32;
    fn DeleteFileW(name: *const u16) -> i32;
    fn CloseHandle(h: PTR) -> i32;
}
#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(key: PTR, sub: *const u16, name: *const u16, flags: u32, ty: *mut u32, data: PTR, bytes: *mut u32) -> i32;
    fn RegDeleteKeyValueW(key: PTR, sub: *const u16, name: *const u16) -> i32;
}

const HKCU: PTR = 0x8000_0001u32 as i32 as isize as PTR;
const RUN_KEY: *const u16 = w!(b"Software\\Microsoft\\Windows\\CurrentVersion\\Run\0");

/// Is the `Run` value of version 0.1.0 still there?
pub unsafe fn legacy() -> bool {
    RegGetValueW(HKCU, RUN_KEY, w!(b"ClearBar\0"), 0xFFFF, null_mut(), null_mut(), null_mut()) == 0
}

/// Does ClearBar start with Windows?
pub unsafe fn enabled() -> bool {
    schtasks("/query /tn ClearBar", null()) == Some(0)
}

/// Starts ClearBar with Windows, in the background. Returns false if Windows refused.
pub unsafe fn enable() -> bool {
    let mut exe = [0u16; 1024];
    if exe_path(&mut exe).is_none() {
        return false;
    }
    let mut user = [0u16; 300];
    let n = GetEnvironmentVariableW(w!(b"USERDOMAIN\0"), user.as_mut_ptr(), 128) as usize;
    if n == 0 || n >= 128 {
        return false;
    }
    user[n] = b'\\' as u16;
    let m = GetEnvironmentVariableW(w!(b"USERNAME\0"), user.as_mut_ptr().add(n + 1), 128) as usize;
    if m == 0 || m >= 128 {
        return false;
    }

    static mut XML: Buf<4096> = Buf::new();
    let x = &mut *addr_of_mut!(XML);
    x.clear().ch(0xFEFF); // byte order mark
    x.s("<?xml version=\"1.0\" encoding=\"UTF-16\"?>\r\n")
        .s("<Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\r\n")
        .s("  <RegistrationInfo><Description>Makes the taskbar background invisible.</Description></RegistrationInfo>\r\n")
        .s("  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>")
        .xml(user.as_ptr())
        .s("</UserId></LogonTrigger></Triggers>\r\n")
        .s("  <Principals><Principal id=\"Author\"><UserId>")
        .xml(user.as_ptr())
        .s("</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>\r\n")
        .s("  <Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>")
        .s("<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>")
        .s("<ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>5</Priority></Settings>\r\n")
        .s("  <Actions Context=\"Author\"><Exec><Command>")
        .xml(exe.as_ptr())
        .s("</Command><Arguments>--background</Arguments></Exec></Actions>\r\n</Task>\r\n");

    let mut file = Buf::<300>::new();
    let mut tmp = [0u16; 261];
    let n = GetTempPathW(261, tmp.as_mut_ptr());
    if n == 0 || n > 260 {
        return false;
    }
    file.w(tmp.as_ptr()).s("clearbar-task.xml");
    let h = CreateFileW(file.ptr(), 0x4000_0000, 0, null_mut(), 2, 0x80, null_mut()); // GENERIC_WRITE, CREATE_ALWAYS
    if h as isize == -1 {
        return false;
    }
    let mut written = 0;
    let bytes = x.units();
    WriteFile(h, bytes.as_ptr() as *const u8, (bytes.len() * 2) as u32, &mut written, null_mut());
    CloseHandle(h);

    let ok = schtasks("/create /tn ClearBar /f /xml ", file.ptr()) == Some(0);
    DeleteFileW(file.ptr());
    if ok {
        RegDeleteKeyValueW(HKCU, RUN_KEY, w!(b"ClearBar\0"));
    }
    ok
}

/// ClearBar no longer starts with Windows.
pub unsafe fn disable() {
    schtasks("/delete /tn ClearBar /f", null());
    RegDeleteKeyValueW(HKCU, RUN_KEY, w!(b"ClearBar\0"));
}

/// Runs `schtasks.exe` with these arguments, plus a quoted path if given, without a console window.
unsafe fn schtasks(args: &str, path: *const u16) -> Option<u32> {
    let mut app = [0u16; 300];
    let n = GetSystemDirectoryW(app.as_mut_ptr(), 260) as usize;
    if n == 0 || n >= 260 {
        return None;
    }
    let mut exe = Buf::<300>::new();
    exe.w(app.as_ptr()).s("\\schtasks.exe");
    let mut cmd = Buf::<400>::new();
    cmd.s("schtasks ").s(args);
    if !path.is_null() {
        cmd.ch(b'"' as u16).w(path).ch(b'"' as u16);
    }
    spawn(exe.ptr(), cmd.as_mut_ptr(), 15_000, CREATE_NO_WINDOW)
}
