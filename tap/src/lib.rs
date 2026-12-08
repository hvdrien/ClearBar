//! Loaded into Explorer by Windows' own XAML diagnostics. Finds the rectangles that paint the
//! taskbar background, sets their opacity once, then disconnects. No hook, timer or thread stays.
#![no_std]
#![allow(non_snake_case)]

use core::ffi::c_void;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::SeqCst};

type HRESULT = i32;
type PTR = *mut c_void;
const S_OK: HRESULT = 0;
const E_NOINTERFACE: HRESULT = 0x8000_4002u32 as i32;
const E_POINTER: HRESULT = 0x8000_4003u32 as i32;
const E_FAIL: HRESULT = 0x8000_4005u32 as i32;
const E_OUTOFMEMORY: HRESULT = 0x8007_000Eu32 as i32;
const CLASS_E_NOAGGREGATION: HRESULT = 0x8004_0110u32 as i32;
const CLASS_E_CLASSNOTAVAILABLE: HRESULT = 0x8004_0111u32 as i32;

#[link(name = "kernel32")]
extern "system" {
    fn GetProcessHeap() -> PTR;
    fn HeapAlloc(heap: PTR, flags: u32, size: usize) -> PTR;
    fn HeapFree(heap: PTR, flags: u32, mem: PTR) -> i32;
    fn CreateThread(sa: PTR, stack: usize, f: extern "system" fn(PTR) -> u32, arg: PTR, flags: u32, id: *mut u32) -> PTR;
    fn CloseHandle(h: PTR) -> i32;
    fn Sleep(ms: u32);
    fn OpenEventW(access: u32, inherit: i32, name: *const u16) -> PTR;
    fn SetEvent(h: PTR) -> i32;
    fn GetModuleHandleExW(flags: u32, name: *const u16, module: *mut PTR) -> i32;
}
#[link(name = "oleaut32")]
extern "system" {
    fn SysFreeString(s: *mut u16);
    fn SysStringLen(s: *const u16) -> u32;
}
#[link(name = "ntdll")]
extern "system" {}

/// The linker wants this symbol as soon as floating point is used without the C runtime.
#[no_mangle]
pub static _fltused: i32 = 0;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    // Nothing in this file can panic; never take Explorer down with an abort.
    loop {
        unsafe { Sleep(u32::MAX) }
    }
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
struct GUID(u32, u16, u16, [u8; 8]);

const IID_IUNKNOWN: GUID = GUID(0, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
const IID_ICLASSFACTORY: GUID = GUID(1, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
const IID_IAGILE: GUID = GUID(0x94EA2B94, 0xE9CC, 0x49E0, [0xC0, 0xFF, 0xEE, 0x64, 0xCA, 0x8F, 0x5B, 0x90]);
const IID_IOBJECTWITHSITE: GUID = GUID(0xFC4801A3, 0x2BA9, 0x11CF, [0xA2, 0x29, 0x00, 0xAA, 0x00, 0x3D, 0x73, 0x52]);
const IID_ICALLBACK: GUID = GUID(0xAA7A8931, 0x80E4, 0x4FEC, [0x8F, 0x3B, 0x55, 0x3F, 0x87, 0xB4, 0x96, 0x6E]);
const IID_ICALLBACK2: GUID = GUID(0xBAD9EB88, 0xAE77, 0x4397, [0xB9, 0x48, 0x5F, 0xA2, 0xDB, 0x0A, 0x19, 0xEA]);
const IID_ITREESERVICE: GUID = GUID(0xA593B11A, 0xD17F, 0x48BB, [0x8F, 0x66, 0x83, 0x91, 0x07, 0x31, 0xC8, 0xA5]);
const IID_IDIAGNOSTICS: GUID = GUID(0x18C9E2B6, 0x3F43, 0x4116, [0x9F, 0x2B, 0xFF, 0x93, 0x5D, 0x77, 0x70, 0xD2]);
const IID_IUIELEMENT: GUID = GUID(0x676D0BE9, 0xB65C, 0x41C6, [0xBA, 0x40, 0x58, 0xCF, 0x87, 0xF2, 0x01, 0xC1]);
/// Must match `CLSID_TAP` in the app.
const CLSID_TAP: GUID = GUID(0x5C1EA2BA, 0x7C4B, 0x4D0E, [0x9A, 0x51, 0x3E, 0x0B, 0x86, 0xD2, 0x71, 0x4F]);

#[repr(C)]
struct SourceInfo {
    file: *const u16,
    line: u32,
    column: u32,
    pos: u32,
    hash: *const u16,
}
#[repr(C)]
struct Relation {
    parent: u64,
    child: u64,
    index: u32,
}
#[repr(C)]
struct Element {
    handle: u64,
    src: SourceInfo,
    type_: *const u16,
    name: *const u16,
    children: u32,
}

// ---- Calling COM objects -------------------------------------------------------------------

/// Function pointer number `n` in the vtable of `obj`.
unsafe fn slot(obj: PTR, n: usize) -> *const c_void {
    *(*(obj as *const *const *const c_void)).add(n)
}
unsafe fn query(obj: PTR, iid: &GUID) -> PTR {
    let f: extern "system" fn(PTR, *const GUID, *mut PTR) -> HRESULT = core::mem::transmute(slot(obj, 0));
    let mut out = null_mut();
    if f(obj, iid, &mut out) < 0 {
        null_mut()
    } else {
        out
    }
}
unsafe fn release(obj: PTR) {
    if !obj.is_null() {
        let f: extern "system" fn(PTR) -> u32 = core::mem::transmute(slot(obj, 2));
        f(obj);
    }
}

/// Is this BSTR equal to the ASCII text?
unsafe fn bstr_is(s: *const u16, text: &[u8]) -> bool {
    if s.is_null() || SysStringLen(s) as usize != text.len() {
        return false;
    }
    for (i, &c) in text.iter().enumerate() {
        if *s.add(i) != c as u16 {
            return false;
        }
    }
    true
}

// ---- The scan object: IObjectWithSite at offset 0, IVisualTreeServiceCallback2 at offset 8 ---

const SLOTS: usize = 8; // taskbars (one per screen)

#[repr(C)]
struct Scan {
    site_vtbl: *const SiteVtbl,
    cb_vtbl: *const CallbackVtbl,
    refs: AtomicU32,
    /// Rectangles handled so far.
    found: AtomicU32,
    service: PTR,
    diag: PTR,
    opacity: f64,
    /// Handles of `Taskbar.TaskbarBackground` elements, and of their direct children.
    backgrounds: [AtomicU64; SLOTS],
    panels: [AtomicU64; SLOTS],
}

fn remember(list: &[AtomicU64; SLOTS], h: u64) {
    for s in list {
        if s.load(SeqCst) == h || s.compare_exchange(0, h, SeqCst, SeqCst).is_ok() {
            return;
        }
    }
}
fn known(list: &[AtomicU64; SLOTS], h: u64) -> bool {
    h != 0 && list.iter().any(|s| s.load(SeqCst) == h)
}

#[repr(C)]
struct SiteVtbl {
    qi: unsafe extern "system" fn(PTR, *const GUID, *mut PTR) -> HRESULT,
    add: unsafe extern "system" fn(PTR) -> u32,
    rel: unsafe extern "system" fn(PTR) -> u32,
    set_site: unsafe extern "system" fn(PTR, PTR) -> HRESULT,
    get_site: unsafe extern "system" fn(PTR, *const GUID, *mut PTR) -> HRESULT,
}
#[repr(C)]
struct CallbackVtbl {
    qi: unsafe extern "system" fn(PTR, *const GUID, *mut PTR) -> HRESULT,
    add: unsafe extern "system" fn(PTR) -> u32,
    rel: unsafe extern "system" fn(PTR) -> u32,
    tree: unsafe extern "system" fn(PTR, Relation, Element, u32) -> HRESULT,
    state: unsafe extern "system" fn(PTR, u64, u32, *const u16) -> HRESULT,
}
static SITE: SiteVtbl = SiteVtbl { qi: site_qi, add: site_add, rel: site_rel, set_site, get_site };
static CALLBACK: CallbackVtbl = CallbackVtbl { qi: cb_qi, add: cb_add, rel: cb_rel, tree: on_tree, state: on_state };

/// Callback interface pointer -> object pointer.
unsafe fn base(cb: PTR) -> PTR {
    (cb as *mut u8).sub(8) as PTR
}
unsafe fn callback(scan: PTR) -> PTR {
    (scan as *mut u8).add(8) as PTR
}

unsafe extern "system" fn site_qi(this: PTR, iid: *const GUID, out: *mut PTR) -> HRESULT {
    if iid.is_null() || out.is_null() {
        return E_POINTER;
    }
    let iid = *iid;
    *out = if iid == IID_IUNKNOWN || iid == IID_IOBJECTWITHSITE || iid == IID_IAGILE {
        this
    } else if iid == IID_ICALLBACK || iid == IID_ICALLBACK2 {
        callback(this)
    } else {
        *out = null_mut();
        return E_NOINTERFACE;
    };
    site_add(this);
    S_OK
}
unsafe extern "system" fn site_add(this: PTR) -> u32 {
    (*(this as *const Scan)).refs.fetch_add(1, SeqCst) + 1
}
unsafe extern "system" fn site_rel(this: PTR) -> u32 {
    let left = (*(this as *const Scan)).refs.fetch_sub(1, SeqCst).wrapping_sub(1);
    if left == 0 {
        let s = &*(this as *const Scan);
        release(s.service);
        release(s.diag);
        HeapFree(GetProcessHeap(), 0, this);
    }
    left
}
unsafe extern "system" fn cb_qi(this: PTR, iid: *const GUID, out: *mut PTR) -> HRESULT {
    site_qi(base(this), iid, out)
}
unsafe extern "system" fn cb_add(this: PTR) -> u32 {
    site_add(base(this))
}
unsafe extern "system" fn cb_rel(this: PTR) -> u32 {
    site_rel(base(this))
}
unsafe extern "system" fn get_site(_: PTR, _: *const GUID, out: *mut PTR) -> HRESULT {
    if !out.is_null() {
        *out = null_mut();
    }
    E_FAIL
}

/// Windows hands us its diagnostics object.
unsafe extern "system" fn set_site(this: PTR, site: PTR) -> HRESULT {
    let s = &mut *(this as *mut Scan);
    if site.is_null() || !s.service.is_null() {
        return S_OK;
    }
    s.service = query(site, &IID_ITREESERVICE);
    s.diag = query(site, &IID_IDIAGNOSTICS);
    if s.service.is_null() || s.diag.is_null() {
        return S_OK;
    }
    // Initialisation data: "1" = give the normal taskbar back, anything else = clear.
    let get: extern "system" fn(PTR, *mut *mut u16) -> HRESULT = core::mem::transmute(slot(s.diag, 10));
    let mut data = null_mut();
    if get(s.diag, &mut data) >= 0 && bstr_is(data, b"1") {
        s.opacity = 1.0;
    }
    SysFreeString(data);

    // Subscribing from this (UI) thread can deadlock Explorer, so use a short-lived one.
    site_add(this);
    let t = CreateThread(null_mut(), 0, worker, this, 0, null_mut());
    if t.is_null() {
        site_rel(this);
    } else {
        CloseHandle(t);
    }
    S_OK
}

extern "system" fn worker(this: PTR) -> u32 {
    unsafe {
        let s = &*(this as *const Scan);
        let cb = callback(this);
        let advise: extern "system" fn(PTR, PTR) -> HRESULT = core::mem::transmute(slot(s.service, 3));
        let unadvise: extern "system" fn(PTR, PTR) -> HRESULT = core::mem::transmute(slot(s.service, 4));
        let hr = advise(s.service, cb); // replays the existing tree through on_tree
        #[cfg(feature = "trace")]
        trace::num(b"advise", hr as u32 as u64);
        if hr >= 0 {
            let mut tries = 0;
            while s.found.load(SeqCst) == 0 && tries < 20 {
                Sleep(100);
                tries += 1;
            }
            Sleep(200); // the second rectangle, other screens
            unadvise(s.service, cb);
        }
        #[cfg(feature = "trace")]
        trace::num(b"found", s.found.load(SeqCst) as u64);
        if s.found.load(SeqCst) > 0 {
            const NAME: [u16; 20] = wide(b"Local\\ClearBar.Done\0");
            let e = OpenEventW(2, 0, NAME.as_ptr()); // EVENT_MODIFY_STATE
            if !e.is_null() {
                SetEvent(e);
                CloseHandle(e);
            }
        }
        site_rel(this);
    }
    0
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

/// One element of Explorer's UI was listed (called on the UI thread that owns it).
unsafe extern "system" fn on_tree(this: PTR, rel: Relation, el: Element, mutation: u32) -> HRESULT {
    if mutation != 0 {
        return S_OK;
    }
    let s = &*(base(this) as *const Scan);
    #[cfg(feature = "trace")]
    trace::element(&rel, &el);

    if bstr_is(el.type_, b"Taskbar.TaskbarBackground") {
        remember(&s.backgrounds, el.handle);
    } else if bstr_is(el.name, b"BackgroundFill") || bstr_is(el.name, b"BackgroundStroke") {
        if known(&s.panels, rel.parent) || known(&s.backgrounds, rel.parent) {
            set_opacity(s, el.handle);
        }
    } else if known(&s.backgrounds, rel.parent) {
        remember(&s.panels, el.handle);
    }
    S_OK // always: an error here would reach Explorer
}

unsafe fn set_opacity(s: &Scan, handle: u64) {
    let get: extern "system" fn(PTR, u64, *mut PTR) -> HRESULT = core::mem::transmute(slot(s.diag, 6));
    let mut obj = null_mut();
    if get(s.diag, handle, &mut obj) < 0 || obj.is_null() {
        return;
    }
    let ui = query(obj, &IID_IUIELEMENT);
    release(obj);
    if ui.is_null() {
        return;
    }
    let put: extern "system" fn(PTR, f64) -> HRESULT = core::mem::transmute(slot(ui, 10));
    if put(ui, s.opacity) >= 0 {
        s.found.fetch_add(1, SeqCst);
    }
    release(ui);
}

unsafe extern "system" fn on_state(_: PTR, _: u64, _: u32, _: *const u16) -> HRESULT {
    S_OK
}

// ---- Class factory and DLL exports ---------------------------------------------------------

#[repr(C)]
struct FactoryVtbl {
    qi: unsafe extern "system" fn(PTR, *const GUID, *mut PTR) -> HRESULT,
    add: unsafe extern "system" fn(PTR) -> u32,
    rel: unsafe extern "system" fn(PTR) -> u32,
    create: unsafe extern "system" fn(PTR, PTR, *const GUID, *mut PTR) -> HRESULT,
    lock: unsafe extern "system" fn(PTR, i32) -> HRESULT,
}
static FACTORY_VTBL: FactoryVtbl = FactoryVtbl { qi: f_qi, add: f_one, rel: f_one, create: f_create, lock: f_lock };
struct Factory(#[allow(dead_code)] &'static FactoryVtbl);
static FACTORY: Factory = Factory(&FACTORY_VTBL);

unsafe extern "system" fn f_qi(this: PTR, iid: *const GUID, out: *mut PTR) -> HRESULT {
    if iid.is_null() || out.is_null() {
        return E_POINTER;
    }
    if *iid == IID_IUNKNOWN || *iid == IID_ICLASSFACTORY {
        *out = this;
        S_OK
    } else {
        *out = null_mut();
        E_NOINTERFACE
    }
}
unsafe extern "system" fn f_one(_: PTR) -> u32 {
    1
}
unsafe extern "system" fn f_lock(_: PTR, _: i32) -> HRESULT {
    S_OK
}
unsafe extern "system" fn f_create(_: PTR, outer: PTR, iid: *const GUID, out: *mut PTR) -> HRESULT {
    if out.is_null() {
        return E_POINTER;
    }
    *out = null_mut();
    if !outer.is_null() {
        return CLASS_E_NOAGGREGATION;
    }
    // Zeroed: null pointers, empty lists, opacity 0.0.
    let s = HeapAlloc(GetProcessHeap(), 8, core::mem::size_of::<Scan>()) as *mut Scan;
    if s.is_null() {
        return E_OUTOFMEMORY;
    }
    (*s).site_vtbl = &SITE;
    (*s).cb_vtbl = &CALLBACK;
    (*s).refs = AtomicU32::new(1);
    let hr = site_qi(s as PTR, iid, out);
    site_rel(s as PTR);
    hr
}

#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(clsid: PTR, iid: PTR, out: *mut PTR) -> HRESULT {
    if clsid.is_null() || out.is_null() {
        return E_POINTER;
    }
    if *(clsid as *const GUID) != CLSID_TAP {
        *out = null_mut();
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    f_qi(&FACTORY as *const Factory as PTR, iid as *const GUID, out)
}

#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    1 // S_FALSE
}

#[no_mangle]
pub unsafe extern "system" fn DllMain(module: PTR, reason: u32, _: PTR) -> i32 {
    if reason == 1 {
        // Pin: Explorer must never unload code that one of its threads may still be running.
        let mut m = null_mut();
        GetModuleHandleExW(1 | 4, module as *const u16, &mut m);
    }
    1
}

#[cfg(feature = "trace")]
mod trace {
    use super::*;
    extern "system" {
        fn CreateFileW(n: *const u16, a: u32, s: u32, sa: PTR, d: u32, f: u32, t: PTR) -> PTR;
        fn WriteFile(h: PTR, b: *const u8, n: u32, w: *mut u32, o: PTR) -> i32;
        fn GetTempPathW(n: u32, b: *mut u16) -> u32;
    }
    unsafe fn write(line: &[u8]) {
        let mut path = [0u16; 300];
        let n = GetTempPathW(260, path.as_mut_ptr()) as usize;
        for (i, &c) in b"clearbar-trace.txt".iter().enumerate() {
            path[n + i] = c as u16;
        }
        let h = CreateFileW(path.as_ptr(), 4, 3, null_mut(), 4, 0, null_mut());
        if h as isize != -1 {
            let mut w = 0;
            WriteFile(h, line.as_ptr(), line.len() as u32, &mut w, null_mut());
            CloseHandle(h);
        }
    }
    struct Line([u8; 400], usize);
    impl Line {
        fn ch(&mut self, c: u8) {
            if self.1 < 400 {
                self.0[self.1] = c;
                self.1 += 1;
            }
        }
        fn text(&mut self, s: &[u8]) {
            for &c in s {
                self.ch(c)
            }
            self.ch(b' ');
        }
        fn hex(&mut self, v: u64) {
            let mut sh = 64;
            while sh > 0 {
                sh -= 4;
                self.ch(b"0123456789abcdef"[((v >> sh) & 15) as usize]);
            }
            self.ch(b' ');
        }
        unsafe fn bstr(&mut self, s: *const u16) {
            if !s.is_null() {
                let mut i = 0;
                while i < SysStringLen(s) as usize {
                    self.ch(*s.add(i) as u8);
                    i += 1;
                }
            }
            self.ch(b'|');
        }
    }
    pub unsafe fn num(label: &[u8], v: u64) {
        let mut l = Line([0; 400], 0);
        l.text(label);
        l.hex(v);
        l.ch(b'\n');
        write(&l.0[..l.1]);
    }
    pub unsafe fn element(r: &Relation, e: &Element) {
        let mut l = Line([0; 400], 0);
        l.hex(r.parent);
        l.hex(e.handle);
        l.bstr(e.type_);
        l.bstr(e.name);
        l.ch(b'\n');
        write(&l.0[..l.1]);
    }
}
