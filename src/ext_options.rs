//! Immutable environment creation options. WebView2 queries the base and Options6
//! as distinct IUnknown interfaces (SDK 1.0.2903.40, WebView2.idl).
use super::*;
use std::sync::atomic::{AtomicU32, Ordering};
const BASE: u128 = 0x2fde08a81e9a47668c0595a9ceb9d1c5;
const SIX: u128 = 0x57d29cc3c84f42a0b0e2effbd5e179de;
const UNKNOWN: u128 = 0x0000000000000000c000000000000046;
const POINTER: i32 = 0x80004003u32 as i32;
#[repr(C)]
struct Stub {
    table: *const H,
    owner: *mut Options,
}
struct Options {
    base: Stub,
    six: Stub,
    base_vt: [H; 11],
    six_vt: [H; 5],
    refs: AtomicU32,
}
unsafe extern "system" fn query(s: *mut Stub, i: *const [u8; 16], out: *mut H) -> i32 {
    if i.is_null() || out.is_null() {
        return POINTER;
    }
    *out = 0;
    let o = (*s).owner;
    *out = if *i == guid(BASE) || *i == guid(UNKNOWN) {
        &raw mut (*o).base as H
    } else if *i == guid(SIX) {
        &raw mut (*o).six as H
    } else {
        return 0x80004002u32 as i32;
    };
    retain(s);
    0
}
unsafe extern "system" fn retain(s: *mut Stub) -> u32 {
    (*(*s).owner).refs.fetch_add(1, Ordering::Relaxed) + 1
}
unsafe extern "system" fn release(s: *mut Stub) -> u32 {
    let o = (*s).owner;
    let n = (*o).refs.fetch_sub(1, Ordering::AcqRel) - 1;
    if n == 0 {
        drop(Box::from_raw(o))
    }
    n
}
unsafe extern "system" fn empty(_: H, out: *mut H) -> i32 {
    if out.is_null() {
        return POINTER;
    }
    *out = 0;
    0
}
unsafe extern "system" fn target(_: H, out: *mut H) -> i32 {
    #[link(name = "ole32")]
    extern "system" {
        fn CoTaskMemAlloc(size: usize) -> *mut u16;
    }
    if out.is_null() {
        return POINTER;
    }
    *out = 0;
    let v = wide("131.0.2903.40");
    let p = CoTaskMemAlloc(v.len() * 2);
    if p.is_null() {
        return 0x8007000eu32 as i32;
    }
    std::ptr::copy_nonoverlapping(v.as_ptr(), p, v.len());
    *out = p as H;
    0
}
unsafe extern "system" fn put_str(_: H, _: *const u16) -> i32 {
    0x80004001u32 as i32
}
unsafe extern "system" fn put_bool(_: H, _: i32) -> i32 {
    0x80004001u32 as i32
}
unsafe extern "system" fn no(_: H, out: *mut i32) -> i32 {
    if out.is_null() {
        return POINTER;
    }
    *out = 0;
    0
}
unsafe extern "system" fn yes(_: H, out: *mut i32) -> i32 {
    if out.is_null() {
        return POINTER;
    }
    *out = 1;
    0
}
pub(super) fn enabled() -> Callback {
    let stub = || Stub {
        table: std::ptr::null(),
        owner: std::ptr::null_mut(),
    };
    let mut o = Box::new(Options {
        base: stub(),
        six: stub(),
        refs: AtomicU32::new(1),
        base_vt: [
            query as *const () as H,
            retain as *const () as H,
            release as *const () as H,
            empty as *const () as H,
            put_str as *const () as H,
            empty as *const () as H,
            put_str as *const () as H,
            target as *const () as H,
            put_str as *const () as H,
            no as *const () as H,
            put_bool as *const () as H,
        ],
        six_vt: [
            query as *const () as H,
            retain as *const () as H,
            release as *const () as H,
            yes as *const () as H,
            put_bool as *const () as H,
        ],
    });
    let p = &mut *o as *mut Options;
    o.base.owner = p;
    o.six.owner = p;
    o.base.table = o.base_vt.as_ptr();
    o.six.table = o.six_vt.as_ptr();
    let o = Box::into_raw(o);
    Callback(unsafe { &raw mut (*o).base as H })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_interfaces_share_identity() {
        unsafe {
            let b = enabled();
            let six = qi(b.0, SIX);
            assert_ne!(six, 0);
            assert_eq!(get(six, 3), 1);
            let id = qi(six, UNKNOWN);
            assert_eq!(id, b.0);
            dropref(id);
            dropref(six);
            assert_eq!(qi(b.0, 123), 0);
        }
    }
}
