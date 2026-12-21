// Compatibility against a small synthetic NOIVARD4 file from the
// Settings-era profile schema, independent of new serializer helpers.
use super::*;

const LEGACY_PROFILE: &[u8] =
    include_bytes!("../tests/fixtures/continuity/settings-preview-profile.txt");

#[test]
fn previous_profile_keeps_tabs_closed_items_and_bookmarks_during_first_open() {
    let dir = test_dir("settings-preview-compat");
    let file = dir.join("profile.txt");
    fs::write(&file, LEGACY_PROFILE).unwrap();
    let before = Prefs::load(&dir).unwrap();
    let mut app = App::new(before, false, dir.clone());
    assert_eq!(fs::read(&file).unwrap(), LEGACY_PROFILE);
    let urls: Vec<_> = app.tabs.iter().map(|t| t.link.url.as_str()).collect();
    assert_eq!(
        urls,
        [
            "https://opened.example/a",
            "noivard://settings/privacy",
            "https://opened.example/c"
        ]
    );
    assert_eq!(app.at, 2);
    assert!(app.tabs[0].pinned && app.tabs[0].muted);
    assert_eq!([app.tabs[0].zoom, app.tab().zoom], [125, 90]);
    assert_eq!(
        app.closed.last().unwrap().1.link.url,
        "https://closed.example/old"
    );
    assert_eq!(app.prefs.stars[0].label, "Из старого профиля");
    assert!(app.prefs.exceptions.contains("media.example"));
    assert!(app.prefs.blocked_domains.contains("pixel.example"));
    app.checkpoint().unwrap();
    let stored = Prefs::load(&dir).unwrap();
    assert_eq!(stored.stars, app.prefs.stars);
    assert_eq!(stored.session.len(), 3);
    assert_eq!(stored.selected, 2);
    assert_eq!(
        stored.history[0].url,
        "https://history.example/already-visited"
    );
    assert!(stored.exceptions.contains("media.example"));
    fs::remove_dir_all(dir).unwrap();
}

const NESTED_HTML: &[u8] = include_bytes!("../tests/fixtures/continuity/nested-bookmarks.html");
const NESTED_CHROMIUM: &[u8] = include_bytes!("../tests/fixtures/continuity/NestedBookmarks");

#[test]
fn nested_editions_roundtrip_without_flattening_or_cross_folder_deduplication() {
    for (first, second) in [
        (NESTED_HTML, NESTED_CHROMIUM),
        (NESTED_CHROMIUM, NESTED_HTML),
    ] {
        let dir = test_dir("nested-roundtrip");
        fs::write(dir.join("profile.txt"), LEGACY_PROFILE).unwrap();
        let mut a = App::new(Prefs::load(&dir).unwrap(), false, dir.clone());
        let plan = bookmark_import::plan(first, &a.prefs.stars, &a.prefs.bookmark_tree).unwrap();
        assert_eq!((plan.counts.bookmarks, plan.counts.folders), (4, 4));
        assert_eq!((plan.duplicates, plan.invalid), (1, 1));
        let applied = a.save_confirmed_import(plan).unwrap();
        assert_eq!((applied.bookmarks, applied.folders), (4, 4));
        drop(a);
        let current = Prefs::load(&dir).unwrap();
        assert_eq!(current.stars.len(), 1);
        assert_eq!(current.stars[0].url, "https://bookmarks.example/original");
        assert_eq!(current.session.len(), 3);
        assert_eq!(current.selected, 2);
        let other = bookmark_import::plan(second, &current.stars, &current.bookmark_tree).unwrap();
        assert_eq!((other.counts.bookmarks, other.counts.folders), (0, 0));
        let export = crate::bookmark_tree::export(&current.stars, &current.bookmark_tree);
        assert_eq!(export.matches("<H3>Инженерия &amp; дизайн</H3>").count(), 2);
        assert_eq!(
            export
                .matches("https://docs.example/guide?a=1&amp;b=2")
                .count(),
            2
        );
        assert!(export.contains("<H3>Пустая папка</H3>"));
        assert!(!export.contains("javascript:"));
        let fresh = test_dir("nested-reimport");
        let mut b = App::new(Prefs::default(), false, fresh.clone());
        let reimport = bookmark_import::plan(export.as_bytes(), &[], &[]).unwrap();
        let result = b.save_confirmed_import(reimport).unwrap();
        assert_eq!((result.bookmarks, result.folders), (5, 4));
        let imported = Prefs::load(&fresh).unwrap();
        assert_eq!(
            crate::bookmark_tree::export(&imported.stars, &imported.bookmark_tree),
            export
        );
        fs::remove_dir_all(fresh).unwrap();
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn private_window_cannot_create_or_modify_the_bookmark_tree() {
    let dir = test_dir("private-tree");
    fs::write(dir.join("profile.txt"), LEGACY_PROFILE).unwrap();
    let mut opening = App::new(Prefs::load(&dir).unwrap(), false, dir.clone());
    let plan = bookmark_import::plan(
        NESTED_HTML,
        &opening.prefs.stars,
        &opening.prefs.bookmark_tree,
    )
    .unwrap();
    opening.save_confirmed_import(plan).unwrap();
    let file = dir.join("bookmark-folders-v1.json");
    let before = fs::read(&file).unwrap();
    let mut private = App::new(Prefs::load(&dir).unwrap(), true, dir.clone());
    let plan = bookmark_import::plan(NESTED_CHROMIUM, &[], &[]).unwrap();
    assert!(private.save_confirmed_import(plan).is_err());
    assert_eq!(fs::read(file).unwrap(), before);
    assert_eq!(fs::read(dir.join("profile.txt")).unwrap(), LEGACY_PROFILE);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn damaged_live_snapshot_falls_back_without_rewriting_legacy_preferences() {
    let dir = test_dir("journal-cross-version");
    let file = dir.join("profile.txt");
    fs::write(&file, LEGACY_PROFILE).unwrap();
    let mut baseline = Prefs::load(&dir).unwrap();
    recovery::ordinary_start(&dir, &mut baseline).unwrap();
    let previous = recovery::previous(&dir).unwrap();
    let live_file = dir.join("session-live.v1");
    let mut latest = baseline.clone();
    latest.session[2] = Link::new("Last live", "https://new-state.example/");
    recovery::checkpoint(&dir, &latest, false).unwrap();
    // Break a payload byte without truncating the file; reader must reject
    // the entire live record rather than publishing partly mutated tab data.
    let mut raw = fs::read(&live_file).unwrap();
    let last = raw.len() - 2;
    raw[last] ^= 1;
    fs::write(&live_file, raw).unwrap();
    let mut restarted = Prefs::load(&dir).unwrap();
    recovery::ordinary_start(&dir, &mut restarted).unwrap();
    assert_eq!(restarted.session, previous.session);
    assert_eq!(restarted.selected, 2);
    assert_eq!(restarted.tab_flags[0], (true, true));
    assert_eq!(restarted.tab_zoom[0], 125);
    assert_eq!(restarted.history, baseline.history);
    assert_eq!(restarted.stars, baseline.stars);
    assert_eq!(restarted.recent.len(), 1);
    assert_eq!(fs::read(&file).unwrap(), LEGACY_PROFILE);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn repair_keeps_damaged_original_and_bookmark_folders_and_drops_no_valid_tab() {
    let dir = test_dir("repair-and-bookmark-sidecar");
    let file = dir.join("profile.txt");
    fs::write(&file, LEGACY_PROFILE).unwrap();
    let mut app = App::new(Prefs::load(&dir).unwrap(), false, dir.clone());
    let plan =
        bookmark_import::plan(NESTED_HTML, &app.prefs.stars, &app.prefs.bookmark_tree).unwrap();
    app.save_confirmed_import(plan).unwrap();
    app.checkpoint().unwrap();
    let folder_file = dir.join("bookmark-folders-v1.json");
    let folder_bytes = fs::read(&folder_file).unwrap();
    let bad: &[u8] = b"not a NOIVARD profile\n\x81\xA2synthetic";
    fs::write(&file, bad).unwrap();
    assert!(recovery::repairable(&dir));
    assert_eq!(fs::read(&file).unwrap(), bad); // eligibility alone changes nothing
    let fixed = recovery::repair(&dir).unwrap();
    assert_eq!(fixed.session.len(), 3);
    assert_eq!(fixed.session[1].url, "noivard://settings/privacy");
    assert_eq!(fixed.tab_zoom[0], 125);
    assert_eq!(fixed.selected, 2);
    assert!(!fixed.bookmark_tree.is_empty());
    assert_eq!(fs::read(&folder_file).unwrap(), folder_bytes);
    let retained = fs::read_dir(&dir)
        .unwrap()
        .filter_map(Result::ok)
        .any(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("profile.damaged-")
                && fs::read(entry.path()).is_ok_and(|contents| contents == bad)
        });
    assert!(retained);
    assert!(!recovery::repairable(&dir));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn actual_bookmark_scene_enters_distinct_same_name_folders_and_finds_nested_links() {
    use crate::ui::{render, Act};
    for overlay in [false, true] {
        let mut a = new();
        a.prefs.v[service::OVERLAY_PREF] = usize::from(overlay);
        a.prefs.bookmark_tree = bookmark_import::plan(NESTED_HTML, &[], &[])
            .unwrap()
            .entries;
        a.open_panel(BOOK);
        a.sync_motion(1600, 900, false);
        let visible_folders: Vec<_> = render(&a, 1600, 900)
            .hits
            .into_iter()
            .filter_map(|(r, action)| {
                if let Act::BookmarkFolder(id) = action {
                    Some((r, id))
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(visible_folders.len(), 2);
        let root = render(&a, 1600, 900);
        for ([x, y, w, h], id) in &visible_folders {
            assert_eq!(
                root.hits[root.hit(x + w / 2, y + h / 2) as usize].1,
                Act::BookmarkFolder(*id)
            );
        }
        assert!(a.bookmark_enter(visible_folders[0].1));
        let first_path = a.bookmark_dir.clone();
        assert!(a.bookmark_enter(visible_folders[1].1));
        assert_ne!(a.bookmark_dir, first_path);
        assert_eq!(a.bookmark_dir[0].0, first_path[0].0);
        let second = render(&a, 1600, 900);
        assert!(second
            .hits
            .iter()
            .any(|&(_, act)| act == Act::BookmarkParent));
        assert!(second.hits.iter().any(|&(_, act)| {
            if let Act::Open(BOOK, id) = act {
                a.link_at(BOOK, id)
                    .is_some_and(|link| link.url == "https://other.example/")
            } else {
                false
            }
        }));
        a.filter = "тот же адрес в подпапке".into();
        let results = render(&a, 1600, 900);
        assert!(results.hits.iter().any(|&(_, act)| {
            if let Act::Open(BOOK, id) = act {
                a.link_at(BOOK, id)
                    .is_some_and(|link| link.label == "Тот же адрес в подпапке")
            } else {
                false
            }
        }));
    }
}

#[test]
fn previous_session_is_a_real_settings_action_only_in_a_regular_window() {
    use crate::ui::{render, Act};
    for private in [false, true] {
        let mut a = App::new(Prefs::default(), private, PathBuf::new());
        a.open_panel(GENERAL);
        a.filter = "предыдущую сессию".into();
        let scene = render(&a, 1280, 790);
        assert_eq!(
            scene.hits.iter().any(|&(_, act)| act == Act::Do(38)),
            !private
        );
        assert_eq!(
            scene
                .setting_keys
                .iter()
                .any(|&(act, _, _)| act == Act::Do(38)),
            !private
        );
    }
}

#[test]
fn history_opt_out_keeps_automatic_open_tabs_without_previous_session_history() {
    let dir = test_dir("recovery-history-off");
    let file = dir.join("profile.txt");
    let off = String::from_utf8(LEGACY_PROFILE.to_vec()).unwrap();
    let off = off.replace("O\t14\t1", "O\t14\t0");
    fs::write(&file, off).unwrap();
    let mut startup = Prefs::load(&dir).unwrap();
    recovery::ordinary_start(&dir, &mut startup).unwrap();
    assert_eq!(startup.session.len(), 3);
    assert!(recovery::previous(&dir).is_none());
    let mut reopened = Prefs::load(&dir).unwrap();
    recovery::ordinary_start(&dir, &mut reopened).unwrap();
    assert_eq!(reopened.session, startup.session);
    assert!(recovery::previous(&dir).is_none());
    fs::remove_dir_all(dir).unwrap();

    // A stale normal window must still honour a more recent change in a
    // second profile writer. It may checkpoint open tabs for normal relaunch.
    let dir = test_dir("recovery-history-off-stale");
    let file = dir.join("profile.txt");
    fs::write(&file, LEGACY_PROFILE).unwrap();
    let mut primary = App::new(Prefs::load(&dir).unwrap(), false, dir.clone());
    primary.checkpoint().unwrap();
    assert!(recovery::previous(&dir).is_some());
    let mut opted_out = App::new(Prefs::load(&dir).unwrap(), false, dir.clone());
    opted_out.prefs.v[14] = 0;
    recovery::forget(&dir).unwrap();
    opted_out.persist().unwrap();
    primary.tabs[2].link = Link::new("New live tab", "https://later.example/");
    primary.checkpoint().unwrap();
    let mut reopened = Prefs::load(&dir).unwrap();
    assert_eq!(reopened.v[14], 0);
    recovery::ordinary_start(&dir, &mut reopened).unwrap();
    assert_eq!(reopened.session[2].url, "https://later.example/");
    assert!(recovery::previous(&dir).is_none());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn bookmark_search_enter_tracks_the_scrolled_visible_list_in_tab_and_sheet() {
    use crate::ui::{render, Act};
    for overlay in [false, true] {
        let mut app = new();
        app.prefs.v[service::OVERLAY_PREF] = usize::from(overlay);
        app.prefs.stars = (0..24)
            .map(|i| {
                Link::new(
                    &format!("QA match {i}"),
                    &format!("https://scroll.example/{i}"),
                )
            })
            .collect();
        app.open_panel(BOOK);
        app.filter = "qa match".into();
        let initial = render(&app, 1280, 660);
        assert_eq!(initial.bookmark_search_target, Some(Act::Open(BOOK, 0)));
        app.scroll = 7 * 74;
        let scrolled = render(&app, 1280, 660);
        let expected = Act::Open(BOOK, 7);
        assert_eq!(scrolled.bookmark_search_target, Some(expected));
        let (r, actual) = scrolled
            .hits
            .iter()
            .find(|(_, a)| matches!(a, Act::Open(BOOK, _)))
            .unwrap();
        assert_eq!(*actual, expected);
        assert_eq!(
            scrolled.hits[scrolled.hit(r[0] + 6, r[1] + r[3] / 2) as usize].1,
            expected
        );
    }
}
