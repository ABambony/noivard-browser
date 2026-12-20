// Windows x64 COM ABI. Slot numbers follow Microsoft WebView2 SDK 1.0.2903.40.
// All browser objects are used on one STA. Callbacks enqueue work for the UI thread.
use super::*;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    sync::atomic::{AtomicU32, Ordering},
};
use win::{readw, signal, wide, Event, Rect, H};
#[path = "ids.rs"]
mod ids;
use ids::*;
#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(a: H, b: u32) -> i32;
    fn CoTaskMemFree(p: H);
}
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(p: *const u16, f: H, flags: u32) -> H;
    fn GetProcAddress(p: H, f: *const u8) -> H;
}
#[link(name = "shlwapi")]
extern "system" {
    fn SHCreateStreamOnFileEx(
        path: *const u16,
        mode: u32,
        attrs: u32,
        create: i32,
        template: H,
        out: *mut H,
    ) -> i32;
}
unsafe fn slot<T: Copy>(p: H, i: usize) -> T {
    assert!(p != 0);
    std::mem::transmute_copy(&*(*(p as *const *const H)).add(i))
}
macro_rules! call{($p:expr,$i:expr $(,$ty:ty=>$v:expr)*)=>{{let p=$p;slot::<unsafe extern "system" fn(H,$($ty),*)->i32>(p,$i)(p,$($v),*)}}}
#[path = "context.rs"]
pub(crate) mod context;
unsafe fn dropref(p: H) {
    if p != 0 {
        slot::<unsafe extern "system" fn(H) -> u32>(p, 2)(p);
    }
}
unsafe fn addref(p: H) {
    if p != 0 {
        slot::<unsafe extern "system" fn(H) -> u32>(p, 1)(p);
    }
}
fn guid(n: u128) -> [u8; 16] {
    let mut a = n.to_be_bytes();
    a[..4].reverse();
    a[4..6].reverse();
    a[6..8].reverse();
    a
}
unsafe fn qi(p: H, n: u128) -> H {
    let mut r = 0;
    if p != 0 {
        call!(p,0,*const u8=>guid(n).as_ptr(),*mut H=>&mut r);
    }
    r
}
unsafe fn obj(p: H, i: usize) -> H {
    let mut r = 0;
    call!(p,i,*mut H=>&mut r);
    r
}
unsafe fn get(p: H, i: usize) -> i32 {
    let mut v = 0;
    call!(p,i,*mut i32=>&mut v);
    v
}
unsafe fn strval(p: H, i: usize) -> String {
    let v = obj(p, i);
    if v == 0 {
        return String::new();
    }
    let s = readw(v as _);
    CoTaskMemFree(v);
    s
}
thread_local! {
 static READY:Cell<Option<H>>=const{Cell::new(None)};
 static POLICY:Cell<[usize;OPTS.len()]>=const{Cell::new([0;OPTS.len()])};
 static RULES:RefCell<privacy::Rules>=Default::default();
 static BLOCKED:RefCell<HashMap<usize,privacy::Counters>>=Default::default();
 static ORIGINS:RefCell<HashMap<usize,String>>=RefCell::new(HashMap::new());
 static COUNT:Cell<u64>=const{Cell::new(0)};
}
pub fn blocked(id: usize) -> u64 {
    BLOCKED.with(|m| m.borrow().get(&id).map_or(0, |stats| stats.total))
}
pub fn report(id: usize) -> Vec<privacy::BlockedHost> {
    BLOCKED.with(|m| {
        m.borrow()
            .get(&id)
            .map(privacy::Counters::report)
            .unwrap_or_default()
    })
}
fn origin(id: usize, url: &str) {
    ORIGINS.with(|o| {
        o.borrow_mut()
            .insert(id, privacy::site(url).unwrap_or_default())
    });
}
pub fn count() -> u64 {
    COUNT.with(Cell::get)
}
#[repr(C)]
struct Handler {
    table: *const [H; 4],
    vt: [H; 4],
    refs: AtomicU32,
    iid: [u8; 16],
    tab: usize,
    kind: u128,
    origin: Option<String>,
    env: H,
}
unsafe extern "system" fn query(s: *mut Handler, i: *const [u8; 16], out: *mut H) -> i32 {
    if out.is_null() || i.is_null() {
        return -2147467261;
    }
    *out = 0;
    if *i == (*s).iid || *i == guid(0x0000000000000000c000000000000046) {
        *out = s as H;
        retain(s);
        0
    } else {
        -2147467262
    }
}
unsafe extern "system" fn retain(s: *mut Handler) -> u32 {
    (*s).refs.fetch_add(1, Ordering::Relaxed) + 1
}
unsafe extern "system" fn release(s: *mut Handler) -> u32 {
    let n = (*s).refs.fetch_sub(1, Ordering::AcqRel) - 1;
    if n == 0 {
        drop(Box::from_raw(s))
    }
    n
}
unsafe extern "system" fn created(_s: *mut Handler, hr: i32, p: H) -> i32 {
    let v = if hr >= 0 { p } else { 0 };
    addref(v);
    READY.with(|q| q.set(Some(v)));
    0
}
unsafe extern "system" fn result(s: *mut Handler, hr: i32) -> i32 {
    let m = if hr < 0 {
        "Операция не выполнена"
    } else if (*s).kind == ClearBrowsingDataCompletedHandler {
        "Данные очищены"
    } else {
        "Снимок сохранён"
    };
    signal(Event::Note(m));
    0
}

// Read the PNG produced by the runtime, without fetching any site URLs ourselves.
unsafe extern "system" fn favicon(s: *mut Handler, hr: i32, stream: H) -> i32 {
    if hr < 0 || stream == 0 {
        return 0;
    }
    let Some(origin) = &(*s).origin else { return 0 };
    let mut png = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let mut n = 0;
        let hr =
            call!(stream,3,*mut u8=>chunk.as_mut_ptr(),u32=>chunk.len() as u32,*mut u32=>&mut n);
        if hr < 0 || n as usize > chunk.len() || png.len() + n as usize > 256 * 1024 {
            return 0;
        }
        png.extend_from_slice(&chunk[..n as usize]);
        if hr == 1 || n == 0 {
            break;
        }
    }
    if valid_icon(&png) {
        signal(Event::Favicon((*s).tab, origin.clone(), png))
    }
    0
}
unsafe extern "system" fn suspended(_: H, _: i32, _: i32) -> i32 {
    0
}
struct Callback(H);
impl Drop for Callback {
    fn drop(&mut self) {
        unsafe { dropref(self.0) }
    }
}
fn cb(kind: u128, tab: usize, env: H) -> Callback {
    let f = if kind == CreateCoreWebView2EnvironmentCompletedHandler
        || kind == CreateCoreWebView2ControllerCompletedHandler
    {
        created as *const ()
    } else if kind == GetFaviconCompletedHandler {
        favicon as *const ()
    } else if kind == TrySuspendCompletedHandler {
        suspended as *const ()
    } else if kind == ClearBrowsingDataCompletedHandler || kind == CapturePreviewCompletedHandler {
        result as *const ()
    } else {
        invoke as *const ()
    };
    let mut b = Box::new(Handler {
        table: std::ptr::null(),
        vt: [
            query as *const () as H,
            retain as *const () as H,
            release as *const () as H,
            f as H,
        ],
        refs: AtomicU32::new(1),
        iid: guid(kind),
        tab,
        kind,
        origin: None,
        env,
    });
    b.table = &b.vt;
    Callback(Box::into_raw(b) as H)
}
unsafe extern "system" fn invoke(s: *mut Handler, v: H, a: H) -> i32 {
    let h = &*s;
    let id = h.tab;
    let cfg = POLICY.with(Cell::get);
    if v == 0 {
        return 0;
    }
    if h.kind == ContextMenuRequestedEventHandler && a != 0 {
        context::request(id, a);
    } else if h.kind == HistoryChangedEventHandler {
        signal(Event::NavState(id, get(v, 38) != 0, get(v, 39) != 0));
    } else if h.kind == FocusChangedEventHandler {
        signal(Event::PaneFocus(id));
    } else if h.kind == DocumentTitleChangedEventHandler
        || h.kind == SourceChangedEventHandler
        || h.kind == NavigationCompletedEventHandler
    {
        let u = strval(v, 4);
        let title = strval(v, 48);
        if web(&u) {
            origin(id, &u);
            signal(Event::Update(
                id,
                Link::new(
                    if title.is_empty() {
                        host(&u).unwrap_or("")
                    } else {
                        &title
                    },
                    &u,
                ),
                h.kind == NavigationCompletedEventHandler,
                a != 0 && h.kind == NavigationCompletedEventHandler && get(a, 3) != 0,
            ));
        } else if h.kind == NavigationCompletedEventHandler {
            signal(Event::Busy(id, false))
        }
    } else if h.kind == FaviconChangedEventHandler {
        if let Some(origin) = icon_origin(&strval(v, 4)) {
            let q = qi(v, _15);
            if q != 0 {
                let callback = cb(GetFaviconCompletedHandler, id, 0);
                (*(callback.0 as *mut Handler)).origin = Some(origin.into());
                call!(q,112,i32=>0,H=>callback.0);
                dropref(q);
            }
        }
    } else if h.kind == IsDocumentPlayingAudioChangedEventHandler {
        let q = qi(v, _8);
        if q != 0 {
            signal(Event::Sound(id, get(q, 87) != 0));
            dropref(q)
        }
    } else if a != 0 {
        if h.kind == ProcessFailedEventHandler {
            match get(a, 3) {
                kind @ (0 | 1) => signal(Event::Crashed(id, kind == 0)),
                2 => signal(Event::Note("Страница не отвечает")),
                _ => {}
            }
        } else if h.kind == NavigationStartingEventHandler {
            let url = strval(a, 3);
            if !web(&url) && url != "about:blank" {
                call!(a,8,i32=>1);
            } else {
                BLOCKED.with(|m| m.borrow_mut().remove(&id));
                origin(id, &url);
                signal(Event::Busy(id, true))
            }
        } else if h.kind == NewWindowRequestedEventHandler {
            call!(a,6,i32=>1);
            let u = strval(a, 3);
            if (cfg[16] == 0 || get(a, 8) != 0) && web(&u) {
                signal(Event::Open(u, cfg[2] == 0))
            }
        } else if h.kind == PermissionRequestedEventHandler {
            let i = match get(a, 4) {
                1 => 23,
                2 => 22,
                3 => 24,
                4 => 25,
                _ => 29,
            };
            if i < 29 && cfg[i] != 0 {
                call!(a,7,i32=>2);
            }
        } else if h.kind == AcceleratorKeyPressedEventHandler {
            if matches!(get(a, 3), 0 | 2) {
                if let Some(e) = win::shortcut(get(a, 4)) {
                    call!(a,8,i32=>1);
                    signal(e)
                }
            }
        } else if h.kind == WebResourceRequestedEventHandler {
            let k = get(a, 7);
            if k > 1 && (cfg[15] != 0 || cfg[21] == 0) {
                let hide_image = k == 3 && cfg[21] == 0;
                let mut denied_host = None;
                if !hide_image && cfg[15] != 0 {
                    let req = obj(a, 3);
                    if req != 0 {
                        let url = strval(req, 3);
                        dropref(req);
                        denied_host = ORIGINS.with(|origins| {
                            RULES.with(|rules| {
                                rules.borrow().blocked_host(
                                    &url,
                                    origins.borrow().get(&id).map_or("", String::as_str),
                                )
                            })
                        });
                    }
                }
                if hide_image || denied_host.is_some() {
                    let mut r = 0;
                    call!(h.env,4,H=>0,i32=>403,*const u16=>wide("Blocked").as_ptr(),*const u16=>wide("Cache-Control: no-store").as_ptr(),*mut H=>&mut r);
                    if r != 0 {
                        let hr = call!(a,5,H=>r);
                        dropref(r);
                        if hr < 0 {
                            return 0;
                        }
                        if let Some(host) = denied_host {
                            BLOCKED.with(|m| m.borrow_mut().entry(id).or_default().record(host, k));
                        }
                        COUNT.with(|q| q.set(q.get().saturating_add(1)));
                    }
                }
            }
        } else if h.kind == DownloadStartingEventHandler {
            let d = obj(a, 10);
            if d != 0 {
                addref(a);
                signal(Event::SaveAs(id, a, d, strval(a, 6), cfg[26] != 0))
            } else {
                call!(a,5,i32=>1);
            }
        }
    }
    0
}

pub unsafe fn download_dir(prefs: &Prefs) -> PathBuf {
    if !prefs.folder.is_empty() {
        return prefs.folder.clone().into();
    }
    #[link(name = "shell32")]
    extern "system" {
        fn SHGetKnownFolderPath(id: *const u8, flags: u32, token: H, out: *mut H) -> i32;
    }
    let mut p = 0;
    let downloads = guid(0x374de290123f4565916439c4925e467b);
    if SHGetKnownFolderPath(downloads.as_ptr(), 0, 0, &mut p) >= 0 && p != 0 {
        let path = readw(p as _);
        CoTaskMemFree(p);
        return path.into();
    }
    PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Downloads")
}

// The operation owns the reference returned by get_DownloadOperation until
// the final state, independently of the deferred DownloadStarting callback.
pub struct Operation(H);
impl Drop for Operation {
    fn drop(&mut self) {
        unsafe { dropref(self.0) }
    }
}
impl Operation {
    pub unsafe fn refresh(&self, e: &mut downloads::Entry) {
        use downloads::State::*;
        let p = self.0;
        let mut state = 0;
        if call!(p,16,*mut i32=>&mut state) < 0 {
            e.update(Error(-1), false, e.received, e.total);
            return;
        }
        let mut total = 0i64;
        let mut received = e.received as i64;
        call!(p,12,*mut i64=>&mut total);
        call!(p,13,*mut i64=>&mut received);
        let reason = if state == 1 { get(p, 17) } else { 0 };
        let result = match (state, reason) {
            (2, _) => Done,
            (0, _) => Running,
            (1, 26) => Cancelled,
            (1, 28) => Paused,
            _ => Error(reason),
        };
        if result == Done {
            let path = strval(p, 15);
            if !path.is_empty() {
                e.path = path
            }
        }
        e.update(
            result,
            state == 1 && get(p, 21) != 0,
            received.max(0) as u64,
            total.max(0) as u64,
        );
    }
    pub unsafe fn command(&self, cmd: downloads::Command) -> bool {
        use downloads::Command::*;
        let i = match cmd {
            Cancel => 18,
            Pause => 19,
            Resume => 20,
            _ => return false,
        };
        call!(self.0, i) >= 0
    }
}
pub unsafe fn save_as(a: H, d: H, path: Option<&str>, ask: bool) -> Option<Operation> {
    let op = obj(a, 3);
    let ok = op != 0
        && path.is_some_and(|s| {
            Path::new(s).is_absolute() && (!ask || call!(a,7,*const u16=>wide(s).as_ptr()) >= 0)
        })
        && call!(a,9,i32=>1) >= 0;
    if !ok {
        call!(a,5,i32=>1);
    }
    let hr = call!(d, 3);
    dropref(d);
    dropref(a);
    if ok && hr >= 0 {
        Some(Operation(op))
    } else {
        dropref(op);
        None
    }
}
unsafe fn listen(p: H, idx: usize, kind: u128, id: usize, env: H) {
    let c = cb(kind, id, env);
    let mut token = 0i64;
    call!(p,idx,H=>c.0,*mut i64=>&mut token);
}
unsafe fn wait(hr: i32) -> H {
    if hr < 0 {
        return 0;
    }
    loop {
        if let Some(x) = READY.with(Cell::take) {
            return x;
        }
        if !win::pump(false) {
            return 0;
        }
    }
}
struct Page {
    c: H,
    v: H,
    audio: H,
    suspend: H,
    shown: bool,
    asleep: bool,
    zoom: i32,
}
impl Drop for Page {
    fn drop(&mut self) {
        unsafe {
            call!(self.c, 24);
            for p in [self.audio, self.suspend, self.v, self.c] {
                dropref(p)
            }
        }
    }
}
pub struct Engine {
    dll: H,
    env: H,
    pages: HashMap<usize, Page>,
    h: H,
    profile: H,
}
impl Drop for Engine {
    fn drop(&mut self) {
        self.pages.clear();
        unsafe {
            dropref(self.profile);
            dropref(self.env)
        }
    }
}
impl Engine {
    pub unsafe fn new(h: H) -> Self {
        CoInitializeEx(0, 2);
        Self {
            dll: 0,
            env: 0,
            pages: HashMap::new(),
            h,
            profile: 0,
        }
    }
    unsafe fn init(&mut self, dir: &Path) -> bool {
        if self.env != 0 {
            return true;
        }
        let Some(path) = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|v| v.join("WebView2Loader.dll")))
        else {
            return false;
        };
        if self.dll == 0 {
            self.dll = LoadLibraryExW(wide(&path.to_string_lossy()).as_ptr(), 0, 0x900);
        }
        let dll = self.dll;
        if dll == 0 {
            return false;
        }
        let f = GetProcAddress(dll, b"CreateCoreWebView2EnvironmentWithOptions\0".as_ptr());
        if f == 0 {
            return false;
        }
        let create: unsafe extern "system" fn(H, *const u16, H, H) -> i32 = std::mem::transmute(f);
        let callback = cb(CreateCoreWebView2EnvironmentCompletedHandler, 0, 0);
        self.env = wait(create(
            0,
            wide(&dir.join("Web").to_string_lossy()).as_ptr(),
            0,
            callback.0,
        ));
        self.env != 0
    }
    pub unsafe fn create(&mut self, id: usize, a: &App) -> bool {
        if self.pages.contains_key(&id) {
            return true;
        }
        if !self.init(&a.dir) {
            return false;
        }
        let callback = cb(CreateCoreWebView2ControllerCompletedHandler, id, 0);
        let c = if a.private {
            let e = qi(self.env, Environment10);
            if e == 0 {
                return false;
            }
            let opts = obj(e, 20);
            let val = if opts == 0 || call!(opts,6,i32=>1) < 0 {
                0
            } else {
                wait(call!(e,21,H=>self.h,H=>opts,H=>callback.0))
            };
            dropref(opts);
            dropref(e);
            val
        } else {
            wait(call!(self.env,3,H=>self.h,H=>callback.0))
        };
        if c == 0 {
            return false;
        }
        call!(c,4,i32=>0);
        let v = obj(c, 25);
        if v == 0 {
            dropref(c);
            return false;
        }
        listen(c, 15, FocusChangedEventHandler, id, 0);
        listen(c, 19, AcceleratorKeyPressedEventHandler, id, self.env);
        for (idx, kind) in [
            (7, NavigationStartingEventHandler),
            (11, SourceChangedEventHandler),
            (13, HistoryChangedEventHandler),
            (15, NavigationCompletedEventHandler),
            (23, PermissionRequestedEventHandler),
            (25, ProcessFailedEventHandler),
            (44, NewWindowRequestedEventHandler),
            (46, DocumentTitleChangedEventHandler),
            (55, WebResourceRequestedEventHandler),
        ] {
            listen(v, idx, kind, id, self.env)
        }
        call!(v,57,*const u16=>wide("*").as_ptr(),i32=>0);
        let menus = qi(v, _11);
        if menus != 0 {
            listen(menus, 100, ContextMenuRequestedEventHandler, id, 0);
            dropref(menus);
        }
        let icons = qi(v, _15);
        if icons != 0 {
            listen(icons, 109, FaviconChangedEventHandler, id, 0);
            dropref(icons)
        }
        let dl = qi(v, _4);
        if dl != 0 {
            listen(dl, 75, DownloadStartingEventHandler, id, self.env);
            dropref(dl)
        }
        let audio = qi(v, _8);
        if audio != 0 {
            listen(
                audio,
                85,
                IsDocumentPlayingAudioChangedEventHandler,
                id,
                self.env,
            )
        }
        if self.profile == 0 {
            let q = qi(v, _13);
            if q != 0 {
                self.profile = obj(q, 105);
                dropref(q)
            }
        }
        self.pages.insert(
            id,
            Page {
                c,
                v,
                audio,
                suspend: qi(v, _3),
                shown: false,
                asleep: false,
                zoom: 0,
            },
        );
        self.apply(a);
        true
    }
    pub unsafe fn apply(&self, a: &App) {
        let cfg = a.prefs.v;
        POLICY.with(|q| q.set(cfg));
        RULES.with(|r| {
            let mut rules = r.borrow_mut();
            rules.exceptions.clone_from(&a.prefs.exceptions);
            rules.blocked.clone_from(&a.prefs.blocked_domains);
        });
        if self.profile != 0 && !self.tracking(cfg[30]) {
            signal(Event::Note(
                "Обновите WebView2 для настройки защиты от слежки",
            ))
        }
        for p in self.pages.values() {
            let s = obj(p.v, 3);
            if s == 0 {
                continue;
            }
            call!(s,4,i32=>cfg[20] as i32);
            call!(s,6,i32=>0);
            call!(s,16,i32=>0);
            let q = qi(s, Settings4);
            if q != 0 {
                call!(q,26,i32=>(!a.private&&cfg[17]==1)as i32);
                call!(q,28,i32=>(!a.private&&cfg[18]==1)as i32);
                dropref(q)
            }
            dropref(s)
        }
        if self.profile != 0 {
            let path = download_dir(&a.prefs);
            if call!(self.profile,7,*const u16=>wide(&path.to_string_lossy()).as_ptr()) < 0 {
                signal(Event::Note("Не удалось выбрать папку для загрузок"))
            }
        }
    }
    pub unsafe fn tracking(&self, level: usize) -> bool {
        if self.profile == 0 {
            return true;
        }
        // ICoreWebView2Profile3::put_PreferredTrackingPreventionLevel
        let q = qi(self.profile, 0xb188e65956854e05bdbafc640e0f1992);
        if q == 0 {
            return false;
        }
        let ok = call!(q,14,i32=>level as i32) >= 0;
        dropref(q);
        ok
    }
    pub unsafe fn navigate(&self, id: usize, url: &str) -> bool {
        if !web(url) {
            return false;
        }
        let Some(p) = self.pages.get(&id) else {
            return false;
        };
        origin(id, url);
        call!(p.v,5,*const u16=>wide(url).as_ptr()) >= 0
    }
    pub fn remove(&mut self, id: usize) {
        BLOCKED.with(|m| m.borrow_mut().remove(&id));
        self.pages.remove(&id);
        if self.pages.is_empty() {
            unsafe {
                dropref(self.profile);
                dropref(self.env);
            }
            self.profile = 0;
            self.env = 0;
        }
        ORIGINS.with(|o| o.borrow_mut().remove(&id));
    }
    pub unsafe fn layout(&mut self, a: &App, r: Rect, focus: bool) {
        for t in &a.tabs {
            let Some(p) = self.pages.get_mut(&t.id) else {
                continue;
            };
            let show = a.page.is_none() && a.pane(t.id).is_some() && t.live;
            if show != p.shown {
                call!(p.c,4,i32=>show as i32);
                p.shown = show
            }
            let sleep = !show
                && a.prefs.v[12] > 0
                && !t.playing
                && !t.pinned
                && !t.busy
                && t.id != a.tab().id
                && !a.downloads.iter().any(|e| e.tab == t.id && e.active());
            if p.suspend != 0 && sleep != p.asleep {
                if sleep {
                    let cb = cb(TrySuspendCompletedHandler, t.id, 0);
                    call!(p.suspend,68,H=>cb.0);
                } else {
                    call!(p.suspend, 69);
                }
                p.asleep = sleep;
            }
            if p.audio != 0 {
                call!(p.audio,84,i32=>(t.muted||(t.id!=a.tab().id&&a.prefs.v[28]==1))as i32);
            }
            if show {
                let bounds = win::pane_bounds(a, t.id, r);
                call!(p.c,6,Rect=>bounds);
                if p.zoom != t.zoom {
                    call!(p.c,8,f64=>t.zoom as f64/100.);
                    p.zoom = t.zoom
                }
                if focus && t.id == a.tab().id {
                    call!(p.c,12,i32=>0);
                }
            }
        }
    }
    pub unsafe fn move_window(&self) {
        for p in self.pages.values() {
            call!(p.c, 23);
        }
    }
    pub unsafe fn action(&self, id: usize, idx: usize) -> bool {
        let Some(p) = self.pages.get(&id) else {
            return false;
        };
        match idx {
            40 | 41 => get(p.v, idx - 2) != 0 && call!(p.v, idx) >= 0,
            114 => {
                let q = qi(p.v, _16);
                if q == 0 {
                    return false;
                }
                let hr = call!(q,114,i32=>0);
                dropref(q);
                hr >= 0
            }
            31 | 43 | 51 => call!(p.v, idx) >= 0,
            _ => false,
        }
    }
    pub unsafe fn clear(&self, kind: i32) -> bool {
        let q = qi(self.profile, Profile2);
        if q == 0 {
            return false;
        }
        let c = cb(ClearBrowsingDataCompletedHandler, 0, 0);
        let hr = call!(q,10,i32=>kind,H=>c.0);
        dropref(q);
        hr >= 0
    }
    pub unsafe fn capture(&self, id: usize, path: &str) -> bool {
        let Some(p) = self.pages.get(&id) else {
            return false;
        };
        let mut stream = 0;
        if SHCreateStreamOnFileEx(wide(path).as_ptr(), 0x1011, 0x80, 1, 0, &mut stream) < 0 {
            return false;
        }
        let c = cb(CapturePreviewCompletedHandler, id, 0);
        let hr = call!(p.v,30,i32=>0,H=>stream,H=>c.0);
        dropref(stream);
        hr >= 0
    }
}
