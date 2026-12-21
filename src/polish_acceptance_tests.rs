// Both formats describe the same disposable records. No discovery of profile
// directories and no access to Windows, personal bookmarks or the network.
use super::*;

const HTML: &[u8] = br#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<DL><p>
<DT><A HREF="https://existing.example/">At root</A>
<DT><A HREF="https://docs.example/manual?q=1&amp;lang=ru">Repeated from other window</A>
</DL><p>
"#;
const CHROMIUM: &[u8] = include_bytes!("../tests/fixtures/rc3/Bookmarks");

#[test]
fn a_truncated_json_file_never_offers_partially_parsed_records() {
    let end = CHROMIUM.len() / 2;
    let original = vec![Link::new("Untouched", "https://existing.example/")];
    assert!(crate::bookmark_import::plan(&CHROMIUM[..end], &original, &[]).is_err());
    assert_eq!(original[0].label, "Untouched");
}

#[test]
fn pauses_leak_neither_across_tabs_nor_into_saved_state() {
    use crate::privacy::{site, SitePauses};
    let now = Instant::now();
    let later = |seconds| now + Duration::from_secs(seconds);
    let site = |url| site(url).unwrap();
    let main = site("https://EXAMPLE.test/data?q=never-store");
    let same_host_other_scheme = site("http://example.test:8000/another");
    let subdomain = site("https://docs.example.test/");
    let mut pauses = SitePauses::default();
    assert!(pauses.toggle(10, &main, now));
    assert!(pauses.paused(10, &main, later(599)));
    assert!(pauses.paused(10, &same_host_other_scheme, later(599)));
    assert!(!pauses.paused(11, &main, later(599)));
    assert!(!pauses.paused(10, &subdomain, later(599)));
    assert!(!SitePauses::default().paused(10, &main, later(599)));
    pauses.navigate(10, &same_host_other_scheme);
    assert!(pauses.paused(10, &main, later(599)));
    assert!(!pauses.paused(10, &main, later(600)));
    assert_eq!(pauses.expire(later(600)), [10]);
    assert!(pauses.toggle(10, &main, later(601)));
    pauses.navigate(10, &subdomain);
    assert!(!pauses.paused(10, &main, later(602)));
    assert!(pauses.toggle(10, &main, later(603)));
    pauses.close(10);
    assert!(!pauses.paused(10, &main, later(604)));
    assert!(pauses.toggle(11, &main, later(605)));
    assert!(!pauses.toggle(11, &main, later(606)));
}

#[test]
fn confirmed_import_preserves_concurrent_title_and_private_cannot_write() {
    let dir = test_dir("rc3-import-atomic");
    let mut one = App::new(Prefs::default(), false, dir.clone());
    one.save();
    let mut two = App::new(Prefs::load(&dir).unwrap(), false, dir.clone());
    let plan =
        crate::bookmark_import::plan(HTML, &two.prefs.stars, &two.prefs.bookmark_tree).unwrap();
    let from_other_window = Link::new(
        "Keep other window's title",
        "https://DOCS.example:443/manual?q=1&lang=ru",
    );
    one.store_bookmark(from_other_window.clone()).unwrap();
    one.save();
    assert_eq!(two.save_confirmed_import(plan).unwrap().bookmarks, 1);
    let p = Prefs::load(&dir).unwrap();
    assert_eq!(p.stars, [from_other_window.clone()]);
    assert_eq!(p.bookmark_tree.len(), 1);
    assert!(!crate::bookmark_tree::export(&[], &p.bookmark_tree).contains("docs.example"));
    assert!(p.stars.contains(&from_other_window));
    let before = fs::read(dir.join("profile.txt")).unwrap();
    let mut private = App::new(p, true, dir.clone());
    let plan = crate::bookmark_import::plan(HTML, &[], &[]).unwrap();
    assert!(private.save_confirmed_import(plan).is_err());
    assert_eq!(fs::read(dir.join("profile.txt")).unwrap(), before);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn failed_profile_write_keeps_the_active_bookmarks_untouched() {
    let root = test_dir("rc3-import-unwritable");
    let not_a_directory = root.join("plain-file");
    fs::write(&not_a_directory, b"unrelated").unwrap();
    let mut app = App::new(Prefs::default(), false, not_a_directory);
    let before = app.prefs.stars.clone();
    let plan = crate::bookmark_import::plan(HTML, &before, &[]).unwrap();
    assert!(app.save_confirmed_import(plan).is_err());
    assert_eq!(app.prefs.stars, before);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn windows_choice_handoff_never_registers_or_uses_installed_target_from_preview() {
    use crate::bookmark_import::{default_apps_handoff, DEFAULT_APPS, DEFAULT_NOIVARD};
    let mut calls = vec![];
    assert!(default_apps_handoff(true, |u| {
        calls.push(u.to_owned());
        true
    }));
    assert_eq!(calls, [DEFAULT_APPS]);
    calls.clear();
    assert!(default_apps_handoff(false, |u| {
        calls.push(u.to_owned());
        u == DEFAULT_APPS
    }));
    assert_eq!(calls, [DEFAULT_NOIVARD, DEFAULT_APPS]);
    calls.clear();
    assert!(default_apps_handoff(false, |u| {
        calls.push(u.to_owned());
        true
    }));
    assert_eq!(calls, [DEFAULT_NOIVARD]);
}
