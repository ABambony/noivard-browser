use super::*;
pub const BAR: i32 = 36;
pub const GAP: i32 = 10;
impl App {
    // Match immutable tab IDs. Reordering or pinning must never pair different pages.
    pub fn pair(&self) -> Option<[usize; 2]> {
        let ids = self.split?;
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
    pub fn rail(&self, w: i32) -> i32 {
        if self.full || self.prefs.v[VERTICAL] == 0 {
            0
        } else if self.rail_collapsed || w < 900 || (self.pair().is_some() && w < 1060) {
            54
        } else {
            218
        }
    }
    pub fn fit_tabs(&mut self, w: i32, h: i32) {
        self.first = self.first.min(self.at);
        // When moving right keep as many earlier tabs on screen as will fit.
        if self.at >= self.first + self.capacity(w, h) {
            self.first = self.at.saturating_add(1).saturating_sub(
                ((w - if self.private { 378 } else { 286 }).max(104) / 104) as usize,
            );
        }
        let end = self.first + self.capacity(w, h);
        while self.first > 0 {
            self.first -= 1;
            if self.first + self.capacity(w, h) < end {
                self.first += 1;
                break;
            }
        }
    }
    pub fn capacity(&self, w: i32, h: i32) -> usize {
        if self.rail(w) != 0 {
            ((h - self.top() - 194) / 38).max(1) as usize
        } else {
            ui::chrome::capacity(self, w)
        }
    }
    pub fn rail_offset(&self, w: i32, h: i32) -> usize {
        let cap = self.capacity(w, h);
        let first = self.rail_start.min(self.tabs.len().saturating_sub(cap));
        if self.rail_anchor == self.tab().id {
            first
        } else {
            first.clamp((self.at + 1).saturating_sub(cap), self.at)
        }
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
