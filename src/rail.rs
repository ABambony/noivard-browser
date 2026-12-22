use super::*;

pub(super) fn shift_home(s: &mut Scene, dx: i32, (list, hits): (usize, usize)) {
    for item in &mut s.list[list..] {
        let r = match item {
            Item::Clip(_) | Item::EndClip => continue,
            Item::Backdrop(r, ..)
            | Item::Image(r, _)
            | Item::Glyph(r, ..)
            | Item::Box(r, ..)
            | Item::Text(r, ..)
            | Item::SettingsText(r, ..) => r,
            #[cfg(windows)]
            Item::Favicon(r, ..) => r,
        };
        r[0] += dx
    }
    for (b, _) in &mut s.hits[hits..] {
        b[0] += dx
    }
    if let Some((r, _, _)) = s.field.as_mut() {
        r[0] += dx
    }
    if let Some(r) = s.start_search.as_mut() {
        r[0] += dx
    }
}
pub(super) fn render(
    s: &mut Scene,
    a: &App,
    w: i32,
    h: i32,
    [ink, dim, base, field, accent, active, bg]: [C; 7],
) {
    let top = a.top();
    let width = a.vertical_rail(w);
    let thin = width == 54;
    let count = a.visible_tabs().count();
    s.rect([0, top, width, h - top], 0, base);
    s.rect([width - 1, top, 1, h - top], 0, bg);
    if !thin {
        s.text(
            [16, top + 7, width - 80, 32],
            &format!("Вкладки   {}", count),
            14,
            600,
            ink,
            false,
        )
    }
    if w >= 900 && (a.pair().is_none() || w >= 1060) {
        s.icon([width - 43, top + 7, 32, 32], Act::Collapse, a, dim)
    } else {
        s.icon([10, top + 7, 32, 32], Act::Panel(TABS), a, dim)
    }
    let cap = a.capacity(w, h);
    let start = a.rail_offset(w, h);
    for (j, i) in a.visible_tabs().skip(start).take(cap).enumerate() {
        let tab = &a.tabs[i];
        let y = top + 44 + j as i32 * 38;
        let b = [7, y, width - 14, 34];
        if i == a.at {
            s.rect(b, 14, active)
        }
        s.hitbox(b, Act::Tab(i), a);
        if i == a.at {
            s.rect([7, y + 8, 3, 18], 2, crate::studio_theme::for_app(a).mark)
        }
        let col = if i == a.at { ink } else { dim };
        if tab.muted || tab.playing {
            s.hits.push(([15, y + 5, 24, 24], Act::Mute(i)));
            s.glyph(
                27,
                y + 17,
                18,
                if tab.muted {
                    icons::MUTED
                } else {
                    icons::AUDIO
                },
                col,
            )
        } else if let Some(page) = service_page(&tab.link.url) {
            s.glyph(27, y + 17, 17, super::page_icon(page), col)
        } else if let Some(item) = s.site_image(a, &tab.link.url, [19, y + 9, 16, 16]) {
            s.list.push(item)
        } else if tab.link.url.is_empty() {
            s.list.push(Item::Image([18, y + 9, 18, 16], "mark"))
        } else {
            let name = host(&tab.link.url)
                .unwrap_or("·")
                .trim_start_matches("www.")
                .chars()
                .take(1)
                .collect::<String>()
                .to_uppercase();
            s.rect([17, y + 7, 20, 20], 6, field);
            s.text([17, y + 7, 20, 20], &name, 12, 600, col, true)
        }
        if tab.busy {
            s.rect([33, y + 4, 6, 6], 3, accent)
        }
        let group = tab.group.and_then(|id| a.group_name(id).map(|n| (id, n)));
        if let Some((id, _)) = group {
            s.rect([12, y + 25, 8, 3], 2, tab_groups::swatch(id, a.prefs.v[5] == 1));
        }
        if !thin {
            s.text(
                [46, y, width - 91, 34],
                &tab.link.label,
                13,
                crate::typography::tab_weight(i == a.at),
                col,
                false,
            );
            if tab.pinned && i != a.at {
                s.glyph(width - 25, y + 17, 16, icons::PIN, accent)
            } else {
                s.icon([width - 38, y + 5, 24, 24], Act::Close(i), a, dim)
            }
        }
    }
    let y = h - 119;
    let b = [8, y, width - 16, 34];
    s.rect(b, 9, field);
    s.hitbox(b, Act::New, a);
    s.glyph(27, y + 17, 18, icons::PLUS, ink);
    if !thin {
        s.text(
            [46, y, width - 62, 34],
            "Новая вкладка",
            13,
            500,
            ink,
            false,
        )
    }
    if cap < count && !thin {
        let y = y - 27;
        s.rect([18, y + 9, width - 36, 3], 2, field);
        let travel = width - 36;
        s.rect(
            [
                18 + travel * start as i32 / count as i32,
                y + 9,
                (travel * cap as i32 / count as i32).max(4),
                3,
            ],
            2,
            dim,
        );
    }
    for (j, (p, icon, title)) in [
        (READING, icons::READING, "Список чтения"),
        (SETS, icons::STACK, "Наборы вкладок"),
    ]
    .into_iter()
    .enumerate()
    {
        let y = h - 78 + 36 * j as i32;
        s.hitbox([8, y, width - 16, 34], Act::Panel(p), a);
        s.glyph(27, y + 17, 18, icon, dim);
        if !thin {
            s.text([46, y, width - 60, 34], title, 13, 400, ink, false)
        }
    }
}

pub(super) fn utilities(s: &mut Scene, a: &App, w: i32, h: i32) {
    let width = a.utility_rail(w);
    if width == 0 { return; }
    let y = a.top() - if a.prefs.v[10] != 0 { 30 } else { 0 };
    render_utility(s, a, [0, y, width, h - y], false);
}

pub(super) fn utility_overlay(s: &mut Scene, a: &App, bounds: R) {
    render_utility(s, a, bounds, true);
}

fn render_utility(s: &mut Scene, a: &App, [x, y, width, height]: R, hover: bool) {
    let h = y + height;
    let p = crate::studio_theme::for_app(a);
    let ink = ink(a);
    let face = crate::ui::chrome::shell_color(a);
    s.rect([x, y, width, h-y], 0, face);
    s.rect([width - 1, y, 1, h-y], 0, mix(face, p.line, 0.46));
    s.list.push(Item::Image([16, y + 13, 20, 20], "mark"));
    s.rect([15, y + 47, width - 30, 1], 0, mix(face, p.line, 0.48));
    let mut at = y + if height < 440 { 52 } else { 60 };
    let mut previous = 0;
    for (group, pref, action, icon) in [
        (1, Some(38), Act::Home, icons::HOME),
        (1, Some(LIBRARY_BUTTON), Act::LibraryMenu, icons::LIBRARY),
        (2, Some(35), Act::Panel(BOOK), icons::BOOKMARK),
        (2, None, Act::Panel(HIST), icons::HISTORY),
        (3, Some(33), Act::Panel(READING), icons::READING),
        (3, None, Act::Panel(SETS), icons::STACK),
    ] {
        if pref.is_some_and(|i| a.prefs.v[i] == 0) { continue; }
        if a.private && matches!(action, Act::Panel(BOOK | HIST | READING | SETS)) { continue; }
        if previous != 0 && group != previous {
            s.rect([15, at + 2, width - 30, 1], 0, mix(face, p.line, 0.52));
            at += if height < 440 { 8 } else { 13 };
        }
        previous = group;
        let active = match action {
            Act::Panel(page) => a.page == Some(page),
            Act::Home => a.home(),
            _ => false,
        };
        let b = [8, at, width - 16, 34];
        if active {
            s.rect(b, 9, mix(face, p.accent, 0.14));
            s.rect([0, at + 7, 3, 20], 2, p.mark);
        }
        hub::icon(s, a, &ink, b, action, icon, if active { p.accent } else { p.soft });
        at += 36;
    }
    // In the minimum-height window all utility rows and both bottom
    // actions remain independently hittable.
    let pin = [8, h - 86, width - 16, 34];
    hub::icon(s, a, &ink, pin, Act::UtilityRailMode(if hover { 1 } else { 2 }),
        icons::PIN, if hover { p.soft } else { p.accent });
    let b = [8, h - 46, width - 16, 34];
    hub::icon(s, a, &ink, b, Act::Panel(GENERAL), icons::SLIDERS, p.soft);
}

pub(super) fn panes(
    s: &mut Scene,
    a: &App,
    pair: [usize; 2],
    w: i32,
    h: i32,
    [ink, dim, base, field, accent, active, _]: [C; 7],
) {
    let x = a.divider(w);
    let y = a.top() + a.suggestions.height();
    let rail = a.rail(w);
    let gap = workspace::GAP;
    s.rect([rail, y, w - rail, workspace::BAR], 0, base);
    for (i, id) in pair.into_iter().enumerate() {
        let Some((index, t)) = a.tabs.iter().enumerate().find(|(_, t)| t.id == id) else {
            continue;
        };
        let left = if i == 0 { rail + 6 } else { x + 23 };
        let right = if i == 0 { x - 23 } else { w - 40 };
        let b = [left, y + 3, right - left, 29];
        if id == a.tab().id {
            s.rect(b, 12, active);
            s.rect(
                [left, y + 33, right - left, 2],
                1,
                crate::studio_theme::for_app(a).mark,
            )
        }
        s.hitbox(b, Act::Tab(index), a);
        if let Some(item) = s.site_image(a, &t.link.url, [left + 10, y + 10, 15, 15]) {
            s.list.push(item)
        } else {
            s.glyph(left + 17, y + 17, 16, icons::DOCUMENT, dim)
        }
        let site = icon_origin(&t.link.url).unwrap_or("");
        s.text(
            [left + 33, y + 3, right - left - 39, 29],
            site,
            12,
            500,
            if id == a.tab().id { ink } else { dim },
            false,
        );
    }
    s.icon([x - 17, y + 2, 34, 30], Act::Swap, a, ink);
    let close = [w - 36, y + 3, 30, 28];
    s.hitbox(close, Act::Split(None), a);
    s.glyph(w - 21, y + 17, 16, icons::CLOSE, dim);
    let y = y + workspace::BAR;
    let gutter = [x - gap / 2, y, gap, (h - y).max(1)];
    s.rect(gutter, 0, base);
    s.hitbox(gutter, Act::Divider, a);
    s.rect(
        [x - 2, (h + y) / 2 - 20, 4, 40],
        2,
        if a.hover == s.hits.len() as i32 - 1 {
            accent
        } else if field == 0x141416 {
            0x64646e
        } else {
            dim
        },
    );
}
