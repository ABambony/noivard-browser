// Model acceptance on synthetic state; desktop hotkeys and WebView2 require Windows.
use super::*;

#[test]
fn game_guide_accepts_only_the_current_live_page_and_does_not_change_game_policy() {
    let mut a = App::new(Prefs::default(), false, PathBuf::new());
    a.tabs[0].link = Link::new("Manual", "https://guide.example.org/chapter");
    a.tabs[0].live = true;
    let source = a.tab().id;
    a.add(Link::new("Other", "https://docs.example.org/about"), false);
    a.tabs[1].live = true;
    let other = a.tabs[1].id;
    let profiles = a.prefs.encode();
    assert_eq!(
        guide::selected(&a, source),
        Some("https://guide.example.org/chapter")
    );
    assert!(
        guide::selected(&a, other).is_none(),
        "context from another tab"
    );
    assert!(a.toggle_game_mode());
    assert_eq!(
        guide::selected(&a, source),
        Some("https://guide.example.org/chapter")
    );
    assert!(a.game_mode_active());
    assert_eq!(a.prefs.encode(), profiles);

    a.select(1);
    assert!(guide::selected(&a, source).is_none(), "stale active tab");
    a.tabs[1].busy = true;
    assert!(guide::selected(&a, other).is_none(), "navigating tab");
    a.tabs[1].busy = false;
    a.prefs.v[service::OVERLAY_PREF] = 1;
    a.open_panel(GENERAL);
    assert!(a.service_overlay());
    assert!(
        guide::selected(&a, other).is_none(),
        "not a tab under an internal panel"
    );
    a.reset_surface();
    a.recovery_copy = true;
    assert!(guide::selected(&a, other).is_none(), "recovery copy");
    a.recovery_copy = false;
    a.private = true;
    assert!(guide::selected(&a, other).is_none(), "private window");
}
