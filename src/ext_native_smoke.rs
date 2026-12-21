//! Windows-only, opt in with --ignored. Requires a matching WebView2Loader.dll
//! beside this *test executable*. Uses a new disposable UDF, never a user's profile.
use super::*;
use std::{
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
unsafe fn phase(e: &mut Engine, a: &App, f: &Fixture, index: u32, expected: &str) {
    let id = a.tab().id;
    assert!(e.create(id, a));
    assert!(e.navigate(id, &format!("{}/{index}", f.url)));
    let title = format!("phase-{index}-{expected}");
    let timer = SetTimer(0, 0, 50, 0);
    assert_ne!(timer, 0);
    let stop = Instant::now() + Duration::from_secs(20);
    let mut last = String::new();
    while Instant::now() < stop {
        last = strval(e.pages[&id].v, 48);
        if last.starts_with(&format!("phase-{index}-")) {
            break;
        }
        assert!(win::pump(false));
    }
    KillTimer(0, timer);
    assert_eq!(last, title);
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
        std::fs::write(
            folder.join("manifest.json"),
            include_bytes!("../tests/fixtures/local-extension/manifest.json"),
        )
        .unwrap();
        std::fs::write(
            folder.join("marker.js"),
            include_bytes!("../tests/fixtures/local-extension/marker.js"),
        )
        .unwrap();
        let a = App::new(Prefs::default(), false, dir.clone());
        let mut e = Engine::new(w.0);
        assert!(e.ext_list(&a).unwrap().is_empty());
        // The fresh profile must accept an extension from the manager even before
        // any real web tab exists (the first page is browser-owned Settings).
        e.ext_add(&a, &folder).unwrap();
        let rows = e.ext_list(&a).unwrap();
        assert_eq!(rows.len(), 1);
        let id = rows[0].id;
        assert!(rows[0].enabled);
        phase(&mut e, &a, &fixture, 1, "present");
        e.ext_change(&a, id, Some(false)).unwrap();
        assert!(!e.ext_list(&a).unwrap()[0].enabled);
        phase(&mut e, &a, &fixture, 2, "absent");
        // Restart while disabled: the disabled state must survive too.
        drop(e);
        let mut e = Engine::new(w.0);
        let rows = e.ext_list(&a).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, id);
        assert!(!rows[0].enabled);
        phase(&mut e, &a, &fixture, 3, "absent");
        e.ext_change(&a, id, Some(true)).unwrap();
        phase(&mut e, &a, &fixture, 7, "present");
        {
            let p = App::new(Prefs::default(), true, dir.clone());
            let mut private = Engine::new(w.0);
            assert!(private.ext_list(&p).is_err());
            phase(&mut private, &p, &fixture, 4, "absent");
        }
        drop(e);
        let mut e = Engine::new(w.0);
        let rows = e.ext_list(&a).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, id);
        phase(&mut e, &a, &fixture, 5, "present");
        e.ext_change(&a, id, None).unwrap();
        assert!(e.ext_list(&a).unwrap().is_empty());
        phase(&mut e, &a, &fixture, 6, "absent");
        drop(e);
        drop(a);
        drop(fixture);
        let _ = std::fs::remove_dir_all(&dir); // only this test's unique temporary profile
    }
}
