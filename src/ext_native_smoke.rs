//! Windows-only, opt in with --ignored. Requires a matching WebView2Loader.dll
//! beside this *test executable*. Uses a new disposable UDF, never a user's profile.
use super::*;
use std::{
    cell::Cell,
    io::{Read, Write},
    net::TcpListener,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
#[link(name = "user32")]
extern "system" {
    fn CreateWindowExW(
        style: u32,
        class: *const u16,
        name: *const u16,
        flags: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: H,
        menu: H,
        inst: H,
        arg: H,
    ) -> H;
    fn DestroyWindow(h: H) -> i32;
    fn SetTimer(h: H, id: usize, millis: u32, cb: H) -> usize;
    fn KillTimer(h: H, id: usize) -> i32;
}
struct Window(H);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}
struct Fixture {
    url: String,
    stop: Arc<AtomicBool>,
    server: Option<thread::JoinHandle<()>>,
}
impl Fixture {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        listener.set_nonblocking(true).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        let server = thread::spawn(move || {
            while !done.load(Ordering::Relaxed) {
                let Ok((mut c, _)) = listener.accept() else {
                    thread::sleep(Duration::from_millis(10));
                    continue;
                };
                c.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
                let mut buf = [0u8; 2048];
                let Ok(n) = c.read(&mut buf) else { continue };
                let req = String::from_utf8_lossy(&buf[..n]);
                let key = req
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("")
                    .trim_start_matches('/')
                    .parse::<u32>()
                    .unwrap_or(0);
                let body = format!(
                    r#"<!doctype html><html><head><title>waiting</title></head><body>NOIVARD local extension test<script>
addEventListener('load',()=>setTimeout(()=>{{document.title="phase-{key}-"+(document.documentElement.dataset.noivardQaMarker==="present"?"present":"absent")}},600));
</script></body></html>"#
                );
                let _=write!(c,"HTTP/1.1 200 OK\r\nCache-Control: no-store\r\nContent-Length: {}\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n{}",body.len(),body);
            }
        });
        Self {
            url,
            stop,
            server: Some(server),
        }
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.server.take() {
            let _ = t.join();
        }
    }
}
// WebView2 SDK 1.0.2903.40: Environment5 is the native completion fence
// for *all* browser processes and resources associated with this UDF.
const EXIT_ENV5: u128 = 0x319e423de0d74b8d9254ae9475de9b17;
const EXIT_HANDLER: u128 = 0xfa504257a2164911a860fe8825712861;

#[repr(C)]
struct ExitHandler {
    vt: *const H,
    table: [H; 4],
    refs: AtomicU32,
    pid: u32,
    result: Rc<Cell<Option<i32>>>,
}

unsafe extern "system" fn exit_query(
    this: *mut ExitHandler, iid: *const [u8; 16], out: *mut H,
) -> i32 {
    if out.is_null() {
        return 0x80004003u32 as i32;
    }
    *out = 0;
    if iid.is_null() {
        return 0x80004003u32 as i32;
    }
    if *iid != guid(EXIT_HANDLER) && *iid != guid(0x0000000000000000c000000000000046) {
        return 0x80004002u32 as i32;
    }
    *out = this as H;
    exit_retain(this);
    0
}
unsafe extern "system" fn exit_retain(this: *mut ExitHandler) -> u32 {
    (*this).refs.fetch_add(1, Ordering::Relaxed) + 1
}
unsafe extern "system" fn exit_release(this: *mut ExitHandler) -> u32 {
    let refs = (*this).refs.fetch_sub(1, Ordering::AcqRel) - 1;
    if refs == 0 {
        drop(Box::from_raw(this));
    }
    refs
}
unsafe extern "system" fn exit_event(this: *mut ExitHandler, _sender: H, args: H) -> i32 {
    if args == 0 {
        (*this).result.set(Some(0x80004003u32 as i32));
        return 0;
    }
    let mut pid = 0u32;
    let hr = call!(args,4,*mut u32=>&mut pid);
    if hr < 0 {
        (*this).result.set(Some(hr));
    } else if pid == (*this).pid {
        let mut kind = -1i32;
        let hr = call!(args,3,*mut i32=>&mut kind);
        (*this).result.set(Some(if hr < 0 { hr } else { kind }));
    }
    0
}

struct ExitSubscription {
    env: Callback,
    token: i64,
}
impl Drop for ExitSubscription {
    fn drop(&mut self) {
        unsafe {
            call!(self.env.0,13,i64=>self.token);
        }
    }
}

unsafe fn stop_browser(e: Engine, tab: usize, stage: &str) {
    // Subscribe while the exact real page and its native browser are live.
    let mut pid = 0u32;
    let hr = call!(e.pages[&tab].v,37,*mut u32=>&mut pid);
    assert!(hr >= 0 && pid != 0, "{stage}: WebView2 PID unavailable ({hr:#x})");
    let env = Callback(qi(e.env, EXIT_ENV5));
    assert_ne!(env.0, 0, "{stage}: WebView2 Environment5 unavailable");
    let result = Rc::new(Cell::new(None));
    let mut handler = Box::new(ExitHandler {
        vt: std::ptr::null(),
        table: [
            exit_query as *const () as H,
            exit_retain as *const () as H,
            exit_release as *const () as H,
            exit_event as *const () as H,
        ],
        refs: AtomicU32::new(1),
        pid,
        result: result.clone(),
    });
    handler.vt = handler.table.as_ptr();
    let handler = Callback(Box::into_raw(handler) as H);
    let mut token = 0i64;
    let hr = call!(env.0,12,H=>handler.0,*mut i64=>&mut token);
    assert!(hr >= 0, "{stage}: could not subscribe to BrowserProcessExited ({hr:#x})");
    // Keep the registered handler and its original environment alive through
    // shutdown; remove the handler before relinquishing that environment.
    let _subscription = ExitSubscription { env, token };
    let timer = SetTimer(0, 0, 50, 0);
    assert_ne!(timer, 0, "{stage}: could not wake the STA message pump");
    let _timer = WakeTimer(timer);
    eprintln!("{stage}: awaiting WebView2 {pid} ({}) shutdown", strval(e.env, 5));
    drop(e);
    let deadline = Instant::now() + Duration::from_secs(20);
    while result.get().is_none() {
        assert!(Instant::now() < deadline, "{stage}: WebView2 {pid} did not release the UDF");
        assert!(win::pump(false), "{stage}: message pump closed while waiting for WebView2 {pid}");
    }
    assert_eq!(result.get(), Some(0), "{stage}: WebView2 {pid} did not exit normally");
    eprintln!("{stage}: WebView2 {pid} exited normally; UDF released");
}

unsafe fn phase(e: &mut Engine, a: &App, f: &Fixture, index: u32, expected: &str) {
    let id = a.tab().id;
    assert!(e.create(id, a));
    assert!(e.navigate(id, &format!("{}/{index}", f.url)));
    let title = format!("phase-{index}-{expected}");
    let timer = SetTimer(0, 0, 50, 0);
    assert_ne!(timer, 0);
    let stop = Instant::now() + Duration::from_secs(20);
    let host = e.h;
    let mut last = String::new();
    while Instant::now() < stop {
        last = strval(e.pages[&id].v, 48);
        if last.starts_with(&format!("phase-{index}-")) {
            break;
        }
        assert!(win::pump_engine_fixture(e, host));
    }
    KillTimer(0, timer);
    assert_eq!(last, title);
}
// The runtime may seed its own entries in an otherwise clean profile.
#[track_caller]
fn assert_inventory(rows: &[Entry], baseline: &[Entry], fixture: Option<(Id, &str, bool)>) {
    assert_eq!(
        rows.len(),
        baseline.len() + usize::from(fixture.is_some()),
        "extension inventory mismatch: baseline={baseline:?}; current={rows:?}; expected fixture={fixture:?}",
    );
    for before in baseline {
        let mut entries = rows.iter().filter(|row| row.id == before.id);
        let after = entries.next().expect("baseline extension missing");
        assert!(entries.next().is_none(), "duplicate baseline extension ID");
        assert_eq!(after.name, before.name, "baseline extension label changed");
        assert_eq!(after.enabled, before.enabled, "baseline extension state changed");
    }
    if let Some((id, name, enabled)) = fixture {
        assert!(!baseline.iter().any(|row| row.id == id));
        let mut entries = rows.iter().filter(|row| row.id == id);
        let row = entries.next().expect("test extension missing");
        assert!(entries.next().is_none(), "duplicate test extension ID");
        assert_eq!(row.name, name);
        assert_eq!(row.enabled, enabled);
    }
}

#[test]
#[ignore = "Native WebView2 Runtime and an adjacent x64 SDK loader are required"]
fn local_extension_lifecycle_and_private_isolation() {
    unsafe {
        let w = Window(CreateWindowExW(
            0,
            wide("STATIC").as_ptr(),
            wide("NOIVARD isolated test").as_ptr(),
            0x80000000,
            0,
            0,
            300,
            200,
            0,
            0,
            0,
            0,
        ));
        assert_ne!(w.0, 0);
        let fixture = Fixture::new();
        let dir = std::env::temp_dir().join(format!(
            "noivard-ext-sandbox-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&dir).unwrap();
        let folder: PathBuf = dir.join("fixture");
        std::fs::create_dir(&folder).unwrap();
        let manifest = include_bytes!("../tests/fixtures/local-extension/manifest.json");
        let metadata: serde_json::Value = serde_json::from_slice(manifest).unwrap();
        let name = metadata["name"].as_str().expect("fixture extension name");
        std::fs::write(folder.join("manifest.json"), manifest).unwrap();
        std::fs::write(
            folder.join("marker.js"),
            include_bytes!("../tests/fixtures/local-extension/marker.js"),
        )
        .unwrap();
        let a = App::new(Prefs::default(), false, dir.clone());
        let mut e = Engine::new(w.0);
        let baseline = e.ext_list(&a).expect("initial runtime inventory");
        assert_inventory(&baseline, &baseline, None);
        // Install from the manager before a real site tab exists. Track only the
        // newly created fixture ID, never an extension seeded by the runtime.
        e.ext_add(&a, &folder).unwrap();
        let rows = e.ext_list(&a).unwrap();
        let mut added = rows.iter().filter(|row| !baseline.iter().any(|before| before.id == row.id));
        let id = added.next().expect("fixture did not create a new ID").id;
        assert!(added.next().is_none(), "unexpected extra extension IDs");
        let expected = |enabled| Some((id, name, enabled));
        assert_inventory(&rows, &baseline, expected(true));
        phase(&mut e, &a, &fixture, 1, "present");
        e.ext_change(&a, id, Some(false)).unwrap();
        assert_inventory(&e.ext_list(&a).unwrap(), &baseline, expected(false));
        phase(&mut e, &a, &fixture, 2, "absent");
        // Restart while disabled: the disabled state must survive too.
        stop_browser(e, a.tab().id, "restart-disabled");
        let mut e = Engine::new(w.0);
        assert_inventory(&e.ext_list(&a).unwrap(), &baseline, expected(false));
        phase(&mut e, &a, &fixture, 3, "absent");
        e.ext_change(&a, id, Some(true)).unwrap();
        assert_inventory(&e.ext_list(&a).unwrap(), &baseline, expected(true));
        phase(&mut e, &a, &fixture, 7, "present");
        {
            let p = App::new(Prefs::default(), true, dir.clone());
            let mut private = Engine::new(w.0);
            assert!(private.ext_list(&p).is_err());
            phase(&mut private, &p, &fixture, 4, "absent");
        }
        stop_browser(e, a.tab().id, "restart-enabled-after-private");
        let mut e = Engine::new(w.0);
        assert_inventory(&e.ext_list(&a).unwrap(), &baseline, expected(true));
        phase(&mut e, &a, &fixture, 5, "present");
        e.ext_change(&a, id, None).unwrap();
        assert_inventory(&e.ext_list(&a).unwrap(), &baseline, None);
        phase(&mut e, &a, &fixture, 6, "absent");
        stop_browser(e, a.tab().id, "restart-removed");
        let mut e = Engine::new(w.0);
        assert_inventory(&e.ext_list(&a).unwrap(), &baseline, None);
        phase(&mut e, &a, &fixture, 8, "absent");
        stop_browser(e, a.tab().id, "cleanup");
        drop(a);
        drop(fixture);
        let _ = std::fs::remove_dir_all(&dir); // only this test's unique temporary profile
    }
}
