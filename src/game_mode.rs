//! Window-local eligibility for WebView2's reversible low memory target.
//! No settings, page content, processes, games or network requests are observed
//! or written by this policy. The native layer still checks controller support,
//! visibility and audio before applying the hint.
use crate::{downloads, web, App, Tab};
use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

const BACKGROUND_GRACE: Duration = Duration::from_secs(20);
#[derive(Default)]
pub(crate) struct Plan {
    active: bool,
    low: HashSet<usize>,
    protected: HashSet<usize>,
}
impl Plan {
    pub(crate) fn active(&self) -> bool {
        self.active
    }
    pub(crate) fn low(&self, tab_id: usize) -> bool {
        self.low.contains(&tab_id)
    }
    pub(crate) fn protected(&self, tab_id: usize) -> bool {
        // Ineligible only due to the grace interval is not an active
        // protection event that would wake a previously suspended view.
        self.protected.contains(&tab_id)
    }
}

impl Tab {
    pub(crate) fn game_load_finished(&mut self) {
        self.game_load_at = Instant::now();
    }
}

impl App {
    // This is an app/window eligibility check, not a native API or memory
    // availability report. A missing engine interface must never cause unload.
    pub(crate) fn game_mode_available(&self) -> bool {
        !self.private && !self.recovery_copy
    }
    pub(crate) fn game_mode_active(&self) -> bool {
        self.game_mode_enabled && self.game_mode_available()
    }
    pub(crate) fn toggle_game_mode(&mut self) -> bool {
        if self.game_mode_available() {
            self.game_mode_enabled = !self.game_mode_enabled;
            self.game_memory_status = (0, 0, 0);
        }
        self.game_mode_active()
    }
    pub(crate) fn game_memory_plan(&self) -> Plan {
        self.game_memory_plan_at(Instant::now())
    }
    fn game_memory_plan_at(&self, now: Instant) -> Plan {
        if !self.game_mode_active() {
            return Plan::default();
        }
        let active_id = self.tab().id;
        let transfers: HashSet<_> = self
            .downloads
            .iter()
            .filter(|entry| entry.active() || entry.state == downloads::State::Paused)
            .map(|entry| entry.tab)
            .collect();
        let mut plan = Plan {
            active: true,
            ..Plan::default()
        };
        for t in &self.tabs {
            if t.id == active_id
                // Retain both split panes even while a browser-owned
                // settings/library tab temporarily covers that layout.
                || self.split.is_some_and(|pair| pair.contains(&t.id))
                || !t.live
                || t.crashed
                || t.pinned
                || t.busy
                // Mute is not quiet: background music and call audio
                // still count even when currently inaudible.
                || t.playing
                || transfers.contains(&t.id)
                || !web(&t.link.url)
            {
                plan.protected.insert(t.id);
            } else if now
                .checked_duration_since(t.last.max(t.game_load_at))
                .is_some_and(|elapsed| elapsed >= BACKGROUND_GRACE)
            {
                plan.low.insert(t.id);
            }
        }
        plan
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{service::service_link, Link, Prefs, BOOK};
    use std::path::PathBuf;

    fn app(private: bool) -> App {
        App::new(Prefs::default(), private, PathBuf::new())
    }
    fn add(a: &mut App, name: &str, origin: Instant) -> (usize, usize) {
        a.add(Link::new(name, &format!("https://game.test/{name}")), false);
        let idx = a.tabs.len() - 1;
        let t = &mut a.tabs[idx];
        t.live = true;
        t.last = origin;
        t.game_load_at = origin;
        (idx, t.id)
    }
    #[test]
    fn runtime_scope_is_enabled_explicitly_and_never_serialized() {
        let mut a = app(false);
        let baseline = a.prefs.encode();
        let origin = Instant::now();
        let (_, bg) = add(&mut a, "idle", origin);
        let now = origin + BACKGROUND_GRACE;
        assert!(a.game_mode_available());
        assert!(!a.game_memory_plan_at(now).active());
        assert!(!a.game_memory_plan_at(now).low(bg));
        assert!(a.toggle_game_mode());
        let p = a.game_memory_plan_at(now);
        assert!(p.active() && p.low(bg));
        assert_eq!(a.prefs.encode(), baseline);
        assert!(!App::new(Prefs::decode(&baseline), false, PathBuf::new()).game_mode_active());
        assert!(!app(true).toggle_game_mode());
        let mut recovery = app(false);
        recovery.recovery_copy = true;
        assert!(!recovery.game_mode_available());
        assert!(!recovery.toggle_game_mode());
        assert!(!recovery.game_memory_plan_at(now).active());
        a.game_memory_status = (1, 2, 3);
        assert!(!a.toggle_game_mode());
        assert_eq!(a.game_memory_status, (0, 0, 0));
        assert!(!a.game_memory_plan_at(now).low(bg));
        assert_eq!(a.prefs.encode(), baseline);
    }
    #[test]
    fn audio_hidden_split_downloads_and_busy_pages_never_get_low() {
        use downloads::State::*;
        let origin = Instant::now();
        let mut a = app(false);
        let (pinned, pinned_id) = add(&mut a, "pinned", origin);
        a.tabs[pinned].pinned = true;
        let (playing, playing_id) = add(&mut a, "muted_music", origin);
        a.tabs[playing].playing = true;
        a.tabs[playing].muted = true;
        a.prefs.v[13] = 0; // Game mode protects playback even if system unload normally wouldn't.
        let (busy, busy_id) = add(&mut a, "loading", origin);
        a.tabs[busy].busy = true;
        let (crashed, crashed_id) = add(&mut a, "crashed", origin);
        a.tabs[crashed].crashed = true; // even inconsistent native view state is protected
        let (cold, cold_id) = add(&mut a, "not_live", origin);
        a.tabs[cold].live = false;
        let (_, left) = add(&mut a, "split_left", origin);
        let (_, right) = add(&mut a, "split_right", origin);
        a.split = Some([left, right]);
        let (_, running) = add(&mut a, "running", origin);
        let (_, paused) = add(&mut a, "paused", origin);
        let (_, resume) = add(&mut a, "resumable", origin);
        let (_, done) = add(&mut a, "completed", origin);
        for (id, state, resumable) in [
            (running, Running, false),
            (paused, Paused, false),
            (resume, Error(1), true),
            (done, Done, false),
        ] {
            let mut d = downloads::Entry::new(id, "test.bin".into());
            d.update(state, resumable, 1, 2);
            a.downloads.push(d);
        }
        let (internal, internal_id) = add(&mut a, "internal", origin);
        a.tabs[internal].link = service_link(BOOK).unwrap();
        let (visible, visible_id) = add(&mut a, "visible", origin);
        a.at = visible;
        let (blank, blank_id) = add(&mut a, "blank", origin);
        a.tabs[blank].link.url.clear();
        assert!(a.toggle_game_mode());
        let p = a.game_memory_plan_at(origin + BACKGROUND_GRACE);
        assert!(p.low(done));
        for id in [
            pinned_id,
            playing_id,
            busy_id,
            crashed_id,
            cold_id,
            left,
            right,
            running,
            paused,
            resume,
            internal_id,
            visible_id,
            blank_id,
        ] {
            assert!(!p.low(id), "unsafe tab {id} was eligible");
            assert!(p.protected(id), "missing explicit protection for tab {id}");
        }
    }
    #[test]
    fn grace_is_since_recent_loading_or_focus_and_updates_on_growth_and_toggle() {
        let origin = Instant::now();
        let mut a = app(false);
        let (idx, id) = add(&mut a, "working", origin);
        a.toggle_game_mode();
        assert!(!a
            .game_memory_plan_at(origin + BACKGROUND_GRACE - Duration::from_millis(1))
            .low(id));
        let early = origin + BACKGROUND_GRACE;
        assert!(a.game_memory_plan_at(early).low(id));
        a.tabs[idx].game_load_at = early;
        assert!(!a.game_memory_plan_at(early).low(id));
        let settled = early + BACKGROUND_GRACE;
        assert!(a.game_memory_plan_at(settled).low(id));
        a.tabs[idx].last = settled;
        assert!(!a.game_memory_plan_at(settled).low(id));
        a.tabs[idx].last = early;
        let old: Vec<_> = (0..1024)
            .map(|i| add(&mut a, &format!("old{i}"), early).1)
            .collect();
        let (_, fresh) = add(&mut a, "fresh", settled);
        let p = a.game_memory_plan_at(settled);
        assert!(!p.low(fresh));
        assert!(!p.protected(fresh));
        assert!(p.low(id) && old.iter().all(|id| p.low(*id)));
        a.tabs.remove(idx);
        assert!(!a.game_memory_plan_at(settled).low(id));
        a.toggle_game_mode();
        assert!(!a.game_memory_plan_at(settled).active());
        a.toggle_game_mode();
        assert!(a.game_memory_plan_at(settled).low(old[0]));
    }
}
