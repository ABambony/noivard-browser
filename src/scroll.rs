use super::*;

#[derive(Clone, Copy, Debug)]
pub struct Scrollbar {
    pub track: R,
    pub top: i32,
    pub thumb: i32,
    pub max: usize,
}
impl Scrollbar {
    pub fn offset(self, y: i32, grab: i32) -> usize {
        let travel = (self.track[3] - self.thumb).max(1) as usize;
        let pos = (y - grab - self.track[1]).clamp(0, travel as i32) as usize;
        (pos * self.max + travel / 2) / travel
    }
    pub fn page(self) -> i32 {
        (self.track[3] - 32).max(1)
    }
}

pub(super) struct View {
    pub start: usize,
    pub count: usize,
    pub y: i32,
    first_hit: usize,
    bounds: R,
}

impl Scene {
    // Keep the fixed header outside the clip. Only build rows touching the viewport.
    pub(super) fn begin_list(&mut self, a: &App, bounds: R, len: usize, step: usize) -> View {
        let [x, y, w, height] = bounds;
        let h = height.max(1) as usize;
        let total = len.saturating_mul(step);
        self.maxscroll = total.saturating_sub(h);
        let offset = a.scroll.min(self.maxscroll);
        if self.maxscroll > 0 && h > 1 {
            let thumb = (h * h / total).max(32).min(h - 1);
            let pos = (offset * (h - thumb) + self.maxscroll / 2) / self.maxscroll;
            let track = [x + w + 4, y, 18, h as i32];
            self.bar = Some(Scrollbar {
                track,
                top: y + pos as i32,
                thumb: thumb as i32,
                max: self.maxscroll,
            });
        }
        self.list.push(Item::Clip(bounds));
        View {
            start: offset / step,
            count: (h + offset % step).div_ceil(step),
            y: y - (offset % step) as i32,
            first_hit: self.hits.len(),
            bounds,
        }
    }

    pub(super) fn end_list(&mut self, a: &App, view: View) {
        self.list.push(Item::EndClip);
        let [_, top, _, h] = view.bounds;
        // Clip pointer targets, too, so a hidden row cannot intercept a click.
        for (r, _) in &mut self.hits[view.first_hit..] {
            let bottom = (r[1] + r[3]).min(top + h);
            r[1] = r[1].max(top);
            r[3] = (bottom - r[1]).max(0);
        }
        self.hits.retain(|(r, _)| r[3] > 0);
        if let Some(bar) = self.bar {
            let x = bar.track[0];
            let light = a.prefs.v[5] == 1;
            self.rect(
                [x + 6, top, 6, h],
                3,
                if light { 0xe2e6ed } else { 0x26272c },
            );
            self.rect(
                [x + 5, bar.top, 8, bar.thumb],
                4,
                if light { 0x929dab } else { 0x777b89 },
            );
        }
    }
}
