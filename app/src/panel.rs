//! The small window shown when ClearBar is opened: a standard Windows task dialog.
//!
//! It runs in its own short-lived process and only talks to the resident copy through its window,
//! so nothing of it stays in memory once closed.

use crate::text::Buf;
use crate::{exe_path, quit, resident_window, shortcut, spawn_self, startup, w, PTR};
use core::ptr::{addr_of_mut, null, null_mut};

#[repr(C, packed)]
struct Button {
    id: i32,
    text: *const u16,
}

#[repr(C, packed)]
struct Config {
    size: u32,
    parent: PTR,
    instance: PTR,
    flags: u32,
    common_buttons: u32,
    title: *const u16,
    main_icon: PTR,
    instruction: *const u16,
    content: *const u16,
    button_count: u32,
    buttons: *const Button,
    default_button: i32,
    radio_count: u32,
    radios: *const Button,
    default_radio: i32,
    verification: *const u16,
    expanded: *const u16,
    expanded_control: *const u16,
    collapsed_control: *const u16,
    footer_icon: PTR,
    footer: *const u16,
    callback: Option<unsafe extern "system" fn(PTR, u32, usize, isize, isize) -> i32>,
    data: isize,
    width: u32,
}

#[repr(C)]
struct MemoryCounters {
    cb: u32,
    page_faults: u32,
    sizes: [usize; 8],
    private: usize,
}

#[link(name = "comctl32")]
extern "system" {
    fn TaskDialogIndirect(c: *const Config, button: *mut i32, radio: *mut i32, verified: *mut i32) -> i32;
    fn LoadIconMetric(inst: PTR, name: *const u16, metric: i32, icon: *mut PTR) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> PTR;
    fn GetUserDefaultUILanguage() -> u16;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> PTR;
    fn K32GetProcessMemoryInfo(p: PTR, c: *mut MemoryCounters, cb: u32) -> i32;
    fn CloseHandle(h: PTR) -> i32;
    fn Sleep(ms: u32);
}
#[link(name = "user32")]
extern "system" {
    fn SendMessageW(h: PTR, m: u32, w: usize, l: isize) -> isize;
    fn GetWindowThreadProcessId(h: PTR, pid: *mut u32) -> u32;
}
#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(h: PTR, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> PTR;
}
#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(r: PTR, flags: u32) -> i32;
}

const TDF_ENABLE_HYPERLINKS: u32 = 0x1;
const TDF_USE_HICON_MAIN: u32 = 0x2;
const TDF_ALLOW_DIALOG_CANCELLATION: u32 = 0x8;
const TDF_USE_COMMAND_LINKS: u32 = 0x10;
const TDCBF_CLOSE_BUTTON: u32 = 0x20;
const TDN_CREATED: u32 = 0;
const TDN_BUTTON_CLICKED: u32 = 2;
const TDN_HYPERLINK_CLICKED: u32 = 3;
const TDM_NAVIGATE_PAGE: u32 = 0x400 + 101;
const WM_SETICON: u32 = 0x80;
const S_OK: i32 = 0;
const S_FALSE: i32 = 1;

const TOGGLE: i32 = 101;
const REAPPLY: i32 = 102;
const UNINSTALL: i32 = 103;
const OPEN_FOLDER: i32 = 104;
const STARTUP: i32 = 105;

/// The application icon, resource number 1 (`MAKEINTRESOURCE(1)`).
const ICON_ID: *const u16 = core::ptr::without_provenance(1);
const REPO: &str = "https://github.com/hvdrien/ClearBar";

/// Everything a page points to. One static instance: the dialog reads it while it is shown.
struct Page {
    config: Config,
    buttons: [Button; 4],
    instruction: Buf<128>,
    content: Buf<512>,
    labels: [Buf<160>; 4],
    footer: Buf<256>,
}

static mut PAGE: Page = Page {
    config: unsafe { core::mem::zeroed() },
    buttons: [const { Button { id: 0, text: null() } }; 4],
    instruction: Buf::new(),
    content: Buf::new(),
    labels: [const { Buf::new() }; 4],
    footer: Buf::new(),
};
static mut FRENCH: bool = false;
static mut ICON_LARGE: PTR = null_mut();
static mut ICON_SMALL: PTR = null_mut();

/// French or English text, following the Windows display language.
fn tx<'a>(en: &'a str, fr: &'a str) -> &'a str {
    if unsafe { FRENCH } {
        fr
    } else {
        en
    }
}

pub unsafe fn show() -> u32 {
    CoInitializeEx(null_mut(), 0x2 | 0x4); // apartment threaded, no OLE1 DDE: for ShellExecute
    FRENCH = GetUserDefaultUILanguage() & 0x3FF == 0x0C;
    let inst = GetModuleHandleW(null());
    LoadIconMetric(inst, ICON_ID, 1, addr_of_mut!(ICON_LARGE));
    LoadIconMetric(inst, ICON_ID, 0, addr_of_mut!(ICON_SMALL));
    let page = build(false);
    TaskDialogIndirect(page, null_mut(), null_mut(), null_mut());
    0
}

/// Fills the page from the current state. `uninstalled`: the page shown after *Uninstall*.
unsafe fn build(uninstalled: bool) -> *const Config {
    let p = &mut *addr_of_mut!(PAGE);
    let running = !resident_window().is_null();
    let mut flags = TDF_ENABLE_HYPERLINKS | TDF_ALLOW_DIALOG_CANCELLATION | TDF_USE_COMMAND_LINKS;
    let mut count = 0;

    p.instruction.clear();
    p.content.clear();
    for l in p.labels.iter_mut() {
        l.clear();
    }

    if uninstalled {
        p.instruction.s(tx("ClearBar is uninstalled", "ClearBar est désinstallé"));
        p.content.s(tx(
            "The taskbar is back to normal and ClearBar will no longer start with Windows. To finish, delete its folder. \
             If Windows refuses, sign out and back in first.",
            "La barre est redevenue normale et ClearBar ne démarrera plus avec Windows. Pour finir, supprime son dossier. \
             Si Windows refuse, ferme ta session puis réessaie.",
        ));
        p.labels[0].s(tx("Open the folder", "Ouvrir le dossier"));
        p.buttons[0] = Button { id: OPEN_FOLDER, text: p.labels[0].ptr() };
        count = 1;
    } else {
        if running {
            p.instruction.s(tx("ClearBar is on", "ClearBar est activé"));
            p.content.s(tx("The taskbar is transparent. ClearBar uses ", "La barre des tâches est transparente. ClearBar utilise "));
            memory(&mut p.content);
            p.content.s(tx(" of memory and no CPU.", " de mémoire et aucun processeur."));
            p.labels[0].s(tx("Turn off\nGives the normal taskbar back.", "Désactiver\nRend la barre des tâches normale."));
            p.labels[1].s(tx("Apply again\nIf the taskbar has become opaque.", "Réappliquer\nSi la barre est redevenue opaque."));
        } else {
            p.instruction.s(tx("ClearBar is off", "ClearBar est désactivé"));
            p.content.s(tx("The taskbar is normal.", "La barre des tâches est normale."));
            p.labels[0].s(tx("Turn on\nMakes the taskbar transparent.", "Activer\nRend la barre des tâches transparente."));
        }
        p.buttons[count] = Button { id: TOGGLE, text: p.labels[0].ptr() };
        count += 1;
        if running {
            p.buttons[count] = Button { id: REAPPLY, text: p.labels[1].ptr() };
            count += 1;
        }
        // A command link rather than the dialog's own checkbox: on recent Windows 11 builds that
        // checkbox is created disabled and ignores clicks.
        let starts = startup::enabled();
        p.content.s(tx(
            if starts {
                "
It starts with Windows."
            } else {
                "
It does not start with Windows."
            },
            if starts {
                "
Il démarre avec Windows."
            } else {
                "
Il ne démarre pas avec Windows."
            },
        ));
        p.labels[2].s(if starts {
            tx(
                "Don't start with Windows
ClearBar will stay off after the next sign-in.",
                "Ne plus lancer avec Windows
ClearBar restera arrêté après la prochaine ouverture de session.",
            )
        } else {
            tx(
                "Start with Windows
ClearBar turns on each time you sign in.",
                "Lancer avec Windows
ClearBar s'activera à chaque ouverture de session.",
            )
        });
        p.buttons[count] = Button { id: STARTUP, text: p.labels[2].ptr() };
        count += 1;
        p.labels[3].s(tx(
            "Uninstall
Stops ClearBar and removes it from start-up.",
            "Désinstaller
Arrête ClearBar et le retire du démarrage.",
        ));
        p.buttons[count] = Button { id: UNINSTALL, text: p.labels[3].ptr() };
        count += 1;
    }

    p.footer.clear().s("Version ").s(env!("CARGO_PKG_VERSION")).s(" · <a href=\"").s(REPO).s("\">");
    p.footer.s("github.com/hvdrien/ClearBar</a>");

    if !ICON_LARGE.is_null() {
        flags |= TDF_USE_HICON_MAIN;
    }
    p.config = Config {
        size: core::mem::size_of::<Config>() as u32,
        parent: null_mut(),
        instance: null_mut(),
        flags,
        common_buttons: TDCBF_CLOSE_BUTTON,
        title: w!(b"ClearBar\0"),
        main_icon: ICON_LARGE,
        instruction: p.instruction.ptr(),
        content: p.content.ptr(),
        button_count: count as u32,
        buttons: p.buttons.as_ptr(),
        default_button: 8, // Close
        radio_count: 0,
        radios: null(),
        default_radio: 0,
        verification: null(),
        expanded: null(),
        expanded_control: null(),
        collapsed_control: null(),
        footer_icon: null_mut(),
        footer: p.footer.ptr(),
        callback: Some(callback),
        data: 0,
        width: 0,
    };
    &p.config
}

/// Private memory of the resident copy, such as "1,1 Mo" or "1.1 MB".
unsafe fn memory(out: &mut Buf<512>) {
    let mut pid = 0;
    GetWindowThreadProcessId(resident_window(), &mut pid);
    let h = OpenProcess(0x1000, 0, pid); // PROCESS_QUERY_LIMITED_INFORMATION
    let mut c: MemoryCounters = core::mem::zeroed();
    c.cb = core::mem::size_of::<MemoryCounters>() as u32;
    if h.is_null() || K32GetProcessMemoryInfo(h, &mut c, c.cb) == 0 {
        out.s(tx("very little", "très peu"));
    } else {
        let tenths = (c.private as u64 * 10).div_ceil(1024 * 1024);
        out.num(tenths / 10).s(tx(".", ",")).num(tenths % 10).s(tx(" MB", " Mo"));
    }
    if !h.is_null() {
        CloseHandle(h);
    }
}

/// Waits until the resident copy has closed its window.
unsafe fn gone() {
    let mut i = 0;
    while !resident_window().is_null() && i < 60 {
        Sleep(50);
        i += 1;
    }
}

unsafe extern "system" fn callback(h: PTR, msg: u32, wp: usize, lp: isize, _: isize) -> i32 {
    match msg {
        TDN_CREATED => {
            SendMessageW(h, WM_SETICON, 0, ICON_SMALL as isize);
            SendMessageW(h, WM_SETICON, 1, ICON_LARGE as isize);
            S_OK
        }
        TDN_BUTTON_CLICKED => {
            let uninstalled = match wp as i32 {
                TOGGLE if resident_window().is_null() => {
                    spawn_self("--background", 0);
                    shortcut::create();
                    // Wait for it to be up, so that the page shows the new state.
                    let mut i = 0;
                    while resident_window().is_null() && i < 60 {
                        Sleep(50);
                        i += 1;
                    }
                    false
                }
                TOGGLE => {
                    quit();
                    gone();
                    false
                }
                STARTUP => {
                    if startup::enabled() {
                        startup::disable();
                    } else {
                        startup::enable();
                        shortcut::create();
                    }
                    false
                }
                REAPPLY => {
                    spawn_self("--apply", 15_000);
                    false
                }
                UNINSTALL => {
                    startup::disable();
                    shortcut::remove();
                    quit();
                    gone();
                    true
                }
                OPEN_FOLDER => {
                    let mut exe = [0u16; 1024];
                    if let Some(mut n) = exe_path(&mut exe) {
                        while n > 0 && exe[n - 1] != b'\\' as u16 {
                            n -= 1;
                        }
                        exe[n] = 0;
                        ShellExecuteW(null_mut(), w!(b"open\0"), exe.as_ptr(), null(), null(), 1);
                    }
                    return S_FALSE;
                }
                _ => return S_OK, // Close
            };
            SendMessageW(h, TDM_NAVIGATE_PAGE, 0, build(uninstalled) as isize);
            S_FALSE
        }
        TDN_HYPERLINK_CLICKED => {
            ShellExecuteW(null_mut(), w!(b"open\0"), lp as *const u16, null(), null(), 1);
            S_OK
        }
        _ => S_OK,
    }
}
