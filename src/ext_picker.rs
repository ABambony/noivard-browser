//! The Windows common-item dialog returns an exact UTF-16 filesystem path,
//! rather than truncating it to the legacy shell browser's MAX_PATH buffer.
use super::*;
use std::{ffi::OsString, os::windows::ffi::OsStringExt};

#[link(name = "ole32")]
extern "system" {
    fn CoCreateInstance(
        class: *const u8,
        outer: H,
        context: u32,
        interface: *const u8,
        out: *mut H,
    ) -> i32;
}

pub(crate) unsafe fn folder(owner: H) -> Result<Option<PathBuf>, &'static str> {
    const CLSID: u128 = 0xdc1c5a9ce88a4ddea5a160f82a20aef7;
    const IID: u128 = 0xd57c7288d4ad4768be029d969532d960;
    const CANCELLED: i32 = 0x800704c7u32 as i32;
    const FOS: u32 = 0x02000868; // don't add to Recent, existing folders, filesystem only, no cwd change
    const ERROR: &str = "Не удалось открыть папку расширения.";
    let mut handle = 0;
    let hr = CoCreateInstance(guid(CLSID).as_ptr(), 0, 1, guid(IID).as_ptr(), &mut handle);
    if hr < 0 || handle == 0 {
        return Err(ERROR);
    }
    let dialog = Callback(handle);
    let mut options = 0;
    if call!(dialog.0,10,*mut u32=>&mut options) < 0
        || call!(dialog.0,9,u32=>options|FOS) < 0
        || call!(dialog.0,17,*const u16=>wide("Папка расширения с manifest.json").as_ptr()) < 0
    {
        return Err(ERROR);
    }
    let hr = call!(dialog.0,3,H=>owner);
    if hr == CANCELLED {
        return Ok(None);
    }
    if hr < 0 {
        return Err(ERROR);
    }
    let item = Callback(obj(dialog.0, 20));
    if item.0 == 0 {
        return Err(ERROR);
    }
    let mut p: *const u16 = std::ptr::null();
    let hr = call!(item.0,6,u32=>0x80058000,*mut *const u16=>&mut p); // SIGDN_FILESYSPATH
    if hr < 0 || p.is_null() {
        if !p.is_null() {
            CoTaskMemFree(p as H);
        }
        return Err(ERROR);
    }
    let mut len = 0;
    while len < 32_768 && *p.add(len) != 0 {
        len += 1;
    }
    let path = (len > 0 && len < 32_768)
        .then(|| PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(p, len))));
    CoTaskMemFree(p as H);
    path.map(Some).ok_or(ERROR)
}
