//! Window-local finder. A playing document stays identifiable while explicitly
//! muted, so clicking the same button can restore its sound without activating it.
use super::*;
const ROW: usize = 54;

impl App {
    pub(crate) fn finder_toggle(&mut self) {
        if self.page == Some(TABS) {
            self.audible_only = !self.audible_only;
            self.finder_pick = None;
            self.scroll = 0;
        }
    }
    pub(crate) fn finder_mute(&mut self, id: usize) -> bool {
        if self.page != Some(TABS) {
            return false;
        }
        let Some(i) = self
            .matching_tabs()
            .find_map(|(i, t)| (t.id == id && t.live && (t.playing || t.muted)).then_some(i))
        else {
            return false;
        };
        self.tabs[i].muted = !self.tabs[i].muted;
        true
    }
    pub(crate) fn finder_open(&self, id: usize) -> Option<usize> {
        (self.page == Some(TABS))
            .then(|| {
                self.matching_tabs()
                    .find_map(|(i, t)| (t.id == id).then_some(i))
            })
            .flatten()
    }
    pub(crate) fn finder_context_action(&self, act: Act, middle: bool) -> Option<Act> {
        match act {
            // The icon owns its part of the row: middle-click does nothing,
            // rather than bubbling back to the row's close gesture.
            Act::FinderMute(_) if middle => None,
            Act::FinderOpen(id) | Act::FinderMute(id) => self.finder_open(id).map(Act::Tab),
            other => Some(other),
        }
    }
    pub(crate) fn refresh_playback(&mut self, id: usize, current: impl FnOnce() -> bool) -> bool {
        let Some(t) = self.tabs.iter_mut().find(|t| t.id == id && t.live) else {
            return false;
        };
        let playing = current();
        std::mem::replace(&mut t.playing, playing) != playing
    }
    pub(crate) fn finder_step(&mut self, down: bool, viewport: usize) {
        let ids: Vec<_> = self.matching_tabs().map(|(_, t)| t.id).collect();
        if ids.is_empty() || self.page != Some(TABS) {
            self.finder_pick = None;
            return;
        }
        let visible = self.scroll / ROW;
        let prev = self
            .finder_pick
            .and_then(|id| ids.iter().position(|x| *x == id));
        let row = match (prev, down) {
            (Some(i), true) => (i + 1).min(ids.len() - 1),
            (Some(i), false) => i.saturating_sub(1),
            (None, _) => visible.min(ids.len() - 1),
        };
        self.finder_pick = Some(ids[row]);
        let y = row * ROW;
        let bottom = y + ROW;
        self.scroll = self
            .scroll
            .clamp(bottom.saturating_sub(viewport).min(y), y)
            .min((ids.len() * ROW).saturating_sub(viewport));
    }
}

pub(super) fn render(s: &mut Scene, a: &App, [x, y, w, h]: R, p: &Ink) {
    let stacked = w < 380;
    let button_w = 126.min(w.max(1));
    let (button, list_y) = if stacked {
        hub::search(s, a, p, [x, y, w, 40]);
        ([x, y + 47, button_w, 34], y + 91)
    } else {
        hub::search(s, a, p, [x, y, w - button_w - 10, 40]);
        ([x + w - button_w, y + 2, button_w, 36], y + 53)
    };
    hub::button(
        s,
        a,
        p,
        button,
        Act::FinderFilter,
        icons::AUDIO,
        "Со звуком",
        a.audible_only,
    );
    let rows: Vec<_> = a.matching_tabs().collect();
    let list_h = (y + h - list_y - 10).max(1);
    let view = s.begin_list(a, [x, list_y, w, list_h], rows.len(), ROW);
    s.finder_height = Some(list_h as usize);
    if rows.is_empty() {
        let msg = if a.audible_only && a.filter.is_empty() {
            "Сейчас ни одна вкладка не воспроизводит звук"
        } else if a.audible_only {
            "Среди вкладок со звуком совпадений нет"
        } else {
            "Ничего не найдено"
        };
        s.text(
            [x + 6, list_y, (w - 12).max(1), 42],
            msg,
            14,
            400,
            p.sub,
            false,
        );
    }
    for (n, (_, t)) in rows.iter().enumerate().skip(view.start).take(view.count) {
        let top = view.y + ((n - view.start) * ROW) as i32;
        let row = [x, top, w, 47];
        let center = top + 23;
        // A partially scrolled row may already be entirely inside its bottom gap.
        let visible = top + 47 > list_y && top < list_y + list_h;
        let action = Act::FinderOpen(t.id);
        let picked = a.finder_pick == Some(t.id);
        if visible && (s.finder_target.is_none() || picked) {
            s.finder_target = Some(t.id);
        }
        hub::card(s, p, row, if picked { 1. } else { a.motion.heat(action) });
        s.hits.push((row, action));
        let origin = clean(&t.link.url);
        let audio_control = t.live && (t.playing || t.muted);
        let text_w = (w - if audio_control { 67 } else { 24 }).max(1);
        let prefix = if t.id == a.tab().id {
            "Текущая · "
        } else if t.pinned {
            "Закреплена · "
        } else {
            ""
        };
        s.text(
            [x + 12, top + 2, text_w, 23],
            &format!("{prefix}{}", t.link.label),
            14,
            500,
            p.fg,
            false,
        );
        let blocked_bg = t.id != a.tab().id && a.prefs.v[28] == 1;
        let status = if t.muted {
            "Без звука"
        } else if t.playing && blocked_bg {
            "Фоновый звук отключён"
        } else if t.playing {
            "Воспроизводится"
        } else {
            ""
        };
        let summary = if status.is_empty() {
            origin.to_owned()
        } else {
            format!("{status} · {origin}")
        };
        s.text(
            [x + 12, top + 23, text_w, 20],
            &summary,
            12,
            400,
            p.sub,
            false,
        );
        if audio_control {
            hub::icon(
                s,
                a,
                p,
                [x + w - 44, center - 17, 35, 34],
                Act::FinderMute(t.id),
                if t.muted { icons::MUTED } else { icons::AUDIO },
                if t.muted || blocked_bg {
                    p.sub
                } else {
                    p.accent
                },
            );
        }
    }
    s.end_list(a, view);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn opened(private: bool, overlay: bool) -> (App, [usize; 2]) {
        let mut a = App::new(Prefs::default(), private, PathBuf::new());
        a.prefs.v[service::OVERLAY_PREF] = usize::from(overlay);
        for s in ["one", "two"] {
            a.add(
                Link::new("Одинаковое название", &format!("https://audio.example/{s}")),
                false,
            );
            let t = a.tabs.last_mut().unwrap();
            t.live = true;
            t.playing = true;
        }
        let ids = [a.tabs[1].id, a.tabs[2].id];
        a.open_panel(TABS);
        a.finder_toggle();
        (a, ids)
    }
    fn hit(s: &Scene, a: Act) -> R {
        let r = s.hits.iter().find(|(_, act)| *act == a).unwrap().0;
        assert_eq!(
            s.hits[s.hit(r[0] + r[2] / 2, r[1] + r[3] / 2) as usize].1,
            a
        );
        r
    }
    #[test]
    fn filtered_result_targets_sound_not_page_and_not_an_equal_title() {
        for overlay in [false, true] {
            let (mut a, [one, two]) = opened(false, overlay);
            let finder = a.tab().id;
            a.filter = "two".into();
            let s = crate::ui::render(&a, 1000, 700);
            hit(&s, Act::FinderMute(two));
            hit(&s, Act::FinderFilter);
            assert_eq!(s.finder_target, Some(two));
            assert!(s.hits.iter().all(|(_, act)| *act != Act::FinderOpen(one)));
            a.move_tab(1, 2);
            assert!(a.finder_mute(two));
            assert!(a.tabs[a.finder_open(two).unwrap()].muted);
            assert!(!a.tabs.iter().find(|t| t.id == one).unwrap().muted);
            assert_eq!(
                (a.tab().id, a.page, a.filter.as_str()),
                (finder, Some(TABS), "two")
            );
            assert!(a.finder_mute(two));
            assert!(!a.tabs[a.finder_open(two).unwrap()].muted);
        }
    }
    #[test]
    fn middle_click_on_speaker_cannot_use_the_rows_close_gesture() {
        let (a, [one, _]) = opened(false, false);
        let s = crate::ui::render(&a, 1000, 700);
        let act_at = |r: R| s.hits[s.hit(r[0] + 2, r[1] + r[3] / 2) as usize].1;
        let row = act_at(hit(&s, Act::FinderOpen(one)));
        let speaker = act_at(hit(&s, Act::FinderMute(one)));
        let index = a.finder_open(one).unwrap();
        assert_eq!(a.finder_context_action(speaker, true), None);
        assert_eq!(a.finder_context_action(row, true), Some(Act::Tab(index)));
        assert_eq!(
            a.finder_context_action(speaker, false),
            Some(Act::Tab(index))
        );
    }
    #[test]
    fn queued_playback_hint_reads_replacement_controller_with_same_tab_id() {
        let (mut a, [one, _]) = opened(false, false);
        let index = a.finder_open(one).unwrap();
        a.tabs[index].crashed();
        assert!(!a.refresh_playback(one, || panic!("no live controller")));
        // A late hint says only that something changed; an old playing=true
        // must not turn a newly created silent WebView into a playing result.
        a.tabs[index].live = true;
        a.tabs[index].crashed = false;
        assert!(!a.refresh_playback(one, || false));
        assert!(a.finder_open(one).is_none());
        assert!(a.refresh_playback(one, || true));
        assert!(a.finder_open(one).is_some());
        assert!(!a.refresh_playback(one, || true));
        assert!(a.refresh_playback(one, || false));
        assert!(a.finder_open(one).is_none());
    }
    #[test]
    fn updates_from_playback_and_crash_remove_stale_results() {
        let (mut a, [one, two]) = opened(false, false);
        let first = a.finder_open(one).unwrap();
        a.tabs[first].playing = false;
        assert!(a.finder_open(one).is_none());
        assert!(!a.finder_mute(one));
        let last = a.finder_open(two).unwrap();
        a.tabs[last].crashed();
        let s = crate::ui::render(&a, 660, 510);
        assert!(s.finder_target.is_none());
        assert!(!a.finder_mute(two));
        assert!(s
            .list
            .iter()
            .any(|i| matches!(i,Item::Text(_,msg,..) if msg.contains("не воспроизводит"))));
        a.filter = "xxx".into();
        assert!(crate::ui::render(&a, 660, 510)
            .list
            .iter()
            .any(|i| matches!(i,Item::Text(_,msg,..) if msg.contains("совпадений нет"))));
        a.finder_toggle();
        a.filter.clear();
        assert!(a.finder_open(two).is_some());
        assert!(crate::ui::render(&a, 660, 510)
            .hits
            .iter()
            .all(|(_, act)| *act != Act::FinderMute(two)));
    }
    #[test]
    fn keyboard_steps_without_activating_and_hidden_or_closed_target_cannot_retune() {
        let (mut a, [one, two]) = opened(true, true);
        let owner = a.tab().id;
        a.finder_step(true, 180);
        assert_eq!(a.finder_pick, Some(one));
        a.finder_step(true, 180);
        assert_eq!(a.finder_pick, Some(two));
        let s = crate::ui::render(&a, 920, 700);
        assert_eq!(s.finder_target, Some(two));
        assert!(a.finder_mute(two));
        assert_eq!(a.tab().id, owner);
        a.tabs.retain(|t| t.id != two);
        assert!(!a.finder_mute(two));
        let s = crate::ui::render(&a, 920, 700);
        assert_eq!(s.finder_target, Some(one));
        let other = App::new(Prefs::default(), false, PathBuf::new());
        assert!(!other.tabs.iter().any(|t| t.playing));
        a.reset_surface();
        assert!(!a.audible_only);
        assert!(a.finder_pick.is_none());
        assert!(a.finder_open(one).is_none());
        assert!(!a.finder_mute(one));
    }
}
