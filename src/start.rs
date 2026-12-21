use super::*;
fn pill(s: &mut Scene, a: &App, p: &Ink, r: R, act: Act, ic: icons::Icon, label: &str) {
    let [x, y, w, h] = r;
    let k = a.motion.heat(act);
    s.hits.push((r, act));
    // Keep the editor discoverable even before hover; ordinary home links
    // stay visually quiet. Photos still get an opaque, legible surface.
    if act == Act::Customize {
        s.rect(r, 10, p.line);
        s.rect(
            [x + 1, y + 1, w - 2, h - 2],
            9,
            mix(p.panel, p.accent, 0.05 + 0.11 * k),
        );
    } else if k > 0. || !a.prefs.wallpaper.is_empty() {
        s.rect(r, 10, mix(p.panel, p.line, k * 0.45));
    }
    s.glyph(x + 15, y + h / 2, 16, ic, mix(p.sub, p.accent, k));
    s.text([x + 29, y, w - 32, h], label, 13, 500, p.fg, false);
}
// The wide layout uses the same pinned links and actions as the icon grid.
// Paint may move a few DIPs; the caller keeps hit testing at the final slot.
fn board_card(s: &mut Scene, a: &App, p: &Ink, link: Option<&Link>, b: R, heat: f32, reveal: f32) {
    let [x, y, w, h] = b;
    let lift = if a.motion.enabled() { 2. * heat } else { 0. };
    let y = y + ((1. - reveal) * 7. - lift).round() as i32;
    let domain = link
        .and_then(|l| host(&l.url))
        .unwrap_or("")
        .trim_start_matches("www.");
    // Actual site icons keep their identity. Synthetic initials belong to the
    // browser surface, not a random site colour.
    let color = p.accent;
    let face = if link.is_some() {
        mix(p.panel, color, 0.07)
    } else {
        p.well
    };
    let radius = (h / 2).min(18);
    s.rect([x, y, w, h], radius, mix(p.line, color, 0.72 * heat));
    s.rect(
        [x + 1, y + 1, w - 2, h - 2],
        radius - 1,
        mix(face, color, heat * 0.08),
    );

    let labels = a.prefs.v[42] != 0;
    let side_by_side = labels && w >= 132 && h >= 38;
    let stacked = labels && !side_by_side && h >= 40;
    let side = if stacked {
        (h - 25).clamp(15, 32)
    } else {
        (h - 14).clamp(14, 38)
    }
    .min(w - 8);
    let cx = if side_by_side {
        x + 15 + side / 2
    } else {
        x + w / 2
    };
    let cy = if stacked { y + (h - 17) / 2 } else { y + h / 2 };
    if link.is_some() {
        s.rect(
            [cx - side / 2, cy - side / 2, side, side],
            (side / 3).min(11),
            mix(face, color, 0.16),
        );
    }
    let icon = (side - 8).clamp(12, 26);
    if let Some(l) = link {
        if let Some(pic) = s.site_image(a, &l.url, [cx - icon / 2, cy - icon / 2, icon, icon]) {
            s.list.push(pic);
        } else {
            let initial = l
                .label
                .chars()
                .next()
                .or_else(|| domain.chars().next())
                .unwrap_or('?')
                .to_uppercase()
                .to_string();
            s.text(
                [cx - side / 2, cy - side / 2, side, side],
                &initial,
                icon,
                600,
                color,
                true,
            );
        }
    } else {
        s.glyph(cx, cy, icon, icons::PLUS, color);
    }
    let name = link.map_or("Добавить", |l| {
        if l.label.is_empty() {
            domain
        } else {
            &l.label
        }
    });
    if side_by_side {
        let left = cx + side / 2 + 9;
        let width = x + w - left - 8;
        if !domain.is_empty() && h >= 48 && !name.eq_ignore_ascii_case(domain) {
            s.text([left, cy - 18, width, 21], name, 14, 600, p.fg, false);
            s.text([left, cy + 3, width, 16], domain, 11, 400, p.sub, false);
        } else {
            s.text([left, y, width, h], name, 13, 600, p.fg, false);
        }
    } else if stacked {
        s.text([x + 4, y + h - 20, w - 8, 17], name, 12, 500, p.fg, true);
    }
}

pub(super) fn home(s: &mut Scene, a: &App, w: i32, h: i32, t: i32, offset: i32) {
    let p = ink(a);
    let v = &a.prefs.v;
    let height = h - t;
    s.list.push(Item::Backdrop(
        [0, t, w, height],
        v[6],
        v[5] == 1,
        v[45],
        a.prefs.wallpaper.clone(),
        v[46],
    ));
    if !a.customize {
        return start_content(s, a, p, w, h, t, offset);
    }
    let sheet = HomeEditor::new(w, h, t);
    if sheet.dock {
        // Show the actual start renderer to the left, without a hidden native
        // edit or clickable shortcuts behind the customization surface.
        let first = s.hits.len();
        start_content(s, a, ink(a), sheet.bounds[0] - 12, h, t, offset);
        s.hits.truncate(first);
        if let Some((rect, ..)) = s.field.take() {
            s.text(
                rect,
                &format!("Найти в {} или ввести адрес", ENGINES[v[0]]),
                14,
                400,
                p.sub,
                false,
            );
        }
        s.start_search = None;
        let tag = [20, t + 16, 116, 25];
        s.rect(tag, 8, p.panel);
        s.text(tag, "Как выглядит", 12, 500, p.sub, true);
    }
    settings(s, a, &p, sheet);
}

fn start_content(s: &mut Scene, a: &App, p: Ink, w: i32, h: i32, t: i32, offset: i32) {
    let v = &a.prefs.v;
    let height = h - t;
    let small = height < 535;
    let gap = if small || w < 560 { 16 } else { 28 };
    let usable = (w - gap * 2).max(100);
    let n = if v[9] > 0 {
        (a.prefs.pins.len() + 1).min(MAX_PINS) as i32
    } else {
        0
    };
    let board = v[40] == 2;
    let auto = if board {
        ((usable / 154).clamp(2, 3)).max((n + 2) / 3)
    } else {
        (usable / 97).clamp(4, 9)
    };
    let cols = [auto, 6, 8, 9][v[47]].min((usable / 64).max(1));
    let rows = (n + cols - 1) / cols;
    let cell_limit = if board {
        [168, 204, 232]
    } else {
        [92, 104, 114]
    };
    let cell = (usable / cols).min(cell_limit[v[41]]);
    // Identity, search and links share a leading edge. The last partial row
    // starts there as well; moving or adding a tile never recentres its siblings.
    let sw = (cols * cell).max(432).min(usable);
    let x = (w - sw) / 2;
    let sh = if small { 48 } else { 56 };
    let tool_band = if n > 0 || v[44] != 0 {
        if small {
            37
        } else {
            49
        }
    } else {
        0
    };
    let available = (height - gap - 38 - gap).max(1);
    let ident = if v[43] == 0 && v[8] == 0 {
        0
    } else if small {
        45
    } else {
        63
    };
    let ident = ident.min((available - sh - tool_band - rows * 37).max(0));
    let ideal = if board {
        [58, 70, 82][v[41]]
    } else {
        [78, 91, 105][v[41]] - if v[42] == 0 { 18 } else { 0 }
    };
    let step = if rows == 0 {
        0
    } else {
        ((available - sh - tool_band - ident) / rows).clamp(1, ideal)
    };
    let total = ident + sh + tool_band + rows * step;
    let head = t + gap + (available - total).max(0) * 2 / 5;
    let y = head + ident;
    if ident >= 34 {
        if v[43] > 0 {
            let rise = ((1. - a.motion.reveal(0)) * 4.).round() as i32;
            // The name is type, not a downsampled picture: use the display cut
            // at the current Windows DPI and the current theme's text colour.
            let identity = [x, head + rise, (sw - 166).max(100), ident];
            if !a.prefs.wallpaper.is_empty() {
                s.rect([x - 4, head + (ident - 40) / 2, 142, 40], 11, p.panel);
            }
            s.text(
                identity,
                "Noivard",
                if small { 24 } else { 32 },
                600,
                p.fg,
                false,
            );
        }
        if v[8] > 0 {
            let cx = x + sw - 154;
            let cy = head + ident / 2 - 2;
            if !a.prefs.wallpaper.is_empty() {
                s.rect([cx - 6, cy - 19, 159, 38], 11, p.panel);
            }
            s.text([cx, cy - 19, 154, 22], &a.time, 18, 600, p.fg, false);
            s.text([cx, cy + 2, 154, 17], &a.date, 12, 400, p.sub, false);
        }
    }
    let bar_y = y + sh;
    if n > 0 && (sw >= 410 || v[44] == 0) {
        if !a.prefs.wallpaper.is_empty() {
            s.rect([x, bar_y + (tool_band - 28) / 2, 125, 28], 8, p.panel);
        }
        s.text(
            [x + 3, bar_y, 140, tool_band],
            "Быстрые ссылки",
            13,
            600,
            p.fg,
            false,
        );
    }
    if v[44] > 0 {
        let ex = x + sw;
        let ty = bar_y + (tool_band - 32) / 2;
        pill(
            s,
            a,
            &p,
            [ex - 217, ty, 128, 32],
            Act::Panel(READING),
            icons::READING,
            "Читать позже",
        );
        pill(
            s,
            a,
            &p,
            [ex - 86, ty, 86, 32],
            Act::Panel(SETS),
            icons::STACK,
            "Наборы",
        );
    }
    s.start_search = Some([x, y, sw, sh]);
    let f = a.motion.search_focus();
    let mid = y + sh / 2;
    let radius = (sh / 2).min(19);
    if f > 0. {
        s.rect(
            [x - 2, y - 2, sw + 4, sh + 4],
            radius + 2,
            mix(p.well, p.accent, 0.48 * f),
        );
    }
    s.rect([x, y, sw, sh], radius, mix(p.line, p.accent, f));
    s.rect([x + 1, y + 1, sw - 2, sh - 2], radius - 1, p.panel);
    let engine = Act::Do(34);
    let k = a.motion.heat(engine);
    s.hits.push(([x + 7, mid - 19, 53, 38], engine));
    if k > 0. {
        s.rect(
            [x + 8, mid - 18, 50, 36],
            18,
            mix(p.panel, p.line, k * 0.65),
        );
    }
    if v[0] == 0 {
        s.list
            .push(Item::Image([x + 17, mid - 10, 20, 20], "google"));
    } else {
        s.glyph(x + 27, mid, 20, icons::SEARCH, p.accent);
    }
    s.glyph(x + 47, mid, 13, icons::CHEVRON, p.sub);
    s.rect([x + 62, mid - 10, 1, 20], 0, p.line);
    s.field = Some(([x + 77, mid - 11, sw - 144, 23], p.panel, p.fg));
    let end = x + sw - sh / 2;
    let go = a.motion.heat(Act::Go);
    let radius = (sh - 18) / 2 + (go * 2.) as i32;
    s.hits.push(([end - 22, mid - 22, 44, 44], Act::Go));
    s.rect(
        [end - radius, mid - radius, radius * 2, radius * 2],
        radius,
        p.accent,
    );
    s.glyph(end + (go * 2.) as i32, mid, 21, icons::FORWARD, p.on);
    let slot = |i: i32| {
        let row = i / cols;
        [
            x + (i % cols) * cell + cell / 2,
            bar_y + tool_band + row * step,
        ]
    };

    for i in 0..n {
        let [cx, top] = slot(i);
        let link = a.prefs.pins.get(i as usize);
        let act = if link.is_some() {
            Act::Open(ADD, i as usize)
        } else {
            Act::Add
        };
        let hit = if board {
            [cx - cell / 2 + 4, top + 2, cell - 8, (step - 8).max(1)]
        } else {
            [cx - cell / 2 + 2, top - 2, cell - 4, step]
        };
        s.hits.push((hit, act));
        let [cx, top] = a.motion.position(i, slot);
        let target = a
            .pin_drag
            .is_some_and(|(_, x, y)| inside(hit, x - offset, y));
        let heat = if target { 1. } else { a.motion.heat(act) };
        let k = a.motion.reveal(i as usize + 1);
        if board {
            let b = [cx - cell / 2 + 4, top + 2, hit[2], hit[3]];
            board_card(s, a, &p, link, b, heat, k);
            continue;
        }
        let label = v[42] != 0;
        let max_side = (step - if label { 25 } else { 9 })
            .min(cell - 16)
            .min([44, 56, 66][v[41]]);
        let size = (max_side as f32 * (0.76 + 0.24 * k)).round() as i32;
        let cy = top + max_side / 2 + 3 + ((1. - k) * 16. - heat * 4.).round() as i32;
        let tw = size;
        let r = if v[40] == 1 {
            size / 2
        } else {
            (size * 3 / 10).min(19)
        };
        let left = cx - tw / 2;
        let ty = cy - size / 2;
        let fill = mix(p.panel, p.accent, 0.11 * heat);
        s.rect([left, ty + 2, tw, size], r, mix(p.well, p.line, 0.2));
        s.rect([left, ty, tw, size], r, mix(p.line, p.accent, heat));
        s.rect([left + 1, ty + 1, tw - 2, size - 2], r - 1, fill);
        let sz = (size / 2).clamp(16, 30) + (heat * 2.) as i32;
        if let Some(l) = link {
            if let Some(pic) = s.site_image(a, &l.url, [cx - sz / 2, cy - sz / 2, sz, sz]) {
                s.list.push(pic);
            } else {
                let letter = l
                    .label
                    .chars()
                    .next()
                    .unwrap_or('?')
                    .to_uppercase()
                    .to_string();
                s.text([left, ty, tw, size], &letter, sz - 1, 600, p.accent, true);
            }
        } else {
            s.glyph(cx, cy, sz, icons::PLUS, p.accent);
        }
        if label {
            let bx = cx - cell / 2 + 2;
            let by = ty + size + 5;
            if !a.prefs.wallpaper.is_empty() {
                let name = link.map_or("Добавить", |l| l.label.as_str());
                let len = (name.chars().count() as i32 * 8 + 16).clamp(38, cell - 10);
                s.rect([cx - len / 2, by - 1, len, 21], 10, p.panel);
            }
            s.text(
                [bx + 5, by, cell - 14, 19],
                link.map_or("Добавить", |l| &l.label),
                12,
                500,
                p.fg,
                true,
            );
        }
    }
    if let Some((i, x, y)) = a.pin_drag.filter(|_| !a.customize) {
        let x = x - offset;
        s.rect([x - 25, y - 25, 50, 50], 16, p.accent);
        s.rect([x - 23, y - 23, 46, 46], 14, p.panel);
        if let Some(icon) = a
            .prefs
            .pins
            .get(i)
            .and_then(|l| s.site_image(a, &l.url, [x - 12, y - 12, 24, 24]))
        {
            s.list.push(icon);
        } else {
            s.glyph(x, y, 21, icons::LINK, p.accent);
        }
    }
    if a.customize {
        return;
    }
    if a.private {
        pill(
            s,
            a,
            &p,
            [gap, h - gap - 36, 149, 36],
            Act::Panel(PRIV),
            icons::LOCK,
            "Приватность",
        );
    }
    pill(
        s,
        a,
        &p,
        [w - 142 - gap, h - gap - 36, 142, 36],
        Act::Customize,
        icons::SLIDERS,
        "Оформление",
    );
}

#[derive(Clone, Copy)]
struct HomeEditor {
    bounds: R,
    dock: bool,
}
impl HomeEditor {
    fn new(w: i32, h: i32, t: i32) -> Self {
        let room = h - t;
        let dock = w >= 1070 && room >= 638;
        let gap = if dock { 18 } else { 8 };
        let width = if dock { 406 } else { (w - 2 * gap).min(746) };
        let height = (room - 2 * gap).min(if dock { 606 } else { 418 });
        let x = if dock {
            w - width - gap
        } else {
            (w - width) / 2
        };
        let y = if dock {
            t + gap
        } else {
            t + (room - height) / 2
        };
        Self {
            bounds: [x, y, width, height],
            dock,
        }
    }
}

struct HomeControls<'a> {
    a: &'a App,
    p: &'a Ink,
    row: i32,
}
impl HomeControls<'_> {
    fn section(&self, s: &mut Scene, x: i32, y: i32, w: i32, label: &str) {
        s.text([x, y, w, 22], label, 14, 600, self.p.fg, false);
    }
    fn button(
        &self,
        s: &mut Scene,
        [x, y, w, h]: R,
        label: &str,
        act: Act,
        icon: Option<icons::Icon>,
        primary: bool,
    ) {
        let p = self.p;
        let k = self.a.motion.heat(act);
        let ink = if primary { p.on } else { p.fg };
        s.hits.push(([x, y, w, h], act));
        s.rect(
            [x, y, w, h],
            9,
            if primary {
                mix(p.accent, p.fg, 0.11 * k)
            } else {
                mix(p.well, p.accent, 0.045 + 0.12 * k)
            },
        );
        if let Some(icon) = icon {
            s.glyph(x + 14, y + h / 2, 14, icon, ink);
            s.text([x + 25, y, w - 29, h], label, 12, 600, ink, false);
        } else {
            s.text([x + 3, y, w - 6, h], label, 13, 600, ink, true);
        }
    }
    fn options(&self, s: &mut Scene, [x, y, w, _]: R, title: &str, id: usize, options: &[&str]) {
        let row = self.row;
        let p = self.p;
        let label_w = if w < 281 { 65 } else { 76 };
        s.text([x, y, label_w, row], title, 12, 500, p.sub, false);
        let left = x + label_w;
        let unit = w - label_w;
        for (i, label) in options.iter().enumerate() {
            let l = left + unit * i as i32 / options.len() as i32;
            let r = left + unit * (i + 1) as i32 / options.len() as i32 - 2;
            let b = [l, y + 1, r - l, row - 2];
            let act = Act::Style(id, i);
            let active = self.a.prefs.v[id] == i;
            let heat = self.a.motion.heat(act);
            s.hits.push((b, act));
            s.rect(
                b,
                7,
                if active {
                    p.accent
                } else {
                    mix(p.well, p.accent, heat * 0.14)
                },
            );
            s.text(
                [l + 1, y, r - l - 2, row],
                label,
                12,
                if active { 600 } else { 400 },
                if active { p.on } else { p.fg },
                true,
            );
        }
    }
    fn toggle(&self, s: &mut Scene, [x, y, w, _]: R, label: &str, id: usize) {
        let row = self.row;
        let p = self.p;
        let on = self.a.prefs.v[id] != 0;
        let act = Act::Style(id, 1 - usize::from(on));
        let heat = self.a.motion.heat(act);
        let b = [x, y, w, row - 1];
        s.hits.push((b, act));
        if heat > 0. {
            s.rect(b, 8, mix(p.panel, p.accent, 0.10 * heat));
        }
        s.text([x + 2, y, w - 49, row], label, 13, 500, p.fg, false);
        let [track_x, track_y] = [x + w - 37, y + (row - 16) / 2];
        let rail = if on { p.accent } else { p.line };
        s.rect([track_x, track_y, 34, 16], 8, rail);
        let knob = if on { p.on } else { p.sub };
        s.rect(
            [track_x + 2 + if on { 18 } else { 0 }, track_y + 2, 12, 12],
            6,
            knob,
        );
    }
    fn swatch(&self, s: &mut Scene, [x, y, w, h]: R, theme: usize) {
        let v = &self.a.prefs.v;
        let p = self.p;
        let selected = v[6] == theme && self.a.prefs.wallpaper.is_empty();
        let act = Act::Style(6, theme);
        let sample = crate::studio_theme::for_mode(v[5] == 1, theme, self.a.private);
        s.hits.push(([x, y, w, h], act));
        s.rect(
            [x, y, w, h],
            8,
            if selected {
                p.accent
            } else {
                mix(p.line, p.accent, 0.50 * self.a.motion.heat(act))
            },
        );
        s.rect([x + 1, y + 1, w - 2, h - 2], 7, sample.panel);
        s.rect([x + 6, y + (h - 13) / 2, 13, 13], 4, sample.mark);
        if selected {
            s.glyph(x + 12, y + h / 2, 11, icons::DONE, sample.on_accent);
        }
        s.text(
            [x + 24, y, w - 26, h],
            crate::studio_theme::theme_name(v[5] == 1, theme),
            12,
            if selected { 600 } else { 400 },
            sample.text,
            false,
        );
    }
}

fn settings(s: &mut Scene, a: &App, p: &Ink, sheet: HomeEditor) {
    let [x, y, w, h] = sheet.bounds;
    let left = x + 16;
    let margin = 16;
    let inner = w - 2 * margin;
    let body = y + 48;
    let row = if sheet.dock {
        28
    } else {
        ((h - 139) / 8).clamp(23, 29)
    };
    let c = HomeControls { a, p, row };
    let gap = 18;
    let col_w = if sheet.dock { inner } else { (inner - gap) / 2 };
    let v = &a.prefs.v;
    let has_photo = !a.prefs.wallpaper.is_empty();
    s.rect(sheet.bounds, 18, p.line);
    s.rect([x + 1, y + 1, w - 2, h - 2], 17, p.panel);
    s.text(
        [left, y + 8, w - 139, 33],
        "Оформление стартовой",
        if sheet.dock { 21 } else { 23 },
        600,
        p.fg,
        false,
    );
    c.button(
        s,
        [x + w - 105, y + 10, 88, 30],
        "Готово",
        Act::Customize,
        Some(icons::DONE),
        true,
    );
    s.rect([left, y + 43, inner, 1], 0, p.line);

    c.section(s, left, body, col_w, "Фон");
    let swatch_y = body + 23;
    let swatch_step = 28;
    let swatch_cols = 2;
    let swatch_rows = 4 / swatch_cols;
    for i in 0..4 {
        let j = i % swatch_cols;
        let l = left + col_w * j / swatch_cols;
        let r = left + col_w * (j + 1) / swatch_cols - 4;
        c.swatch(
            s,
            [
                l,
                swatch_y + (i / swatch_cols) * swatch_step,
                r - l,
                swatch_step - 3,
            ],
            i as usize,
        );
    }
    let fy = swatch_y + swatch_rows * swatch_step;
    c.button(
        s,
        [left, fy + 1, col_w, row - 2],
        if has_photo {
            "Заменить фото…"
        } else {
            "Выбрать своё фото…"
        },
        Act::Photo,
        Some(icons::FOLDER),
        false,
    );
    c.options(
        s,
        [left, fy + row, col_w, row],
        "Интерфейс",
        5,
        &["Тёмный", "Светлый"],
    );
    let (tone_name, tone) = if has_photo {
        ("Тон фото", 46)
    } else {
        ("Рисунок", 45)
    };
    c.options(
        s,
        [left, fy + 2 * row, col_w, row],
        tone_name,
        tone,
        OPTS[tone].2,
    );
    c.button(
        s,
        [left, fy + 3 * row + 1, col_w, row - 2],
        &format!("Поисковик: {}", ENGINES[v[0]]),
        Act::Do(34),
        Some(icons::SEARCH),
        false,
    );
    c.toggle(
        s,
        [left, fy + 4 * row, col_w, row],
        "Анимация интерфейса",
        39,
    );

    let (right, show_y) = if sheet.dock {
        (left, fy + 5 * row + 5)
    } else {
        (left + col_w + gap, body)
    };
    c.section(s, right, show_y, col_w, "Что показывать");
    let group = show_y + 22;
    for (i, (label, id)) in [
        ("Часы и дата", 8),
        ("Быстрые ссылки", 9),
        ("Надпись Noivard", 43),
        ("Чтение и наборы", 44),
    ]
    .into_iter()
    .enumerate()
    {
        c.toggle(s, [right, group + i as i32 * row, col_w, row], label, id);
    }
    let links_y = group + 4 * row + 4;
    c.section(s, right, links_y, col_w, "Ярлыки");
    let links = links_y + 22;
    c.options(
        s,
        [right, links, col_w, row],
        "Вид",
        40,
        &["Плитки", "Круги", "Карточки"],
    );
    c.options(
        s,
        [right, links + row, col_w, row],
        "Размер",
        41,
        OPTS[41].2,
    );
    c.options(
        s,
        [right, links + 2 * row, col_w, row],
        "В ряду",
        47,
        OPTS[47].2,
    );
    c.toggle(
        s,
        [right, links + 3 * row, col_w, row],
        "Подписи ярлыков",
        42,
    );

    let foot = y + h - 39;
    s.rect([left, foot - 5, inner, 1], 0, p.line);
    c.button(
        s,
        [left, foot, 176, 29],
        "Сбросить оформление",
        Act::ResetStart,
        Some(icons::RELOAD),
        false,
    );
    c.button(
        s,
        [x + w - margin - 122, foot, 122, 29],
        "Все настройки",
        Act::Panel(LOOK),
        Some(icons::SLIDERS),
        false,
    );
}

#[cfg(test)]
mod alignment_tests {
    use super::*;
    #[test]
    fn home_appearance_keeps_actions_inside_both_editor_sizes_and_has_no_hidden_clicks() {
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        a.customize = true;
        a.time = "12:34".into();
        let mut wide = false;
        let mut compact = false;
        for (w, h) in [
            (660, 510),
            (660, 495),
            (900, 560),
            (1060, 820),
            (1280, 790),
            (1920, 1080),
        ] {
            for rail in [0, 1] {
                for light in [0, 1] {
                    for photo in [false, true] {
                        a.prefs.v[VERTICAL] = rail;
                        a.prefs.v[5] = light;
                        a.prefs.v[10] = 1;
                        a.prefs.wallpaper = if photo {
                            "synthetic-photo.jpg".into()
                        } else {
                            String::new()
                        };
                        a.sync_motion(w, h, false);
                        let scene = super::super::render(&a, w, h);
                        let dx = a.rail(w);
                        let editor = HomeEditor::new(w - dx, h, a.top());
                        wide |= editor.dock;
                        compact |= !editor.dock;
                        let [sx, sy, sw, sh] = editor.bounds;
                        let clip = [sx + dx, sy, sw, sh];
                        let items: Vec<_> = scene
                            .hits
                            .iter()
                            .copied()
                            .filter(|(_, a)| {
                                matches!(
                                    a,
                                    Act::Style(..)
                                        | Act::Customize
                                        | Act::Photo
                                        | Act::ResetStart
                                        | Act::Panel(LOOK)
                                        | Act::Do(34)
                                )
                            })
                            .collect();
                        assert_eq!(
                            items.len(),
                            29 + usize::from(photo),
                            "{w}×{h}, rail={rail} light={light} photo={photo}"
                        );
                        for (i, (r, act)) in items.iter().copied().enumerate() {
                            let [x, y, rw, rh] = r;
                            assert!(
                                rw > 0
                                    && rh > 0
                                    && x >= clip[0]
                                    && x + rw <= clip[0] + sw
                                    && y >= sy
                                    && y + rh <= sy + sh,
                                "{w}×{h}, {r:?} {act:?} outside {clip:?}"
                            );
                            for &([x2, y2, w2, h2], act2) in &items[i + 1..] {
                                assert!(
                                    x >= x2 + w2 || x + rw <= x2 || y >= y2 + h2 || y + rh <= y2,
                                    "{w}×{h}, {act:?} overlaps {act2:?}"
                                );
                            }
                            assert_eq!(
                                scene.hits[scene.hit(x + rw / 2, y + rh / 2) as usize].1,
                                act
                            );
                        }
                        assert!(scene.field.is_none() && scene.start_search.is_none());
                        assert!(!scene
                            .hits
                            .iter()
                            .any(|(_, a)| matches!(a, Act::Open(ADD, _) | Act::Add | Act::Go)));
                        assert_eq!(
                            scene
                                .list
                                .iter()
                                .any(|i| matches!(i,Item::Text(_,v,..) if v=="12:34")),
                            editor.dock
                        );
                        assert_eq!(
                            scene.list.iter().any(
                                |i| matches!(i,Item::Text(_,v,..) if v.starts_with("Найти в "))
                            ),
                            editor.dock
                        );
                        assert!(items
                            .iter()
                            .any(|(_, a)| *a == Act::Style(if photo { 46 } else { 45 }, 0)));
                        assert!(!items
                            .iter()
                            .any(|(_, a)| *a == Act::Style(if photo { 45 } else { 46 }, 0)));
                    }
                }
            }
        }
        assert!(wide && compact);
    }

    #[test]
    fn a_partial_row_shares_its_first_slot_and_native_search_stays_between_controls() {
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        a.prefs.pins.pop();
        for (w, h) in [(660, 510), (900, 660), (1280, 790), (1920, 1080)] {
            a.sync_motion(w, h, false);
            let scene = super::super::render(&a, w, h);
            let r = |act| scene.hits.iter().find(|(_, op)| *op == act).unwrap().0;
            let first = r(Act::Open(ADD, 0));
            let row2 = r(Act::Open(ADD, 3));
            assert!(row2[1] > first[1]);
            assert_eq!(first[0], row2[0]);
            let outer = scene.start_search.unwrap();
            let (edit, _, _) = scene.field.unwrap();
            let engine = r(Act::Do(34));
            let submit = r(Act::Go);
            for dpi in [96, 120, 144, 168, 192] {
                let px = |n| (n * dpi + 48) / 96;
                assert!(px(edit[0]) > px(engine[0]) + px(engine[2]));
                assert!(px(edit[0]) + px(edit[2]) < px(submit[0]));
                assert!(px(edit[1]) > px(outer[1]));
                assert!(px(edit[1]) + px(edit[3]) < px(outer[1] + outer[3]));
            }
            for act in [Act::Add, Act::Panel(SETS), Act::Customize] {
                let b = r(act);
                let at = scene.hit(b[0] + b[2] / 2, b[1] + b[3] / 2);
                assert_eq!(scene.hits[at as usize].1, act);
            }
        }
    }
}
