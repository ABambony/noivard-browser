//! Browser-owned destinations. These strings are display/session identifiers only.
//! No arbitrary URI, document from the web, or page title can create native UI.
use super::*;

pub(crate) const OVERLAY_PREF: usize = 49;
const ROUTES: [&str; PAGES.len()] = [
    "noivard://settings",
    "noivard://settings/appearance",
    "noivard://settings/performance",
    "noivard://settings/privacy",
    "noivard://settings/sites",
    "noivard://settings/files",
    "noivard://about",
    "noivard://bookmarks",
    "noivard://history",
    "noivard://menu",
    "", // An add/edit form is transient and can include unsaved input.
    "noivard://tabs",
    "noivard://downloads",
    "noivard://reading-list",
    "noivard://tab-sets",
    "", // Legacy Protection is now Privacy settings + the anchored shield.
    "noivard://settings/privacy/rules",
    "noivard://extensions",
];
pub(crate) fn service_page(url: &str) -> Option<usize> {
    match url {
        "noivard://protection" => Some(PRIV),
        "noivard://protection/rules" => Some(RULES),
        "" => None,
        _ => ROUTES.iter().position(|route| *route == url),
    }
}
pub(crate) fn service_link(page: usize) -> Option<Link> {
    let page = target(page);
    let url = *ROUTES.get(page)?;
    if url.is_empty() {
        return None;
    }
    Some(Link::new(
        if page <= FILES {
            "Настройки"
        } else {
            PAGES[page]
        },
        url,
    ))
}
pub(crate) fn target(page: usize) -> usize {
    if page == SHIELD { PRIV } else { page }
}

pub(crate) fn canonical(link: Link) -> Link {
    match link.url.as_str() {
        "noivard://protection" => service_link(PRIV).unwrap(),
        "noivard://protection/rules" => service_link(RULES).unwrap(),
        _ => link,
    }
}

#[derive(Default)]
pub(crate) struct Trail {
    back: Vec<usize>,
    forward: Vec<usize>,
}
impl Trail {
    fn push(items: &mut Vec<usize>, page: usize) {
        if items.len() == 32 { items.remove(0); }
        items.push(page);
    }
    fn visit(&mut self, previous: usize, next: usize) {
        if previous == next { return; }
        Self::push(&mut self.back, previous);
        self.forward.clear();
    }
    fn step(&mut self, previous: usize, forward: bool) -> Option<usize> {
        let (from, into) = if forward { (&mut self.forward, &mut self.back) }
            else { (&mut self.back, &mut self.forward) };
        let next = from.pop()?;
        Self::push(into, previous);
        Some(next)
    }
}

fn family(page: usize) -> usize {
    match page {
        GENERAL..=ABOUT | RULES | BOOK | HIST | DOWNLOADS | READING | SETS | EXTENSIONS => GENERAL,
        p => p,
    }
}
impl App {
    pub(crate) fn service_overlay(&self) -> bool {
        self.page.is_some() && self.overlay_host == Some(self.tab().id)
    }
    // Resolve a contextual command using the actual invoking tab, never a
    // process-local ID read from disk or the next tab to occupy its position.
    pub(crate) fn page_source(&self) -> Option<&Tab> {
        let t = self.tab();
        if service_page(&t.link.url).is_some() {
            return t
                .invoker
                .and_then(|id| self.tabs.iter().find(|v| v.id == id));
        }
        Some(t)
    }
    pub(crate) fn source_index(&self) -> Option<usize> {
        let id = self.page_source()?.id;
        self.tabs.iter().position(|t| t.id == id)
    }
    pub(crate) fn reset_surface(&mut self) {
        self.organizer = None;
        self.overlay_host = None;
        self.service_overlay_trail = Trail::default();
        self.page = service_page(&self.tab().link.url);
        self.filter.clear();
        self.audible_only = false;
        self.finder_pick = None;
        self.setting_pick = None;
        self.scroll = 0;
        self.from = None;
    }
    pub(crate) fn present(&mut self, page: usize) {
        let Some(link) = service_link(page) else {
            return;
        };
        let page = target(page);
        let current = self.tab().id;
        if let Some(previous) = service_page(&self.tab().link.url) {
            let t = &mut self.tabs[self.at];
            t.service_trail.visit(previous, page);
            t.link = link;
            self.overlay_host = None;
            return;
        }
        if self.prefs.v[OVERLAY_PREF] != 0 {
            if self.overlay_host == Some(current) {
                if let Some(previous) = self.page.filter(|p| service_link(*p).is_some()) {
                    self.service_overlay_trail.visit(previous, page);
                }
            } else {
                self.service_overlay_trail = Trail::default();
            }
            self.overlay_host = Some(current);
            return;
        }
        self.overlay_host = None;
        let key = family(page);
        if let Some(i) = self.tabs.iter()
            .position(|t| t.group == self.active_group() && service_page(&t.link.url).is_some_and(|p| family(p) == key))
        {
            let t = &mut self.tabs[i];
            if t.invoker != Some(current) {
                t.service_trail = Trail::default();
            } else if let Some(previous) = service_page(&t.link.url) {
                t.service_trail.visit(previous, page);
            }
            t.link = link;
            t.invoker = Some(current);
            self.select(i);
        } else {
            self.add_active(link, true);
            self.tabs[self.at].invoker = Some(current);
        }
    }

    pub(crate) fn service_forward(&self) -> bool {
        if self.service_overlay() {
            !self.service_overlay_trail.forward.is_empty()
        } else {
            service_page(&self.tab().link.url).is_some() && !self.tab().service_trail.forward.is_empty()
        }
    }
    pub(crate) fn service_travel(&mut self, forward: bool) -> bool {
        let Some(current) = self.page.filter(|p| service_link(*p).is_some()) else {
            return false;
        };
        if self.service_overlay() {
            let Some(next) = self.service_overlay_trail.step(current, forward) else {
                return false;
            };
            self.page = Some(next);
            self.open_panel(next);
            return true;
        }
        if service_page(&self.tab().link.url).is_none() { return false; }
        let t = &mut self.tabs[self.at];
        let Some(next) = t.service_trail.step(current, forward) else {
            return false;
        };
        t.link = service_link(next).unwrap();
        self.open_panel(next);
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn app() -> App {
        App::new(Prefs::default(), false, PathBuf::new())
    }
    #[test]
    fn pages_are_tabs_and_settings_sections_share_an_identity() {
        let mut a = app();
        a.tabs[0].link = Link::new("Site", "https://example.com/");
        let host = a.tab().id;
        a.open_panel(GENERAL);
        let settings = a.tab().id;
        assert_ne!(settings, host);
        assert_eq!(a.page_source().unwrap().id, host);
        a.open_panel(LOOK);
        assert_eq!(a.tab().id, settings);
        assert_eq!(a.tab().link.url, "noivard://settings/appearance");
        a.open_panel(HIST);
        assert_eq!(a.tabs.len(), 2);
        assert_eq!(a.tab().id, settings);
        assert!(a.service_travel(false));
        assert_eq!(a.page, Some(LOOK));
        assert!(a.service_forward() && a.service_travel(true));
        assert_eq!(a.page, Some(HIST));
        assert!(a.service_travel(false));
        a.select(1);
        assert_eq!(a.page, Some(LOOK));
        a.select(0);
        assert_eq!(a.page, None);
        a.open_panel(GENERAL);
        assert_eq!(a.tab().id, settings);
        assert!(!a.service_overlay());
    }
    #[test]
    fn selector_hops_and_legacy_aliases_reuse_one_workspace_with_bounded_history() {
        for overlay in [false, true] {
            let mut a = app();
            a.tabs[0].link = Link::new("Caller", "https://caller.test/");
            let started = a.tab().id;
            a.prefs.v[OVERLAY_PREF] = usize::from(overlay);
            a.open_panel(GENERAL);
            let workspace = a.tab().id;
            for dest in [BOOK, HIST, DOWNLOADS, EXTENSIONS, GENERAL] {
                a.open_panel(dest);
                assert_eq!(a.tab().id, workspace);
                assert_eq!(a.tabs.len(), if overlay { 1 } else { 2 });
                assert_eq!(a.page_source().unwrap().id, started);
                assert_eq!(a.page, Some(dest));
            }
            assert!(a.service_travel(false));
            assert_eq!(a.page, Some(EXTENSIONS));
            assert!(a.service_forward() && a.service_travel(true));
            assert_eq!(a.page, Some(GENERAL));
            for n in 0..36 {
                a.open_panel(if n % 2 == 0 { BOOK } else { HIST });
            }
            for _ in 0..32 { assert!(a.service_travel(false)); }
            assert!(!a.service_travel(false));
            a.open_panel(RULES);
            assert!(!a.service_forward());
        }
        let mut a = app();
        a.add(Link::new("Old Protection", "noivard://protection"), true);
        assert_eq!(a.page, Some(PRIV));
        assert_eq!(a.tab().link.url, "noivard://settings/privacy");
        a.add(Link::new("Old Rules", "noivard://protection/rules"), true);
        assert_eq!(a.tab().link.url, "noivard://settings/privacy/rules");
        assert_eq!(a.page, Some(RULES));
    }

    #[test]
    fn overlay_never_becomes_a_tab_or_survives_a_switch() {
        let mut a = app();
        a.prefs.v[OVERLAY_PREF] = 1;
        a.open_panel(BOOK);
        assert!(a.service_overlay());
        assert_eq!(a.tabs.len(), 1);
        let mut p = Prefs::default();
        a.capture_tabs(&mut p, false);
        assert!(p.session[0].url.is_empty());
        a.reset_surface();
        assert_eq!(a.page, None);
        a.open_panel(HIST);
        a.add(Link::new("A", "https://example.org/"), true);
        assert!(!a.service_overlay());
        a.select(0);
        assert_eq!(a.page, None);
        a.open_panel(DOWNLOADS);
        assert!(a.service_overlay());
        assert_eq!(a.tab().link.url, "");
        a.reset_surface();
        a.prefs.v[OVERLAY_PREF] = 0;
        a.open_panel(DOWNLOADS);
        assert!(!a.service_overlay());
        assert_eq!(a.tab().link.url, "noivard://downloads");
    }
    #[test]
    fn site_actions_remain_bound_to_origin_across_reorders_and_do_not_retarget_on_close() {
        let mut a = app();
        a.tabs[0].link = Link::new("One", "https://example.com/");
        a.add(Link::new("Two", "https://example.org/"), true);
        let origin = a.tab().id;
        a.open_panel(PRIV);
        a.open_panel(READING);
        a.open_panel(SETS);
        a.move_tab(1, 0);
        assert_eq!(a.source_index(), Some(0));
        assert_eq!(a.page_source().unwrap().id, origin);
        let source = a.source_index().unwrap();
        a.ratio = 62;
        let ids = [a.tabs[1].id, origin];
        a.split = Some(ids);
        let mut snapshot = Prefs::default();
        a.capture_tabs(&mut snapshot, false);
        let resumed = App::new(Prefs::decode(&snapshot.encode()), false, PathBuf::new());
        assert_eq!(resumed.page, Some(SETS));
        assert_eq!(
            resumed.split,
            Some([resumed.tabs[1].id, resumed.tabs[0].id])
        );
        assert_eq!(resumed.ratio, 62);
        a.library
            .save_set("Pages", &a.tabs, source, Some((ids, a.ratio)))
            .unwrap();
        let set = &a.library.sets[0];
        assert_eq!(set.tabs.len(), 2);
        assert_eq!(set.tabs[set.selected].link.url, "https://example.org/");
        assert_eq!(set.split, Some(([1, 0], 62)));
        a.tabs.remove(0);
        a.at -= 1;
        assert!(a.page_source().is_none());
        a.open_panel(SHIELD);
        assert!(a.page_source().is_none());
    }
    #[test]
    fn system_pages_roundtrip_without_becoming_web_history_or_sites() {
        let mut a = app();
        a.open_panel(LOOK);
        a.open_panel(BOOK);
        a.open_panel(DOWNLOADS);
        let mut p = Prefs::default();
        a.capture_tabs(&mut p, false);
        let mut serial = p.encode();
        serial
            .push_str("U\tnoivard://unknown\nU\tfile:///tmp/local\nV\tspoof\tnoivard://history\n");
        let back = App::new(Prefs::decode(&serial), false, PathBuf::new());
        assert_eq!(back.tabs.len(), 2);
        assert_eq!(back.page, Some(DOWNLOADS));
        assert!(back.page_source().is_none());
        assert!(back.prefs.history.is_empty());
        for i in 0..PAGES.len() {
            let Some(link) = service_link(i) else {
                assert_eq!(i, ADD);
                continue;
            };
            assert_eq!(service_page(&link.url), Some(target(i)));
            assert!(!web(&link.url));
        }
        let mut private = App::new(Prefs::default(), true, PathBuf::new());
        private.open_panel(GENERAL);
        private.capture_tabs(&mut p, false);
        assert!(p.session.is_empty());
    }
}
