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
unsafe fn phase(
    e: &mut Engine,
    a: &App,
    f: &Fixture,
    index: u32,
    checkpoint: &str,
    expected: &str,
) {
    let id = a.tab().id;
    assert!(e.create(id, a), "{checkpoint}: failed to create WebView");
    assert!(
        e.navigate(id, &format!("{}/{index}", f.url)),
        "{checkpoint}: loopback navigation failed"
    );
    let title = format!("phase-{index}-{expected}");
    let timer = SetTimer(0, 0, 50, 0);
    assert_ne!(timer, 0, "{checkpoint}: timer failed");
    let stop = Instant::now() + Duration::from_secs(20);
    let mut last = String::new();
    while Instant::now() < stop {
        last = strval(e.pages[&id].v, 48);
        if last.starts_with(&format!("phase-{index}-")) {
            break;
        }
        assert!(win::pump(false), "{checkpoint}: message pump exited");
    }
    KillTimer(0, timer);
    assert_eq!(last, title, "{checkpoint}: unexpected loopback DOM marker");
}
// Startup and controller changes can alter WebView2's unrelated inventory.
fn assert_prior_entries(rows: &[Entry], baseline: &[Entry], checkpoint: &str) {
    for (i, row) in rows.iter().enumerate() {
        assert!(
            !rows[..i].iter().any(|other| other.id == row.id),
            "{checkpoint}: duplicate extension ID {:?}",
            row.id
        );
        if let Some(before) = baseline.iter().find(|before| before.id == row.id) {
            assert_eq!(
                row.name, before.name,
                "{checkpoint}: initial entry label changed for {:?}",
                row.id
            );
            assert_eq!(
                row.enabled, before.enabled,
                "{checkpoint}: initial entry state changed for {:?}",
                row.id
            );
        }
    }
}

unsafe fn assert_inventory(
    e: &mut Engine,
    a: &App,
    baseline: &[Entry],
    fixture: (Id, &str),
    enabled: Option<bool>,
    checkpoint: &str,
) {
    let (id, name) = fixture;
    let rows = e
        .ext_list(a)
        .unwrap_or_else(|err| panic!("{checkpoint}: {err}"));
    assert_prior_entries(&rows, baseline, checkpoint);
    let mut named = rows.iter().filter(|row| row.name == name);
    let by_name = named.next();
    assert!(
        named.next().is_none(),
        "{checkpoint}: duplicate fixture name"
    );
    let by_id = rows.iter().find(|row| row.id == id);
    if let Some(enabled) = enabled {
        let row = by_id.unwrap_or_else(|| {
            panic!(
                "{checkpoint}: expected fixture ID {id:?} missing; matching name listed: {}",
                by_name.is_some()
            )
        });
        assert_eq!(
            row.name, name,
            "{checkpoint}: fixture name changed for {id:?}"
        );
        assert_eq!(
            row.enabled, enabled,
            "{checkpoint}: wrong fixture state for {id:?}"
        );
    } else {
        assert!(
            by_id.is_none() && by_name.is_none(),
            "{checkpoint}: removed fixture ID or name is still listed"
        );
    }
}

unsafe fn added_fixture(e: &mut Engine, a: &App, baseline: &[Entry], name: &str) -> Id {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let rows = e.ext_list(a).expect("after-add: WebView2 inventory");
        assert_prior_entries(&rows, baseline, "after-add");
        let mut named = rows.iter().filter(|row| row.name == name);
        if let Some(row) = named.next() {
            assert!(named.next().is_none(), "after-add: duplicate fixture name");
            assert!(
                !baseline.iter().any(|before| before.id == row.id),
                "after-add: fixture ID was present before install"
            );
            assert!(
                row.enabled,
                "after-add: newly added fixture must be enabled"
            );
            return row.id;
        }
        assert!(
            Instant::now() < deadline,
            "after-add: fixture name never appeared"
        );
        thread::sleep(Duration::from_millis(50));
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
        let baseline = e
            .ext_list(&a)
            .expect("before-add: initial WebView2 inventory");
        assert_prior_entries(&baseline, &[], "before-add");
        assert!(
            !baseline.iter().any(|row| row.name == name),
            "before-add: fixture name already listed"
        );
        // Install before a real site tab exists. Only the unique newly
        // listed entry matching this exact fixture manifest may be changed.
        e.ext_add(&a, &folder).expect("after-add: install fixture");
        let id = added_fixture(&mut e, &a, &baseline, name);
        phase(&mut e, &a, &fixture, 1, "after-add", "present");

        e.ext_change(&a, id, Some(false))
            .expect("after-disable: disable fixture");
        assert_inventory(
            &mut e,
            &a,
            &baseline,
            (id, name),
            Some(false),
            "after-disable",
        );
        phase(&mut e, &a, &fixture, 2, "after-disable", "absent");

        drop(e);
        let mut e = Engine::new(w.0);
        assert_inventory(
            &mut e,
            &a,
            &baseline,
            (id, name),
            Some(false),
            "disabled-restart",
        );
        phase(&mut e, &a, &fixture, 3, "disabled-restart", "absent");
        e.ext_change(&a, id, Some(true))
            .expect("after-enable: enable fixture");
        assert_inventory(
            &mut e,
            &a,
            &baseline,
            (id, name),
            Some(true),
            "after-enable",
        );
        phase(&mut e, &a, &fixture, 7, "after-enable", "present");
        {
            let p = App::new(Prefs::default(), true, dir.clone());
            let mut private = Engine::new(w.0);
            assert!(
                private.ext_list(&p).is_err(),
                "private: extension manager became accessible"
            );
            phase(&mut private, &p, &fixture, 4, "private", "absent");
        }
        drop(e);
        let mut e = Engine::new(w.0);
        assert_inventory(
            &mut e,
            &a,
            &baseline,
            (id, name),
            Some(true),
            "enabled-restart",
        );
        phase(&mut e, &a, &fixture, 5, "enabled-restart", "present");
        e.ext_change(&a, id, None)
            .expect("after-remove: remove fixture");
        assert_inventory(&mut e, &a, &baseline, (id, name), None, "after-remove");
        phase(&mut e, &a, &fixture, 6, "after-remove", "absent");

        drop(e);
        let mut e = Engine::new(w.0);
        assert_inventory(&mut e, &a, &baseline, (id, name), None, "removed-restart");
        phase(&mut e, &a, &fixture, 8, "removed-restart", "absent");
        drop(e);
        drop(a);
        drop(fixture);
        let _ = std::fs::remove_dir_all(&dir); // only this test's unique temporary profile
    }
}
