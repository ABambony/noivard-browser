//! Window-local provenance, separate from the service-page invoker and from
//! the web document's window.opener. Never saved to a profile or tab set.
use super::*;

impl App {
    /// An explicit link/child action carries the actual source ID, including
    /// events raised by a WebView which isn't the selected tab in a split.
    pub(super) fn open_child(&mut self, source: usize, link: Link, select: bool) -> bool {
        let Some(origin) = self.tabs.iter().find(|t| t.id == source) else {
            return false; // The originating tab closed before the event ran.
        };
        self.add_in_group(link, select, origin.group);
        self.tabs.last_mut().unwrap().opener = Some(source);
        true
    }

    /// The caller has already handled confirmation/last-window policy. Keep
    /// the existing document (and native overlay) untouched on background close.
    pub(super) fn remove_for_close(&mut self, index: usize) -> Tab {
        let was_active = index == self.at;
        let t = self.tabs.remove(index);
        if self.split.is_some_and(|pair| pair.contains(&t.id)) {
            self.split = None;
        }
        if self.tabs.is_empty() {
            self.at = 0;
        } else if was_active {
            let return_to = if service_page(&t.link.url).is_some() {
                t.invoker
            } else {
                t.opener
            };
            let at = return_to
                .and_then(|id| self.tabs.iter().position(|tab| tab.id == id))
                .or_else(|| self.group_indices(t.group).find(|&i| i >= index))
                .or_else(|| self.group_indices(t.group).next_back())
                .or_else(|| self.group_indices(None).next())
                .unwrap_or_else(|| index.min(self.tabs.len() - 1));
            if self.tabs[at].group != t.group { self.reset_group_scrollers(); }
            self.at = at;
            self.select(at);
        } else if index < self.at {
            self.at -= 1;
        }
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        App::new(Prefs::default(), false, PathBuf::new())
    }
    fn link(n: &str) -> Link {
        Link::new(n, &format!("https://example.test/{n}"))
    }
    fn at(a: &App, id: usize) -> usize {
        a.tabs.iter().position(|t| t.id == id).unwrap()
    }

    #[test]
    fn child_returns_to_actual_source_despite_background_open_reorder_and_pin() {
        let mut a = app();
        let parent = a.tab().id;
        a.tabs[0].link = link("results");
        a.tabs[0].live = true;
        a.tabs[0].can_back = true;
        a.add(link("unrelated"), true);
        let other = a.tab().id;
        assert!(a.open_child(parent, link("first"), false));
        assert!(a.open_child(parent, link("second"), false));
        assert_eq!(a.tab().id, other);
        let first = a.tabs[2].id;
        a.move_tab(2, 1);
        a.tabs[0].pinned = true;
        a.select(at(&a, first));
        a.remove_for_close(a.at);
        assert_eq!(a.tab().id, parent);
        assert!(a.tab().live && a.tab().can_back && a.tab().pinned);
        assert_eq!(a.tab().link, link("results"));
    }

    #[test]
    fn siblings_return_to_immediate_opener_and_invalid_ids_never_redirect() {
        let mut a = app();
        let root = a.tab().id;
        a.open_child(root, link("parent"), true);
        let parent = a.tab().id;
        a.open_child(parent, link("nested"), true);
        a.add(link("neighbor"), false);
        a.remove_for_close(a.at);
        assert_eq!(a.tab().id, parent);
        a.open_child(parent, link("third"), true);
        a.remove_for_close(at(&a, parent));
        let current = a.tab().id;
        a.add(link("next"), false);
        assert!(!a.open_child(parent, link("late"), true));
        assert_eq!(a.tab().id, current);
        a.remove_for_close(a.at);
        assert_eq!(a.tab().link, link("next")); // old nearby rule
    }

    #[test]
    fn closing_background_tab_does_not_change_overlay_or_steal_selection() {
        let mut a = app();
        let root = a.tab().id;
        a.add(link("active"), true);
        let active = a.tab().id;
        a.open_child(root, link("background"), false);
        a.prefs.v[service::OVERLAY_PREF] = 1;
        a.open_panel(BOOK);
        a.filter = "needle".into();
        a.remove_for_close(0);
        a.remove_for_close(1);
        assert_eq!(a.tab().id, active);
        assert!(a.service_overlay());
        assert_eq!(a.filter, "needle");
    }

    #[test]
    fn service_invoker_split_and_restored_session_keep_separate_semantics() {
        let mut a = app();
        let root = a.tab().id;
        a.tabs[0].link = link("source");
        a.open_child(root, link("page"), true);
        let child = a.tab().id;
        a.open_panel(BOOK);
        let service = a.tab().id;
        a.open_child(service, link("bookmark"), true);
        a.remove_for_close(a.at);
        assert_eq!(a.tab().id, service);
        a.remove_for_close(a.at);
        assert_eq!(a.tab().id, child);
        a.split = Some([root, child]);
        let mut snapshot = Prefs::default();
        a.capture_tabs(&mut snapshot, false);
        let restored = App::new(snapshot, false, PathBuf::new());
        assert!(restored.tabs.iter().all(|t| t.opener.is_none()));
        a.remove_for_close(a.at);
        assert_eq!(a.tab().id, root);
        assert_eq!(a.split, None);
    }
}
