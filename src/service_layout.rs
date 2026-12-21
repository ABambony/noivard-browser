//! Internal pages use the same controls and hit targets in a tab or a sheet.
use super::*;

pub(super) fn page_icon(page: usize) -> icons::Icon {
    match page {
        MENU => icons::MENU_LINES,
        BOOK => icons::BOOKMARK,
        HIST => icons::HISTORY,
        DOWNLOADS => icons::DOWNLOAD,
        READING => icons::READING,
        SETS => icons::STACK,
        SHIELD | RULES => icons::SHIELD,
        GENERAL => icons::SLIDERS,
        LOOK => icons::PALETTE,
        SMART => icons::SPEED,
        PRIV => icons::LOCK,
        SITES => icons::GLOBE,
        FILES => icons::FOLDER,
        EXTENSIONS => icons::STACK,
        TABS => icons::SEARCH,
        ADD => icons::PLUS,
        _ => icons::INFO,
    }
}

const GROUP_WIDE: i32 = 1136;

pub(super) fn canvas(a: &App) -> C {
    crate::studio_theme::for_app(a).well
}

// Whole-tab controls align to the rail, not to the middle of the remaining
// monitor. The smaller sheet retains centered, bounded placement.
pub(super) fn workspace(w: i32, rail: i32, sheet: bool) -> (i32, i32) {
    let pad = if sheet { 28 } else { (w / 55).clamp(15, 28) };
    let width = (w - rail - pad - pad.max(25)).clamp(1, if sheet { 848 } else { GROUP_WIDE });
    let x = if sheet { (w - width) / 2 } else { rail + pad };
    (x, width)
}

// Center over the owner pane when it has room. In a narrow split, keep the
// controls legible across the deck without changing either WebView's bounds.
pub(super) fn window(a: &App, [x, mut y, w, mut h]: R, window_w: i32) -> R {
    let mut owner = [x, w];
    if let Some(ids) = a.pair() {
        y += workspace::BAR;
        h -= workspace::BAR;
        let d = a.divider(window_w);
        owner = if ids[0] == a.tab().id {
            [x, d - workspace::GAP / 2 - x]
        } else {
            [d + workspace::GAP / 2, x + w - d - workspace::GAP / 2]
        };
    }
    let padding_x = (w / 14).clamp(14, 64);
    let padding_y = (h / 15).clamp(12, 48);
    let max_w = (w - 2 * padding_x).clamp(1, 880);
    let width = if owner[1] >= 620 {
        (owner[1] - 2 * padding_x).min(max_w)
    } else {
        max_w
    };
    let height = (h - 2 * padding_y).clamp(1, 600);
    let left = (owner[0] + (owner[1] - width) / 2).clamp(
        x + padding_x,
        (x + w - padding_x - width).max(x + padding_x),
    );
    [left, y + (h - height) / 2, width, height]
}

fn clip([x, y, w, h]: R, [bx, by, bw, bh]: R) -> R {
    let l = x.max(bx);
    let t = y.max(by);
    [
        l,
        t,
        (x + w).min(bx + bw).saturating_sub(l).max(0),
        (y + h).min(by + bh).saturating_sub(t).max(0),
    ]
}

// Build the panel once in local coordinates, then place everything together:
// lists, editable HWND positions, hit targets and the scroll thumb. Native
// mouse events use absolute client coordinates even when sent by the sheet.
pub(super) fn place(s: &mut Scene, (start, hits): (usize, usize), bounds: R) {
    let [x, y, _, _] = bounds;
    let moved = |r: &mut R| {
        r[0] += x;
        r[1] += y
    };
    for item in &mut s.list[start..] {
        let r = match item {
            Item::EndClip => continue,
            Item::Clip(r)
            | Item::Backdrop(r, ..)
            | Item::Image(r, ..)
            | Item::Glyph(r, ..)
            | Item::Box(r, ..)
            | Item::Text(r, ..)
            | Item::SettingsText(r, ..) => r,
            #[cfg(windows)]
            Item::Favicon(r, ..) => r,
        };
        moved(r);
    }
    for (r, _) in &mut s.hits[hits..] {
        moved(r);
        *r = clip(*r, bounds);
    }
    for edit in [&mut s.field, &mut s.pin_name] {
        if let Some((r, _, _)) = edit {
            moved(r);
            *r = clip(*r, bounds);
            if r[2] == 0 || r[3] == 0 {
                *edit = None
            }
        }
    }
    if let Some(bar) = s.bar.as_mut() {
        moved(&mut bar.track);
        bar.top += y;
    }
}

// Conservative estimate for Segoe UI 14. Text still uses the native label
// renderer’s ellipsis at unusual scales; never cut inside a Unicode scalar.
pub(super) fn split_label(label: &str, available: i32) -> Option<(&str, &str)> {
    let limit = (available / 8).max(5) as usize;
    if label.chars().count() <= limit {
        return None;
    }
    let end = label
        .char_indices()
        .nth(limit + 1)
        .map_or(label.len(), |(b, _)| b);
    let at = label[..end].rfind(' ')?;
    Some((&label[..at], &label[at + 1..]))
}
