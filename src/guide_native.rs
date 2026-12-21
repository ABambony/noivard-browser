//! Ordinary Windows topmost window; never discovers or communicates with games.
use super::*;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

#[link(name = "user32")]
extern "system" {
    fn RegisterHotKey(h: H, id: i32, modifiers: u32, key: u32) -> i32;
    fn UnregisterHotKey(h: H, id: i32) -> i32;
    fn IsWindowVisible(h: H) -> i32;
    fn IsWindow(h: H) -> i32;
    fn PostThreadMessageW(thread: u32, m: u32, w: H, l: H) -> i32;
}
#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(key: H, name: W, options: u32, access: u32, out: *mut H) -> i32;
    fn RegCloseKey(key: H) -> i32;
}
#[link(name = "ole32")]
extern "system" {
    fn CoCreateGuid(out: *mut [u32; 4]) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetStdHandle(id: u32) -> H;
    fn GetFileType(h: H) -> u32;
    fn GetDriveTypeW(root: W) -> u32;
    fn GetCurrentThreadId() -> u32;
}
const OWNER_GONE: u32 = 0x809e;
const HOTKEY: i32 = 0x47ab;
thread_local! {
    static VIEW:RefCell<Option<web::GuideView>>=const{RefCell::new(None)};
    static OWNER_WINDOW:Cell<H>=const{Cell::new(0)};
    static OWNER_ALIVE:RefCell<Option<Arc<AtomicBool>>>=const{RefCell::new(None)};
    static APP_CACHE:RefCell<Option<std::ffi::OsString>>=const{RefCell::new(None)};
    static CLOSED:Cell<bool>=const{Cell::new(false)};
    static REGISTERED:Cell<bool>=const{Cell::new(false)};
}

pub(super) fn mark_app_cache_args(args: &str) {
    APP_CACHE.with(|v| *v.borrow_mut() = Some(args.into()));
}
pub(super) fn live(h: H) -> bool {
    !CLOSED.with(Cell::get)
        && OWNER_ALIVE.with(|v| {
            v.borrow()
                .as_ref()
                .is_some_and(|a| a.load(Ordering::Acquire))
        })
        && unsafe { IsWindow(h) != 0 }
}
pub(super) unsafe fn owner_message(m: &Msg) -> bool {
    if m.hw != 0 || m.m != OWNER_GONE {
        return false;
    }
    let h = OWNER_WINDOW.with(Cell::get);
    if h == 0 {
        return false;
    }
    if !CLOSED.with(Cell::get) {
        SendMessageW(h, 0x10, 0, 0);
    }
    true
}
// Regular child windows must also regenerate our cache flag. Otherwise an
// internally generated flag would look like an external override one generation later.
pub(super) fn child_command(exe: &std::path::Path) -> Command {
    let mut cmd = Command::new(exe);
    let key = "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS";
    let current = std::env::var_os(key);
    if current.is_some() && APP_CACHE.with(|v| *v.borrow() == current) {
        // Strip only our own cache-size flag generated from an initially absent
        // variable. Never discard externally supplied WebView2 settings.
        cmd.env_remove(key);
    }
    cmd
}

pub(super) fn launch(url: &str) -> bool {
    if guide::origin(url).is_none() {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let mut cmd = child_command(&exe);
    let Ok(mut child) = cmd
        .arg(guide::FLAG)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let Some(mut pipe) = child.stdin.take() else {
        return false;
    };
    let url = url.to_owned();
    // Do not block the browser's GUI on the child startup, including pipe backpressure.
    std::thread::Builder::new()
        .name("guide-start".into())
        .spawn(move || {
            if guide::write_target(&mut pipe, &url).is_ok() {
                let _ = child.wait(); // owning the write end ties the guide to this process
            }
            drop(pipe);
        })
        .is_ok()
}

fn overrides_present() -> bool {
    if std::env::vars_os().any(|(key, _)| {
        key.to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("WEBVIEW2_")
    }) {
        return true;
    }
    // Even an app-specific enterprise override must not open a non-temporary profile.
    // Inspect only policy key existence, never read values or alter policy.
    unsafe {
        for root in [-2147483646isize, -2147483647isize] {
            for view in [0x100, 0x200] {
                for leaf in [
                    "UserDataFolder",
                    "AdditionalBrowserArguments",
                    "BrowserExecutableFolder",
                ] {
                    let path = wide(&format!(
                        r"Software\Policies\Microsoft\Edge\WebView2\{leaf}"
                    ));
                    let mut handle = 0;
                    let hr = RegOpenKeyExW(root, path.as_ptr(), 0, 1 | view, &mut handle);
                    if hr == 0 {
                        RegCloseKey(handle);
                        return true;
                    }
                    if hr != 2 && hr != 3 {
                        return true;
                    }
                }
            }
        }
    }
    false
}
struct Temp(PathBuf);
impl Temp {
    unsafe fn new() -> Option<Self> {
        let mut id = [0u32; 4];
        if CoCreateGuid(&mut id) < 0 {
            return None;
        }
        let base = std::env::temp_dir().canonicalize().ok()?;
        use std::path::{Component, Prefix};
        let drive = match base.components().next()? {
            Component::Prefix(p) => match p.kind() {
                Prefix::Disk(d) | Prefix::VerbatimDisk(d) => d,
                _ => return None,
            },
            _ => return None,
        };
        if GetDriveTypeW(wide(&format!("{}:\\", char::from(drive))).as_ptr()) != 3
            || base.components().any(|p| {
                ["noivard studio", "valebrowser"]
                    .iter()
                    .any(|name| p.as_os_str().to_string_lossy().eq_ignore_ascii_case(name))
            })
        {
            return None;
        }
        let p = base.join(format!(
            "NoivardGuide-{:08x}{:08x}{:08x}{:08x}",
            id[0], id[1], id[2], id[3]
        ));
        std::fs::create_dir(&p).ok()?;
        let owned = Self(p);
        std::fs::create_dir(owned.0.join("PrivateWeb")).ok()?;
        Some(owned)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        // WebView runtime can release handles asynchronously. Never chase other
        // folders, delete an effective override, or enumerate profiles on startup.
        for _ in 0..25 {
            match std::fs::remove_dir_all(&self.0) {
                Ok(()) => return,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
                _ => {}
            }
            std::thread::sleep(std::time::Duration::from_millis(80));
        }
    }
}
unsafe fn sync(h: H) {
    VIEW.with(|v| {
        if let Ok(mut v) = v.try_borrow_mut() {
            if let Some(viewer) = v.as_mut() {
                let mut r = Rect::default();
                GetClientRect(h, &mut r);
                viewer.layout(r, IsWindowVisible(h) != 0 && IsIconic(h) == 0);
            }
        }
    });
}
unsafe extern "system" fn guide_proc(h: H, m: u32, w: H, l: H) -> H {
    match m {
        0x0312 if w == HOTKEY as H && REGISTERED.with(Cell::get) => {
            if IsWindowVisible(h) != 0 && IsIconic(h) == 0 {
                ShowWindow(h, 0);
            } else {
                ShowWindow(h, 4);
            }
            0
        }
        0x02e0 if l != 0 => {
            let r = *(l as *const Rect);
            SetWindowPos(h, 0, r.l, r.t, r.r - r.l, r.b - r.t, 0x14);
            0
        }
        3 | 5 | 0x18 => {
            let res = DefWindowProcW(h, m, w, l);
            sync(h);
            res
        }
        0x10 => {
            // COM may re-enter during layout. Do not borrow the viewer twice.
            let Ok(viewer) = VIEW.with(|v| v.try_borrow_mut().map(|mut v| v.take())) else {
                PostMessageW(h, 0x10, 0, 0);
                return 0;
            };
            drop(viewer);
            DestroyWindow(h);
            0
        }
        2 => {
            CLOSED.with(|c| c.set(true));
            if REGISTERED.with(|v| v.replace(false)) {
                UnregisterHotKey(h, HOTKEY);
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
unsafe fn fail(h: H, reason: &str) {
    // A non-modal message, still covered by the owner pipe lifetime.
    SetWindowTextW(h, wide("Гайд недоступен").as_ptr());
    CreateWindowExW(
        0,
        wide("STATIC").as_ptr(),
        wide(reason).as_ptr(),
        0x50000000,
        px(16),
        px(18),
        px(410),
        px(130),
        h,
        0,
        GetModuleHandleW(std::ptr::null()),
        0,
    );
    let mut m = Msg::default();
    while GetMessageW(&mut m, 0, 0, 0) > 0 {
        if owner_message(&m) {
            continue;
        }
        TranslateMessage(&m);
        DispatchMessageW(&m);
    }
    if live(h) {
        DestroyWindow(h);
    }
}
pub(super) unsafe fn run(inst: H) {
    // This process has not constructed a regular window, profile, session or App.
    if GetFileType(GetStdHandle(-10i32 as u32)) != 3 {
        return;
    } // anonymous pipe, not console or file
    let mut stdin = std::io::stdin();
    let Some(url) = guide::read_target(&mut stdin) else {
        return;
    };
    let Some(origin) = guide::origin(&url) else {
        return;
    };
    let class = wide("NOIVARDGuideWindow");
    let wc = Wc {
        style: 0,
        proc: guide_proc,
        cls: 0,
        win: 0,
        inst,
        icon: LoadIconW(inst, 1 as W),
        cursor: LoadCursorW(0, 32512 as W),
        bg: 6,
        menu: std::ptr::null(),
        name: class.as_ptr(),
    };
    if RegisterClassW(&wc) == 0 {
        return;
    }
    // The standard caption, resize border, minimize/close and taskbar entry
    // remain available even when some other application owns the shortcut.
    let h = CreateWindowExW(
        0x00040008,
        class.as_ptr(),
        wide("Гайд · загрузка…").as_ptr(),
        0x02ce0000,
        i32::MIN,
        0,
        px(500),
        px(570),
        0,
        0,
        inst,
        0,
    );
    if h == 0 {
        return;
    }
    // EOF or unexpected input after the one target closes our own window even
    // when the launching browser crashes. This does not watch the game process.
    let thread = GetCurrentThreadId();
    OWNER_WINDOW.with(|w| w.set(h));
    let alive = Arc::new(AtomicBool::new(true));
    OWNER_ALIVE.with(|v| *v.borrow_mut() = Some(alive.clone()));
    if std::thread::Builder::new()
        .name("guide-owner".into())
        .spawn(move || {
            let _ = stdin.read(&mut [0u8; 1]);
            alive.store(false, Ordering::Release);
            PostThreadMessageW(thread, OWNER_GONE, 0, 0);
        })
        .is_err()
    {
        DestroyWindow(h);
        return;
    }
    let m = monitor(h).work;
    SCALE.with(|s| s.set(GetDpiForWindow(h).max(96) as i32));
    let w = px(500).min(m.r - m.l);
    let height = px(570).min(m.b - m.t);
    SetWindowPos(
        h,
        -1,
        (m.r - w - px(18)).max(m.l),
        (m.t + px(18)).min(m.b - height),
        w,
        height,
        0x10,
    );
    ShowWindow(h, 4);
    if overrides_present() {
        fail(
            h,
            "Изоляцию профиля нельзя гарантировать: заданы параметры WebView2. Гайд не открыт.",
        );
        return;
    }
    let Some(temp) = Temp::new() else {
        fail(
            h,
            "Не удалось создать отдельную временную папку гайда на локальном диске.",
        );
        return;
    };
    let Some(viewer) = web::GuideView::open(h, &temp.0, &url) else {
        if live(h) {
            fail(h,"Не удалось открыть отдельный профиль. Проверьте Microsoft Edge WebView2 Runtime и доступ к временной папке.");
        }
        return;
    };
    if !live(h) {
        if !CLOSED.with(Cell::get) {
            DestroyWindow(h);
        }
        return;
    }
    VIEW.with(|v| *v.borrow_mut() = Some(viewer));
    let registered = RegisterHotKey(h, HOTKEY, 0x4006, 0x78) != 0; // CTRL | SHIFT | NOREPEAT; F9
    REGISTERED.with(|v| v.set(registered));
    let shortcut = if registered {
        "Ctrl+Shift+F9"
    } else {
        "Ctrl+Shift+F9 недоступно • сверните окно"
    };
    SetWindowTextW(
        h,
        wide(&format!(
            "Гайд · {} · {shortcut}",
            origin.split_once("://").map_or(&*origin, |(_, h)| h)
        ))
        .as_ptr(),
    );
    sync(h);
    let mut msg = Msg::default();
    while GetMessageW(&mut msg, 0, 0, 0) > 0 {
        if owner_message(&msg) {
            continue;
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    drop(VIEW.with(|v| v.borrow_mut().take()));
    if !CLOSED.with(Cell::get) {
        DestroyWindow(h);
    }
}
