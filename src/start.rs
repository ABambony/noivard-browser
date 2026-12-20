//! New tab composition in logical pixels. Live customization changes the
//! same preferences as the Appearance page without leaving the tab.
use super::*;
use crate::motion::mix;
struct Ink {
    fg: C,
    sub: C,
    panel: C,
    line: C,
    accent: C,
    on: C,
    well: C,
}
fn ink(a: &App) -> Ink {
    let theme = a.prefs.v[6];
    if a.prefs.v[5] == 1 {
        Ink {
            fg: 0x1b2035,
            sub: 0x424d6a,
            panel: 0xffffff,
            line: 0xcbd2e4,
            accent: if a.private {
                0x7348bd
            } else {
                [0x006da4, 0xb94324, 0x435bce, 0x435bce][theme]
            },
            on: 0xffffff,
            well: 0xeff2fa,
        }
    } else {
        Ink {
            fg: 0xf6f7ff,
            sub: 0xc2c8dc,
            panel: 0x262936,
            line: 0x454b60,
            accent: if a.private {
                0xd5b3ff
            } else {
                [0x86dafa, 0xffae85, 0xabbcff, 0xabbcff][theme]
            },
            on: 0x151a30,
            well: 0x191c27,
        }
    }
}
fn pill(s: &mut Scene, a: &App, p: &Ink, r: R, act: Act, ic: icons::Icon, label: &str) {
    let [x, y, w, h] = r;
    let k = a.motion.heat(act);
    let dy = (k * 2.).round() as i32;
    s.hits.push((r, act));
    s.rect([x, y - dy, w, h], h / 2, mix(p.line, p.accent, k));
    s.rect(
        [x + 1, y + 1 - dy, w - 2, h - 2],
        h / 2 - 1,
        mix(p.panel, p.accent, k * 0.1),
    );
    s.glyph(x + 20, y + h / 2 - dy, 17, ic, mix(p.sub, p.accent, k));
    s.text([x + 35, y - dy, w - 43, h], label, 13, 500, p.fg, false);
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
    if a.customize {
        return settings(s, a, &p, w, h, t);
    }
    let small = height < 535;
    let gap = if small { 14 } else { 24 };
    let top = t + gap;
    if v[44] > 0 {
        pill(
            s,
            a,
            &p,
            [gap, top, 138, 36],
            Act::Panel(READING),
            icons::READING,
            "Читать позже",
        );
        pill(
            s,
            a,
            &p,
            [gap + 146, top, 99, 36],
            Act::Panel(SETS),
            icons::STACK,
            "Наборы",
        );
    }
    if v[8] > 0 {
        let x = w - gap - 170;
        if !a.prefs.wallpaper.is_empty() {
            s.rect([x - 4, top - 6, 178, 61], 18, p.panel);
        }
        s.text([x, top - 5, 170, 34], &a.time, 27, 500, p.fg, true);
        s.text([x, top + 27, 170, 19], &a.date, 12, 400, p.sub, true);
    }
    let n = if v[9] > 0 {
        (a.prefs.pins.len() + 1).min(MAX_PINS) as i32
    } else {
        0
    };
    let cols = [(w / 97).clamp(6, 9), 6, 8, 9][v[47]].min(((w - 28) / 76).max(6));
    let rows = (n + cols - 1) / cols;
    let cell = ((w - 32) / cols).min([92, 104, 114][v[41]]);
    let sh = if small { 50 } else { 60 };
    let margin = if small { 14 } else { 26 };
    let avail = height - if small { 122 } else { 152 };
    let logo_h = if v[43] == 0 || avail - sh - margin - rows * 60 < 60 {
        0
    } else {
        (avail - sh - margin - rows * 64).clamp(54, if small { 82 } else { 116 })
    };
    let step = if rows == 0 {
        0
    } else {
        ((avail - sh - margin - logo_h) / rows)
            .min([82, 96, 108][v[41]] - if v[42] == 0 { 20 } else { 0 })
    };
    let total = logo_h + sh + margin + step * rows;
    let y = t + (height - total) / 2 + logo_h + if small { 5 } else { -5 };
    let phase = a.motion.reveal(0);
    if logo_h > 0 {
        let logo = ((logo_h - 6) * 3).min(w / 2);
        let width = (logo as f32 * (0.88 + 0.12 * phase)) as i32;
        let mid = y - logo_h / 2 - 5 + ((1. - phase) * 13.) as i32;
        s.list.push(Item::Image(
            [(w - width) / 2, mid - width / 6, width, width / 3],
            if v[5] == 1 && cfg!(windows) {
                "word-ink"
            } else {
                "word"
            },
        ));
    }
    let sw = (w - 70).min(660);
    let x = (w - sw) / 2;
    let f = a.motion.search_focus();
    let mid = y + sh / 2;
    let rim = 2 + (f * 3.).round() as i32;
    s.rect(
        [x - rim, y - rim, sw + 2 * rim, sh + 2 * rim],
        sh / 2 + rim,
        mix(p.well, p.accent, 0.16 + f * 0.16),
    );
    s.rect([x, y, sw, sh], sh / 2, mix(p.line, p.accent, f));
    s.rect([x + 1, y + 1, sw - 2, sh - 2], sh / 2 - 1, p.panel);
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
        let per = (n - row * cols).min(cols);
        [
            w / 2 - per * cell / 2 + (i % cols) * cell + cell / 2,
            y + sh + margin + row * step,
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
        let hit = [cx - cell / 2 + 2, top - 2, cell - 4, step];
        s.hits.push((hit, act));
        let [cx, top] = a.motion.position(i, slot);
        let target = a
            .pin_drag
            .is_some_and(|(_, x, y)| inside(hit, x - offset, y));
        let heat = if target { 1. } else { a.motion.heat(act) };
        let k = a.motion.reveal(i as usize + 1);
        let label = v[42] != 0;
        let max_side = (step - if label { 25 } else { 9 })
            .min(cell - 16)
            .min([44, 56, 66][v[41]]);
        let size = (max_side as f32 * (0.76 + 0.24 * k)).round() as i32;
        let cy = top + max_side / 2 + 3 + ((1. - k) * 16. - heat * 4.).round() as i32;
        let tw = if v[40] == 2 { cell - 11 } else { size };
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
                let hue = l
                    .url
                    .bytes()
                    .fold(0usize, |h, c| h.wrapping_mul(31).wrapping_add(c as usize))
                    % 5;
                let c = if v[5] == 1 {
                    [0x175cba, 0x0d715c, 0x9c4433, 0x774ac7, 0xa63468]
                } else {
                    [0x97c8ff, 0x87e5ce, 0xffb197, 0xc8acff, 0xff9dce]
                };
                s.text([left, ty, tw, size], &letter, sz - 1, 600, c[hue], true);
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
    if let Some((i, x, y)) = a.pin_drag {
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
        "Настроить",
    );
}

fn settings(s: &mut Scene, a: &App, p: &Ink, w: i32, h: i32, t: i32) {
    let width = (w - 42).min(620);
    let x = (w - width) / 2;
    let step = ((h - t - 30) / 10).clamp(34, 51);
    let height = step * 10;
    let y = t + (h - t - height) / 2 + ((1. - a.motion.reveal(0)) * 10.) as i32;
    let v = &a.prefs.v;
    let inner = width - 36;
    let bx = x + 18;
    s.rect([x, y, width, height], 23, p.line);
    s.rect([x + 1, y + 1, width - 2, height - 2], 22, p.panel);
    s.text(
        [bx + 4, y, 300, step],
        "Новая вкладка",
        18,
        600,
        p.fg,
        false,
    );
    let button = |s: &mut Scene, b: R, label: &str, act: Act, on: bool| {
        let [x, y, w, h] = b;
        let k = a.motion.heat(act);
        s.hits.push((b, act));
        s.rect(
            [x, y, w, h],
            10,
            if on { p.accent } else { mix(p.well, p.line, k) },
        );
        s.text(
            [x + 2, y, w - 4, h],
            label,
            13,
            500,
            if on { p.on } else { p.fg },
            true,
        );
    };
    let rh = (step - 6).min(35);
    let row = |i| y + i * step + (step - rh) / 2;
    button(
        s,
        [bx + inner - 89, row(0), 89, rh],
        "Готово",
        Act::Customize,
        true,
    );
    let sw = (inner - 4 * 6) / 5;
    for (i, title) in ["Лёд", "Огонь", "Графит", "Однотонный", "Моё фото"]
        .iter()
        .enumerate()
    {
        let left = bx + i as i32 * (sw + 6);
        let act = if i == 4 { Act::Photo } else { Act::Style(6, i) };
        let checked = if a.prefs.wallpaper.is_empty() {
            i == v[6]
        } else {
            i == 4
        };
        let b = [left, row(1), sw, rh];
        s.hits.push((b, act));
        let c = [0x195682, 0x883842, 0x444877, 0x191c26, 0x36576c][i];
        s.rect(b, 10, if checked { p.accent } else { p.panel });
        s.rect(
            [left + 2, row(1) + 2, sw - 4, rh - 4],
            8,
            mix(c, 0xffffff, a.motion.heat(act) * 0.15),
        );
        s.text(b, title, 12, 600, 0xffffff, true);
    }
    for (i, (name, idx)) in [
        ("Тема", 5),
        if a.prefs.wallpaper.is_empty() {
            ("Стиль фона", 45)
        } else {
            ("Тонировка", 46)
        },
        ("Форма ярлыков", 40),
        ("Размер", 41),
        ("В ряду", 47),
    ]
    .into_iter()
    .enumerate()
    {
        let y = row(i as i32 + 2);
        s.text([bx + 4, y, 130, rh], name, 13, 500, p.sub, false);
        let opts = OPTS[idx].2;
        let dw = (inner - 138 + 5) / opts.len() as i32;
        for (j, label) in opts.iter().enumerate() {
            button(
                s,
                [bx + 138 + j as i32 * dw, y, dw - 5, rh],
                label,
                Act::Style(idx, j),
                v[idx] == j,
            );
        }
    }
    for (i, (name, idx)) in [
        ("Часы", 8),
        ("Ярлыки", 9),
        ("Подписи", 42),
        ("Логотип", 43),
        ("Библиотека", 44),
        ("Анимация", 39),
    ]
    .into_iter()
    .enumerate()
    {
        let dw = (inner + 6) / 3;
        button(
            s,
            [bx + (i as i32 % 3) * dw, row(7 + i as i32 / 3), dw - 6, rh],
            name,
            Act::Style(idx, 1 - v[idx]),
            v[idx] == 1,
        );
    }
    button(
        s,
        [bx, row(9) - 3, 170, rh],
        "Сбросить оформление",
        Act::ResetStart,
        false,
    );
    button(
        s,
        [bx + inner - 174, row(9) - 3, 174, rh],
        "Все настройки",
        Act::Panel(LOOK),
        false,
    );
}
