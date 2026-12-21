// Application-level coverage outside the settings implementation. Coordinates
// come from the actual Rust scene; nothing opens a URL or touches a profile.
use super::*;
use crate::ui::{render, Act, R};

fn inside([bx, by, bw, bh]: R, [x, y, w, h]: R) -> bool {
    w > 0 && h > 0 && x >= bx && y >= by && x + w <= bx + bw && y + h <= by + bh
}
fn point([x, y, w, h]: R) -> (i32, i32) {
    (x + w / 2, y + h / 2)
}

#[test]
fn settings_navigation_targets_do_not_overlap_search_or_escape_their_surface() {
    for (w, h) in [
        (660, 510),
        (800, 600),
        (1016, 675),
        (1280, 790),
        (1920, 1080),
    ] {
        for overlay in [false, true] {
            for rail in [0, 1] {
                for selected in [GENERAL, FILES, ABOUT] {
                    let mut app = new();
                    app.prefs.v[service::OVERLAY_PREF] = usize::from(overlay);
                    app.prefs.v[VERTICAL] = rail;
                    let original = Link::new("QA fixture", "https://tabs.example/fixture");
                    app.tabs[app.at].link = original.clone();
                    app.open_panel(selected);
                    app.sync_motion(w, h, false);
                    let scene = render(&app, w, h);
                    let surface = scene.service_window.unwrap_or([
                        app.rail(w),
                        app.top(),
                        w - app.rail(w),
                        h - app.top(),
                    ]);
                    let search = scene.field.expect("native search field").0;
                    assert!(
                        inside(surface, search),
                        "{w}x{h}: {search:?} outside {surface:?}"
                    );
                    for section in GENERAL..=ABOUT {
                        let target = scene.hits.iter().find(|(box_, act)| {
                            *act == Act::Panel(section) && inside(surface, *box_)
                        }).unwrap_or_else(|| panic!("missing section {section} at {w}x{h}, sheet={overlay}, rail={rail}"));
                        assert!(!inside(search, target.0));
                        let (x, y) = point(target.0);
                        assert_eq!(
                            scene.hits.get(scene.hit(x, y) as usize).unwrap().1,
                            Act::Panel(section)
                        );
                    }
                    assert_eq!(app.service_overlay(), overlay);
                    if overlay {
                        assert_eq!(app.tab().link, original);
                    } else {
                        assert_eq!(service::service_page(&app.tab().link.url), Some(selected));
                    }
                }
            }
        }
    }
}

#[test]
fn migration_settings_search_actions_work_with_keyboard_in_tab_and_sheet() {
    for sheet in [false, true] {
        for (width, height) in [(660, 510), (1280, 790)] {
            let mut app = new();
            app.prefs.v[service::OVERLAY_PREF] = usize::from(sheet);
            app.open_panel(GENERAL);
            app.filter = "переезд".into();
            let mut found = Vec::new();
            for i in 0usize..5 {
                let scene = render(&app, width, height);
                let (step, scroll) = scene
                    .step_setting(i.checked_sub(1), true, app.scroll)
                    .unwrap();
                assert_eq!(step, i);
                app.scroll = scroll;
                app.setting_pick = Some(step);
                let scene = render(&app, width, height);
                let action = scene.setting_keys[step].0;
                assert!(scene.hits.iter().any(|&(_, act)| act == action));
                found.push(action);
            }
            assert_eq!(found, [Act::Do(16), Act::Do(40), Act::Do(41), Act::Do(42), Act::Do(28)]);
            app.open_panel(FILES);
            assert!(app.filter.is_empty());
            assert_eq!(app.setting_pick, None);
            assert_eq!(app.scroll, 0);
        }
    }
}

#[test]
fn top_shortcuts_route_to_existing_tabs_and_keep_the_invoking_page() {
    for (width, height) in [(1280, 790), (1920, 1080)] {
        for (dest, url) in [
            (BOOK, "noivard://bookmarks"),
            (HIST, "noivard://history"),
            (DOWNLOADS, "noivard://downloads"),
            (EXTENSIONS, "noivard://extensions"),
        ] {
            let mut app = new();
            let original = Link::new("QA appointment", "https://tabs.example/fixture");
            app.tabs[0].link = original.clone();
            let id = app.tab().id;
            app.open_panel(GENERAL);
            app.sync_motion(width, height, false);
            let scene = render(&app, width, height);
            let action = Act::Panel(dest);
            let bounds = scene
                .hits
                .iter()
                .find(|(r, act)| *act == action && r[1] >= app.top())
                .unwrap_or_else(|| panic!("settings does not advertise {url}"))
                .0;
            let (x, y) = point(bounds);
            assert_eq!(scene.hits.get(scene.hit(x, y) as usize).unwrap().1, action);
            // The actual Windows handler calls open_panel(i) for these actions.
            app.open_panel(dest);
            assert!(!app.service_overlay());
            assert_eq!(app.tab().link.url, url);
            assert_eq!(app.page_source().map(|tab| tab.id), Some(id));
            assert_eq!(app.tabs[0].link, original);
        }
    }
}

#[test]
fn wide_settings_match_centered_geometry_and_keep_each_real_palette() {
    use crate::ui::Item;
    use std::collections::BTreeSet;
    let (w, h) = (1920, 1080);
    let mut fields = BTreeSet::new();
    for light in 0..=1 {
        for theme in 0..4 {
            for private in [false, true] {
                let mut app = App::new(Prefs::default(), private, PathBuf::new());
                app.prefs.v[5] = light;
                app.prefs.v[6] = theme;
                app.open_panel(GENERAL);
                app.sync_motion(w, h, false);
                let scene = render(&app, w, h);
                let (search, fill, ink) = scene.field.unwrap();
                let c = crate::studio_theme::for_app(&app);
                let graphite = light == 0 && theme == 2 && !private;
                let panel = if graphite { 0x181818 } else { c.panel };
                assert_eq!((fill, ink), (if graphite {0x3d3d3d} else {c.well}, c.text));
                let rail = scene
                    .list
                    .iter()
                    .find_map(|item| match item {
                        Item::Box(bounds, 12, color)
                            if bounds[2] == 232 && *color == panel && inside(*bounds, search) =>
                        {
                            Some(*bounds)
                        }
                        _ => None,
                    })
                    .expect("search belongs in settings rail");
                let body = scene
                    .list
                    .iter()
                    .find_map(|item| match item {
                        Item::Box(bounds, 12, color)
                            if bounds[0] > rail[0] + rail[2]
                                && bounds[1] == rail[1]
                                && bounds[2] > 800
                                && *color == panel =>
                        {
                            Some(*bounds)
                        }
                        _ => None,
                    })
                    .expect("solid right pane");
                let right = body[0] + body[2];
                assert_eq!(rail[0], 326);
                assert_eq!(body[0] - rail[0] - rail[2], 8);
                assert_eq!(right - rail[0], 1268);
                assert_eq!(right + rail[0], w);
                fields.insert((fill, ink));
            }
        }
    }
    assert_eq!(fields.len(), 16, "a distinct palette was flattened");
}

#[test]
fn importing_tabs_writes_named_sets_without_opening_or_touching_current_session() {
    let dir = test_dir("migration-tabs-int");
    let picked = dir.join("Синтетические вкладки.txt");
    fs::write(&picked, "A	https://one.example/a
B	https://two.example/b
https://one.example/a
").unwrap();
    let mut app = App::new(Prefs::default(), false, dir.clone());
    app.add(Link::new("Existing", "https://active.example/"), true);
    let current = app.tab().id;
    for _ in 0..2 {
        let plan = tab_migration::read_selected(&picked).unwrap();
        assert_eq!(plan.links.len(), 2);
        assert_eq!(app.save_imported_tabs(plan).unwrap(), 2);
        assert_eq!(app.tabs.len(), 2);
        assert_eq!(app.tab().id, current);
        assert!(!app.tab().live);
    }
    let library = library::Library::open(&dir, false);
    assert_eq!(library.sets[1].name, "Синтетические вкладки");
    assert_eq!(library.sets[0].name, "Синтетические вкладки (2)");
    assert_eq!(library.sets[0].tabs[0].link.url, "https://one.example/a");
    assert_eq!(library.sets[0].tabs[1].link.url, "https://two.example/b");
    assert!(!dir.join("profile.txt").exists(), "tab-set import did not rewrite the profile");
    let mut private = App::new(Prefs::default(), true, dir.clone());
    assert!(private.save_imported_tabs(tab_migration::read_selected(&picked).unwrap()).is_err());
    assert_eq!(library::Library::open(&dir, false).sets.len(), 2);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn importing_preferences_respects_fresh_disk_and_rejects_a_stale_preview_atomically() {
    let dir = test_dir("migration-prefs-int");
    let prefs = Prefs::default();
    let path = dir.join("profile.txt");
    fs::write(&path, prefs.encode()).unwrap();
    let picked = dir.join("Preferences");
    fs::write(&picked, br#"{"bookmark_bar":{"show_on_all_tabs":true},"browser":{"show_home_button":false},"profile":{"password_manager_enabled":true}}"#).unwrap();
    let mut app = App::new(prefs.clone(), false, dir.clone());
    let plan = prefs_migration::read_selected(&picked, &prefs).unwrap();
    assert!(plan.count() >= 1);
    let mut other = prefs.clone();
    other.v[15] = 0; // unrelated shield preference changed on disk
    other.history.push(Link::new("Disk", "https://local.example/"));
    fs::write(&path, other.encode()).unwrap();
    app.prefs.folder = "Pending unrelated folder".into();
    app.save_imported_prefs(&plan).unwrap();
    let fresh = Prefs::load(&dir).unwrap();
    assert_eq!(fresh.v[10], 1);
    assert_eq!(fresh.v[15], 0);
    assert_eq!(fresh.history, other.history);
    assert_eq!(fresh.v[17], prefs.v[17]);
    assert_eq!(app.prefs.folder, "Pending unrelated folder");
    assert!(fresh.folder.is_empty());

    let picked = dir.join("Preferences");
    fs::write(&picked, br#"{"bookmark_bar":{"show_on_all_tabs":false},"browser":{"show_home_button":true}}"#).unwrap();
    let outdated = prefs_migration::read_selected(&picked, &fresh).unwrap();
    let mut newer = fresh.clone();
    newer.v[10] = 0;
    let before = newer.encode();
    fs::write(&path, &before).unwrap();
    assert!(app.save_imported_prefs(&outdated).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
    let mut private = App::new(fresh, true, dir.clone());
    assert!(private.save_imported_prefs(&outdated).is_err());
    fs::remove_dir_all(dir).unwrap();
}
