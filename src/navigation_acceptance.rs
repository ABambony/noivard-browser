// An actual integration path: audio controls + an opener + a background close.
use super::*;
#[test]
fn audio_filter_survives_background_close_and_playing_child_returns_to_its_own_opener() {
    let mut a = App::new(Prefs::default(), false, PathBuf::new());
    a.tabs[0].link = Link::new("Index", "https://docs.example/");
    let origin = a.tab().id;
    a.open_child(origin, Link::new("Live", "https://radio.example/a"), false);
    let first = a.tabs.last().unwrap().id;
    a.open_child(origin, Link::new("Live", "https://radio.example/b"), false);
    let second = a.tabs.last().unwrap().id;
    for t in a.tabs.iter_mut().skip(1) { t.live = true; t.playing = true; }
    a.prefs.v[service::OVERLAY_PREF] = 1;
    a.open_panel(TABS);
    a.finder_toggle();
    assert_eq!(a.matching_tabs().map(|(_,t)|t.id).collect::<Vec<_>>(),vec![first,second]);
    assert!(a.finder_mute(second));
    assert!(!a.tabs[1].muted && a.tabs[2].muted && a.service_overlay());
    a.remove_for_close(1); // closes the other audio result without switching
    assert_eq!(a.tab().id,origin);
    assert!(a.service_overlay() && a.audible_only);
    assert_eq!(a.finder_open(first),None);
    let row=a.finder_open(second).unwrap();
    a.select(row); a.remove_for_close(row);
    assert_eq!(a.tab().id,origin);
    assert!(a.page.is_none());
}
