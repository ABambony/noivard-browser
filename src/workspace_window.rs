//! Open a saved set in a separate ordinary window without copying live state.
use super::*;
const PREFIX: &str = "--noivard-set-window=";
pub fn argument(id: u64) -> String {
    format!("{PREFIX}{id}")
}
/// Zero means an invalid detached request; it must not restore the main session.
pub fn parse(args: &[String]) -> Option<u64> {
    let mut ids = args.iter().filter_map(|arg| arg.strip_prefix(PREFIX));
    let id = ids.next()?.parse::<u64>().unwrap_or(0);
    Some(if ids.next().is_some() { 0 } else { id })
}

pub fn start(prefs: Prefs, dir: PathBuf, id: u64) -> App {
    let mut startup = prefs.clone();
    startup.take_tabs(Prefs::default());
    startup.v[1] = 0;
    let mut a = App::new(startup, false, dir);
    a.prefs = prefs.clone();
    a.baseline = prefs;
    // Never promote or replace the normal startup session, even if the
    // original window quits before this child obtains its own window.
    a.recovery_copy = true;
    #[cfg(windows)]
    { a.secondary = true; }
    if let Err(msg) = library::restore_new_window(&mut a, id) {
        a.note(msg);
    }
    a
}

pub fn utilities(private: bool) -> &'static [(&'static str, ui::Act)] {
    use ui::Act::Panel;
    if private {
        // Expose only the private window's own tabs and downloads.
        &[("Поиск по вкладкам	Ctrl+Shift+A", Panel(TABS)), ("Загрузки в этом окне", Panel(DOWNLOADS))]
    } else {
        &[
            ("Поиск по вкладкам	Ctrl+Shift+A", Panel(TABS)),
            ("Наборы вкладок", Panel(SETS)),
            ("Закладки	Ctrl+B", Panel(BOOK)),
            ("История	Ctrl+H", Panel(HIST)),
            ("Все загрузки", Panel(DOWNLOADS)),
            ("Список чтения", Panel(READING)),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::Act::{LibraryMenu, Panel, RemoveSet, RestoreSet, RestoreSetWindow};
    #[test]
    fn detached_arguments_and_private_utility_scope() {
        assert_eq!(parse(&["--new-window".into()]), None);
        assert_eq!(parse(&[argument(42)]), Some(42));
        assert_eq!(parse(&[argument(42), argument(44)]), Some(0));
        assert_eq!(parse(&["--noivard-set-window=oops".into()]), Some(0));
        assert_eq!(utilities(false).iter().map(|(_, a)| *a).collect::<Vec<_>>(),
            [Panel(TABS), Panel(SETS), Panel(BOOK), Panel(HIST), Panel(DOWNLOADS), Panel(READING)]);
        assert_eq!(utilities(true).iter().map(|(_, a)| *a).collect::<Vec<_>>(),
            [Panel(TABS), Panel(DOWNLOADS)]);
    }
    #[test]
    fn a_new_set_window_restores_order_flags_and_focus_but_not_the_primary_session() {
        let dir = crate::tests::test_dir("set-window-test");
        let mut parent = App::new(Prefs::default(), false, dir.clone());
        parent.add(Link::new("First", "https://example.test/first"), false);
        parent.add(Link::new("Second", "https://example.test/second"), true);
        let (first, second) = (parent.tabs[1].id, parent.tabs[2].id);
        parent.tabs[1].pinned = true;
        parent.tabs[2].muted = true;
        parent.tabs[2].zoom = 130;
        parent.library.save_set("Workspace", &parent.tabs, parent.at, Some(([first, second], 52))).unwrap();
        parent.save();
        let profile = dir.join("profile.txt");
        let original = fs::read(&profile).unwrap();
        let id = parent.library.sets[0].id;
        let mut child = start(Prefs::load(&dir).unwrap(), dir.clone(), id);
        assert!(child.recovery_copy);
        #[cfg(windows)]
        assert!(child.secondary);
        assert_eq!(child.tabs.len(), 2, "no orphan blank tab");
        assert_eq!(child.tab().link.label, "Second");
        assert!(child.tabs[0].pinned && child.tab().muted);
        assert_eq!(child.tab().zoom, 130);
        assert_eq!(child.split, Some([child.tabs[0].id, child.tabs[1].id]));
        assert_eq!(child.ratio, 52);
        assert!(child.tabs.iter().all(|t| !t.live));
        child.checkpoint_on_exit(false).unwrap();
        assert_eq!(fs::read(profile).unwrap(), original);
        let missing = start(Prefs::load(&dir).unwrap(), dir.clone(), id + 1);
        assert!(missing.home() && !missing.notice.is_empty());
        let mut private = App::new(Prefs::default(), true, dir.clone());
        assert!(library::restore_new_window(&mut private, id).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn compact_library_launcher_has_a_distinct_hit_target_and_can_be_hidden() {
        let mut app = App::new(Prefs::default(), false, PathBuf::new());
        for compact in [0, 1] {
            app.prefs.v[7] = compact;
            for w in [660, 1280] {
                let scene = ui::render(&app, w, 650);
                let &(r, _) = scene.hits.iter().find(|(_, act)| *act == LibraryMenu).unwrap();
                assert_eq!(scene.hits[scene.hit(r[0] + 2, r[1] + 2) as usize].1, LibraryMenu);
                assert!(r[0] + r[2] <= app.utility_rail(w));
                assert!(r[1] >= app.top());
                let mut no_rail = App::new(app.prefs.clone(), false, PathBuf::new());
                no_rail.prefs.v[UTILITY_RAIL] = 0;
                let alternate = ui::render(&no_rail, w, 650);
                let &(s, _) = alternate.hits.iter().find(|(_, act)| *act == LibraryMenu).unwrap();
                assert!(s[0] > alternate.address[0] + alternate.address[2] && s[1] + s[3] < no_rail.top());
            }
        }
        app.prefs.v[7] = 0;
        app.address_focus = true;
        let narrow = ui::render(&app, 540, 510);
        assert!(!narrow.hits.iter().any(|(_, act)| *act == LibraryMenu));
        let [edit_x, _, edit_w, _] = narrow.input.unwrap().0;
        let &(clear, _) = narrow.hits.iter().find(|(_, act)| *act == ui::Act::ClearAddress).unwrap();
        assert!(edit_x + edit_w <= clear[0]);
        app.prefs.v[LIBRARY_BUTTON] = 0;
        assert!(!ui::render(&app, 660, 510).hits.iter().any(|(_, act)| *act == LibraryMenu));
    }

    #[test]
    fn set_window_action_does_not_replace_open_or_delete_targets() {
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        a.add(Link::new("One", "https://example.test/one"), true);
        a.library.save_set("Project", &a.tabs, a.at, None).unwrap();
        let id = a.library.sets[0].id;
        a.open_panel(SETS);
        for w in [660, 1280] {
            let scene = ui::render(&a, w, 640);
            for act in [RestoreSet(id), RestoreSetWindow(id), RemoveSet(id)] {
                let &(r, _) = scene.hits.iter().find(|(_, a)| *a == act).unwrap();
                let x = if act == RestoreSet(id) { r[0] + 25 } else { r[0] + r[2] / 2 };
                assert_eq!(scene.hits[scene.hit(x, r[1] + r[3] / 2) as usize].1, act);
            }
        }
        a.private = true;
        assert!(!ui::render(&a, 660, 640).hits.iter()
            .any(|(_, act)| *act == RestoreSetWindow(id)));
    }
}
