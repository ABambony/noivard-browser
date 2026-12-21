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
    let mut expected = Prefs::default().v;
    expected[40] = 0; // A historical profile without a stored shape.
    assert_eq!(p.v, expected);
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
    assert!(!t.sleepy(&a.prefs));
    a.prefs.v[11] = 3;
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
        let mut seen = [false; OPTS.len()];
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
        assert!(
            seen.iter()
                .enumerate()
                .all(|(i, v)| *v || (cfg!(feature = "preview") && i == 29)),
            "{seen:?}"
        )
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
    assert_eq!(a.top(), 68);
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
    assert_eq!(a.top(), 92);
    a.prefs.v[10] = 1;
    assert_eq!(a.top(), 122);
    a.open_panel(FILES);
    let scene = render(&a, 1100, 800);
    for k in [6, 13, 14, 15, 16, 17] {
        assert!(scene.hits.iter().any(|(_, op)| *op == Act::Do(k)));
    }
}
pub(crate) fn test_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "noivard-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    dir
}
#[test]
fn two_windows() {
    let dir = test_dir("multi");
    let mut a = App::new(Prefs::default(), false, dir.clone());
    a.prefs.visit(Link::new("old", "https://example.org"));
    a.save();
    let mut b = App::new(Prefs::load(&dir).unwrap(), false, dir.clone());
    a.prefs.star(Link::new("new", "https://example.com"));
    a.prefs.history.clear();
    a.save();
    b.prefs.visit(Link::new("later", "https://example.net"));
    b.prefs.star(Link::new("second", "https://example.edu"));
    b.save();
    let p = Prefs::load(&dir).unwrap();
    assert_eq!(p.stars.len(), 2);
    assert_eq!(p.history.len(), 1);
    assert_eq!(p.history[0].label, "later");
    fs::remove_dir_all(dir).unwrap()
}
#[test]
fn large_session() {
    let dir = test_dir("tabs");
    let mut a = App::new(Prefs::default(), false, dir.clone());
    a.prefs.v[1] = 1;
    for i in 0..125 {
        a.add(Link::new("test", &format!("https://example.com/{i}")), true)
    }
    a.tabs[1].pinned = true;
    a.tabs[125].muted = true;
    a.save();
    let b = App::new(Prefs::load(&dir).unwrap(), false, dir.clone());
    assert_eq!(b.tabs.len(), 126);
    assert_eq!(b.at, 125);
    assert!(b.tab().muted && b.tabs[1].pinned);
    fs::remove_dir_all(dir).unwrap()
}
#[test]
fn import_v02() {
    let dir = test_dir("json");
    let json = r#"{"search":"Bing","theme":"ember","remember":false,"pins":[{"url":"https://example.com","title":"Сайт"},{"url":"file:///test","title":"Файл"}]}"#;
    fs::write(dir.join("preferences.json"), json).unwrap();
    let p = Prefs::load(&dir).unwrap();
    assert_eq!(p.pins.len(), 1);
    assert_eq!(p.v[40], 0);
    assert_eq!((p.v[0], p.v[6], p.v[14]), (2, 1, 0));
    assert_eq!(
        fs::read_to_string(dir.join("preferences.json")).unwrap(),
        json
    );
    fs::remove_dir_all(dir).unwrap()
}
#[test]
fn operators() {
    for q in ["16:9", "site:github.com", "rust::vec", "@noivard"] {
        assert!(dest(q, 0).unwrap().contains("search?q="))
    }
    for q in [
        "file:///secret",
        "javascript:alert(1)",
        "https://user@example.org",
    ] {
        assert!(dest(q, 0).is_none())
    }
}
#[test]
fn tab_search() {
    let mut a = new();
    a.add(Link::new("Документы", "https://example.org/"), false);
    a.open_panel(TABS);
    a.filter = "док".into();
    assert_eq!(a.matching_tabs().next().unwrap().0, 1);
    let scene = render(&a, 660, 510);
    assert!(scene
        .hits
        .iter()
        .any(|(r, k)| *k == Act::Tab(1) && r[1] > a.top()));
    a.filter = "example.org".into();
    assert_eq!(a.matching_tabs().count(), 1);
}
#[test]
fn new_tab_layout() {
    let mut a = new();
    for width in [660, 800, 1100, 1920] {
        for height in [510, 640, 768, 1080] {
            for theme in 0..4 {
                a.prefs.v[6] = theme;
                let s = render(&a, width, height);
                for (r, action) in s.hits {
                    assert!(
                        r[0] >= 0 && r[0] + r[2] <= width && r[1] + r[3] <= height,
                        "{action:?}"
                    );
                }
                assert!(s.field.is_some());
            }
        }
    }
}

#[test]
fn filtering_and_exceptions() {
    let url = "https://analytics.163.com/resource";
    assert!(privacy::domains().len() > 6000);
    assert!(privacy::block(url, "https://example.com"));
    assert!(!privacy::block(
        "https://notanalytics.163.com",
        "https://example.com"
    ));
    assert!(!privacy::block(url, "https://analytics.163.com"));
    let mut p = Prefs::default();
    p.exceptions.insert("example.com".into());
    let p = Prefs::decode(&p.encode());
    assert!(!privacy::filtered(
        url,
        "https://EXAMPLE.com./page",
        &p.exceptions
    ));
    assert!(privacy::filtered(
        url,
        "https://example.com.other",
        &p.exceptions
    ));
}
#[test]
fn search_across_settings() {
    let mut a = new();
    a.open_panel(GENERAL);
    a.filter = "строгая".into();
    let scene = render(&a, 660, 510);
    assert!(scene.field.is_some());
    assert!(scene.hits.iter().any(|(_, k)| *k == Act::Set(30)));
    assert!(!scene.hits.iter().any(|(_, k)| *k == Act::Set(0)));
    a.prefs.v[30] = 3;
    assert_eq!(Prefs::decode(&a.prefs.encode()).v[30], 3);
}
#[test]
fn isolate_crashed_tabs() {
    let mut a = new();
    for _ in 0..3 {
        a.add(Link::new("Tab", "https://example.com/"), true);
        a.tabs[a.at].live = true;
    }
    let id = a.tab().id;
    assert_eq!(a.fail_pages(id, false), [id]);
    assert!(a.tabs[1].live && a.tab().crashed);
    assert!(render(&a, 660, 510)
        .hits
        .iter()
        .any(|(_, k)| *k == Act::Do(29)));
    assert_eq!(a.tab().link.url, "https://example.com/");
    assert_eq!(a.fail_pages(a.tabs[1].id, true).len(), 2);
    assert!(a.fail_pages(id, true).is_empty());
    assert!(!a.tabs[0].crashed);
}

#[test]
fn private_and_incomplete_transfers_leave_no_records() {
    use downloads::*;
    let dir = test_dir("transfers");
    let file = dir.join("Проверка (1).txt");
    fs::write(&file, "hello").unwrap();
    let mut e = Entry::new(3, file.to_str().unwrap().into());
    remember(&dir, false, &e).unwrap();
    e.update(State::Done, false, 5, 5);
    remember(&dir, true, &e).unwrap();
    assert!(!dir.join("downloads").exists());
    remember(&dir, false, &e).unwrap();
    fs::write(dir.join("downloads/2.json"), "bad").unwrap();
    assert!(load(&dir, true).is_empty());
    let rows = load(&dir, false);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].path, e.path);
    assert_eq!(rows[0].received, 5);
    forget(&dir, rows[0].id).unwrap();
    assert!(load(&dir, false).is_empty());
    assert_eq!(fs::read_to_string(&file).unwrap(), "hello");
    fs::remove_dir_all(dir).unwrap()
}
#[test]
fn transfer_states_and_progress() {
    use downloads::{Command::*, Entry, State::*};
    let mut e = Entry::new(2, "archive.zip".into());
    e.update(Running, false, 1024, 0);
    assert!(!e.label().contains('%'));
    assert_eq!(e.actions(), (Some(Pause), Cancel));
    e.update(Running, false, 1024, 4096);
    assert!(e.label().starts_with("25%"));
    e.update(Paused, true, 1024, 4096);
    assert_eq!(e.actions(), (Some(Resume), Cancel));
    e.update(Error(14), true, 1024, 4096);
    assert!(e.active());
    e.update(Error(3), false, 1024, 4096);
    assert!(e.label().contains("диске"));
    assert_eq!(e.actions(), (None, Forget));
    e.update(Done, false, 4096, 4096);
    assert_eq!(e.actions(), (Some(Reveal), Forget));
}
#[test]
fn downloads_fit_and_filter_without_replacing_a_tab() {
    use downloads::{Command, Entry};
    let mut a = new();
    let original = a.tab().link.clone();
    a.open_panel(DOWNLOADS);
    for i in 0..20 {
        let mut e = Entry::new(1, format!("файл {i}.zip"));
        e.id = i;
        a.downloads.push(e);
    }
    for (w, h) in [(660, 510), (820, 560), (1280, 800), (1920, 1080)] {
        for light in [0, 1] {
            a.prefs.v[5] = light;
            a.prefs.v[10] = 1;
            let s = render(&a, w, h);
            assert!(s.maxscroll > 0);
            for (r, act) in &s.hits {
                if let Act::Transfer(..) = act {
                    assert!(r[0] + r[2] <= w && r[1] + r[3] <= h);
                    assert_eq!(
                        s.hits[s.hit(r[0] + r[2] / 2, r[1] + r[3] / 2) as usize].1,
                        *act
                    );
                }
            }
        }
    }
    a.filter = "файл 14".into();
    let scene = render(&a, 660, 510);
    assert_eq!(scene.maxscroll, 0);
    assert!(scene
        .hits
        .iter()
        .any(|(_, act)| *act == Act::Transfer(14, Command::Cancel)));
    assert_eq!(a.tab().link, original);
    assert!(!a.tab().live);
}
#[test]
fn suggestions_prioritize_existing_tabs_and_respect_privacy() {
    let mut a = new();
    let l = Link::new("Новости", "https://news.example/");
    a.add(l.clone(), false);
    a.prefs.stars.push(l.clone());
    a.prefs.visit(l);
    a.suggest(suggestions::Field::Address, "НОВО");
    assert_eq!(a.suggestions.list.len(), 1);
    assert_eq!(a.suggestions.list[0].tab, Some(a.tabs[1].id));
    a.suggestions.step(-1);
    assert_eq!(a.suggestions.selected, Some(0));
    a.suggestions.step(1);
    assert!(a.suggestions.selected.is_none());
    a.prefs
        .visit(Link::new("Secret", "https://private.example/"));
    a.suggest(suggestions::Field::Address, "secret");
    assert_eq!(a.suggestions.list.len(), 1);
    a.private = true;
    a.suggest(suggestions::Field::Address, "secret");
    assert!(a.suggestions.list.is_empty());
    a.private = false;
    a.prefs.v[14] = 0;
    a.suggest(suggestions::Field::Address, "secret");
    assert!(a.suggestions.list.is_empty());
}
#[test]
fn start_suggestions_are_local_field_scoped_and_respect_history() {
    use suggestions::Field;
    let mut a = new();
    let open = Link::new("Local open tab", "https://local.example/tab");
    a.add(open.clone(), false);
    a.prefs.stars.push(open.clone());
    a.prefs.stars.push(Link::new(
        "Local bookmark",
        "https://local.example/bookmark",
    ));
    a.prefs
        .pins
        .push(Link::new("Local pin", "https://local.example/pin"));
    a.prefs
        .visit(Link::new("Local history", "https://local.example/history"));
    a.suggest(Field::Start, "local");
    assert!(a.suggestions.from(Field::Start));
    assert!(!a.suggestions.from(Field::Address));
    assert_eq!(
        a.suggestions
            .list
            .iter()
            .map(|s| s.source)
            .collect::<Vec<_>>(),
        ["Вкладка", "Закладка", "Ярлык", "История"]
    );
    assert_eq!(a.suggestions.list[0].tab, Some(a.tabs[1].id));
    a.suggestions.step(1);
    assert_eq!(a.suggestions.selected, Some(0));
    a.suggest(Field::Address, "local");
    assert!(a.suggestions.from(Field::Address));
    assert!(!a.suggestions.from(Field::Start));
    assert_eq!(a.suggestions.selected, None);
    a.private = true;
    a.suggest(Field::Start, "history");
    assert!(!a.suggestions.from(Field::Start));
    a.private = false;
    a.prefs.v[14] = 0;
    a.suggest(Field::Start, "history");
    assert!(!a.suggestions.from(Field::Start));
    a.customize = true;
    a.suggest(Field::Start, "local");
    assert!(!a.suggestions.from(Field::Start));
    a.customize = false;
    a.open_panel(LOOK);
    a.suggest(Field::Start, "local");
    assert!(!a.suggestions.from(Field::Start));
    a.select(1);
    a.suggest(Field::Start, "local");
    assert!(!a.suggestions.from(Field::Start));
}
#[test]
fn start_suggestions_anchor_moves_with_rail_and_rows_fit() {
    use suggestions::{fit_rows, Field};
    let mut a = new();
    a.prefs.v[VERTICAL] = 1;
    let s = render(&a, 660, 510);
    let [x, y, w, h] = s.suggestion_anchor(Field::Start).unwrap();
    let [ex, ey, ew, eh] = s.field.unwrap().0;
    assert!(x >= a.rail(660) && x <= ex && ex + ew <= x + w);
    assert!(y < ey && ey + eh < y + h);
    a.customize = true;
    assert!(render(&a, 660, 510)
        .suggestion_anchor(Field::Start)
        .is_none());
    assert_eq!(fit_rows(284, 400, 5, 44, 48), (5, false));
    assert_eq!(fit_rows(120, 284, 5, 44, 48), (5, true));
    assert_eq!(fit_rows(188, 100, 5, 44, 48), (3, false));
    assert_eq!(fit_rows(91, 0, 5, 44, 48), (0, false));
}

#[test]
fn favicon_scope_and_dimensions() {
    assert_eq!(
        icon_origin("https://example.org:8080/query?q"),
        Some("https://example.org:8080")
    );
    assert_ne!(
        icon_origin("http://example.org/"),
        icon_origin("https://example.org/")
    );
    assert_eq!(icon_origin("file:///test"), None);
    let mut png = include_bytes!("../assets/mark.png").to_vec();
    assert!(valid_icon(&png));
    png[16] = 1;
    assert!(!valid_icon(&png));
    assert!(!valid_icon(&png[..10]));
}

#[test]
fn pane_identity_survives_reorder_and_leaving_the_pair() {
    let mut a = new();
    a.add(Link::new("Docs", "https://docs.example/"), true);
    a.add(Link::new("Source", "https://code.example/"), true);
    a.tabs[1].live = true;
    a.tabs[2].live = true;
    let ids = [a.tabs[1].id, a.tabs[2].id];
    a.split = Some(ids);
    a.move_tab(1, 0);
    assert_eq!(a.pane(ids[0]), Some(0));
    assert_eq!(a.pane(ids[1]), Some(1));
    a.select(1);
    assert!(a.pair().is_none());
    a.select(0);
    assert_eq!(a.pair(), Some(ids));
    a.full = true;
    assert!(a.pair().is_none());
    a.full = false;
    a.open_panel(SETS);
    assert!(a.pair().is_none());
    a.page = None;
    a.fail_pages(ids[1], false);
    assert!(a.pair().is_none());
}

#[test]
fn vertical_layout_and_split_controls_fit_small_windows() {
    let mut a = new();
    a.prefs.v[VERTICAL] = 1;
    for i in 0..23 {
        a.add(Link::new("Test", &format!("https://example.org/{i}")), true);
        a.tabs[a.at].live = true;
    }
    let ids = [a.tabs[a.at - 1].id, a.tab().id];
    for (w, h) in [(660, 510), (900, 512), (1060, 730), (1440, 900)] {
        for compact in 0..=1 {
            a.prefs.v[7] = compact;
            a.prefs.v[10] = 1;
            a.split = Some(ids);
            assert!(a.rail_offset(w, h) + a.capacity(w, h) > a.at);
            for x in [-1, w / 2, w + 50] {
                a.set_divider(x, w);
                assert!(a.divider(w) - a.rail(w) >= 236);
                assert!(w - a.divider(w) >= 236);
                let scene = render(&a, w, h);
                assert_eq!(scene.paint_height, h);
                for (r, act) in &scene.hits {
                    assert!(
                        r[0] >= 0 && r[0] + r[2] <= w && r[1] >= 0 && r[1] + r[3] <= h,
                        "{act:?} {r:?}"
                    );
                    if matches!(
                        act,
                        Act::Divider | Act::Swap | Act::Collapse | Act::New | Act::Panel(SETS)
                    ) {
                        let i = scene.hit(r[0] + r[2] / 2, r[1] + r[3] / 2);
                        assert_eq!(scene.hits[i as usize].1, *act)
                    }
                }
            }
            a.split = None;
            assert_eq!(render(&a, w, h).paint_height, h);
            a.select(0);
            let scene = render(&a, w, h);
            let (r, _, _) = scene.field.unwrap();
            assert!(r[0] > a.rail(w) && r[0] + r[2] < w);
            a.select(a.tabs.len() - 1)
        }
    }
}

#[test]
fn custom_rules_survive_other_window_edits_and_validate_on_load() {
    let dir = test_dir("rules");
    let mut a = App::new(Prefs::default(), false, dir.clone());
    let mut b = App::new(Prefs::default(), false, dir.clone());
    a.prefs.blocked_domains.insert("metrics.example".into());
    a.persist().unwrap();
    b.prefs.blocked_domains.insert("other.example".into());
    b.persist().unwrap();
    a.prefs.blocked_domains.clear();
    a.persist().unwrap();
    let p = Prefs::load(&dir).unwrap();
    assert_eq!(
        p.blocked_domains.into_iter().collect::<Vec<_>>(),
        ["other.example"]
    );
    let p = Prefs::decode("NOIVARD4\nR\t../\nR\t#bad\nR\tExaMple.Net\n");
    assert_eq!(
        p.blocked_domains.into_iter().collect::<Vec<_>>(),
        ["example.net"]
    );
    fs::remove_dir_all(dir).unwrap()
}

#[test]
fn brave_search_preserves_existing_provider_indices() {
    assert_eq!(ENGINES[3], "Яндекс");
    assert_eq!(
        dest("rust windows", 4).as_deref(),
        Some("https://search.brave.com/search?q=rust%20windows")
    );
    assert_eq!(
        dest("noivard.example", 4).as_deref(),
        Some("https://noivard.example")
    );
}

#[test]
fn setup_only_supplies_the_first_background() {
    let dir = test_dir("setup");
    let load = |name: &str| {
        Prefs::load_with_theme(&dir, || Some(name.to_string()))
            .unwrap()
            .v[6]
    };
    assert_eq!([load("ice"), load("ember"), load("mono")], [0, 1, 2]);
    assert_eq!(load("unknown"), Prefs::default().v[6]);
    assert!(!dir.join("profile.txt").exists());
    fs::write(dir.join("preferences.json"), r#"{"theme":"ember"}"#).unwrap();
    assert_eq!(load("ice"), 1);
    let mut p = Prefs::default();
    p.v[6] = 3;
    fs::write(dir.join("profile.txt"), p.encode()).unwrap();
    assert_eq!(load("ice"), 3);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn hidden_toolbar_buttons_expand_address_and_keep_shortcut_access() {
    let mut a = new();
    let normal = render(&a, 1024, 740).input.unwrap().0[2];
    for i in 32..=38 {
        a.prefs.v[i] = 0;
    }
    let scene = render(&a, 1024, 740);
    for act in [
        Act::Split(None),
        Act::Panel(READING),
        Act::Do(26),
        Act::Panel(BOOK),
        Act::Do(6),
        Act::Star,
        Act::Home,
    ] {
        assert!(
            !scene.hits.iter().any(|(r, v)| r[1] < a.top() && *v == act),
            "{act:?}"
        );
    }
    assert!(scene.hits.iter().any(|(_, v)| *v == Act::Do(21)));
    assert!(scene.input.unwrap().0[2] > normal + 150);
    let p = Prefs::decode(&a.prefs.encode());
    assert!(p.v[32..=38].iter().all(|&v| v == 0));
    assert!(Prefs::decode("NOIVARD4\n").v[32..=38]
        .iter()
        .all(|&v| v == 1));
}

#[test]
fn scrollbar_reaches_both_ends_and_clips_partially_visible_rows() {
    let mut a = new();
    a.open_panel(LOOK);
    for (w, h) in [(660, 510), (1024, 720), (1920, 870)] {
        a.scroll = 0;
        let first = render(&a, w, h);
        let bar = first.bar.unwrap();
        let [x, y, _, height] = bar.track;
        assert_eq!(bar.top, y);
        assert_eq!(bar.offset(y + 4, 4), 0);
        assert_eq!(bar.offset(y + height + 100, 4), bar.max);
        assert!(first.hit(x + 6, y + 10) < 0);
        for offset in [1, 43, 69, bar.max, usize::MAX] {
            a.scroll = offset;
            let s = render(&a, w, h);
            let current = s.bar.unwrap();
            assert!(current.top >= y && current.top + current.thumb <= y + height);
            for (r, act) in &s.hits {
                if matches!(act, Act::Set(_)) && r[1] > a.top() {
                    assert!(r[1] >= y && r[3] > 0 && r[1] + r[3] <= y + height);
                }
            }
            if offset >= bar.max {
                assert_eq!(current.top + current.thumb, y + height);
                assert!(s
                    .hits
                    .iter()
                    .any(|(_, act)| *act
                        == Act::Set(OPTS.iter().rposition(|o| o.1 == LOOK).unwrap())));
            }
        }
    }
    a.filter = "кнопка загрузок".into();
    let s = render(&a, 660, 510);
    assert!(s.bar.is_none() && s.maxscroll == 0);
    assert!(s.hits.iter().any(|(_, act)| *act == Act::Set(36)));
}

#[test]
fn restore_layout_preserves_blank_tabs_and_side_and_zoom() {
    let dir = test_dir("restore-layout");
    let mut a = App::new(Prefs::default(), false, dir.clone());
    a.prefs.v[1] = 1;
    a.add(Link::new("Left", "https://example.org/l"), true);
    a.tabs[1].zoom = 135;
    a.add(Link::new("Blank", ""), false);
    a.add(Link::new("Right", "https://example.org/r"), true);
    a.tabs[3].zoom = 90;
    a.split = Some([a.tabs[3].id, a.tabs[1].id]);
    a.ratio = 37;
    a.save();
    let mut b = App::new(Prefs::load(&dir).unwrap(), false, dir.clone());
    assert_eq!(b.tabs.len(), 4);
    assert_eq!(b.at, 3);
    assert_eq!(b.split, Some([b.tabs[3].id, b.tabs[1].id]));
    assert_eq!(b.ratio, 37);
    assert_eq!([b.tabs[1].zoom, b.tabs[3].zoom], [135, 90]);
    b.prefs.v[1] = 0;
    b.save();
    let p = Prefs::load(&dir).unwrap();
    assert_eq!(p.session.len(), 4);
    assert_eq!(p.layout, Some(([3, 1], 37)));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn regular_exit_always_restores_tabs_regardless_of_startup_fallback() {
    for fallback in 0..3 {
        let dir = test_dir("always-restore");
        let mut p = Prefs::default();
        p.v[1] = fallback;
        p.v[14] = 0; // History off does not turn this into a private window.
        p.home = "https://fallback.example/".into();
        let mut a = App::new(p, false, dir.clone());
        if fallback == 2 {
            assert_eq!(a.tab().link.url, "https://fallback.example/");
        }
        a.tabs[0].link = Link::new("Pinned", "https://one.example/");
        a.tabs[0].pinned = true;
        a.tabs[0].muted = true;
        a.tabs[0].zoom = 150;
        a.add(Link::new("Background blank", ""), false);
        a.add(Link::new("Another site", "https://two.example/"), false);
        a.add(Link::new("Active blank", ""), true);
        a.checkpoint().unwrap();

        let saved = Prefs::load(&dir).unwrap();
        assert_eq!(saved.v[1], fallback);
        assert!(saved.recent.is_empty());
        let mut b = App::new(saved, false, dir.clone());
        assert_eq!(
            b.tabs
                .iter()
                .map(|t| t.link.url.as_str())
                .collect::<Vec<_>>(),
            ["https://one.example/", "", "https://two.example/", ""]
        );
        assert_eq!(b.at, 3);
        assert!(b.tabs[0].pinned && b.tabs[0].muted);
        assert_eq!(b.tabs[0].zoom, 150);
        b.startup_link("https://external.example/", false);
        assert_eq!(b.tabs.len(), 5);
        assert!(b.tabs[3].link.url.is_empty());
        assert_eq!(b.tab().link.url, "https://external.example/");
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn restoring_a_window_of_only_blank_tabs_does_not_collapse_it() {
    let dir = test_dir("only-blank");
    let mut a = App::new(Prefs::default(), false, dir.clone());
    a.tabs[0].pinned = true;
    a.add(Link::new("Draft", ""), false);
    a.add(Link::new("Draft two", ""), true);
    a.checkpoint().unwrap();
    let b = App::new(Prefs::load(&dir).unwrap(), false, dir.clone());
    assert_eq!((b.tabs.len(), b.at), (3, 2));
    assert!(b.tabs[0].pinned);
    assert!(b.tabs.iter().all(|t| t.link.url.is_empty()));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_unused_auxiliary_window_is_not_a_replacement_session() {
    let mut a = new();
    assert!(!a.meaningful_window());
    a.tabs[0].pinned = true;
    assert!(a.meaningful_window());
    a.tabs[0].pinned = false;
    a.tabs[0].muted = true;
    assert!(a.meaningful_window());
    a.tabs[0].muted = false;
    a.tabs[0].zoom += 10;
    assert!(a.meaningful_window());
    a.tabs[0].zoom -= 10;
    a.add(Link::new("Second blank", ""), false);
    assert!(a.meaningful_window());
    a.tabs.pop();
    a.tabs[0].link = Link::new("Site", "https://site.example/");
    assert!(a.meaningful_window());
    a.private = true;
    assert!(!a.meaningful_window());
}

#[cfg(windows)]
#[test]
fn secondary_only_takes_the_unlocked_session_on_meaningful_graceful_exit() {
    let dir = test_dir("secondary-exit");
    let mut first = App::new(Prefs::default(), false, dir.clone());
    first.primary = win::restart::primary(&dir);
    assert!(first.primary.is_some());
    first.tabs[0].link = Link::new("Primary", "https://primary.example/");
    first.checkpoint().unwrap();

    let mut later = App::new(Prefs::default(), false, dir.clone());
    later.prefs = Prefs::load(&dir).unwrap();
    later.baseline = later.prefs.clone();
    later.secondary = true;
    later.tabs[0].link = Link::new("Secondary", "https://secondary.example/");
    later.checkpoint_on_exit(false).unwrap();
    assert!(later.secondary);
    assert_eq!(
        Prefs::load(&dir).unwrap().session[0].url,
        "https://primary.example/"
    );

    drop(first);
    later.tabs[0].link = Link::new("New tab", "");
    later.checkpoint_on_exit(false).unwrap();
    assert!(later.secondary);
    later.tabs[0].link = Link::new("Secondary", "https://secondary.example/");
    later.checkpoint().unwrap();
    assert_eq!(
        Prefs::load(&dir).unwrap().session[0].url,
        "https://primary.example/"
    );

    later.checkpoint_on_exit(false).unwrap();
    assert!(!later.secondary);
    assert_eq!(
        Prefs::load(&dir).unwrap().session[0].url,
        "https://secondary.example/"
    );
    drop(later);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn closing_the_only_tab_does_not_reopen_it_as_part_of_the_session() {
    let dir = test_dir("closed-last-tab");
    let mut a = App::new(Prefs::default(), false, dir.clone());
    a.tabs[0].link = Link::new("Deliberately closed", "https://closed.example/");
    a.checkpoint().unwrap();
    a.checkpoint_window(true).unwrap();
    let mut b = App::new(Prefs::load(&dir).unwrap(), false, dir.clone());
    assert!(b.home());
    assert!(b.reopen());
    assert_eq!(b.tab().link.url, "https://closed.example/");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn failed_exit_checkpoint_preserves_live_tabs_and_private_never_writes() {
    let dir = test_dir("blocked-exit");
    let impossible_dir = dir.join("not-a-dir");
    fs::write(&impossible_dir, "file").unwrap();
    let mut a = App::new(Prefs::default(), false, impossible_dir);
    a.tabs[0].link = Link::new("Keep this tab", "https://keep.example/");
    assert!(a.checkpoint().is_err());
    assert!(a.checkpoint_window(true).is_err());
    assert_eq!(a.tab().link.url, "https://keep.example/");

    let mut public = App::new(Prefs::default(), false, dir.clone());
    public.tabs[0].link = Link::new("Regular", "https://regular.example/");
    public.checkpoint().unwrap();
    let before = fs::read(dir.join("profile.txt")).unwrap();
    let mut private = App::new(Prefs::load(&dir).unwrap(), true, dir.clone());
    assert!(private.home());
    private.tabs[0].link = Link::new("Private", "https://private.example/");
    private.checkpoint().unwrap();
    private.checkpoint_window(true).unwrap();
    assert_eq!(fs::read(dir.join("profile.txt")).unwrap(), before);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn invalid_layout_does_not_discard_previous_session() {
    let old = "NOIVARD4\nO\t1\t1\nT\tOne\thttps://example.org\nT\tTwo\thttps://example.com\n";
    for layout in ["", "L\t0\t99\t50", "L\t0\t0\t80", "L\t0\t1\tbad"] {
        let p = Prefs::decode(&format!("{old}{layout}\nZ\t0\t999\nZ\t3\t90\n"));
        assert_eq!(p.layout, None);
        assert_eq!(p.session.len(), 2);
        assert_eq!(p.tab_zoom, [400, 100]);
    }
}

#[test]
fn reopen_respects_pinned_boundary_and_keeps_tab_preferences() {
    let mut a = new();
    a.tabs[0].pinned = true;
    a.add(Link::new("test", "https://example.org"), true);
    let mut closed = a.tabs.pop().unwrap();
    let old_id = closed.id;
    closed.muted = true;
    closed.zoom = 130;
    a.at = 0;
    a.remember_closed(0, closed);
    assert!(a.reopen());
    assert_eq!(a.at, 1);
    assert_ne!(a.tab().id, old_id);
    assert!(a.tab().muted && a.tab().zoom == 130 && !a.tab().live);
    let mut pinned = a.tabs.remove(1);
    pinned.pinned = true;
    a.at = 0;
    a.remember_closed(9, pinned);
    assert!(a.reopen());
    assert!(a.tab().pinned);
    assert!(!a.reopen());
}

#[test]
fn strip_keeps_active_tab_visible_with_mixed_pins_and_window_sizes() {
    for private in [true, false] {
        let mut a = App::new(Prefs::default(), private, PathBuf::new());
        for i in 1..36 {
            a.add(Link::new(&i.to_string(), ""), false);
        }
        for tab in &mut a.tabs[..8] {
            tab.pinned = true;
        }
        for width in [1920, 660, 900, 1366, 660, 1920] {
            for compact in 0..=1 {
                a.prefs.v[7] = compact;
                for selected in [0, 8, 26, 35, 7, 22, 5] {
                    a.select(selected);
                    a.fit_tabs(width, 640);
                    let tabs = ui::chrome::tabs(&a, width, 640);
                    assert!(tabs.iter().any(|&(i, _)| i == a.at));
                    let mut end = 48;
                    for (i, [x, y, w, h]) in tabs {
                        assert!(x >= end && y + h <= a.top());
                        assert!(if a.tabs[i].pinned { w == 44 } else { w >= 102 });
                        end = x + w;
                    }
                    let scene = render(&a, width, 640);
                    let plus = scene.hits.iter().find(|(_, op)| *op == Act::New).unwrap().0;
                    assert!(
                        plus[0] >= end
                            && plus[0] + plus[2] <= width - 172 - if private { 92 } else { 0 }
                    );
                }
            }
        }
    }
}
#[test]
fn address_edit_leaves_room_for_actions_at_minimum_width() {
    let mut a = new();
    a.tabs[0].link = Link::new("Example", "https://example.org");
    a.tabs[0].zoom = 150;
    for compact in 0..=1 {
        a.prefs.v[7] = compact;
        for editing in [true, false] {
            a.address_focus = editing;
            for width in [660, 744, 900, 1200] {
                let s = render(&a, width, 650);
                let ([x, y, w, h], _, _) = s.input.unwrap();
                assert!(w >= 100);
                for &([bx, by, bw, bh], act) in &s.hits {
                    if act == Act::AddressFocus {
                        continue;
                    }
                    assert!(
                        x + w <= bx || x >= bx + bw || y + h <= by || y >= by + bh,
                        "{act:?}"
                    );
                }
            }
        }
    }
}
#[test]
fn bulk_close_always_keeps_pins_and_context_tab() {
    let mut a = new();
    for _ in 0..5 {
        a.add(Link::new("Example", "https://example.org"), false);
    }
    a.tabs[0].pinned = true;
    a.tabs[1].pinned = true;
    assert_eq!(a.bulk_close_targets(3, false), vec![2, 4, 5]);
    assert_eq!(a.bulk_close_targets(3, true), vec![4, 5]);
    assert_eq!(a.bulk_close_targets(0, true), vec![2, 3, 4, 5]);
    assert!(a.bulk_close_targets(5, true).is_empty());
}
#[test]
fn tab_motion_retargets_and_respects_reduced_motion() {
    let mut a = new();
    a.add(Link::new("Second", ""), false);
    a.sync_motion(1024, 640, true);
    let tabs = ui::chrome::tabs(&a, 1024, 640);
    let (first, second) = (tabs[0].1, tabs[1].1);
    a.select(1);
    a.sync_motion(1024, 640, true);
    assert_eq!(a.motion.selection(second), first);
    a.motion.now += 0.1;
    let mid = a.motion.selection(second);
    assert!(mid[0] > first[0] && mid[0] < second[0]);
    a.motion.now += 1.;
    assert_eq!(a.motion.selection(second), second);
    a.select(0);
    a.sync_motion(1024, 640, false);
    assert_eq!(a.motion.selection(first), first);
    assert!(!a.motion.running());
}

#[test]
fn shortcut_customization_survives_roundtrip_and_rejects_invalid_links() {
    let mut p = Prefs::default();
    p.v[40] = 2;
    p.v[41] = 0;
    p.v[47] = 3;
    p.wallpaper = r"C:\Pictures\Туман.jpg".into();
    p.pins.clear();
    for i in 0..MAX_PINS {
        p.pin(
            Link::new(&format!("Pin {i}"), &format!("https://example.org/{i}")),
            None,
        )
        .unwrap();
    }
    assert!(p
        .pin(Link::new("Extra", "https://example.com"), None)
        .is_err());
    assert!(p
        .pin(Link::new("Duplicate", "https://example.org/1"), Some(2))
        .is_err());
    assert!(p
        .pin(Link::new("Invalid", "javascript:alert(1)"), Some(0))
        .is_err());
    p.reorder_pin(0, MAX_PINS - 1);
    p.pin(Link::new("Edited", "https://example.com/"), Some(1))
        .unwrap();
    let other = Prefs::decode(&p.encode());
    assert_eq!(
        (other.v, other.wallpaper, other.pins),
        (p.v, p.wallpaper, p.pins)
    );
    assert_eq!(
        Prefs::decode("NOIVARD4\nP\tOld\thttps://example.org/\n").v[42],
        1
    );
}
#[test]
fn start_grid_and_customization_fit_even_at_maximum_density() {
    let mut a = new();
    a.prefs.pins = vec![Link::new("Test", "https://example.org"); MAX_PINS];
    a.prefs.v[10] = 1;
    for (w, h) in [
        (660, 510),
        (900, 510),
        (900, 639),
        (1366, 768),
        (1920, 1080),
    ] {
        for layout in 0..4 {
            for size in 0..3 {
                a.prefs.v[47] = layout;
                a.prefs.v[41] = size;
                a.prefs.v[VERTICAL] = size % 2;
                for custom in [true, false] {
                    a.customize = custom;
                    let s = render(&a, w, h);
                    assert_eq!(s.field.is_some(), !custom);
                    let mut count = 0;
                    for &(r, act) in &s.hits {
                        let [x, y, b, c] = r;
                        assert!(
                            x >= 0 && y >= 0 && x + b <= w && y + c <= h,
                            "{r:?} {act:?}"
                        );
                        if matches!(act, Act::Open(ADD, _) | Act::Style(..) | Act::Customize) {
                            assert_eq!(s.hits[s.hit(x + b / 2, y + c / 2) as usize].1, act);
                        }
                        if matches!(act, Act::Open(ADD, _)) {
                            count += 1;
                            assert!(y >= s.field.unwrap().0[1] + 23);
                        }
                    }
                    assert_eq!(count, if custom { 0 } else { MAX_PINS });
                }
            }
        }
    }
}
#[test]
fn board_keeps_targets_still_and_labels_inside_cards() {
    let mut a = new();
    assert_eq!(a.prefs.v[40], 2);
    for old in 0..3 {
        a.prefs.v[40] = old;
        assert_eq!(Prefs::decode(&a.prefs.encode()).v[40], old);
    }
    a.prefs.pins = (0..MAX_PINS)
        .map(|i| {
            Link::new(
                &format!("Мой сайт {i}"),
                &format!("https://site{i}.example/p"),
            )
        })
        .collect();
    a.prefs.v[10] = 1;
    for (w, h) in [(660, 510), (900, 510), (1280, 790)] {
        for layout in 0..4 {
            for size in 0..3 {
                a.prefs.v[47] = layout;
                a.prefs.v[41] = size;
                a.prefs.v[VERTICAL] = size % 2;
                a.sync_motion(w, h, true);
                let pending = render(&a, w, h);
                a.motion.now += 1.;
                let still = render(&a, w, h);
                let hits = |s: &ui::Scene| {
                    s.hits
                        .iter()
                        .copied()
                        .filter(|(_, a)| matches!(a, Act::Open(ADD, _)))
                        .collect::<Vec<_>>()
                };
                assert_eq!(hits(&pending), hits(&still));
                assert_eq!(hits(&still).len(), MAX_PINS);
                for (r, act) in hits(&still) {
                    let [x, y, width, height] = r;
                    assert_eq!(
                        still.hits[still.hit(x + width / 2, y + height / 2) as usize].1,
                        act
                    );
                    let Act::Open(_, i) = act else { unreachable!() };
                    let name = &a.prefs.pins[i].label;
                    assert!(still.list.iter().any(|item| matches!(item, ui::Item::Text([tx, ty, tw, th], text, ..)
                        if text == name && *tx >= x && *ty >= y && tx + tw <= x + width && ty + th <= y + height)),
                        "{name}: {r:?} at {w}x{h} / {layout} / {size}");
                }
            }
        }
    }
    a.prefs.v[42] = 0;
    let scene = render(&a, 1280, 790);
    assert!(!scene.list.iter().any(|i| matches!(i, ui::Item::Text(_, text, ..) if text == "Мой сайт 0" || text == "site0.example")));
}

#[test]
fn hover_reversals_and_fast_sweeps_are_continuous() {
    let mut a = new();
    a.sync_motion(1200, 700, true);
    let m = &mut a.motion;
    m.hover(Some(Act::Back));
    m.now += 0.035;
    let back = m.heat(Act::Back);
    assert!(back > 0. && back < 1.);
    m.hover(Some(Act::Forward));
    assert_eq!(m.heat(Act::Back), back);
    assert_eq!(m.heat(Act::Forward), 0.);
    m.now += 0.018;
    let levels = (m.heat(Act::Back), m.heat(Act::Forward));
    m.hover(Some(Act::New));
    assert_eq!((m.heat(Act::Back), m.heat(Act::Forward)), levels);
    m.hover(Some(Act::Back));
    assert_eq!(m.heat(Act::Back), levels.0);
    m.now += 0.2;
    assert_eq!((m.heat(Act::Back), m.heat(Act::Forward)), (1., 0.));
    a.sync_motion(1200, 700, false);
    a.motion.hover(Some(Act::New));
    assert_eq!(
        (a.motion.heat(Act::New), a.motion.heat(Act::Back)),
        (1., 0.)
    );
    assert!(!a.motion.running());
}

#[test]
fn start_pin_shortcuts_follow_visible_cards() {
    let mut a = new();
    a.prefs.pins.clear();
    a.prefs.v[9] = 1;
    a.prefs.v[VERTICAL] = 1;
    a.prefs.pins = (0..9)
        .map(|i| Link::new(&format!("Pin {i}"), &format!("https://example.org/{i}")))
        .collect();
    let s = render(&a, 660, 510);
    for i in 0..9 {
        let key = 0x31 + i;
        assert_eq!(
            s.start_pin_shortcut(key, true, false, false),
            Some(Act::Open(ADD, i))
        );
        assert_eq!(s.start_pin_shortcut(key, false, false, false), None);
        assert_eq!(s.start_pin_shortcut(key, true, true, false), None);
        assert_eq!(s.start_pin_shortcut(key, true, false, true), None);
    }
    for key in [0x30, 0x41, 0x61] {
        // zero, A, and numeric keypad 1
        assert_eq!(s.start_pin_shortcut(key, true, false, false), None);
    }
    a.prefs.pins.truncate(1);
    let mut s = render(&a, 660, 510);
    assert_eq!(s.start_pin_shortcut(0x32, true, false, false), None); // Add tile
    let (pin, _) = *s
        .hits
        .iter()
        .find(|(_, act)| *act == Act::Open(ADD, 0))
        .unwrap();
    s.hits.push((pin, Act::Add));
    assert_eq!(s.start_pin_shortcut(0x31, true, false, false), None);
    a.customize = true;
    assert_eq!(
        render(&a, 660, 510).start_pin_shortcut(0x31, true, false, false),
        None
    );
    a.customize = false;
    a.prefs.v[9] = 0;
    assert_eq!(
        render(&a, 660, 510).start_pin_shortcut(0x31, true, false, false),
        None
    );
    a.prefs.v[9] = 1;
    a.open_panel(LOOK);
    assert_eq!(
        render(&a, 660, 510).start_pin_shortcut(0x31, true, false, false),
        None
    );
    a.page = None;
    a.tabs[0].link = Link::new("Site", "https://example.org");
    assert_eq!(
        render(&a, 660, 510).start_pin_shortcut(0x31, true, false, false),
        None
    );
}

#[test]
fn start_reveal_reorder_reduced_motion() {
    let mut a = new();
    a.sync_motion(1200, 700, true);
    a.motion.now += 0.15;
    assert!(a.motion.reveal(0) > a.motion.reveal(8));
    a.move_pin(0, 2, false);
    assert_eq!(a.motion.position(2, |j| [100 * j, 0]), [0, 0]);
    a.motion.now += 0.4;
    assert_eq!(a.motion.position(2, |j| [100 * j, 0]), [200, 0]);
    a.sync_motion(1200, 700, false);
    assert_eq!(a.motion.reveal(17), 1.);
    assert!(!a.motion.running());
}

#[test]
fn filtered_bookmarks_keep_identity_and_support_undo() {
    let mut a = new();
    let one = Link::new("Zoo", "https://a.org/");
    let two = Link::new("Art", "https://z.org/");
    a.store_bookmark(two.clone()).unwrap();
    a.store_bookmark(one.clone()).unwrap();
    a.link_sort[0] = 1;
    assert_eq!(a.listed_links(BOOK)[0].0, 1);
    a.link_sort[0] = 2;
    assert_eq!(a.listed_links(BOOK)[0].0, 0);
    a.filter = "art".into();
    let i = a.listed_links(BOOK)[0].0;
    let l = a.prefs.stars.remove(i);
    a.removed = Some((BOOK, i, l));
    a.restore_link();
    a.restore_link();
    assert_eq!(a.prefs.stars, [one.clone(), two.clone()]);
    a.bookmark_edit = Some(two.clone());
    assert!(a.store_bookmark(one.clone()).is_err());
    a.prefs.stars.pop();
    assert!(a.store_bookmark(two).is_err());
    assert_eq!(a.prefs.stars, [one]);
}
#[test]
fn bookmark_rename_survives_other_window_adding_site() {
    let dir = test_dir("bookmark-rename");
    let mut a = App::new(Prefs::default(), false, dir.clone());
    let old = Link::new("old", "https://example.com/");
    a.store_bookmark(old.clone()).unwrap();
    a.save();
    let mut b = App::new(Prefs::load(&dir).unwrap(), false, dir.clone());
    b.bookmark_edit = Some(old);
    a.store_bookmark(Link::new("other", "https://example.org/"))
        .unwrap();
    a.save();
    b.store_bookmark(Link::new("renamed", "https://example.com/"))
        .unwrap();
    b.save();
    let prefs = Prefs::load(&dir).unwrap();
    assert_eq!(prefs.stars.len(), 2);
    assert_eq!(prefs.stars[1].label, "renamed");
    fs::remove_dir_all(dir).unwrap()
}
#[test]
fn transfer_filters_include_paused_and_eta_is_conditional() {
    use downloads::{Entry, State};
    let mut e = Entry::new(1, "C:/Downloads/Отчёт.pdf".into());
    e.speed = 100;
    e.total = 150;
    assert!(e.matches(1, "отчёт") && e.label().contains("≈ 2 с"));
    e.total = 0;
    assert!(!e.label().contains('≈'));
    e.update(State::Paused, true, 50, 150);
    assert!(e.matches(1, "") && !e.matches(3, ""));
    e.update(State::Cancelled, false, 50, 150);
    assert!(e.matches(3, "pdf") && !e.matches(1, ""));
    e.update(State::Done, false, 150, 150);
    assert!(e.matches(2, "") && !e.matches(2, "zip"));
}
#[test]
fn panel_transitions_finish_and_respect_reduced_motion() {
    let mut a = new();
    a.open_panel(BOOK);
    a.sync_motion(1024, 720, true);
    a.open_panel(HIST);
    a.sync_motion(1024, 720, true);
    assert_eq!(a.motion.nav_y(90, |_| Some(40)), 40);
    assert!(a.motion.row_offset(2) > 0);
    a.motion.switch_from(10, false);
    assert_eq!(a.motion.toggle(10, true), 0.);
    a.motion.now += 1.;
    assert_eq!(a.motion.nav_y(90, |_| Some(40)), 90);
    assert_eq!(a.motion.toggle(10, true), 1.);
    a.open_panel(DOWNLOADS);
    a.sync_motion(1024, 720, false);
    assert_eq!(a.motion.row_offset(5), 0);
    assert_eq!(a.motion.nav_y(100, |_| Some(40)), 100);
    assert!(!a.motion.running());
}

#[test]
fn upgrade_defaults_keep_opt_out_after_migration() {
    let mut p = Prefs::decode("NOIVARD4\nO\t1\t0\nO\t3\t0\n");
    assert_eq!((p.v[1], p.v[3]), (1, 1));
    p.v[1] = 0;
    p.v[3] = 0;
    let p = Prefs::decode(&p.encode());
    assert_eq!((p.v[1], p.v[3]), (0, 0));
    assert_eq!(Prefs::decode("NOIVARD4\nO\t1\t0\nO\t14\t0\n").v[1], 0);
    assert_eq!(Prefs::decode("NOIVARD4\nO\t1\t2\n").v[1], 2);
}
#[test]
fn active_start_and_closed_sites_survive_restart() {
    let dir = test_dir("active-start");
    let mut a = App::new(Prefs::default(), false, dir.clone());
    a.tabs[0].link = Link::new("one", "https://example.org/");
    a.add(Link::new("two", "https://two.org/"), false);
    let mut t = a.tabs.pop().unwrap();
    t.zoom = 140;
    t.muted = true;
    a.remember_closed(1, t);
    a.add(Link::new("Новая вкладка", ""), true);
    a.checkpoint().unwrap();
    let mut b = App::new(Prefs::load(&dir).unwrap(), false, dir.clone());
    assert_eq!(b.tabs.len(), 2);
    assert!(b.home());
    assert!(b.reopen());
    assert!(b.tab().muted);
    assert_eq!(b.tab().zoom, 140);
    assert_eq!(b.tab().link.url, "https://two.org/");
    b.prefs.v[14] = 0;
    let t = b.tabs.pop().unwrap();
    b.select(0);
    b.remember_closed(2, t);
    b.checkpoint().unwrap();
    assert!(Prefs::load(&dir).unwrap().recent.is_empty());
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn handoff_restores_once_without_changing_startup() {
    let dir = test_dir("handoff");
    let mut p = Prefs::default();
    p.v[1] = 0;
    let mut a = App::new(p, false, dir.clone());
    a.add(Link::new("left", "https://left.org"), true);
    a.add(Link::new("right", "https://right.org"), true);
    a.tabs[1].zoom = 155;
    a.tabs[2].muted = true;
    a.ratio = 44;
    a.split = Some([a.tabs[2].id, a.tabs[1].id]);
    let pid = std::process::id();
    a.stage_restart(pid).unwrap();
    let p = Prefs::load(&dir).unwrap();
    assert_eq!(p.session.len(), 3);
    let b = App::resume(p.clone(), dir.clone(), pid, pid).unwrap();
    assert!(App::resume(p.clone(), dir.clone(), pid, pid).is_err());
    assert_eq!((b.tabs.len(), b.at, b.ratio, b.prefs.v[1]), (3, 2, 44, 0));
    assert!(b.tab().muted && b.tabs[1].zoom == 155);
    assert_eq!(b.split.unwrap(), [b.tabs[2].id, b.tabs[1].id]);
    let mut private = App::new(p, true, dir.clone());
    assert!(private.stage_restart(pid).is_err());
    a.downloads
        .push(downloads::Entry::new(0, "file.txt".into()));
    assert!(a.stage_restart(pid).is_err());
    assert!(!session::restart_path(&dir, pid, pid).exists());
    fs::remove_dir_all(dir).unwrap()
}
#[test]
fn duplicates_never_include_pinned_playing_or_downloading_tabs() {
    let mut a = new();
    for _ in 0..5 {
        a.add(Link::new("same", "https://example.org"), false);
    }
    a.tabs[1].pinned = true;
    a.tabs[3].playing = true;
    a.downloads
        .push(downloads::Entry::new(a.tabs[4].id, "large.zip".into()));
    assert_eq!(a.duplicates(2), vec![5]);
    a.tabs[5].link.url.push_str("#different");
    assert!(a.duplicates(2).is_empty());
}
