use super::*;
pub const BAR: i32 = 36;
pub const GAP: i32 = 10;
impl App {
    // Match immutable tab IDs. Reordering or pinning must never pair different pages.
    pub fn pair(&self) -> Option<[usize; 2]> {
        let ids = self.compatible_split()?;
        if self.full
            || (self.page.is_some() && !self.service_overlay())
            || !ids.contains(&self.tab().id)
        {
            return None;
        }
        ids.iter()
            .all(|id| {
                self.tabs
                    .iter()
                    .any(|t| t.id == *id && t.live && !t.crashed)
            })
            .then_some(ids)
    }
    pub fn pane(&self, id: usize) -> Option<usize> {
        if let Some(ids) = self.pair() {
            ids.iter().position(|v| *v == id)
        } else {
            (id == self.tab().id).then_some(0)
        }
    }
    fn utility_supported(&self, width: i32) -> bool {
        !self.full && self.prefs.v[VERTICAL] == 0 && width >= 660
    }
    pub fn has_utility_tools(&self, width: i32) -> bool {
        self.utility_supported(width) && self.prefs.v[UTILITY_RAIL] != 0
    }
    pub fn utility_rail(&self, width: i32) -> i32 {
        if self.utility_supported(width) && self.prefs.v[UTILITY_RAIL] == 1 { 52 } else { 0 }
    }
    pub fn utility_hover_eligible(&self, width: i32, height: i32) -> bool {
        self.utility_supported(width) && self.prefs.v[UTILITY_RAIL] == 2
            && !self.service_overlay() && height > self.top() + 46
    }
    pub fn utility_overlay(&self, width: i32, height: i32) -> Option<ui::R> {
        (self.utility_revealed && self.utility_hover_eligible(width, height))
            .then_some([0, self.top(), 52, height - self.top()])
    }
    pub fn dismiss_utility_peek(&mut self) {
        if self.utility_revealed { self.utility_edge_armed = false; }
        self.utility_revealed = false;
        self.utility_hover_since = None;
    }
    pub fn set_utility_mode(&mut self, mode: usize) {
        if mode < UTILITY_RAIL_MODES.len() {
            self.dismiss_utility_peek();
            self.prefs.v[UTILITY_RAIL] = mode;
            self.utility_edge_armed = true;
        }
    }
    pub fn update_utility_hover(
        &mut self, width: i32, height: i32, pointer: Option<(i32, i32)>, dragging: bool, now: Instant,
    ) -> bool {
        let was = self.utility_revealed;
        let Some((x, y)) = pointer.filter(|_| self.utility_hover_eligible(width, height)) else {
            self.dismiss_utility_peek();
            return was;
        };
        let in_height = (self.top()..height).contains(&y);
        let edge = in_height && (0..10).contains(&x);
        if self.utility_revealed {
            if !in_height || !(0..52).contains(&x) {
                self.utility_revealed = false;
                self.utility_hover_since = None;
                self.utility_edge_armed = true;
            }
        } else if !edge {
            self.utility_hover_since = None;
            self.utility_edge_armed = true;
        } else if dragging {
            self.utility_hover_since = None;
        } else if self.utility_edge_armed
            && now.saturating_duration_since(*self.utility_hover_since.get_or_insert(now))
                >= Duration::from_millis(120)
        {
            self.utility_revealed = true;
        }
        was != self.utility_revealed
    }
    pub fn rail(&self, w: i32) -> i32 {
        self.vertical_rail(w).max(self.utility_rail(w))
    }
    pub fn vertical_rail(&self, w: i32) -> i32 {
        if self.full || self.prefs.v[VERTICAL] == 0 {
            0
        } else if self.rail_collapsed || w < 900 || (self.pair().is_some() && w < 1060) {
            54
        } else {
            218
        }
    }
    pub fn fit_tabs(&mut self, w: i32, _h: i32) {
        let visible = self.visible_tabs().collect::<Vec<_>>();
        let Some(at) = visible.iter().position(|i| *i == self.at) else { return };
        let spacing = ui::chrome::space(self, w);
        self.first = self.first.min(at);
        if at >= self.first + ui::chrome::capacity_from(self, &visible, self.first, spacing) {
            self.first = (at + 1).saturating_sub((spacing / 104) as usize);
        }
        let end = self.first + ui::chrome::capacity_from(self, &visible, self.first, spacing);
        while self.first > 0 {
            self.first -= 1;
            if self.first + ui::chrome::capacity_from(self, &visible, self.first, spacing) < end {
                self.first += 1;
                break;
            }
        }
    }
    pub fn capacity(&self, w: i32, h: i32) -> usize {
        if self.vertical_rail(w) != 0 {
            ((h - self.top() - 194) / 38).max(1) as usize
        } else {
            ui::chrome::capacity(self, w)
        }
    }
    pub fn rail_offset(&self, w: i32, h: i32) -> usize {
        let cap = self.capacity(w, h);
        let at = self.visible_tabs().position(|i| i == self.at).unwrap_or(0);
        let first = self.rail_start.min(self.visible_tabs().count().saturating_sub(cap));
        if self.rail_anchor == self.tab().id { first }
        else { first.clamp((at + 1).saturating_sub(cap), at) }
    }
    pub fn divider(&self, w: i32) -> i32 {
        let left = self.rail(w);
        let width = w - left;
        let min = 236.min(width / 2);
        left + (width * self.ratio / 100).clamp(min, width - min)
    }
    pub fn set_divider(&mut self, x: i32, w: i32) {
        let left = self.rail(w);
        self.ratio = ((x - left) * 100 / (w - left).max(1)).clamp(20, 80)
    }
}

#[cfg(test)]
mod utility_rail_tests {
    use super::*;
    use crate::ui::{self, Act};

    #[test]
    fn utility_modes_persist_without_repurposing_legacy_off_and_fixed_flags() {
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        for mode in [0, 1, 2] {
            a.set_utility_mode(mode);
            let restored = Prefs::decode(&a.prefs.encode());
            assert_eq!(restored.v[UTILITY_RAIL], mode);
            assert_eq!(a.rail(1176), if mode == 1 { 52 } else { 0 });
            assert_eq!(a.has_utility_tools(1176), mode != 0);
            assert_eq!(a.utility_hover_eligible(1176, 700), mode == 2);
        }
        a.full = true;
        assert!(!a.utility_hover_eligible(1176, 700));
        a.full = false;
        a.prefs.v[VERTICAL] = 1;
        assert!(!a.utility_hover_eligible(1176, 700));
        assert_eq!(a.prefs.v[UTILITY_RAIL], 2);
    }

    #[test]
    fn edge_dwell_reveal_never_reserves_viewport_or_reopens_after_dismissal_without_exit() {
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        a.set_utility_mode(2);
        let (w, h) = (660, 510);
        let p = (7, a.top() + 50);
        let t = Instant::now();
        let divider = a.divider(w);
        let update = |a: &mut App, cursor, drag, ms| {
            a.update_utility_hover(w, h, cursor, drag, t + Duration::from_millis(ms))
        };
        assert!(a.utility_overlay(w, h).is_none());
        assert!(!update(&mut a, Some(p), true, 0));
        assert!(!update(&mut a, Some(p), true, 400));
        assert!(!update(&mut a, Some(p), false, 401));
        assert!(!update(&mut a, Some(p), false, 500));
        assert!(update(&mut a, Some(p), false, 521));
        assert_eq!(a.utility_overlay(w, h).unwrap()[2], 52);
        assert_eq!((a.rail(w), a.divider(w)), (0, divider));
        assert!(!update(&mut a, Some((51, p.1)), false, 530));
        assert!(update(&mut a, Some((52, p.1)), false, 535));
        assert!(!update(&mut a, Some(p), false, 540));
        assert!(update(&mut a, Some(p), false, 661));
        a.dismiss_utility_peek();
        assert!(!update(&mut a, Some(p), false, 900));
        assert!(!update(&mut a, Some((17, p.1)), false, 910));
        assert!(!update(&mut a, Some(p), false, 921));
        assert!(update(&mut a, Some(p), false, 1041));
        assert!(update(&mut a, None, false, 1050));
    }

    #[test]
    fn hover_overlay_owns_visible_hits_without_clicking_content_or_hiding_downloads() {
        use crate::ui::Act;
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        a.set_utility_mode(2);
        a.prefs.v[10] = 1;
        a.utility_revealed = true;
        let (w, h) = (660, 510);
        let mut s = ui::render(&a, w, h);
        let [x, y, rw, rh] = s.utility_window.unwrap();
        let mut hits: Vec<_> = s.hits[s.utility_hits.clone()].to_vec();
        hits.sort_by_key(|v| v.0[1]);
        for &(r, act) in &hits {
            assert!(r[0] >= x && r[0] + r[2] <= x + rw);
            assert!(r[1] >= y && r[1] + r[3] <= y + rh);
            let selected = s.hit(r[0] + r[2] / 2, r[1] + r[3] / 2);
            assert_eq!(s.hits[selected as usize].1, act);
        }
        assert!(hits.windows(2).all(|p| p[0].0[1] + p[0].0[3] <= p[1].0[1]));
        assert!(hits.iter().any(|(_, op)| *op == Act::UtilityRailMode(1)));
        let empty = [x + 1, y + 1, 5, 5];
        s.hits.insert(s.utility_hits.start, (empty, Act::Exit)); // unrelated content behind the rail
        s.utility_hits.start += 1;
        s.utility_hits.end += 1;
        assert_eq!(s.hit(x + 2, y + 2), -1);
        let files = s.hits.iter().filter(|(_, op)| *op == Act::Do(6)).count();
        assert_eq!(files, 1);

        a.private = true;
        let s = ui::render(&a, w, h);
        assert!(s.hits[s.utility_hits.clone()].iter().all(|(_, op)|
            !matches!(op, Act::Panel(BOOK | HIST | READING | SETS))));
        assert!(s.hits[s.utility_hits.clone()].iter().any(|(_, op)| *op == Act::Panel(GENERAL)));
    }

    #[test]
    fn sidebar_and_horizontal_tabs_have_distinct_geometry_in_supported_widths() {
        let mut app = App::new(Prefs::default(), false, PathBuf::new());
        app.tabs[0].link = Link::new("Docs", "https://fixture.example/");
        app.tabs[0].live = true;
        app.add(Link::new("Second", "https://other.example/"), false);
        app.tabs[1].live = true;
        for w in [660, 1176, 1600] {
            for compact in [0, 1] {
                app.prefs.v[7] = compact;
                assert_eq!(app.rail(w), 52);
                assert_eq!(app.vertical_rail(w), 0);
                let scene = ui::render(&app, w, 600);
                let r = |op| scene.hits.iter().find(|(_, k)| *k == op).unwrap().0;
                for op in [Act::LibraryMenu, Act::Panel(BOOK), Act::Panel(HIST), Act::Panel(SETS)] {
                    let [x, y, bw, bh] = r(op);
                    assert!(x + bw <= app.rail(w) && y >= app.top());
                    assert_eq!(scene.hits[scene.hit(x + bw/2, y + bh/2) as usize].1, op);
                }
                let [x, y, bw, bh] = r(Act::Do(6));
                assert!(x >= app.rail(w) && y + bh <= app.top());
                assert_eq!(scene.hits[scene.hit(x + bw / 2, y + bh / 2) as usize].1, Act::Do(6));
                assert!(r(Act::Tab(0))[1] < app.top());
                assert!(scene.input.unwrap().0[2] > 200);
                assert_eq!(scene.paint_height, 600);
                app.split = Some([app.tabs[0].id, app.tabs[1].id]);
                assert!(app.divider(w) > app.rail(w));
                app.split = None;
            }
        }
        app.full = true;
        assert_eq!(app.rail(1176), 0);
        assert!(ui::render(&app, 1176, 700).hits.is_empty());
        app.full = false;
        app.prefs.v[VERTICAL] = 1;
        assert_eq!(app.utility_rail(1176), 0);
        assert!(app.vertical_rail(1176) > 0);
        app.prefs.v[VERTICAL] = 0;
        app.prefs.v[UTILITY_RAIL] = 0;
        let off = ui::render(&app, 1176, 700);
        assert_eq!(app.rail(1176), 0);
        assert!(off.hits.iter().any(|(r, op)| *op == Act::LibraryMenu && r[1] < app.top()));
    }
}
