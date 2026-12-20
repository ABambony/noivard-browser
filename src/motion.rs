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
    last: Option<Act>,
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
    pub fn hover(&mut self, act: Option<Act>) {
        if self.hovered != act {
            self.last = self.hovered;
            self.hovered = act;
            self.hover_time = self.now;
        }
    }
    pub fn heat(&self, act: Act) -> f32 {
        let k = ease(self.phase(self.hover_time, 0.145));
        if self.hovered == Some(act) {
            k
        } else if self.last == Some(act) {
            1. - k
        } else {
            0.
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
    pub fn running(&self) -> bool {
        self.enabled
            && (self.loading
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
        self.enabled = enabled;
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
    }
}
