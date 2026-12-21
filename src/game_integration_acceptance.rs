// Integrated App policy across tab/session lifecycle, no native API claims.
use super::*;

#[test]
fn game_mode_selects_only_unprotected_background_and_leaves_prefs_untouched() {
    let mut a = App::new(Prefs::default(), false, PathBuf::new());
    a.tabs[0].link = Link::new("Main", "https://front.example/");
    a.tabs[0].live = true;
    let front = a.tab().id;
    for title in [
        "quiet", "pinned", "loading", "music", "download", "split", "recent",
    ] {
        a.add(
            Link::new(title, &format!("https://fixture.example/{title}")),
            false,
        );
        let t = a.tabs.last_mut().unwrap();
        t.live = true;
        t.last -= Duration::from_secs(80);
        t.game_load_at = t.last;
    }
    let quiet = a.tabs[1].id;
    a.tabs[2].pinned = true;
    a.tabs[3].busy = true;
    a.tabs[4].playing = true;
    a.downloads
        .push(downloads::Entry::new(a.tabs[5].id, "fixture.bin".into()));
    a.split = Some([front, a.tabs[6].id]);
    a.tabs[7].last = Instant::now();
    let prefs = a.prefs.encode();
    assert!(!a.game_memory_plan().active());
    assert!(a.toggle_game_mode());
    let plan = a.game_memory_plan();
    assert!(plan.active());
    assert_eq!(
        a.tabs
            .iter()
            .filter(|t| plan.low(t.id))
            .map(|t| t.id)
            .collect::<Vec<_>>(),
        vec![quiet]
    );
    assert_eq!(a.prefs.encode(), prefs);
    a.select(1);
    assert!(!a.game_memory_plan().low(quiet));
    assert!(!a.toggle_game_mode());
    assert!(!a.game_memory_plan().active());
    let private = App::new(Prefs::default(), true, PathBuf::new());
    assert!(!private.game_mode_available() && !private.game_memory_plan().active());
    let restarted = App::new(a.prefs, false, PathBuf::new());
    assert!(!restarted.game_memory_plan().active());
}
