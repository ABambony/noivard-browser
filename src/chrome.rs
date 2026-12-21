//! Geometry and painting of the tab strip and navigation toolbar, in DIPs.
use super::*;
use crate::motion::mix;

use crate::studio_theme::{for_app as palette, Palette};

pub(crate) struct Metrics {
    pub(crate) strip: i32,
    shelf: i32,
    nav: i32,
    field: i32,
    pub(crate) bottom: i32,
}

pub(crate) fn metrics(a: &App) -> Metrics {
    let (strip, air, nav, field, bottom) = if a.prefs.v[7] == 0 {
        (42, 8, 74, 36, 100)
    } else {
        (32, 6, 56, 30, 76)
    };
    Metrics {
        strip,
        shelf: strip + air,
        nav: nav + air,
        field,
        bottom: bottom + air,
    }
}

fn first_slot(a: &App) -> i32 {
    if a.prefs.v[SHOW_RAIL_BUTTON] != 0 {
        48
    } else {
        8
    }
}
pub(crate) fn space(a: &App, w: i32) -> i32 {
    (w - 238 - first_slot(a) - if a.private { 92 } else { 0 }).max(104)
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
    let mut x = first_slot(a);
    slice
        .iter()
        .enumerate()
        .map(|(j, tab)| {
            let step = if tab.pinned { 46 } else { width };
            let rect = [
                x,
                if compact { 4 } else { 6 },
                step - 2,
                if compact { 26 } else { 34 },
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
    let height = (r - 4).min(30);
    let rail = a.rail(w);
    let privacy_width = if a.private { 92 } else { 0 };
    let right = w - 172 - privacy_width;
    let origin = first_slot(a);
    if a.prefs.v[SHOW_RAIL_BUTTON] != 0 {
        button(
            s,
            a,
            [7, mid - height / 2, 32, height],
            Act::Set(VERTICAL),
            icons::RAIL,
            19,
            if rail > 0 { p.accent } else { p.soft },
            p.bg,
            p.hover,
        );
    }
    if rail == 0 {
        let layout = tabs(a, w, h);
        let animated = |i: usize, goal| {
            let [x, y, w, h] = a.motion.tab(a.tabs[i].id, goal);
            // A switch to compact mode can inherit a taller tab in flight.
            // Keep its outline and hit target above the channel anyway.
            [x, y, w, h.min(r - 2 - y)]
        };
        let mut next = origin;
        if let Some(&(index, target)) = layout.iter().find(|(i, _)| *i == a.at) {
            let mut face = a.motion.selection(target);
            let moving = animated(index, target);
            face[1] = moving[1];
            face[3] = moving[3];
            let radius = 17.min(face[2] / 2).min(face[3] / 2);
            s.rect(
                [face[0] - 1, face[1] - 1, face[2] + 2, face[3] + 2],
                radius + 1,
                mix(p.bg, p.line, 0.74),
            );
            s.rect(face, radius, p.active);
        }
        // Animate each tab by its persistent ID. Paint the selected label last.
        for selected in [false, true] {
            for &(i, goal) in &layout {
                if (i == a.at) != selected {
                    continue;
                }
                let t = &a.tabs[i];
                let [x, y, tw, th] = animated(i, goal);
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
                    // Preserve title space when ten or more tabs share the strip.
                    // The selected tab always has a close target. On inactive
                    // compact tabs hover exposes it without waiting for motion.
                    let close = selected
                        || tw >= 170
                        || a.motion.is_hovered(Act::Tab(i))
                        || a.motion.is_hovered(Act::Close(i));
                    let label = &t.link.label;
                    s.text(
                        [
                            x + 31,
                            cy - 12,
                            (tw - if close { 62 } else { 39 }).max(1),
                            24,
                        ],
                        label,
                        13,
                        crate::typography::tab_weight(selected),
                        ink,
                        false,
                    );
                    if close {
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
                }
                if !selected && t.busy {
                    s.rect([cx + 4, cy + 4, 6, 6], 3, p.accent);
                }
            }
        }
        if let Some(&(_, dest)) = layout.iter().find(|(i, _)| *i == a.at) {
            let [x, _, tw, _] = a.motion.selection(dest);
            let phase = 0.5 + 0.5 * a.motion.selected_phase();
            let top = animated(a.at, dest)[1];
            let len = ((tw - 32).clamp(0, 36) as f32 * phase).round() as i32;
            if len > 0 {
                s.rect([x + 16, top + 1, len, 2], 1, p.mark);
            }
        }
        next = a.motion.new_button(next).min(right - 34);
        button(
            s,
            a,
            [next, mid - height / 2, 30, height],
            Act::New,
            icons::PLUS,
            18,
            p.text,
            p.bg,
            p.hover,
        );
        s.drag = [next + 32, 0, (right - next - 34).max(0), r];
    } else {
        s.list
            .push(Item::Image([origin + 6, mid - 9, 20, 18], "mark"));
        s.text([origin + 34, 0, 106, r], "NOIVARD", 14, 600, p.text, false);
        s.text(
            [origin + 144, 0, right - origin - 152, r],
            &a.tab().link.label,
            13,
            400,
            p.soft,
            true,
        );
        s.drag = [origin - 3, 0, right - origin + 2, r];
    }
    button(
        s,
        a,
        [right, mid - height / 2, 32, height],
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
        shelf,
        nav,
        field: bh,
        bottom,
    } = metrics(a);
    let light = a.prefs.v[5] == 1;
    // The lowered channel runs across the entire window, including below the
    // window buttons. No controls, outlines or hover fills enter this space.
    let channel = mix(p.bg, 0, if light { 0.085 } else { 0.46 });
    s.rect([0, 0, w, r], 0, p.bg);
    s.rect([0, r, w, shelf - r], 0, channel);
    s.rect([0, shelf, w, bottom - shelf], 0, p.panel);
    strip(s, a, w, h, p, r);
    let t = a.tab();
    let sz = if compact { 30 } else { 34 };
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
            p.panel,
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
            s.rect(b, sz / 2, mix(p.panel, p.accent, 0.16));
        }
        button(
            s,
            a,
            b,
            act,
            icon,
            19,
            if on { p.accent } else { p.text },
            p.panel,
            p.hover,
        );
        if idx == 36 && count > 0 {
            badge(s, right + 25, nav - 10, count as u64, p.accent, p.panel)
        }
    }
    if right < w - 44 {
        s.rect([w - 49, nav - 8, 1, 16], 0, mix(p.panel, p.line, 0.78));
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
    let tint = fill;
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
    s.rect([0, bottom - 1, w, 1], 0, mix(p.panel, p.line, 0.65));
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

#[cfg(test)]
mod density_tests {
    use super::*;
    #[test]
    fn narrow_tabs_prioritize_titles_and_reveal_close_under_the_pointer() {
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        for i in 0..10 {
            a.add(
                Link::new(&format!("Документ {i}"), "https://example.test/"),
                false,
            );
        }
        let (w, h) = (1100, 700);
        for animate in [false, true] {
            a.sync_motion(w, h, animate);
            a.motion.hover(None);
            let idle = super::super::render(&a, w, h);
            let has = |s: &Scene, act| s.hits.iter().any(|(_, op)| *op == act);
            assert!(has(&idle, Act::Close(a.at)));
            assert!(!has(&idle, Act::Close(1)));
            let measure = |s: &Scene| {
                s.list
                    .iter()
                    .find_map(|it| match it {
                        Item::Text(r, text, ..) if text == "Документ 0" => Some(r[2]),
                        _ => None,
                    })
                    .unwrap()
            };
            for op in [Act::Tab(1), Act::Close(1)] {
                a.motion.hover(Some(op));
                let active = super::super::render(&a, w, h);
                let (r, _) = active
                    .hits
                    .iter()
                    .find(|(_, op)| *op == Act::Close(1))
                    .unwrap();
                let idx = active.hit(r[0] + r[2] / 2, r[1] + r[3] / 2);
                assert_eq!(active.hits[idx as usize].1, Act::Close(1));
                assert_eq!(measure(&idle) - measure(&active), 23);
            }
        }
    }
    #[test]
    fn rail_button_is_independent_persistent_and_reclaims_the_strip() {
        let legacy = Prefs::decode("NOIVARD4\nO\t31\t1\n");
        assert_eq!((legacy.v[VERTICAL], legacy.v[SHOW_RAIL_BUTTON]), (1, 1));
        let mut a = App::new(legacy, false, PathBuf::new());
        a.prefs.v[SHOW_RAIL_BUTTON] = 0;
        let saved = Prefs::decode(&a.prefs.encode());
        assert_eq!((saved.v[VERTICAL], saved.v[SHOW_RAIL_BUTTON]), (1, 0));
        for private in [false, true] {
            a.private = private;
            for compact in [0, 1] {
                a.prefs.v[7] = compact;
                a.prefs.v[VERTICAL] = 1;
                a.sync_motion(900, 600, false);
                assert!(a.rail(900) > 0);
                let vertical = super::super::render(&a, 900, 600);
                assert!(!vertical
                    .hits
                    .iter()
                    .any(|(_, act)| *act == Act::Set(VERTICAL)));
                assert!(vertical.hits.iter().any(|(_, act)| *act == Act::Collapse));
                a.prefs.v[VERTICAL] = 0;
                while a.tabs.len() < 15 {
                    a.add(Link::new("Страница", "https://example.test"), false);
                }
                a.tabs[0].pinned = true;
                a.select(0);
                for width in [660, 742, 1040, 1280] {
                    a.prefs.v[SHOW_RAIL_BUTTON] = 1;
                    a.fit_tabs(width, 600);
                    let old = tabs(&a, width, 600);
                    let old_space = space(&a, width);
                    assert_eq!(old[0].1[0], 48);
                    let shown = super::super::render(&a, width, 600);
                    assert!(shown.hits.iter().any(|(_, act)| *act == Act::Set(VERTICAL)));
                    a.prefs.v[SHOW_RAIL_BUTTON] = 0;
                    a.fit_tabs(width, 600);
                    a.sync_motion(width, 600, false);
                    let hidden = super::super::render(&a, width, 600);
                    let first = tabs(&a, width, 600)[0].1;
                    assert_eq!((first[0], first[2]), (8, 44));
                    assert_eq!(space(&a, width), old_space + 40);
                    assert!(tabs(&a, width, 600).len() >= old.len());
                    assert!(!hidden.hits.iter().any(|(_, op)| *op == Act::Set(VERTICAL)));
                    let at = hidden.hit(23, first[1] + first[3] / 2);
                    assert_eq!(hidden.hits[at as usize].1, Act::Tab(0));
                    a.select(14);
                    a.fit_tabs(width, 600);
                    assert!(tabs(&a, width, 600).iter().any(|&(i, _)| i == 14));
                    a.select(0);
                }
            }
        }
    }
    #[test]
    fn open_channel_separates_paint_and_actions_in_normal_and_compact_frames() {
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        a.prefs.v[6] = 2; // light Sage and dark Graphite
        a.tabs[0].link = Link::new("Origin", "https://example.org/");
        a.add(Link::new("Second", "https://second.example/"), true);
        let (w, h) = (930, 670);
        for light in [0, 1] {
            a.prefs.v[5] = light;
            for compact in [0, 1, 0, 1] {
                a.prefs.v[7] = compact;
                a.motion.now += 0.3;
                a.sync_motion(w, h, true);
                a.motion.hover(Some(Act::Do(6)));
                let s = super::super::render(&a, w, h);
                let m = metrics(&a);
                let palette = palette(&a);
                let air = if compact == 0 { 8 } else { 6 };
                let [x, y, width, height] =
                    s.hits.iter().find(|(_, op)| *op == Act::Do(6)).unwrap().0;
                let download_anchor = y + height + 2;
                assert_eq!(
                    s.hits[s.hit(x + width / 2, y + height / 2) as usize].1,
                    Act::Do(6)
                );
                assert!(download_anchor > m.shelf && download_anchor < a.top());
                assert_eq!(m.shelf - m.strip, air);
                assert_eq!(a.top(), m.bottom);
                let equal = |r: R| match r {
                    [_, y, _, h] => y + h <= m.strip || y >= m.shelf,
                };
                let mut channel = None;
                for item in &s.list[..s.header.0] {
                    if let Item::Box(r, 0, c) = item {
                        if *r == [0, m.strip, w, air] {
                            channel = Some(*c);
                            continue;
                        }
                    }
                    if let Item::Box(r, ..) | Item::Glyph(r, ..) = item {
                        assert!(equal(*r), "{r:?} crosses the channel");
                    }
                }
                let channel = channel.unwrap();
                assert_ne!(channel, palette.bg);
                assert_ne!(channel, palette.panel);
                for py in m.strip..m.shelf {
                    for px in 0..w {
                        assert_eq!(s.hit(px, py), -1, "unexpected hit at {px},{py}");
                    }
                }
                for dpi in [96, 120, 144, 168, 192] {
                    let px = |n| (n * dpi + 48) / 96;
                    assert!(px(m.shelf) - px(m.strip) >= (air * dpi) / 96);
                    assert!(px(download_anchor) < px(a.top()));
                }
            }
        }
    }
}
