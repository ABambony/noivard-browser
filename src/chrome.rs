//! Geometry and painting of the tab strip and navigation toolbar, in DIPs.
use super::*;
use crate::motion::mix;

use crate::studio_theme::{for_app as palette, Palette};

pub(crate) struct Metrics {
    strip: i32,
    nav: i32,
    field: i32,
    pub(crate) bottom: i32,
}

pub(crate) fn metrics(a: &App) -> Metrics {
    let (strip, nav, field, bottom) = if a.prefs.v[7] == 0 {
        (42, 74, 36, 100)
    } else {
        (32, 56, 30, 76)
    };
    Metrics {
        strip,
        nav,
        field,
        bottom,
    }
}

fn space(a: &App, w: i32) -> i32 {
    (w - 286 - if a.private { 92 } else { 0 }).max(104)
}
pub fn capacity(a: &App, w: i32) -> usize {
    let mut free = space(a, w);
    let mut count = 0;
    for tab in a
        .tabs
        .iter()
        .skip(a.first.min(a.tabs.len().saturating_sub(1)))
    {
        // Pinned tabs reserve only their icon slot.
        let width = if tab.pinned { 46 } else { 104 };
        if free < width {
            break;
        }
        free -= width;
        count += 1;
    }
    count.max(1)
}
pub fn tabs(a: &App, w: i32, _h: i32) -> Vec<(usize, R)> {
    if a.rail(w) != 0 || a.top() == 0 {
        return vec![];
    }
    let compact = a.prefs.v[7] > 0;
    let first = a.first.min(a.tabs.len() - 1);
    let slice = &a.tabs[first..(first + capacity(a, w)).min(a.tabs.len())];
    let pins = slice.iter().filter(|t| t.pinned).count() as i32;
    let n = (slice.len() as i32 - pins).max(1);
    let width = ((space(a, w) - 46 * pins) / n).min(245);
    let mut x = 48;
    slice
        .iter()
        .enumerate()
        .map(|(j, tab)| {
            let step = if tab.pinned { 46 } else { width };
            let rect = [
                x,
                if compact { 4 } else { 6 },
                step - 2,
                if compact { 28 } else { 36 },
            ];
            x += step;
            (j + first, rect)
        })
        .collect()
}
fn button(
    s: &mut Scene,
    a: &App,
    b: R,
    act: Act,
    icon: icons::Icon,
    size: i32,
    col: C,
    bg: C,
    hover: C,
) {
    let [x, y, w, h] = b;
    s.hits.push((b, act));
    let k = a.motion.heat(act);
    let press = a.motion.pulse(act);
    let side = w.min(h) - 2;
    if k > 0. || press > 0. {
        let q = side - ((1. - k) * 4.) as i32;
        s.rect(
            [x + (w - q) / 2, y + (h - q) / 2, q, q],
            q / 2,
            mix(bg, hover, k.max(press)),
        );
    }
    s.glyph(
        x + w / 2,
        y + h / 2,
        size - (press * 3.).round() as i32,
        icon,
        col,
    );
}
fn strip(s: &mut Scene, a: &App, w: i32, h: i32, p: Palette, r: i32) {
    let mid = r / 2 + 2;
    let rail = a.rail(w);
    let privacy_width = if a.private { 92 } else { 0 };
    let right = w - 172 - privacy_width;
    button(
        s,
        a,
        [7, mid - 15, 32, 30],
        Act::Set(VERTICAL),
        icons::RAIL,
        19,
        if rail > 0 { p.accent } else { p.soft },
        p.bg,
        p.hover,
    );
    if rail == 0 {
        let layout = tabs(a, w, h);
        let mut next = 48;
        if let Some(&(index, target)) = layout.iter().find(|(i, _)| *i == a.at) {
            let mut face = a.motion.selection(target);
            let moving = a.motion.tab(a.tabs[index].id, target);
            face[1] = moving[1];
            face[3] = moving[3];
            let radius = 17.min(face[2] / 2).min(face[3] / 2);
            s.rect(face, radius, p.active);
        }
        // Animate each tab by its persistent ID. Paint the selected label last.
        for selected in [false, true] {
            for &(i, goal) in &layout {
                if (i == a.at) != selected {
                    continue;
                }
                let t = &a.tabs[i];
                let [x, y, tw, th] = a.motion.tab(t.id, goal);
                next = next.max(x + tw + 5);
                let hot = a.motion.heat(Act::Tab(i)).max(a.motion.heat(Act::Close(i)));
                let fill = if selected {
                    p.active
                } else {
                    mix(p.bg, p.hover, hot * 0.75)
                };
                if !selected && hot > 0. {
                    s.rect([x, y + 1, tw, th - 4], 10, fill)
                } else if !selected
                    && i + 1 != a.at
                    && i + 1 < a.tabs.len()
                    && a.motion.selected_phase() > 0.98
                {
                    s.rect([x + tw, mid - 8, 1, 16], 0, p.line);
                }
                s.hits.push(([x, y, tw, th], Act::Tab(i)));
                let ink = if selected {
                    p.text
                } else {
                    mix(p.soft, p.text, hot)
                };
                let cy = y + th / 2 - 1;
                let cx = if t.pinned { x + tw / 2 } else { x + 20 };
                if t.playing || t.muted {
                    button(
                        s,
                        a,
                        [cx - 11, cy - 11, 22, 22],
                        Act::Mute(i),
                        if t.muted { icons::MUTED } else { icons::AUDIO },
                        16,
                        ink,
                        fill,
                        p.line,
                    );
                } else if let Some(page) = service_page(&t.link.url) {
                    s.glyph(cx, cy, 17, super::page_icon(page), p.accent);
                } else if t.link.url.is_empty() {
                    s.list.push(Item::Image([cx - 9, cy - 8, 18, 16], "mark"));
                } else if let Some(pic) = s.site_image(a, &t.link.url, [cx - 8, cy - 8, 16, 16]) {
                    s.list.push(pic)
                } else {
                    s.glyph(cx, cy, 17, icons::GLOBE, ink)
                }
                if !t.pinned {
                    let label = &t.link.label;
                    s.text(
                        [x + 31, cy - 12, (tw - 62).max(1), 24],
                        label,
                        13,
                        crate::typography::tab_weight(selected),
                        ink,
                        false,
                    );
                    button(
                        s,
                        a,
                        [x + tw - 28, cy - 11, 22, 22],
                        Act::Close(i),
                        icons::CLOSE,
                        14,
                        ink,
                        fill,
                        p.hover,
                    );
                }
                if !selected && t.busy {
                    s.rect([cx + 4, cy + 4, 6, 6], 3, p.accent);
                }
            }
        }
        if let Some(&(_, dest)) = layout.iter().find(|(i, _)| *i == a.at) {
            let [x, _, tw, _] = a.motion.selection(dest);
            let phase = 0.5 + 0.5 * a.motion.selected_phase();
            let top = a.motion.tab(a.tabs[a.at].id, dest)[1];
            let len = ((tw - 32).clamp(0, 36) as f32 * phase).round() as i32;
            if len > 0 {
                s.rect([x + 16, top + 1, len, 2], 1, p.mark);
            }
        }
        next = a.motion.new_button(next).min(right - 34);
        button(
            s,
            a,
            [next, mid - 15, 30, 30],
            Act::New,
            icons::PLUS,
            18,
            p.text,
            p.bg,
            p.hover,
        );
        s.drag = [next + 32, 0, (right - next - 34).max(0), r];
    } else {
        s.list.push(Item::Image([54, mid - 9, 20, 18], "mark"));
        s.text([82, 0, 106, r], "NOIVARD", 14, 600, p.text, false);
        s.text(
            [192, 0, right - 200, r],
            &a.tab().link.label,
            13,
            400,
            p.soft,
            true,
        );
        s.drag = [45, 0, right - 46, r];
    }
    button(
        s,
        a,
        [right, mid - 15, 32, 30],
        Act::Panel(TABS),
        icons::CHEVRON,
        18,
        p.soft,
        p.bg,
        p.hover,
    );
    if a.private {
        s.rect([right + 38, mid - 12, 88, 24], 12, p.panel);
        s.glyph(right + 51, mid, 13, icons::LOCK, p.accent);
        s.text(
            [right + 60, mid - 12, 64, 24],
            "Приватно",
            11,
            600,
            p.accent,
            false,
        );
    }
    for (j, act, icon) in [
        (0, Act::Min, icons::MIN),
        (1, Act::Max, if a.max { icons::RESTORE } else { icons::MAX }),
        (2, Act::Exit, icons::CLOSE),
    ] {
        let b = [w - 132 + j * 44, 0, 44, r - 1];
        let heat = a.motion.heat(act);
        s.hits.push((b, act));
        if heat > 0. {
            s.rect(
                b,
                0,
                mix(p.bg, if j == 2 { 0xc44050 } else { p.hover }, heat),
            );
        }
        s.glyph(
            b[0] + 22,
            r / 2,
            16,
            icon,
            if j == 2 && heat > 0.5 {
                0xffffff
            } else {
                p.text
            },
        );
    }
}
pub fn render(s: &mut Scene, a: &App, w: i32, h: i32) {
    let p = palette(a);
    let compact = a.prefs.v[7] > 0;
    let Metrics {
        strip: r,
        nav,
        field: bh,
        bottom,
    } = metrics(a);
    s.rect([0, 0, w, r], 0, p.bg);
    s.rect([0, r, w, bottom - r], 0, p.bg);
    strip(s, a, w, h, p, r);
    let t = a.tab();
    let sz = if compact { 30 } else { 34 };
    let light = a.prefs.v[5] == 1;
    let muted = mix(p.bg, p.soft, 0.48);
    let mut left = 8;
    for (act, icon, on) in [
        (Act::Back, icons::BACK, a.page.is_some() || t.can_back),
        (Act::Forward, icons::FORWARD, t.can_forward),
        (
            Act::Reload,
            if t.busy { icons::CLOSE } else { icons::RELOAD },
            t.live || t.crashed,
        ),
        (Act::Home, icons::HOME, true),
    ] {
        if act == Act::Home && a.prefs.v[38] == 0 {
            continue;
        }
        button(
            s,
            a,
            [left, nav - sz / 2, sz, sz],
            act,
            icon,
            19,
            if on { p.text } else { muted },
            p.bg,
            p.hover,
        );
        left += 36;
    }
    left += 3;
    let mut right = w - 44;
    let menu = Act::Do(21);
    button(
        s,
        a,
        [right, nav - sz / 2, sz, sz],
        menu,
        icons::MENU_LINES,
        19,
        p.text,
        p.panel,
        p.hover,
    );
    let count = a.downloads.iter().filter(|e| e.active()).count();
    for (idx, act, icon) in [
        (36, Act::Do(6), icons::DOWNLOAD),
        (35, Act::Panel(BOOK), icons::BOOKMARK),
        (33, Act::Panel(READING), icons::READING),
        (32, Act::Split(None), icons::SPLIT),
    ] {
        if a.prefs.v[idx] == 0 {
            continue;
        }
        right -= 36;
        let on = match act {
            Act::Panel(section) => a.page == Some(section),
            Act::Do(6) => a.quick_downloads_open || a.page == Some(DOWNLOADS),
            _ => a.pair().is_some(),
        };
        let b = [right, nav - sz / 2, sz, sz];
        if on {
            s.rect(b, sz / 2, mix(p.bg, p.accent, 0.16));
        }
        button(
            s,
            a,
            b,
            act,
            icon,
            19,
            if on { p.accent } else { p.text },
            p.bg,
            p.hover,
        );
        if idx == 36 && count > 0 {
            badge(s, right + 25, nav - 10, count as u64, p.accent, p.panel)
        }
    }
    right -= 8;
    let aw = right - left;
    let y = nav - bh / 2;
    let radius = 16.min(bh / 2);
    let f = a.motion.focused();
    let fill = p.well;
    let hover = a.motion.heat(Act::AddressFocus);
    let edge = mix(p.line, p.soft, hover * 0.19);
    let line = mix(edge, p.accent, f);
    if f > 0. {
        s.rect(
            [left - 3, y - 3, aw + 6, bh + 6],
            radius + 3,
            mix(p.bg, p.accent, f * 0.18),
        );
    }
    s.rect([left - 1, y - 1, aw + 2, bh + 2], radius + 1, line);
    s.rect([left, y, aw, bh], radius, fill);
    s.address = [left, y, aw, bh];
    s.hits.push((s.address, Act::AddressFocus));
    let q = if compact { 24 } else { 28 };
    let mid = left + if compact { 17 } else { 21 };
    let site = web(&t.link.url) && !a.address_focus;
    let leading = if site {
        Act::Panel(SHIELD)
    } else {
        Act::SwitchEngine
    };
    let b = [mid - q / 2, nav - q / 2, q, q];
    let tint = mix(fill, p.soft, 0.13);
    s.rect(b, q / 2, tint);
    button(
        s,
        a,
        b,
        leading,
        if site { icons::SLIDERS } else { icons::SEARCH },
        16,
        p.soft,
        tint,
        p.hover,
    );
    let mut tail = right - 5;
    if a.prefs.v[34] != 0 {
        tail -= q;
        let on = a.prefs.v[15] != 0
            && !a.shield_paused
            && !a
                .page_source()
                .and_then(|t| privacy::site(&t.link.url))
                .is_some_and(|name| a.prefs.exceptions.contains(&name));
        let c = if !on { p.soft } else { p.success };
        button(
            s,
            a,
            [tail, nav - q / 2, q, q],
            Act::Do(26),
            icons::SHIELD,
            19,
            c,
            fill,
            p.hover,
        );
        if on {
            s.glyph(tail + q / 2, nav, 19, icons::CHECK, c);
        }
        if a.tab_blocked > 0 && on {
            badge(s, tail + q - 4, nav - 10, a.tab_blocked, c, p.panel);
        }
        tail -= 2;
    }
    if a.prefs.v[37] != 0 {
        tail -= q;
        let saved = a.prefs.is_star(&t.link.url);
        let star = if saved {
            if light {
                0xb4650c
            } else {
                0xffcf80
            }
        } else {
            p.soft
        };
        button(
            s,
            a,
            [tail, nav - q / 2, q, q],
            Act::Star,
            icons::STAR,
            18 + (a.motion.pulse(Act::Star) * 6.) as i32,
            star,
            fill,
            p.hover,
        );
    }
    if a.address_focus || (site && aw >= 310) {
        tail -= q;
        let check = a.motion.copied.is_some_and(|v| a.motion.now - v < 1.6);
        let (act, ic) = if a.address_focus {
            (Act::ClearAddress, icons::CLOSE)
        } else {
            (
                Act::CopyAddress,
                if check { icons::DONE } else { icons::LINK },
            )
        };
        button(
            s,
            a,
            [tail, nav - q / 2, q, q],
            act,
            ic,
            17,
            if check { p.accent } else { p.soft },
            fill,
            p.hover,
        );
    }
    if t.zoom != 100 && site && tail - left > 275 {
        tail -= 52;
        let b = [tail, nav - 11, 48, 22];
        s.rect(b, 11, mix(fill, p.accent, 0.14));
        s.hits.push((b, Act::Do(23)));
        s.text(b, &format!("{}%", t.zoom), 12, 600, p.accent, true);
    }
    let start = mid + q / 2 + 8;
    // The native EDIT paints an opaque rectangle. Keep it in the flat band,
    // with room for independent coordinate and width rounding at native DPI.
    let input_end = (tail - 6).min(right - radius - 2);
    s.input = Some((
        [start, nav - 9, (input_end - start).max(32), 20],
        fill,
        p.text,
    ));
    s.rect([0, bottom - 1, w, 1], 0, mix(p.bg, p.line, 0.45));
    if let Some((phase, k)) = a.motion.loading() {
        let len = if phase == 1. { w } else { w / 3 };
        let x = if phase == 1. {
            0
        } else {
            ((w + len) as f32 * phase) as i32 - len
        };
        s.rect([x, bottom - 3, len, 3], 2, mix(p.bg, p.accent, k));
    }
}
fn badge(s: &mut Scene, x: i32, y: i32, n: u64, c: C, bg: C) {
    let r = [x - 9, y - 7, 18, 14];
    s.rect(r, 7, c);
    s.text(
        r,
        &if n > 99 {
            "99+".to_owned()
        } else {
            n.to_string()
        },
        10,
        600,
        bg,
        true,
    );
}
