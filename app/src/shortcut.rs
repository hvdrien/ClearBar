//! The Start menu shortcut, so that ClearBar can be found with Windows search.
//!
//! Created when ClearBar is turned on or set to start with Windows, removed by *Uninstall*.

use crate::text::Buf;
use crate::{exe_path, PTR};
use core::ptr::null_mut;

#[repr(C)]
struct GUID(u32, u16, u16, [u8; 8]);

const CLSID_SHELL_LINK: GUID = GUID(0x0002_1401, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
const IID_ISHELL_LINK_W: GUID = GUID(0x0002_14F9, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
const IID_IPERSIST_FILE: GUID = GUID(0x0000_010B, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
const FOLDERID_PROGRAMS: GUID = GUID(0xA77F_5D77, 0x2E2B, 0x44C3, [0xA6, 0xA2, 0xAB, 0xA6, 0x01, 0x05, 0x4A, 0x51]);

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(r: PTR, flags: u32) -> i32;
    fn CoCreateInstance(clsid: *const GUID, outer: PTR, ctx: u32, iid: *const GUID, out: *mut PTR) -> i32;
    fn CoTaskMemFree(p: PTR);
}
#[link(name = "shell32")]
extern "system" {
    fn SHGetKnownFolderPath(id: *const GUID, flags: u32, token: PTR, path: *mut *mut u16) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn DeleteFileW(name: *const u16) -> i32;
    fn GetUserDefaultUILanguage() -> u16;
}

/// Function pointer number `n` in the vtable of `obj`.
unsafe fn slot(obj: PTR, n: usize) -> *const core::ffi::c_void {
    *(*(obj as *const *const *const core::ffi::c_void)).add(n)
}
unsafe fn release(obj: PTR) {
    if !obj.is_null() {
        let f: extern "system" fn(PTR) -> u32 = core::mem::transmute(slot(obj, 2));
        f(obj);
    }
}

/// `...\Start Menu\Programs\ClearBar.lnk`, or false if Windows does not say where that is.
unsafe fn link_path(out: &mut Buf<600>) -> bool {
    let mut dir = null_mut();
    if SHGetKnownFolderPath(&FOLDERID_PROGRAMS, 0, null_mut(), &mut dir) < 0 {
        return false;
    }
    out.clear().w(dir).s("\\ClearBar.lnk");
    CoTaskMemFree(dir as PTR);
    true
}

/// Creates or updates the shortcut, pointing to this program wherever it is now.
pub unsafe fn create() {
    CoInitializeEx(null_mut(), 0x2 | 0x4); // apartment threaded, no OLE1 DDE
    let mut exe = [0u16; 1024];
    let mut link = Buf::<600>::new();
    if exe_path(&mut exe).is_none() || !link_path(&mut link) {
        return;
    }
    let mut sl = null_mut();
    if CoCreateInstance(&CLSID_SHELL_LINK, null_mut(), 1, &IID_ISHELL_LINK_W, &mut sl) < 0 {
        return;
    }
    let set_path: extern "system" fn(PTR, *const u16) -> i32 = core::mem::transmute(slot(sl, 20));
    let set_description: extern "system" fn(PTR, *const u16) -> i32 = core::mem::transmute(slot(sl, 7));
    set_path(sl, exe.as_ptr());
    let mut text = Buf::<80>::new();
    text.s(if GetUserDefaultUILanguage() & 0x3FF == 0x0C {
        "Rend la barre des tâches transparente."
    } else {
        "Makes the taskbar transparent."
    });
    set_description(sl, text.ptr());

    let query: extern "system" fn(PTR, *const GUID, *mut PTR) -> i32 = core::mem::transmute(slot(sl, 0));
    let mut pf = null_mut();
    if query(sl, &IID_IPERSIST_FILE, &mut pf) >= 0 {
        let save: extern "system" fn(PTR, *const u16, i32) -> i32 = core::mem::transmute(slot(pf, 6));
        save(pf, link.ptr(), 1);
        release(pf);
    }
    release(sl);
}

pub unsafe fn remove() {
    let mut link = Buf::<600>::new();
    if link_path(&mut link) {
        DeleteFileW(link.ptr());
    }
}
