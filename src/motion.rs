//! Animation state belongs to the window. Retarget an interrupted transition
//! from the current frame, never from the previous destination.
use crate::{
    ui::{self, Act, R},
    App,
};
use std::time::Instant;

pub fn ease(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}
pub fn mix(a: u32, b: u32, k: f32) -> u32 {
    let k = (256. * k.clamp(0., 1.)) as u32;
    let f = |m| (((a & m) * (256 - k) + (b & m) * k) >> 8) & m;
    f(0xff00ff) | f(0x00ff00)
}
fn lerp(a: R, b: R, k: f32) -> R {
    std::array::from_fn(|i| (a[i] as f32 + (b[i] - a[i]) as f32 * k).round() as i32)
}
#[derive(Default)]
pub struct Motion {
    home: Option<(usize, bool, usize)>,
    page: Option<usize>,
    page_at: f32,
    prev_page: Option<usize>,
    switch: Option<(usize, f32, f32)>,
    progress: Vec<(u64, f32, f32, f32)>,
    start_at: f32,
    reordered: Option<(i32, i32, f32, bool)>,
    search: (f32, bool, f32),
    enabled: bool,
    width: i32,
    origin: Option<Instant>,
    pub now: f32,
    targets: Vec<(usize, R)>,
    previous: Vec<(usize, R)>,
    started: f32,
    current: Option<(usize, R)>,
    from: Option<R>,
    switched: f32,
    focus: (f32, bool, f32),
    hovered: Option<Act>,
    hover_start: f32,
    cooling: Vec<(Act, f32, f32)>,
    hover_time: f32,
    pressed: Option<(Act, f32)>,
    pub copied: Option<f32>,
    loading: bool,
    loaded: Option<f32>,
}
impl Motion {
    pub fn clock(&mut self) {
        let now = Instant::now();
        self.now = now
            .duration_since(*self.origin.get_or_insert(now))
            .as_secs_f32();
    }
    pub fn phase(&self, start: f32, span: f32) -> f32 {
        if self.enabled {
            ((self.now - start) / span).clamp(0., 1.)
        } else {
            1.
        }
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    pub(super) fn clear_hover(&mut self) {
        self.hovered = None;
        self.cooling.clear();
        self.hover_start = 0.;
    }
    pub fn hover(&mut self, act: Option<Act>) {
        if self.hovered == act {
            return;
        }
        // Start both directions at what is actually on screen. A quick sweep
        // across three targets must not flash the middle one at full strength.
        let start = act.map_or(0., |a| self.heat(a));
        let leaving = self.hovered.map(|a| (a, self.heat(a)));
        let now = self.now;
        self.cooling
            .retain(|&(a, _, at)| Some(a) != act && now - at < 0.145);
        if let Some((a, k)) = leaving.filter(|&(_, k)| self.enabled && k > 0.) {
            self.cooling.push((a, k, now));
        }
        self.hovered = act;
        self.hover_start = start;
        self.hover_time = now;
    }
    pub fn is_hovered(&self, act: Act) -> bool {
        self.hovered == Some(act)
    }
    pub fn heat(&self, act: Act) -> f32 {
        if self.hovered == Some(act) {
            self.hover_start + (1. - self.hover_start) * ease(self.phase(self.hover_time, 0.145))
        } else {
            self.cooling
                .iter()
                .find(|&&(a, _, _)| a == act)
                .map_or(0., |&(_, k, at)| k * (1. - ease(self.phase(at, 0.145))))
        }
    }
    pub fn press(&mut self, act: Act) {
        self.pressed = Some((act, self.now));
    }
    pub fn pulse(&self, act: Act) -> f32 {
        self.pressed.filter(|p| p.0 == act).map_or(0., |(_, at)| {
            let k = self.phase(at, 0.24);
            (k * std::f32::consts::PI).sin().max(0.)
        })
    }
    pub fn focused(&self) -> f32 {
        let (old, on, at) = self.focus;
        old + ((on as u8 as f32) - old) * ease(self.phase(at, 0.21))
    }
    pub fn loading(&self) -> Option<(f32, f32)> {
        if self.loading {
            Some((
                if self.enabled {
                    (self.now / 1.25).fract()
                } else {
                    0.45
                },
                1.,
            ))
        } else {
            self.loaded
                .map(|at| (1., 1. - self.phase(at, 0.25)))
                .filter(|&(_, v)| v > 0.)
        }
    }
    pub fn selection(&self, target: R) -> R {
        let k = ease(self.phase(self.switched, 0.22));
        lerp(self.from.unwrap_or(target), target, k)
    }
    pub fn new_button(&self, dest: i32) -> i32 {
        let k = ease(self.phase(self.started, 0.21));
        let old = self
            .previous
            .iter()
            .map(|(_, b)| b[0] + b[2] + 5)
            .max()
            .unwrap_or(dest);
        if dest >= old {
            dest
        } else {
            (old as f32 + (dest - old) as f32 * k).round() as i32
        }
    }
    pub fn tab(&self, id: usize, target: R) -> R {
        let k = ease(self.phase(self.started, 0.2));
        if k >= 1. || self.previous.is_empty() {
            return target;
        }
        let [x, y, w, h] = target;
        let old = self
            .previous
            .iter()
            .find(|(i, _)| *i == id)
            .map(|v| v.1)
            .unwrap_or([x + 8, y + 9, (w - 16).max(1), h - 9]);
        lerp(old, target, k)
    }
    pub fn selected_phase(&self) -> f32 {
        ease(self.phase(self.switched, 0.23))
    }
    pub fn position(&self, i: i32, slot: impl Fn(i32) -> [i32; 2]) -> [i32; 2] {
        let dest = slot(i);
        let Some((from, to, at, dropped)) = self.reordered else {
            return dest;
        };
        let k = ease(self.phase(at, 0.25));
        if k >= 1. {
            return dest;
        }
        let prev = if i == to {
            if dropped {
                return dest;
            }
            from
        } else if from <= i && i < to {
            i + 1
        } else if to < i && i <= from {
            i - 1
        } else {
            return dest;
        };
        let origin = slot(prev);
        std::array::from_fn(|j| {
            (origin[j] as f32 + (dest[j] - origin[j]) as f32 * k).round() as i32
        })
    }
    pub fn reveal(&self, index: usize) -> f32 {
        ease(self.phase(self.start_at + 0.023 * index.min(10) as f32, 0.34))
    }
    pub fn search_focus(&self) -> f32 {
        let (old, on, at) = self.search;
        old + (on as u8 as f32 - old) * ease(self.phase(at, 0.22))
    }
    pub fn row_offset(&self, index: usize) -> i32 {
        let k = ease(self.phase(self.page_at + index.min(6) as f32 * 0.022, 0.26));
        ((1. - k) * 14.).round() as i32
    }
    pub fn nav_y(&self, end: i32, position: impl Fn(usize) -> Option<i32>) -> i32 {
        let start = self.prev_page.and_then(position).unwrap_or(end);
        (start as f32 + (end - start) as f32 * ease(self.phase(self.page_at, 0.29))).round() as i32
    }
    pub fn toggle(&self, i: usize, on: bool) -> f32 {
        let end = on as u8 as f32;
        if let Some((_, start, at)) = self.switch.filter(|v| v.0 == i) {
            start + (end - start) * ease(self.phase(at, 0.225))
        } else {
            end
        }
    }
    pub fn switch_from(&mut self, i: usize, on: bool) {
        self.clock();
        self.switch = Some((i, self.toggle(i, on), self.now));
    }
    pub fn fraction(&self, id: u64, default: f32) -> f32 {
        self.progress
            .iter()
            .find(|p| p.0 == id)
            .map_or(default, |&(_, a, b, t)| {
                a + (b - a) * ease(self.phase(t, 0.44))
            })
    }
    pub fn running(&self) -> bool {
        self.enabled
            && ((self.home.is_some()
                && (self.now - self.start_at < 0.6 || self.now - self.search.2 < 0.24))
                || self
                    .reordered
                    .is_some_and(|(_, _, at, _)| self.now - at < 0.26)
                || (self.page.is_some()
                    && (self.now - self.page_at < 0.42
                        || self.now - self.search.2 < 0.24
                        || self.switch.is_some_and(|v| self.now - v.2 < 0.24)
                        || self.progress.iter().any(|v| self.now - v.3 < 0.46)))
                || self.loading
                || self.now - self.started < 0.21
                || self.now - self.switched < 0.24
                || self.now - self.hover_time < 0.16
                || self.now - self.focus.2 < 0.22
                || self.pressed.is_some_and(|(_, at)| self.now - at < 0.25)
                || self.loaded.is_some_and(|at| self.now - at < 0.26))
    }
    fn update(
        &mut self,
        targets: Vec<(usize, R)>,
        active: usize,
        focus: bool,
        loading: bool,
        enabled: bool,
    ) {
        self.clock();
        if self.enabled != enabled {
            self.cooling.clear();
            self.hover_start = 1.;
            self.enabled = enabled;
        }
        if self.focus.1 != focus {
            self.focus = (self.focused(), focus, self.now);
        }
        if self.loading != loading {
            self.loaded = (!loading).then_some(self.now);
            self.loading = loading;
        }
        if targets != self.targets {
            self.previous = self
                .targets
                .iter()
                .map(|&(id, r)| (id, self.tab(id, r)))
                .collect();
            self.targets = targets;
            self.started = self.now;
        }
        let next = self.targets.iter().find(|(id, _)| *id == active).copied();
        if next != self.current {
            self.from = self.current.map(|(_, r)| self.selection(r));
            self.current = next;
            self.switched = self.now;
        }
    }
}
impl App {
    pub fn move_pin(&mut self, i: usize, j: usize, dropped: bool) {
        if i != j && i < self.prefs.pins.len() && j < self.prefs.pins.len() {
            self.prefs.reorder_pin(i, j);
            self.motion.clock();
            self.motion.reordered = Some((i as i32, j as i32, self.motion.now, dropped));
        }
    }
    pub fn sync_motion(&mut self, w: i32, h: i32, enabled: bool) {
        if self.motion.width != w {
            self.motion.width = w;
            self.motion.previous.clear();
            self.motion.targets.clear();
            self.motion.current = None;
            self.motion.from = None;
        }
        let layout = ui::chrome::tabs(self, w, h)
            .into_iter()
            .map(|(i, r)| (self.tabs[i].id, r))
            .collect();
        self.motion.update(
            layout,
            self.tab().id,
            self.address_focus,
            self.tab().busy && self.page.is_none() && !self.full,
            enabled,
        );
        let home = self
            .home()
            .then_some((self.tab().id, self.customize, self.prefs.pins.len()));
        let m = &mut self.motion;
        if m.page != self.page {
            m.prev_page = m.page;
            m.page = self.page;
            m.page_at = m.now;
            m.switch = None;
            m.clear_hover();
        }
        if self.page == Some(crate::DOWNLOADS) {
            m.progress = self
                .downloads
                .iter()
                .filter(|e| e.active() && e.total > 0)
                .map(|e| {
                    let goal = (e.received as f32 / e.total as f32).clamp(0., 1.);
                    if let Some(&v) = m.progress.iter().find(|v| v.0 == e.id && v.2 == goal) {
                        v
                    } else {
                        (e.id, m.fraction(e.id, 0.), goal, m.now)
                    }
                })
                .collect();
        } else {
            m.progress.clear();
        }
        if m.home != home {
            m.reordered = None;
            m.home = home;
            m.start_at = m.now;
            m.clear_hover();
        }
        if m.search.1 != self.finder_focus {
            m.search = (m.search_focus(), self.finder_focus, m.now);
        }
    }
}
