use super::*;
use crate::ui::{render, Act};
fn new() -> App {
    App::new(Prefs::default(), false, PathBuf::new())
}
#[test]
fn no_engine_on_start() {
    let mut a = new();
    for i in 0..50 {
        a.add(Link::new(&format!("Tab {i}"), ""), true)
    }
    assert!(a.tabs.iter().all(|t| !t.live));
}
#[test]
fn domain() {
    assert_eq!(address("example.org").unwrap(), "https://example.org");
    assert_eq!(address("localhost:5173").unwrap(), "http://localhost:5173");
    assert_eq!(host("https://[::1]:8080/?test"), Some("[::1]"));
}
#[test]
fn search() {
    assert_eq!(
        dest("one & two", 0).unwrap(),
        "https://www.google.com/search?q=one%20%26%20two"
    );
    for i in 0..4 {
        assert!(web(&dest("Київ", i).unwrap()))
    }
}
#[test]
fn rejects() {
    for s in [
        "ftp://a.com",
        "javascript:alert(document.domain)",
        "https://x@y.com/",
        "file:///c:/",
        "https://host:66666",
        "data:text/html,x",
        "https://a.com\\@b.com",
        "https://a.com\n",
    ] {
        assert!(!web(s), "{s}")
    }
}
#[test]
fn filter() {
    assert!(block("https://ad.doubleclick.net/a", "https://test.net"));
    for u in [
        "https://fakedoubleclick.net",
        "https://doubleclick.net.test",
        "https://accounts.google.com/",
    ] {
        assert!(!block(u, "https://test.net"))
    }
    assert!(!block(
        "https://a.doubleclick.net",
        "https://doubleclick.net/"
    ))
}
#[test]
fn settings() {
    let mut a = Prefs::default();
    for (i, t) in OPTS.iter().enumerate() {
        a.v[i] = t.2.len().max(2) - 1
    }
    let b = Prefs::decode(&a.encode());
    assert_eq!(a.v, b.v);
    assert_eq!(a.pins, b.pins)
}
#[test]
fn malformed() {
    let p = Prefs::decode("VALE3\nO\t0\t100\nO\t100\t4\nT\ta\tfile:///etc");
    assert_eq!(p.v, Prefs::default().v);
    assert!(p.session.is_empty())
}
#[test]
fn restore() {
    let mut p = Prefs::default();
    p.v[1] = 1;
    p.session = p.pins.clone();
    p.selected = 2;
    let a = App::new(Prefs::decode(&p.encode()), false, PathBuf::new());
    assert_eq!(a.tab().link, p.pins[2]);
    assert!(a.tabs.iter().all(|t| !t.live));
}
#[test]
fn private() {
    let mut p = Prefs::default();
    p.v[1] = 1;
    p.session = p.pins.clone();
    let a = App::new(p, true, PathBuf::new());
    assert_eq!(a.tabs.len(), 1);
    assert!(a.home())
}
#[test]
fn idle() {
    let mut a = new();
    let mut t = Tab::new(2, 100);
    t.live = true;
    t.last = Instant::now() - Duration::from_secs(930);
    assert!(t.sleepy(&a.prefs));
    t.playing = true;
    assert!(!t.sleepy(&a.prefs));
    t.playing = false;
    t.pinned = true;
    assert!(!t.sleepy(&a.prefs));
    t.pinned = false;
    a.prefs.v[11] = 0;
    assert!(!t.sleepy(&a.prefs));
}
#[test]
fn roundtrip() {
    let mut a = Prefs::default();
    let e = Link::new("Мій сайт & <1>", "https://domain.org/test?a=1&b=2");
    a.star(e.clone());
    let doc = export(&a.stars);
    let mut list = vec![];
    assert_eq!(import(&mut list, &doc), 1);
    assert_eq!(import(&mut list, &doc), 0);
    assert_eq!(list, a.stars);
    a.star(e);
    assert!(a.stars.is_empty())
}
#[test]
fn history() {
    let mut p = Prefs::default();
    for i in 0..600 {
        p.visit(Link::new("x", &format!("https://example.org/{i}")))
    }
    assert_eq!(p.history.len(), 500);
    p.v[14] = 0;
    p.visit(p.pins[0].clone());
    assert_eq!(p.history[0].url, "https://example.org/599")
}
#[test]
fn settings_visible() {
    for (w, h) in [(660, 510), (1280, 720), (1920, 1080)] {
        let mut a = new();
        let mut seen = [false; 30];
        for p in 0..=ABOUT {
            a.open_panel(p);
            let pages = render(&a, w, h).maxscroll;
            for offset in 0..=pages {
                a.scroll = offset;
                let s = render(&a, w, h);
                for (r, act) in &s.hits {
                    if let Act::Set(i) = act {
                        seen[*i] = true;
                        assert!(r[1] + r[3] <= h)
                    }
                }
            }
        }
        assert!(seen.iter().all(|v| *v), "{seen:?}")
    }
}
#[test]
fn title_buttons() {
    let a = new();
    for w in [660, 1024, 1640] {
        let s = render(&a, w, 735);
        assert_eq!(s.hits[s.hit(w - 20, 17) as usize].1, Act::Exit);
        assert_eq!(s.hits[s.hit(w - 64, 17) as usize].1, Act::Max);
        assert!(s.drag[2] > 0);
        assert_eq!(s.hits[s.hit(57, 17) as usize].1, Act::Tab(0));
    }
}
#[test]
fn full_screen() {
    let mut a = new();
    a.add(Link::new("Example", "https://example.org/"), true);
    a.full = true;
    assert!(render(&a, 1440, 900).list.is_empty());
    a.full = false;
    a.prefs.v[7] = 1;
    assert_eq!(a.top(), 60);
}
#[test]
fn resource_layout() {
    let a = new();
    let t = Instant::now();
    for _ in 0..300 {
        std::hint::black_box(render(&a, 1440, 900));
    }
    println!(
        "Home draw list only, mean over 300 calls: {:.3} ms",
        t.elapsed().as_secs_f64() * 1000. / 300.
    );
}
#[test]
fn reorder_keeps_active() {
    let mut a = new();
    a.add(Link::new("b", ""), true);
    a.add(Link::new("c", ""), false);
    let id = a.tab().id;
    a.move_tab(1, 0);
    assert_eq!(a.at, 0);
    assert_eq!(a.tab().id, id);
    a.tabs[0].pinned = true;
    a.move_tab(0, 2);
    assert_eq!(a.tabs[0].id, id);
}
#[test]
fn toolbar() {
    let mut a = new();
    assert_eq!(a.top(), 68);
    a.prefs.v[10] = 1;
    assert_eq!(a.top(), 98);
    a.open_panel(FILES);
    let scene = render(&a, 1100, 800);
    for k in [6, 13, 14, 15, 16, 17] {
        assert!(scene.hits.iter().any(|(_, op)| *op == Act::Do(k)));
    }
}
