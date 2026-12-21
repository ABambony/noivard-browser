//! Profile extension APIs, verified against WebView2.idl 1.0.2903.40.
use super::*;
use crate::extensions::{Entry, Id};
use std::{cell::RefCell, rc::Rc};
const PROFILE7: u128 = 0x7b4c7906a1aa4cb4b723db09f813d541;
const ADD: u128 = 0xdf1aab2782b94ab6aae8017a49398c14;
const LIST: u128 = 0xfce16a1cf10746018b75fc4940ae25d0;
const REMOVE: u128 = 0x8e41909a9b184bb18cdf930f467a50be;
const ENABLE: u128 = 0x30c186ce7fad421fa3bca8eaf071ddb8;
type Answer = Rc<RefCell<Option<(i32, Callback)>>>;
pub(crate) const TIMEOUT: &str =
    "WebView2 не подтвердил действие. Проверьте список через кнопку «Обновить».";
#[link(name = "user32")]
extern "system" {
    fn SetTimer(h: H, id: usize, interval: u32, callback: H) -> usize;
    fn KillTimer(h: H, id: usize) -> i32;
}
struct WakeTimer(usize);
impl Drop for WakeTimer {
    fn drop(&mut self) {
        unsafe {
            KillTimer(0, self.0);
        }
    }
}
#[repr(C)]
struct Completion {
    vt: *const H,
    table: [H; 4],
    refs: AtomicU32,
    iid: [u8; 16],
    state: Answer,
}
unsafe extern "system" fn query(s: *mut Completion, i: *const [u8; 16], out: *mut H) -> i32 {
    if out.is_null() || i.is_null() {
        return 0x80004003u32 as i32;
    }
    *out = 0;
    if *i != (*s).iid && *i != guid(0x0000000000000000c000000000000046) {
        return 0x80004002u32 as i32;
    }
    *out = s as H;
    retain(s);
    0
}
unsafe extern "system" fn retain(s: *mut Completion) -> u32 {
    (*s).refs.fetch_add(1, Ordering::Relaxed) + 1
}
unsafe extern "system" fn release(s: *mut Completion) -> u32 {
    let n = (*s).refs.fetch_sub(1, Ordering::AcqRel) - 1;
    if n == 0 {
        drop(Box::from_raw(s));
    }
    n
}
unsafe extern "system" fn with_obj(s: *mut Completion, h: i32, p: H) -> i32 {
    if h >= 0 {
        addref(p)
    }
    let p = if h >= 0 { p } else { 0 };
    *(*s).state.borrow_mut() = Some((h, Callback(p)));
    0
}
unsafe extern "system" fn bare(s: *mut Completion, h: i32) -> i32 {
    with_obj(s, h, 0)
}
fn failure(hr: i32) -> String {
    match hr as u32 {
        0x80070032 | 0x80004002 => {
            "Расширения недоступны. Обновите WebView2 и закройте другие версии NOIVARD.".into()
        }
        0x80070002 | 0x80070003 => "WebView2 не нашёл манифест или файлы расширения.".into(),
        0x8007139f => "Профиль занят другой версией NOIVARD. Закройте её и повторите.".into(),
        0x80070005 => "WebView2 отказал в доступе к расширению.".into(),
        _ => format!("WebView2 не выполнил операцию (0x{:08X}).", hr as u32),
    }
}
unsafe fn complete(iid: u128, f: impl FnOnce(H) -> i32) -> Result<Callback, String> {
    let state: Answer = Default::default();
    let fun = if matches!(iid, ADD | LIST) {
        with_obj as *const ()
    } else {
        bare as *const ()
    };
    let mut c = Box::new(Completion {
        vt: std::ptr::null(),
        table: [
            query as *const () as H,
            retain as *const () as H,
            release as *const () as H,
            fun as H,
        ],
        refs: AtomicU32::new(1),
        iid: guid(iid),
        state: state.clone(),
    });
    c.vt = c.table.as_ptr();
    let handler = Callback(Box::into_raw(c) as H);
    // WebView2 callbacks run on this STA. Wake the normal pump periodically
    // so a stalled runtime cannot trap the frame inside a profile call.
    let timer = SetTimer(0, 0, 100, 0);
    if timer == 0 {
        return Err("Не удалось запустить ожидание WebView2. Повторите действие.".into());
    }
    let _timer = WakeTimer(timer);
    let deadline = Instant::now() + Duration::from_secs(12);
    let hr = f(handler.0);
    if hr < 0 {
        return Err(failure(hr));
    }
    loop {
        if let Some((h, obj)) = state.borrow_mut().take() {
            return if h < 0 { Err(failure(h)) } else { Ok(obj) };
        }
        if Instant::now() >= deadline {
            return Err(TIMEOUT.into());
        }
        if !win::pump(false) {
            return Err("Окно закрывается.".into());
        }
    }
}
/// Keep a controller alive while the manager is the only browser surface.
/// Some runtimes terminate the browser process when its last controller closes.
pub(super) struct Manager {
    c: Callback,
    _host: win::service_host::WebHost,
}
impl Drop for Manager {
    fn drop(&mut self) {
        unsafe {
            call!(self.c.0, 24);
        }
    }
}
impl Engine {
    /// A failed opt-in may have left an old-compatible environment alive.
    /// Retry without dropping or interrupting any existing site controllers.
    pub(crate) unsafe fn ext_retry_idle(&mut self) {
        if !self.ext_allowed && self.pages.is_empty() && self.ext_manager.is_none() {
            dropref(self.profile);
            dropref(self.env);
            self.profile = 0;
            self.env = 0;
        }
    }
    pub unsafe fn ext_leave(&mut self) {
        if self.ext_manager.take().is_some() && self.pages.is_empty() {
            dropref(self.profile);
            dropref(self.env);
            self.profile = 0;
            self.env = 0;
        }
    }
    unsafe fn ext_profile(&mut self, a: &App) -> Result<Callback, String> {
        if a.private {
            return Err("Расширения отключены в приватном окне.".into());
        }
        if !self.init(&a.dir, false) {
            return Err("Не удалось запустить Microsoft Edge WebView2.".into());
        }
        if !self.ext_allowed {
            return Err("WebView2 запущен без поддержки расширений. Закройте другие версии браузера и повторите.".into());
        }
        if self.profile == 0 {
            // Open settings before visiting a site: obtain the normal profile using a
            // temporary invisible controller. No user tab is created or navigated.
            let host = win::service_host::WebHost::new(self.h)
                .ok_or("Не удалось открыть профиль WebView2.")?;
            let handler = cb(CreateCoreWebView2ControllerCompletedHandler, 0, 0);
            let c = Callback(wait(call!(self.env,3,H=>host.window,H=>handler.0)));
            if c.0 == 0 {
                return Err("Не удалось открыть профиль WebView2.".into());
            }
            call!(c.0,4,i32=>0);
            let v = Callback(obj(c.0, 25));
            let q = Callback(qi(v.0, _13));
            if q.0 != 0 {
                self.profile = obj(q.0, 105);
            }
            if self.profile != 0 {
                self.ext_manager = Some(Manager { c, _host: host });
            } else {
                call!(c.0, 24);
            }
        }
        let p = Callback(qi(self.profile, PROFILE7));
        if p.0 == 0 {
            Err(
                "Эта версия WebView2 не поддерживает управление расширениями. Обновите WebView2."
                    .into(),
            )
        } else {
            Ok(p)
        }
    }
    unsafe fn ext_objects(&mut self, a: &App) -> Result<Vec<(Entry, Callback)>, String> {
        let p = self.ext_profile(a)?;
        let l = complete(LIST, |h| call!(p.0,23,H=>h))?;
        if l.0 == 0 {
            return Err("WebView2 не вернул список расширений.".into());
        }
        let mut count = 0u32;
        let hr = call!(l.0,3,*mut u32=>&mut count);
        if hr < 0 {
            return Err(failure(hr));
        }
        let mut out = vec![];
        for i in 0..count {
            let mut h = 0;
            let hr = call!(l.0,4,u32=>i,*mut H=>&mut h);
            let item = Callback(h);
            if hr < 0 {
                return Err(failure(hr));
            }
            if h == 0 {
                return Err("Недоступная запись в списке расширений.".into());
            }
            if let Some(id) = Id::parse(&strval(h, 3)) {
                let mut on = 0;
                let hr = call!(h,6,*mut i32=>&mut on);
                if hr < 0 {
                    return Err(failure(hr));
                }
                out.push((
                    Entry {
                        id,
                        name: crate::extensions::label(&strval(h, 4)),
                        enabled: on != 0,
                    },
                    item,
                ));
            }
        }
        out.sort_by_cached_key(|(v, _)| v.name.to_lowercase());
        Ok(out)
    }
    pub unsafe fn ext_list(&mut self, a: &App) -> Result<Vec<Entry>, String> {
        Ok(self.ext_objects(a)?.into_iter().map(|v| v.0).collect())
    }
    pub unsafe fn ext_add(&mut self, a: &App, path: &Path) -> Result<(), String> {
        use std::os::windows::ffi::OsStrExt;
        let p = self.ext_profile(a)?;
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let ext = complete(ADD, |h| call!(p.0,22,*const u16=>wide.as_ptr(),H=>h))?;
        if ext.0 == 0 {
            Err("WebView2 не подтвердил добавление.".into())
        } else {
            Ok(())
        }
    }
    pub unsafe fn ext_change(&mut self, a: &App, id: Id, on: Option<bool>) -> Result<(), String> {
        let (_, e) = self
            .ext_objects(a)?
            .into_iter()
            .find(|(v, _)| v.id == id)
            .ok_or("Расширение больше не установлено.")?;
        if let Some(value) = on {
            complete(ENABLE, |h| call!(e.0,7,i32=>i32::from(value),H=>h))?;
        } else {
            complete(REMOVE, |h| call!(e.0,5,H=>h))?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "ext_native_smoke.rs"]
mod native_smoke;
