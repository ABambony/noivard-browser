use super::*;
fn pill(s: &mut Scene, a: &App, p: &Ink, r: R, act: Act, ic: icons::Icon, label: &str) {
    let [x, y, w, h] = r;
    let k = a.motion.heat(act);
    s.hits.push((r, act));
    // Keep the editor discoverable even before hover; ordinary home links
    // stay visually quiet. Photos still get an opaque, legible surface.
    if act == Act::Customize {
        s.rect(r, 11, mix(p.panel, p.accent, 0.06 + 0.10 * k));
    } else {
        s.rect(r, 10, mix(p.panel, p.line, 0.10 + k * 0.24));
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
    let face = mix(p.panel, color, if link.is_some() { 0.033 } else { 0.065 });
    let radius = (h / 2).min(13);
    s.rect([x, y, w, h], radius, mix(face, color, heat * 0.14));

    let labels = a.prefs.v[42] != 0;
    let stacked = labels && h >= 40;
    let side = if stacked {
        (h - 25).clamp(15, 32)
    } else {
        (h - 14).clamp(14, 38)
    }
    .min(w - 8);
    let cx = x + w / 2;
    let cy = if stacked { y + (h - 20) / 2 } else { y + h / 2 };
    let icon = (side - 8).clamp(12, 26);
    if let Some(l) = link {
        if let Some(pic) = s.site_image(a, &l.url, [cx - icon / 2, cy - icon / 2, icon, icon]) {
            if a.prefs.v[5] == 1 && super::site_icon(&l.url) == Some("chatgpt") {
                s.rect([cx - 17, cy - 17, 34, 34], 9, mix(p.fg, p.well, 0.13));
            }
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
    if stacked {
        s.text([x + 5, y + h - 24, w - 10, 20], name, 13, 500, p.fg, true);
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
    let board = v[40] != 1;
    let tableau = v[40] == 2;
    let auto = if board {
        ((usable / 154).clamp(2, 6)).max((n + 2) / 3)
    } else {
        (usable / 100).clamp(4, 9)
    };
    let cols = [auto, 6, 8, 9][v[47]]
        .min((usable / 64).max(1))
        .min(n.max(1));
    let rows = (n + cols - 1) / cols;
    let cell_limit = if tableau { [108, 136, 156] } else if board { [100, 124, 144] } else { [83, 96, 108] };
    let cell = (usable / cols).min(cell_limit[v[41]]);
    // Centre the search and actual tile matrix independently. Empty columns
    // never drag six links to the left of a much wider address-like field.
    let grid_w = cols * cell;
    let grid_x = (w - grid_w) / 2;
    let sw = grid_w.max(620).min(720).min(usable);
    let x = (w - sw) / 2;
    let sh = if small { 46 } else { 58 };
    let tool_band = if n > 0 || v[44] != 0 {
        if small {
            44
        } else {
            52
        }
    } else {
        0
    };
    let available = (height - gap - 38 - gap).max(1);
    let ident = if v[43] == 0 { 0 } else if small { 38 } else { 48 };
    let ident = ident.min((available - sh - tool_band - rows * 37).max(0));
    let ideal = if tableau {
        [68, 84, 94][v[41]]
    } else if board {
        [64, 78, 88][v[41]]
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
    if ident >= 32 {
        let rise = ((1. - a.motion.reveal(0)) * 4.).round() as i32;
        let logo = if small { 20 } else { 25 };
        let ornament = v[6] == crate::studio_theme::TRICOLOR && !a.private && a.prefs.wallpaper.is_empty();
        let left = w / 2 - if ornament { 72 } else { 53 };
        if !a.prefs.wallpaper.is_empty() {
            s.rect([left - 8, head + (ident - 32) / 2 - 3, 120, 32], 12, p.panel);
        }
        s.list.push(Item::Image([left, head + rise + (ident - logo) / 2 - 4, logo, logo], "mark"));
        s.text([left + 33, head + rise - 4, 91, ident], "NOIVARD", 17, 600, p.fg, false);
        if ornament {
            let cy = head + rise + ident / 2 - 5;
            s.rect([left + 127, cy - 12, 1, 25], 0, mix(p.well, p.line, 0.63));
            let cx = left + 148;
            s.glyph(cx, cy - 3, if small { 21 } else { 26 }, icons::TWO_HEADED_EAGLE, p.accent);
            // Three small parallel bars under the ornament, not a background flag.
            let blue = if v[5] == 1 { 0x3565b0 } else { 0x6092e5 };
            let red = crate::studio_theme::for_app(a).mark;
            s.rect([cx - 7, cy + 11, 14, 8], 1, p.line);
            for (i, color) in [0xfafcff, blue, red].into_iter().enumerate() {
                s.rect([cx - 6, cy + 12 + i as i32 * 2, 12, 2], 0, color);
            }
        }
    }
    if v[8] > 0 && height >= 320 {
        let cx = w - gap - 156;
        let cy = t + gap + 1;
        if !a.prefs.wallpaper.is_empty() {
            s.rect([cx - 6, cy - 2, 163, 42], 11, p.panel);
        }
        // Optional date lives at the edge rather than breaking the centred logo/search.
        s.text([cx, cy, 151, 22], &a.time, 19, 500, p.fg, false);
        s.text([cx, cy + 22, 151, 17], &a.date, 12, 400, p.sub, false);
    }
    let bar_y = y + sh;
    if v[44] > 0 {
        let ex = w / 2 + 110;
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
    let fill = if v[5] == 1 { p.well } else { mix(p.panel, p.fg, 0.048) };
    let edge = mix(mix(fill, p.line, 0.53), p.accent, f);
    // A single one-DIP contrast edge, never a second outside glow.
    s.rect([x, y, sw, sh], radius, edge);
    s.rect([x + 1, y + 1, sw - 2, sh - 2], radius - 1, fill);
    let engine = Act::Do(34);
    let k = a.motion.heat(engine);
    s.hits.push(([x + 7, mid - 19, 53, 38], engine));
    if k > 0. {
        s.rect(
            [x + 8, mid - 17, 50, 34],
            11,
            mix(fill, p.line, k * 0.38),
        );
    }
    if v[0] == 0 {
        s.list
            .push(Item::Image([x + 17, mid - 10, 20, 20], "google"));
    } else {
        s.glyph(x + 27, mid, 20, icons::SEARCH, p.accent);
    }
    s.glyph(x + 47, mid, 13, icons::CHEVRON, p.sub);
    s.rect([x + 62, mid - 8, 1, 16], 0, mix(fill, p.line, 0.62));
    let button = [x + sw - 52, mid - 19, 43, 38];
    s.field = Some(([x + 75, mid - 11, sw - 137, 23], fill, p.fg));
    let go = a.motion.heat(Act::Go);
    s.hits.push((button, Act::Go));
    s.rect(button, 11, mix(fill, p.accent, 0.12 + 0.13 * go));
    s.glyph(button[0] + 21 + (go * 2.) as i32, mid, 19, icons::FORWARD, p.accent);
    let slot = |i: i32| {
        let row = i / cols;
        [
            grid_x + (i % cols) * cell + cell / 2,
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
            [cx - cell / 2 + 3, top + 2, cell - 6, (step - 6).max(1)]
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
            let b = [cx - cell / 2 + 3, top + 2, hit[2], hit[3]];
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
        let fill = mix(p.panel, p.accent, 0.075 + 0.13 * heat);
        s.rect([left, ty, tw, size], r, fill);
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
    let b = [w - 38 - gap, h - gap - 36, 38, 36];
    let hover = a.motion.heat(Act::Customize);
    s.rect(b, 10, mix(p.panel, p.accent, 0.06 + 0.12 * hover));
    s.hits.push((b, Act::Customize));
    s.glyph(b[0] + 19, b[1] + 18, 18, icons::SLIDERS, p.sub);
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
    let swatch_cols = if sheet.dock { 3 } else { 2 };
    let themes = crate::studio_theme::THEME_COUNT as i32;
    let swatch_rows = (themes + swatch_cols - 1) / swatch_cols;
    for i in 0..themes {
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
    fn original_ornament_is_only_an_opt_in_new_tab_accent() {
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        let has_ornament = |a: &App, w| super::super::render(a, w, 766).list.into_iter()
            .any(|item| matches!(item, Item::Glyph(_, path, _) if std::ptr::eq(path, icons::TWO_HEADED_EAGLE)));
        assert!(!has_ornament(&a, 1176));
        a.prefs.v[6] = crate::studio_theme::TRICOLOR;
        for width in [660, 1176] {
            for light in [0, 1] {
                a.prefs.v[5] = light;
                assert!(has_ornament(&a, width));
            }
        }
        a.prefs.wallpaper = "synthetic.jpg".into();
        assert!(!has_ornament(&a, 1176));
        a.prefs.wallpaper.clear();
        a.prefs.v[43] = 0;
        assert!(!has_ornament(&a, 1176));
        a.prefs.v[43] = 1;
        a.private = true;
        assert!(!has_ornament(&a, 1176));
        a.private = false;
        a.tabs[0].link = Link::new("Page", "https://example.test/");
        assert!(!has_ornament(&a, 1176));
        a.open_panel(LOOK);
        assert!(!has_ornament(&a, 1176));
    }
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
                            30 + usize::from(photo),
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
    fn start_search_has_one_focus_edge_and_grid_is_centred() {
        let mut app = App::new(Prefs::default(), false, PathBuf::new());
        for width in [660, 900, 1176, 1440] {
            for light in [0, 1] {
                app.prefs.v[5] = light;
                for shape in [0, 1, 2] {
                    app.prefs.v[40] = shape;
                    app.finder_focus = false;
                    app.sync_motion(width, 766, false);
                    let idle = super::super::render(&app, width, 766);
                    app.finder_focus = true;
                    app.sync_motion(width, 766, false);
                    let focused = super::super::render(&app, width, 766);
                    let [x,y,w,h] = focused.start_search.unwrap();
                    assert_eq!(idle.start_search, focused.start_search);
                    let outline = |scene: &Scene| scene.list.iter().find_map(|i|
                        match i { Item::Box(b, _, color) if *b == [x,y,w,h] => Some(*color), _ => None }).unwrap();
                    assert_ne!(outline(&idle), outline(&focused));
                    assert_eq!(outline(&focused), ink(&app).accent);
                    assert!(!focused.list.iter().any(|i| matches!(i, Item::Box([rx,ry,rw,rh],_,_)
                        if *rx < x && *ry < y && *rw > w && *rh > h && *rh <= h + 10)));
                    let left = app.rail(width);
                    assert!((2*x + w - width - left).abs() <= 1);
                    let first = focused.hits.iter().find(|(_, act)| *act == Act::Open(ADD, 0)).unwrap().0;
                    let last = focused.hits.iter().filter(|(r, op)| r[1] == first[1]
                        && matches!(op, Act::Open(ADD, _) | Act::Add)).map(|(r,_)| *r).last().unwrap();
                    assert!((first[0] + last[0] + last[2] - width - left).abs() <= 1);
                }
            }
        }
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
            // Use a narrow layout with enough pins to form a second row,
            // and require any partial row to stay on the matrix's left edge.
            let row2 = scene.hits.iter().filter(|(b, a)| b[1] > first[1]
                && matches!(a, Act::Open(ADD, _) | Act::Add)).map(|(b, _)| *b).next();
            if let Some(row2) = row2 {
                assert_eq!(first[0], row2[0]);
            }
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
