//! Geometry is shared by the popup's native controls and its painted decoration.
use super::{RecentRow, State, RECENT_LIMIT};
use crate::{
    icons,
    studio_theme::Palette,
    ui::{Item, R},
};

pub const HEADER: i32 = 68;
pub const FOOTER: i32 = 54;
pub const ROW: i32 = 68;
pub const RADIUS: i32 = 15;
pub const MIN_W: i32 = 260;
pub const MAX_W: i32 = 376;
pub const TIP_H: i32 = 8;
pub fn slots(available: i32) -> usize {
    ((available - HEADER - FOOTER - TIP_H).max(0) / ROW).min(RECENT_LIMIT as i32) as usize
}
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Layout {
    pub w: i32,
    pub h: i32,
    pub count: usize,
    pub tip: Option<(i32, bool)>,
}
impl Layout {
    pub fn new(w: i32, count: usize, tip: Option<(i32, bool)>) -> Self {
        let count = count.min(RECENT_LIMIT);
        Self {
            w,
            h: HEADER
                + FOOTER
                + if count == 0 { 59 } else { count as i32 * ROW }
                + if tip.is_some() { TIP_H } else { 0 },
            count,
            tip,
        }
    }
    pub fn top(self) -> i32 {
        if self.tip.is_some_and(|t| t.1) {
            TIP_H
        } else {
            0
        }
    }
    fn bottom(self) -> i32 {
        if self.tip.is_some_and(|t| !t.1) {
            self.h - TIP_H
        } else {
            self.h
        }
    }
    pub fn title(self) -> R {
        [20, self.top() + 15, self.w - 148, 38]
    }
    pub fn folder(self) -> R {
        [self.w - 130, self.top() + 18, 114, 32]
    }
    pub fn empty(self) -> R {
        [63, self.top() + HEADER + 8, self.w - 87, 40]
    }
    pub fn footer(self, second: bool) -> R {
        let y = self.bottom() - FOOTER + 11;
        if second {
            let x = (self.w / 2 - 28).max(116);
            [x, y, self.w - x - 13, 31]
        } else {
            [20, y, 95, 31]
        }
    }
    pub fn row_at(self, y: i32) -> Option<usize> {
        let d = y - (self.top() + HEADER);
        (d >= 0 && d < ROW * self.count as i32).then_some((d / ROW) as usize)
    }
    pub fn row(self, i: usize) -> R {
        [1, self.top() + HEADER + i as i32 * ROW, self.w - 2, ROW]
    }
    pub fn filename(self, i: usize) -> R {
        [57, self.row(i)[1] + 3, self.w - 111, 24]
    }
    pub fn status(self, i: usize) -> R {
        [57, self.row(i)[1] + 27, self.w - 111, 18]
    }
    pub fn track(self, i: usize) -> R {
        [57, self.row(i)[1] + 45, self.w - 111, 2]
    }
    pub fn more(self, i: usize) -> R {
        [self.w - 48, self.row(i)[1] + 12, 34, 42]
    }
    pub fn action(self, i: usize, second: bool) -> R {
        let usable = self.w - 111;
        let first = (usable - 56).min(124);
        let x = if second { 57 + first + 4 } else { 57 };
        [
            x,
            self.row(i)[1] + 47,
            if second {
                (usable - first - 5).min(70)
            } else {
                first
            },
            20,
        ]
    }
}
pub fn metadata(p: Palette) -> u32 {
    crate::motion::mix(p.soft, p.text, 0.30)
}
pub fn action_ink(p: Palette) -> u32 {
    crate::motion::mix(p.accent, p.text, 0.36)
}
pub fn backdrop(
    l: Layout,
    rows: &[RecentRow],
    hot: Option<usize>,
    first: usize,
    total: usize,
    p: Palette,
) -> Vec<Item> {
    // The continuous outline and pointer belong to the per-pixel edge layer.
    // The native core uses a solid fill, never precomposited corner pixels.
    let mut v = vec![Item::Box(
        [0, l.top(), l.w, l.bottom() - l.top()],
        0,
        p.panel,
    )];
    if rows.is_empty() {
        v.push(Item::Glyph(
            [29, l.top() + HEADER + 17, 20, 20],
            icons::DOWNLOAD,
            p.soft,
        ));
    }
    for (i, r) in rows.iter().enumerate() {
        if hot == Some(i) {
            let [_, y, _, h] = l.row(i);
            v.push(Item::Box([8, y, l.w - 16, h], 9, p.hover));
        }
        let y = l.row(i)[1] + 13;
        let (glyph, color) = match r
            .name
            .rsplit('.')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "zip" | "rar" | "7z" | "tar" | "gz" => (icons::FOLDER, p.accent),
            "mp4" | "mkv" | "webm" | "mp3" | "wav" => (icons::PLAY, p.accent),
            "exe" | "msi" | "cmd" | "ps1" => (icons::CODE, p.soft),
            _ => (icons::DOCUMENT, p.soft),
        };
        v.push(Item::Glyph([19, y, 22, 22], glyph, color));
        if let Some(percent) = r.percent {
            let t = l.track(i);
            let n = ((i64::from(t[2]) * i64::from(percent) + 50) / 100) as i32;
            v.push(Item::Box(t, 1, p.line));
            if n > 0 {
                v.push(Item::Box(
                    [t[0], t[1], n, t[3]],
                    1,
                    if r.state == State::Paused {
                        p.soft
                    } else {
                        p.accent
                    },
                ));
            }
        }
    }
    if let Some(thumb) = scrollbar(l, first, total) {
        v.push(Item::Box(thumb, 2, p.soft));
    }
    v
}

fn track(l: Layout) -> (i32, i32) {
    (l.top() + HEADER + 4, l.count as i32 * ROW - 8)
}
pub fn scrollbar(l: Layout, first: usize, total: usize) -> Option<R> {
    if l.count == 0 || l.count >= total {
        return None;
    }
    let (y, h) = track(l);
    let thumb = ((h as i64 * l.count as i64 / total as i64) as i32).max(16);
    let off = (h - thumb) as i64 * first as i64 / (total - l.count) as i64;
    Some([l.w - 5, y + off as i32, 3, thumb])
}
pub fn seek(l: Layout, y: i32, total: usize) -> Option<usize> {
    let thumb = scrollbar(l, 0, total)?;
    let (begin, h) = track(l);
    let room = h - thumb[3];
    let off = (y - begin - thumb[3] / 2).clamp(0, room);
    Some(
        ((off as i64 * (total - l.count) as i64 + room as i64 / 2) / i64::from(room.max(1)))
            as usize,
    )
}

/// Only the actual native hit-test of the open popup's arrow may eat a click.
pub fn eats_activation(open: bool, hit: i32, mouse: u32) -> bool {
    open && hit == 18 && matches!(mouse, 0x201 | 0x203 | 0xa1 | 0xa3)
}
// Only called for a positively identified handoff to the browser. Give
// WM_MOUSEACTIVATE and the real mouse sequence time to finish. A different
// foreground app always wins immediately; the passive wait is bounded.
#[cfg(any(windows, test))]
pub(crate) fn wait_for_owner_handoff(
    elapsed_ms: u128,
    owner_active: bool,
    outside_active: bool,
    button_down: bool,
) -> bool {
    !outside_active && elapsed_ms < 250 && (elapsed_ms < 60 || !owner_active || button_down)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn download_type_has_contrast_on_selected_and_unselected_rows() {
        fn luma(c: u32) -> f64 {
            let v = |s: u32| {
                let k = ((c >> s) & 255) as f64 / 255.;
                if k <= 0.04045 {
                    k / 12.92
                } else {
                    ((k + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * v(16) + 0.7152 * v(8) + 0.0722 * v(0)
        }
        for light in [false, true] {
            for wallpaper in 0..=3 {
                for private in [false, true] {
                    let p = crate::studio_theme::for_mode(light, wallpaper, private);
                    for ink in [metadata(p), action_ink(p), p.text] {
                        for bg in [p.panel, p.hover] {
                            let (a, b) = (luma(ink), luma(bg));
                            let contrast = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                            assert!(contrast>=4.5,"contrast={contrast} light={light} wallpaper={wallpaper} private={private}");
                        }
                    }
                }
            }
        }
    }
    fn inside([x, y, w, h]: R, b: R) -> bool {
        x >= b[0] && y >= b[1] && x + w <= b[0] + b[2] && y + h <= b[1] + b[3]
    }
    #[test]
    fn file_menu_target_never_overlaps_status_or_direct_actions() {
        for width in [MIN_W, MAX_W] {
            let l = Layout::new(width, 1, Some((width - 76, true)));
            let m = l.more(0);
            assert!(m[2] >= 34 && m[3] >= 40);
            for r in [
                l.filename(0),
                l.status(0),
                l.action(0, false),
                l.action(0, true),
                l.track(0),
            ] {
                assert!(r[0] + r[2] < m[0]);
            }
        }
    }
    #[test]
    fn folds_into_monitor_without_hiding_either_footer_action() {
        for w in [MIN_W, 320, MAX_W] {
            for n in 0..=10 {
                for tip in [None, Some((60, true)), Some((60, false))] {
                    let l = Layout::new(w, n, tip);
                    let b = [0, 0, w, l.h];
                    for r in [l.title(), l.folder(), l.footer(false), l.footer(true)] {
                        assert!(inside(r, b));
                    }
                    let a = l.footer(false);
                    let z = l.footer(true);
                    assert!(a[0] + a[2] <= z[0]);
                    for i in 0..n {
                        let row = l.row(i);
                        assert_eq!(l.row_at(row[1]), Some(i));
                        assert!(inside(row, b));
                        for r in [
                            l.filename(i),
                            l.status(i),
                            l.action(i, false),
                            l.action(i, true),
                            l.more(i),
                        ] {
                            assert!(inside(r, row));
                        }
                        assert!(row[1] + row[3] <= l.footer(false)[1]);
                    }
                }
            }
        }
        assert_eq!(slots(849), 10);
        assert_eq!(slots(500), 5);
        assert_eq!(slots(180), 0);
    }
    #[test]
    fn thumb_follows_list_and_can_seek_to_the_end() {
        let l = Layout::new(MAX_W, 7, Some((90, true)));
        assert_eq!(seek(l, -100, 55), Some(0));
        assert_eq!(seek(l, 1_000, 55), Some(48));
        assert!(scrollbar(l, 48, 55).unwrap()[1] > scrollbar(l, 0, 55).unwrap()[1]);
        assert_eq!(scrollbar(l, 0, 7), None);
    }
    #[test]
    fn passive_dismissal_waits_for_our_input_handoff_but_never_for_another_app() {
        assert!(wait_for_owner_handoff(0, false, false, true)); // deactivation first
        assert!(wait_for_owner_handoff(50, true, false, false)); // still in transition
        assert!(wait_for_owner_handoff(90, true, false, true)); // down without up
        assert!(wait_for_owner_handoff(90, false, false, false)); // NULL/stale is not another app
        assert!(!wait_for_owner_handoff(90, true, false, false)); // normal close
        assert!(!wait_for_owner_handoff(1, false, true, true)); // switched apps
        assert!(!wait_for_owner_handoff(250, false, false, true)); // bounded
    }
    #[test]
    fn repeat_activation_accepts_only_the_primary_edge() {
        for m in [0x201, 0x203, 0xa1, 0xa3] {
            assert!(eats_activation(true, 18, m));
        }
        for (o, h, m) in [
            (false, 18, 0xa1),
            (true, 1, 0x201),
            (true, 2, 0xa1),
            (true, 18, 0x204),
        ] {
            assert!(!eats_activation(o, h, m));
        }
    }
}
