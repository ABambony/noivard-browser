//! Geometry and painting of the tab strip and navigation toolbar, in DIPs.
use super::*;
use crate::motion::mix;

use crate::studio_theme::{for_app as palette, Palette};

pub(crate) struct Metrics {
    pub(crate) strip: i32,
    nav: i32,
    field: i32,
    pub(crate) bottom: i32,
}

pub(crate) fn metrics(a: &App) -> Metrics {
    let (strip, nav, field, bottom) = if a.prefs.v[7] == 0 {
        (42, 64, 34, 89)
    } else {
        (30, 49, 28, 70)
    };
    Metrics {
        strip,
        nav,
        field,
        bottom,
    }
}

fn rail_slot(a: &App) -> i32 {
    if a.prefs.v[SHOW_RAIL_BUTTON] != 0 {
        48
    } else {
        8
    }
}
fn group_space(a: &App) -> i32 { if a.has_groups() { 106 } else { 0 } }
fn first_slot(a: &App) -> i32 { rail_slot(a) + group_space(a) }
pub(crate) fn space(a: &App, w: i32) -> i32 {
    (w - 238 - first_slot(a) - if a.private { 92 } else { 0 }).max(104)
}
pub(crate) fn capacity_from(a: &App, visible: &[usize], first: usize, spacing: i32) -> usize {
    let mut free = spacing;
    let mut count = 0;
    for &i in visible.iter().skip(first.min(visible.len().saturating_sub(1))) {
        let width = if a.tabs[i].pinned { 46 } else { 104 };
        if free < width { break; }
        free -= width;
        count += 1;
    }
    count.max(1)
}
pub fn capacity(a: &App, w: i32) -> usize {
    capacity_from(a, &a.visible_tabs().collect::<Vec<_>>(), a.first, space(a, w))
}
pub fn tabs(a: &App, w: i32, _h: i32) -> Vec<(usize, R)> {
    if a.vertical_rail(w) != 0 || a.top() == 0 {
        return vec![];
    }
    let compact = a.prefs.v[7] > 0;
    let visible = a.visible_tabs().collect::<Vec<_>>();
    let first = a.first.min(visible.len().saturating_sub(1));
    let spacing = space(a, w);
    let limit = (first + capacity_from(a, &visible, first, spacing)).min(visible.len());
    let slice = &visible[first..limit];
    let pins = slice.iter().filter(|&&i| a.tabs[i].pinned).count() as i32;
    let n = (slice.len() as i32 - pins).max(1);
    let width = ((spacing - 46 * pins) / n).min(245);
    let mut x = first_slot(a);
    slice.iter()
        .map(|&i| {
            let step = if a.tabs[i].pinned { 46 } else { width };
            let rect = [
                x,
                if compact { 4 } else { 5 },
                step - 2,
                if compact { 26 } else { 37 },
            ];
            x += step;
            (i, rect)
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
    let rail = a.vertical_rail(w);
    let privacy_width = if a.private { 92 } else { 0 };
    let edge = w - 172 - privacy_width;
    let right = edge;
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
    if a.has_groups() {
        let x = rail_slot(a);
        let y = mid - height / 2;
        let active = a.active_group();
        let text = active.and_then(|id| a.group_name(id)).unwrap_or("Домашняя");
        let color = active.map_or(p.soft, |id| tab_groups::swatch(id, a.prefs.v[5] == 1));
        let r = [x, y, 98, height];
        let tint = a.motion.heat(Act::GroupsMenu);
        s.rect(r, 8, mix(p.bg, p.hover, 0.45 + tint * 0.45));
        s.glyph(x + 12, mid, 15, if active.is_some() { icons::STACK } else { icons::HOME }, color);
        s.text([x + 23, y, 60, height], text, 12, 500, p.text, false);
        s.glyph(x + 89, mid, 12, icons::CHEVRON, p.soft);
        s.hits.push((r, Act::GroupsMenu));
    }
    if rail == 0 {
        let layout = tabs(a, w, h);
        let animated = |i: usize, goal| {
            let [x, y, w, h] = a.motion.tab(a.tabs[i].id, goal);
            // A switch to compact mode can inherit a taller tab in flight.
            // Keep its outline and hit target above the channel anyway.
            [x, y, w, h.min(r - y)]
        };
        let mut next = origin;
        if let Some(&(index, target)) = layout.iter().find(|(i, _)| *i == a.at) {
            let mut face = a.motion.selection(target);
            let moving = animated(index, target);
            face[1] = moving[1];
            face[3] = moving[3];
            let radius = 11.min(face[2] / 2).min(face[3] / 2);
            let [x, y, w, h] = face;
            s.rect(face, radius, p.active);
            // Square feet join the active tab to the navigation row instead
            // of leaving it floating as a pill. The upper shoulders stay round.
            s.rect([x, y + h - radius, w, radius], 0, p.active);
            s.rect([x - 2, y + h - 2, w + 4, 2], 0, p.active);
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
                    && a.visible_neighbor(i, 1).is_some_and(|j| j != a.at)
                    && a.motion.selected_phase() > 0.98
                {
                    s.rect([x + tw, mid - 6, 1, 12], 0, mix(p.bg, p.line, 0.55));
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
                let group = t.group.and_then(|id| a.group_name(id).map(|n| (id, n)));
                if let Some((id, _)) = group {
                    let color = tab_groups::swatch(id, a.prefs.v[5] == 1);
                    s.rect([x + tw / 2 - 6, y + th - 3, 12, 2], 1, color);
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
            let [_, top, _, height] = animated(a.at, dest);
            let len = ((tw - 32).clamp(0, 25) as f32 * phase).round() as i32;
            if len > 0 {
                s.rect([x + 16, top + height - 2, len, 1], 1, p.mark);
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
    let right = edge;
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
pub(crate) fn shell_color(a: &App) -> C {
    let p = palette(a);
    mix(p.bg, p.panel, 0.50)
}

pub fn render(s: &mut Scene, a: &App, w: i32, h: i32) {
    let mut p = palette(a);
    p.bg = shell_color(a);
    p.panel = p.bg;
    let light = a.prefs.v[5] == 1;
    let compact = a.prefs.v[7] > 0;
    let Metrics {
        strip: r,
        nav,
        field: bh,
        bottom,
    } = metrics(a);
    // Own every pixel of both rows with a single native fill. This avoids
    // both a decorative black gutter and real gaps from separate DPI rounding.
    s.rect([0, 0, w, bottom], 0, p.bg);
    strip(s, a, w, h, p, r);
    let t = a.tab();
    let sidebar = a.has_utility_tools(w);
    let sz = if compact { 28 } else { 34 };
    let step = if compact { 32 } else { 36 };
    let icon_size = if compact { 17 } else { 19 };
    let muted = mix(p.bg, p.soft, 0.48);
    let mut left = 8;
    for (act, icon, on) in [
        (Act::Back, icons::BACK, a.page.is_some() || t.can_back),
        (Act::Forward, icons::FORWARD, if a.page.is_some() { a.service_forward() } else { t.can_forward }),
        (
            Act::Reload,
            if t.busy { icons::CLOSE } else { icons::RELOAD },
            t.live || t.crashed || t.stopped_retry_url().is_some(),
        ),
        (Act::Home, icons::HOME, true),
    ] {
        if act == Act::Home && (sidebar || a.prefs.v[38] == 0) {
            continue;
        }
        button(
            s,
            a,
            [left, nav - sz / 2, sz, sz],
            act,
            icon,
            icon_size,
            if on { p.text } else { muted },
            p.panel,
            p.hover,
        );
        left += step;
    }
    left += 3;
    let menu_x = w - 44;
    let mut right = menu_x;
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
    // In very narrow scenes leave the address edit and Clear hit target intact.
    // Alt+B continues to open the same library without the toolbar button.
    if !sidebar && a.prefs.v[LIBRARY_BUTTON] != 0 && w >= 640 {
        right -= step;
        button(s, a, [right, nav - sz / 2, sz, sz], Act::LibraryMenu,
            icons::LIBRARY, icon_size, p.soft, p.panel, p.hover);
    }
    let count = a.downloads.iter().filter(|e| e.active()).count();
    for (idx, act, icon) in [
        (36, Act::Do(6), icons::DOWNLOAD),
        (35, Act::Panel(BOOK), icons::BOOKMARK),
        (33, Act::Panel(READING), icons::READING),
        (32, Act::Split(None), icons::SPLIT),
    ] {
        if a.prefs.v[idx] == 0 || (sidebar && !matches!(idx, 32 | 36)) {
            continue;
        }
        right -= step;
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
            icon_size,
            if on { p.accent } else { p.text },
            p.panel,
            p.hover,
        );
        if idx == 36 && count > 0 {
            badge(s, right + 25.min(sz - 9), nav + (-10).max(7 - sz / 2), count as u64, p.accent, p.panel)
        }
    }
    if right < menu_x {
        // Center the paint-only rule between two unchanged button slots. The
        // old fixed x leaned into the first button's hit box in compact mode.
        let gap = step - sz;
        let rule = menu_x - gap / 2;
        s.rect([rule, nav - 6, 1, 12], 0, mix(p.panel, p.line, 0.44));
    }
    right -= 8;
    let aw = right - left;
    let y = nav - bh / 2;
    let radius = 16.min(bh / 2);
    let f = a.motion.focused();
    let fill = if light { p.well } else { mix(p.well, p.text, 0.033) };
    let hover = a.motion.heat(Act::AddressFocus);
    let edge = mix(mix(p.bg, fill, 0.80), p.line, 0.23 + hover * 0.22);
    let line = mix(edge, p.accent, f);
    s.rect([left - 1, y - 1, aw + 2, bh + 2], radius + 1, line);
    s.rect([left, y, aw, bh], radius, fill);
    s.address = [left, y, aw, bh];
    s.hits.push((s.address, Act::AddressFocus));
    let q = if compact { 24 } else { 28 };
    let mid = left + if compact { 17 } else { 21 };
    let web_page = a.page.is_none() && web(&t.link.url);
    let site = web_page && !a.address_focus;
    let b = [mid - q / 2, nav - q / 2, q, q];
    if web_page && a.prefs.v[34] != 0 {
        // The shield protects the loaded page, never an uncommitted address
        // draft. Keep its action in place on focus, but show a neutral icon.
        let on = site && t.live && !t.crashed && !t.busy && a.prefs.v[15] != 0
            && !a.shield_paused
            && privacy::site(&t.link.url).is_some_and(|name| !a.prefs.exceptions.contains(&name));
        let color = if on { p.success } else { p.soft };
        button(s, a, b, Act::Do(26), icons::SHIELD, 19, color, fill, p.hover);
        if on {
            s.glyph(mid, nav, 19, icons::CHECK, color);
            if a.tab_blocked > 0 {
                // Leave the shield outline readable. The exact count stays
                // in its popup, and a tiny paint-only dot marks activity.
                s.rect([b[0] + b[2] - 5, b[1] + 2, 5, 5], 2, color);
            }
        }
    } else {
        button(s, a, b, Act::SwitchEngine, icons::SEARCH, 16, p.soft, fill, p.hover);
    }
    let mut tail = right - 5;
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
    if a.address_focus {
        tail -= q;
        button(s, a, [tail, nav - q / 2, q, q], Act::ClearAddress, icons::CLOSE,
            17, p.soft, fill, p.hover);
    } else if crate::page_menu::Target::current(a).is_some() && tail - left - q >= 102 {
        tail -= q;
        button(s, a, [tail, nav - q / 2, q, q], Act::Do(46), icons::ELLIPSIS,
            20, p.soft, fill, p.hover);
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
    let edit = [start, nav - 9, (input_end - start).max(32), 20];
    s.input = Some((edit, fill, p.text));
    if site && a.page.is_none() && t.live && !t.busy && !t.crashed {
        if let Some((_, doc)) = a.address_title.as_ref()
            .filter(|(id, doc)| *id == t.id && doc.url == t.link.url)
        {
            if let Some(mut readout) = omnibox_readout::layout(
                &t.link.url, &doc.label, edit, left + aw / 2, p.text, p.soft,
            ) {
                readout.domain_target = omnibox_readout::DomainTarget::current(a);
                if readout.domain_target.is_some() { readout.origin_ink = p.accent; }
                s.text(readout.origin_box, &readout.origin, 13, 600, readout.origin_ink, false);
                s.text(readout.title_box, &readout.title, 14, 400, readout.title_ink, true);
                s.address_readout = Some(readout);
            }
        }
    }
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
    fn idle_omnibox_render_never_replaces_native_url_or_reuses_another_document() {
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        let url = "https://github.com/ABambony/noivard-browser/releases";
        a.tabs[0].link = Link::new("Current tab", url);
        a.tabs[0].live = true;
        a.address_title = Some((a.tab().id, Link::new("Release NOIVARD Browser", url)));
        for light in [0, 1] {
            a.prefs.v[5] = light;
            for compact in [0, 1] {
                a.prefs.v[7] = compact;
                for w in [660, 1176, 1866] {
                    a.sync_motion(w, 510, false);
                    let scene = super::super::render(&a, w, 510);
                    assert!(scene.input.is_some(), "native edit always exists");
                    let result = scene.address_readout.as_ref();
                    if w >= 1176 { assert!(result.is_some()); }
                    if let Some(r) = result {
                        assert_eq!(r.origin, "github.com");
                        if w >= 1176 {
                            assert_eq!(r.title, "Release NOIVARD Browser");
                        } else if r.title != "Release NOIVARD Browser" {
                            assert!(r.title.starts_with("Release") && r.title.ends_with('…'));
                        }
                        assert!(r.origin_box[0] + r.origin_box[2] < r.title_box[0]);
                        let [x, y, w, h] = r.title_box;
                        assert_eq!(scene.hits[scene.hit(x + w / 2, y + h / 2) as usize].1, Act::AddressFocus);
                    }
                }
            }
        }
        a.address_focus = true;
        let edit = super::super::render(&a, 1176, 510);
        assert!(edit.address_readout.is_none() && edit.input.is_some());
        assert!(edit.hits.iter().any(|(_, action)| *action == Act::ClearAddress));
        a.address_focus = false;
        a.tabs[0].busy = true;
        assert!(super::super::render(&a, 1176, 510).address_readout.is_none());
        a.tabs[0].busy = false;
        a.tabs[0].link.url = "https://other.example/".into();
        assert!(super::super::render(&a, 1176, 510).address_readout.is_none());
        a.tabs[0].link.url = url.into();
        a.page = Some(GENERAL);
        assert!(super::super::render(&a, 1176, 510).address_readout.is_none());
        assert_eq!(a.tab().link.url, url);
    }

    #[test]
    fn download_flyout_has_one_toolbar_target_and_badge_stays_in_its_slot() {
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        let mut job = downloads::Entry::new(0, "local-demo.txt".into());
        job.update(downloads::State::Running, false, 1, 2);
        a.downloads.push(job);
        a.prefs.v[36] = 1;
        for width in [660, 1176] {
            for compact in [0, 1] {
                a.prefs.v[7] = compact;
                for vertical in [0, 1] {
                    a.prefs.v[VERTICAL] = vertical;
                    for utility in [0, 1] {
                        a.prefs.v[UTILITY_RAIL] = utility;
                        let scene = super::super::render(&a, width, 510);
                        let [x, y, w, h] = scene.hits.iter().filter_map(|(r, op)| (*op == Act::Do(6)).then_some(*r))
                            .reduce(|_, _| panic!("duplicate downloads target")).unwrap();
                        assert!(y + h <= a.top());
                        let badge = scene.list.iter().find_map(|it| match it {
                            Item::Text(r, n, 10, _, _, _) if n == "1" && r[1] > y - 8 && r[0] >= x && r[0] < x + w => Some(*r),
                            _ => None,
                        }).expect("live download badge");
                        assert!(badge[0] + badge[2] <= x + w);
                        assert_eq!(scene.hits[scene.hit(x + w / 2, y + h / 2) as usize].1, Act::Do(6));
                    }
                }
            }
        }
        a.prefs.v[36] = 0;
        assert!(!super::super::render(&a, 660, 510).hits.iter().any(|(_,op)|*op == Act::Do(6)));
    }

    #[test]
    fn single_leading_shield_survives_focus_without_touching_url_edit_or_tail() {
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        a.prefs.v[34] = 1;
        let url = "https://github.com:8443/ABambony/noivard-browser/releases";
        a.tabs[0].link = Link::new("Release", url);
        a.tabs[0].live = true;
        a.address_title = Some((a.tab().id, Link::new("Release NOIVARD Browser", url)));
        a.tab_blocked = 7;
        for width in [660, 1176, 1866] {
            for compact in [0, 1] {
                a.prefs.v[7] = compact;
                for light in [0, 1] {
                    a.prefs.v[5] = light;
                    let mut previous = None;
                    for focus in [false, true] {
                        a.address_focus = focus;
                        let s = super::super::render(&a, width, 510);
                        let shields: Vec<_> = s.hits.iter()
                            .filter_map(|(r, op)| (*op == Act::Do(26)).then_some(*r)).collect();
                        assert_eq!(shields.len(), 1);
                        let [x, y, w, h] = shields[0];
                        assert!(x >= s.address[0] && x + w < s.address[0] + s.address[2] / 2);
                        assert_eq!(s.hits[s.hit(x + w / 2, y + h / 2) as usize].1, Act::Do(26));
                        assert!(!s.hits.iter().any(|(_, op)| matches!(op, Act::SwitchEngine | Act::Do(47))));
                        if let Some(before) = previous { assert_eq!(before, shields[0]); }
                        previous = Some(shields[0]);
                        let edit = s.input.unwrap().0;
                        for dpi in [96, 120, 144, 168, 192] {
                            let px = |n| (n * dpi + 48) / 96;
                            assert!(px(x) + px(w) < px(edit[0]));
                            for (_, r) in [Act::Star, Act::Do(46), Act::ClearAddress].into_iter()
                                .filter_map(|act| s.hits.iter().find(|(_, k)| *k == act).map(|(r, _)| (act, r)))
                            {
                                assert!(px(edit[0]) + px(edit[2]) < px(r[0]));
                            }
                        }
                        let end = |op| s.hits.iter().find_map(|(r, act)| (*act == op).then_some(r[0])).unwrap();
                        assert!(end(Act::Star) < end(Act::Split(None)));
                        assert!(end(Act::Split(None)) < end(Act::Do(6)));
                        assert!(end(Act::Do(6)) < end(Act::Do(21)));
                        if !focus { assert!(end(Act::Do(46)) < end(Act::Star)); }
                        if let Some(readout) = s.address_readout {
                            assert_eq!(readout.origin, "github.com:8443");
                            assert!(x + w < readout.origin_box[0]);
                        }
                        let has_activity = s.list.iter().any(|item| matches!(item,
                            Item::Box(r, 2, _) if *r == [x + w - 5, y + 2, 5, 5]
                        ));
                        assert_eq!(has_activity, !focus);
                        assert_eq!(a.tab().link.url, url);
                    }
                }
            }
        }
        for mode in 0..3 {
            a.address_focus = false;
            if mode == 0 { a.tabs[0].link.url.clear(); }
            if mode == 1 { a.open_panel(GENERAL); }
            if mode == 2 {
                a.select(0);
                a.tabs[0].link.url = url.into();
                a.prefs.v[34] = 0;
            }
            let s = super::super::render(&a, 1176, 510);
            assert!(!s.hits.iter().any(|(_, op)| *op == Act::Do(26)));
            assert!(s.hits.iter().any(|(_, op)| *op == Act::SwitchEngine));
        }
    }

    #[test]
    fn trailing_toolbar_rule_stays_between_complete_hit_slots_at_supported_dpi() {
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        a.tabs[0].link = Link::new("Example", "https://example.org/");
        a.prefs.v[32] = 1;
        a.prefs.v[34] = 1;
        a.prefs.v[UTILITY_RAIL] = 1;
        for w in [660, 1176] {
            for compact in [0, 1] {
                a.prefs.v[7] = compact;
                for light in [0, 1] {
                    a.prefs.v[5] = light;
                    a.address_focus = true;
                    a.sync_motion(w, 510, false);
                    let s = super::super::render(&a, w, 510);
                    let hit = |act| s.hits.iter().find(|r| r.1 == act).unwrap().0;
                    let menu = hit(Act::Do(21));
                    let split = hit(Act::Split(None));
                    let shield = hit(Act::Do(26));
                    let edit = s.input.unwrap().0;
                    let clear = hit(Act::ClearAddress);
                    let sep = s.list[..s.header.0].iter().find_map(|it| match it {
                        Item::Box(r, 0, _) if r[2] == 1 && r[3] == 12 && r[0] > w - 73 => Some(*r),
                        _ => None,
                    }).unwrap();
                    for dpi in [96, 120, 144, 168, 192] {
                        let px = |n| (n * dpi + 48) / 96;
                        assert!(px(split[0] + split[2]) <= px(sep[0]));
                        assert!(px(sep[0] + 1) <= px(menu[0]));
                        assert!(px(shield[0] + shield[2]) < px(split[0]));
                        assert!(px(edit[0]) + px(edit[2]) < px(clear[0]));
                        for (r, action) in [(menu, Act::Do(21)), (split, Act::Split(None)), (shield, Act::Do(26))] {
                            assert!(px(r[2]) >= px(24) && px(r[3]) >= px(24));
                            assert_eq!(s.hits[s.hit(r[0] + r[2] / 2, r[1] + r[3] / 2) as usize].1, action);
                        }
                        assert_eq!(sep[1] + sep[3] / 2, menu[1] + menu[3] / 2);
                    }
                }
            }
        }
    }

    #[test]
    fn continuous_native_frame_has_no_separate_seam_in_any_density_or_theme() {
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        a.tabs[0].link = Link::new("Origin", "https://example.org/");
        a.add(Link::new("Second", "https://second.example/"), true);
        for width in [660, 930, 1176] {
            for light in [0, 1] {
                a.prefs.v[5] = light;
                for theme in 0..4 {
                    a.prefs.v[6] = theme;
                    for compact in [0, 1] {
                        a.prefs.v[7] = compact;
                        a.sync_motion(width, 766, false);
                        let scene = super::super::render(&a, width, 766);
                        let m = metrics(&a);
                        let shell = shell_color(&a);
                        assert!(matches!(scene.list.first(),
                            Some(Item::Box(r, 0, c)) if *r == [0, 0, width, m.bottom] && *c == shell));
                        let full: Vec<_> = scene.list[..scene.header.0].iter().filter_map(|item| {
                            match item {
                                Item::Box(r, 0, c) if r[0] == 0 && r[2] == width => Some((*r,*c)),
                                _ => None,
                            }
                        }).collect();
                        assert_eq!(full.len(), 2, "one base plus the content divider");
                        assert_eq!(full[1].0, [0, m.bottom - 1, width, 1]);
                        let &(d, _) = scene.hits.iter().find(|(_, op)| *op == Act::Do(21)).unwrap();
                        let [x, y, w, h] = d;
                        assert_eq!(scene.hits[scene.hit(x + w / 2, y + h / 2) as usize].1, Act::Do(21));
                        for dpi in [96, 120, 144, 168, 192] {
                            let px = |n| (n * dpi + 48) / 96;
                            assert!(px(m.strip) < px(y));
                            assert!(px(y + h + 2) < px(a.top()));
                            assert!(px(m.strip) < px(m.bottom));
                        }
                    }
                }
            }
        }
    }
}
