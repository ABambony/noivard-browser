use super::*;
pub type R = [i32; 4];
pub type C = u32;
pub const ACC: C = 0x9abafe;
pub const TOP: C = 0x15171d;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Tab(usize),
    Close(usize),
    New,
    Min,
    Max,
    Exit,
    Back,
    Forward,
    Reload,
    Home,
    Star,
    Panel(usize),
    Dismiss,
    Open(usize, usize),
    Del(usize, usize),
    Set(usize),
    Do(usize),
    Go,
    Add,
    Scroll(i32),
}
pub enum Item {
    Box(R, i32, C),
    Line(Vec<(i32, i32)>, i32, C),
    Poly(Vec<(i32, i32)>, C),
    Text(R, String, i32, i32, C, bool),
}
pub struct Scene {
    pub list: Vec<Item>,
    pub hits: Vec<(R, Act)>,
    pub input: Option<(R, C, C)>,
    pub field: Option<(R, C, C)>,
    pub drag: R,
    pub visible: usize,
    pub maxscroll: usize,
}
pub fn inside([x, y, w, h]: R, a: i32, b: i32) -> bool {
    a >= x && b >= y && a < x + w && b < y + h
}
impl Scene {
    pub fn hit(&self, x: i32, y: i32) -> i32 {
        self.hits
            .iter()
            .rposition(|(r, _)| inside(*r, x, y))
            .map(|i| i as i32)
            .unwrap_or(-1)
    }
    fn rect(&mut self, r: R, k: i32, c: C) {
        self.list.push(Item::Box(r, k, c))
    }
    fn line(&mut self, pts: &[(i32, i32)], width: i32, c: C) {
        self.list.push(Item::Line(pts.to_vec(), width, c))
    }
    fn poly(&mut self, pts: Vec<(i32, i32)>, c: C) {
        self.list.push(Item::Poly(pts, c))
    }
    fn text(&mut self, r: R, t: &str, size: i32, weight: i32, color: C, center: bool) {
        self.list
            .push(Item::Text(r, t.to_owned(), size, weight, color, center))
    }
    fn hitbox(&mut self, r: R, a: Act, app: &App) {
        let i = self.hits.len() as i32;
        self.hits.push((r, a));
        if app.hover == i {
            self.rect(
                r,
                7,
                if a == Act::Exit {
                    0xb4454b
                } else if app.prefs.v[5] == 1 {
                    0xd9e5ea
                } else {
                    0x343947
                },
            )
        }
    }
    fn icon(&mut self, r: R, a: Act, app: &App, col: C) {
        self.hitbox(r, a, app);
        let [x, y, w, h] = r;
        let (x, y) = (x + w / 2, y + h / 2);
        let p: &[(i32, i32)] = match a {
            Act::New | Act::Add => &[(-7, 0), (7, 0), (0, 0), (0, -7), (0, 7)],
            Act::Min => &[(-6, 0), (6, 0)],
            Act::Max => &[(-5, -5), (5, -5), (5, 5), (-5, 5), (-5, -5)],
            Act::Back => &[(7, 0), (-7, 0), (-1, -6), (-7, 0), (-1, 6)],
            Act::Forward | Act::Go => &[(-7, 0), (7, 0), (1, -6), (7, 0), (1, 6)],
            Act::Home => &[
                (-8, 0),
                (0, -7),
                (8, 0),
                (6, -2),
                (6, 7),
                (2, 7),
                (2, 2),
                (-2, 2),
                (-2, 7),
                (-6, 7),
                (-6, -2),
            ],
            Act::Star => &[
                (0, -8),
                (3, -3),
                (8, -2),
                (4, 2),
                (5, 8),
                (0, 5),
                (-5, 8),
                (-4, 2),
                (-8, -2),
                (-3, -3),
                (0, -8),
            ],
            Act::Reload if !app.tab().busy => &[
                (6, 3),
                (3, 6),
                (-2, 6),
                (-6, 3),
                (-6, -3),
                (-3, -6),
                (2, -6),
                (6, -3),
                (6, -7),
                (6, -2),
                (1, -2),
            ],
            Act::Do(6) => &[(0, -8), (0, 3), (-5, -2), (0, 3), (5, -2)],
            Act::Panel(BOOK) => &[(-5, -7), (5, -7), (5, 7), (0, 3), (-5, 7), (-5, -7)],
            Act::Do(21) => {
                for d in [-5, 0, 5] {
                    self.line(&[(x - 7, y + d), (x + 7, y + d)], 1, col)
                }
                return;
            }
            _ => &[(-5, -5), (5, 5)],
        };
        if matches!(a, Act::Exit | Act::Close(_) | Act::Del(_, _) | Act::Dismiss)
            || (a == Act::Reload && app.tab().busy)
        {
            self.line(&[(x - 5, y + 5), (x + 5, y - 5)], 1, col)
        }
        if a == Act::Do(6) {
            self.line(
                &[
                    (x - 7, y + 5),
                    (x - 7, y + 7),
                    (x + 7, y + 7),
                    (x + 7, y + 5),
                ],
                1,
                col,
            )
        }
        let pts = p.iter().map(|(a, b)| (x + a, y + b)).collect::<Vec<_>>();
        if a == Act::Star && app.prefs.stars.iter().any(|e| e.url == app.tab().link.url) {
            self.poly(pts, 0xe6ad40)
        } else {
            self.line(&pts, 1, col)
        }
    }
}
fn mix(a: C, b: C, x: i32, max: i32) -> C {
    let f = |s: u32| {
        let l = (a >> s) & 255;
        let r = (b >> s) & 255;
        (l * (max - x) as u32 + r * x as u32) / max as u32
    };
    (f(16) << 16) | (f(8) << 8) | f(0)
}
fn landscape(s: &mut Scene, w: i32, y: i32, h: i32, theme: usize) {
    let colors = match theme {
        0 => [
            0x0c222e, 0x376270, 0x8bb0aa, 0x507f81, 0x315960, 0x1f434d, 0x112d38, 0x0b1e28,
            0xcee7d6,
        ],
        1 => [
            0x221d38, 0x965568, 0xe8a978, 0xbb7072, 0x834962, 0x583653, 0x362943, 0x1c192e,
            0xffcf96,
        ],
        _ => {
            s.rect([0, y, w, h], 0, 0x17232f);
            return;
        }
    };
    let horizon = h * 68 / 100;
    for n in 0..120 {
        let t = n * horizon / 120;
        let col = if n < 74 {
            mix(colors[0], colors[1], n, 74)
        } else {
            mix(colors[1], colors[2], n - 74, 46)
        };
        s.rect([0, y + t, w, horizon / 120 + 2], 0, col)
    }
    let radius = (w / 21).min(h / 11);
    s.rect(
        [
            w * 81 / 100 - radius,
            y + h * 43 / 100 - radius,
            radius * 2,
            radius * 2,
        ],
        radius,
        colors[8],
    );
    for j in 0..8 {
        let x = w * (68 + j * 2) / 100;
        let z = y + h * 26 / 100 + (j * 37 % 45);
        let a = 3 + j % 4;
        s.line(&[(x - a, z - 2), (x, z), (x + a, z - 3)], 1, colors[0])
    }
    for n in 0..60 {
        s.rect(
            [
                0,
                y + horizon + n * (h - horizon) / 60,
                w,
                (h - horizon) / 60 + 2,
            ],
            0,
            mix(colors[3], colors[7], n, 60),
        )
    }
    let ranges = [
        vec![
            54, 48, 50, 41, 49, 51, 45, 55, 52, 50, 55, 51, 54, 48, 46, 50, 42, 51, 43, 47, 52,
        ],
        vec![
            47, 55, 53, 51, 57, 53, 58, 59, 57, 61, 60, 62, 58, 60, 54, 57, 51, 55, 48, 46, 50,
        ],
        vec![
            44, 48, 56, 55, 59, 63, 61, 64, 66, 67, 68, 68, 66, 64, 65, 59, 61, 58, 56, 51, 47,
        ],
    ];
    for (layer, range) in ranges.iter().enumerate() {
        let mut p = vec![(0, y + horizon)];
        for i in 0..200 {
            let a = i / 10;
            let v = range[a] * 10 + (range[a + 1] - range[a]) * (i as i32 % 10);
            let noise = ((i * 3943 + i * i * 17) % 14) as i32;
            p.push((i as i32 * w / 200, y + (v + noise - 7) * h / 1000))
        }
        p.push((w, y + range[20] * h / 100));
        p.push((w, y + horizon));
        s.poly(p, colors[layer + 3]);
    }
    for n in 0..92 {
        let x = (n * 471 + 21) % w;
        let yy = y + horizon + (n * n * 13 + 27) % (h - horizon).max(1);
        s.line(
            &[(x, yy), ((x + 10 + n % 61).min(w), yy)],
            1,
            mix(
                colors[3],
                colors[7],
                (yy - y - horizon - 25).max(0),
                (h - horizon).max(1),
            ),
        )
    }
    for side in 0..2 {
        let sx = |i: i32| if side == 0 { i } else { w - i };
        for j in 0..2 {
            let mut land = vec![(sx(0), y + h)];
            let width = w * (45 - 11 * j - side * 5) / 100;
            for i in 0..100 {
                let x = sx(width * i / 100);
                let b =
                    y + h * (53 + 17 * j + i * (28 - 3 * j) / 100 + side * 5) / 100 + (i * 17 % 7);
                land.push((x, b));
                if i % 2 == 0 && i < 92 {
                    let a = (h * (99 - i) * (7 + (i * 31 + side * 17) % 17) / 18000).max(3);
                    let d = a / 5 + 1;
                    for l in 0..3 {
                        let dy = b - a + l * a / 5;
                        let dx = d * (l + 2) / 4;
                        s.poly(
                            vec![(x, dy), (x - dx, dy + a * 3 / 5), (x + dx, dy + a * 3 / 5)],
                            colors[(6 + j) as usize],
                        );
                    }
                }
            }
            land.push((sx(0), land.last().unwrap().1));
            s.poly(land, colors[(6 + j) as usize])
        }
    }
}
pub fn render(a: &App, w: i32, h: i32) -> Scene {
    let mut s = Scene {
        list: vec![],
        hits: vec![],
        input: None,
        field: None,
        drag: [0; 4],
        visible: 0,
        maxscroll: 0,
    };
    let t = a.top();
    let light = a.prefs.v[5] == 1;
    let (bg, base, ink, dim, field, active, accent) = if light {
        (
            0xeceff5, 0xfafcfd, 0x172733, 0x50636b, 0xe8eff1, 0xdcebff, 0x265bb2,
        )
    } else {
        (TOP, 0x23262e, 0xf3f6fa, 0xb0b5c2, 0x171920, 0x303c55, ACC)
    };
    let compact = a.prefs.v[7] > 0;
    let r = if compact { 28 } else { 32 };
    let nav = r + if compact { 16 } else { 18 };
    if t == 0 {
        return s;
    }
    s.rect([0, 0, w, t], 0, bg);
    s.rect([0, r, w, t - r], 0, base);
    let capacity = ((w - if a.private { 306 } else { 227 }) / 112).max(1) as usize;
    let visible = capacity.min(a.tabs.len());
    s.visible = capacity;
    let start = a.first.min(a.tabs.len() - visible);
    let tw = ((w - if a.private { 305 } else { 226 }) / visible as i32).min(218);
    let mut x = 7;
    for (i, tab) in a.tabs.iter().enumerate().skip(start).take(visible) {
        if i == a.at {
            s.rect([x, 4, tw - 2, r + 2], 6, base)
        }
        s.hitbox([x, 5, tw - 2, r - 5], Act::Tab(i), a);
        let dot = if tab.busy {
            0xe5bb63
        } else if tab.pinned {
            0x84aff2
        } else if !tab.live && !tab.link.url.is_empty() {
            dim
        } else {
            accent
        };
        let dy = r / 2 + 2;
        if tab.link.url.is_empty() && !tab.busy {
            s.line(
                &[
                    (x + 11, dy + 5),
                    (x + 11, dy - 5),
                    (x + 20, dy + 5),
                    (x + 20, dy - 5),
                ],
                2,
                dot,
            );
        } else if tab.muted || tab.playing {
            s.poly(
                vec![
                    (x + 8, dy - 2),
                    (x + 11, dy - 2),
                    (x + 15, dy - 6),
                    (x + 15, dy + 6),
                    (x + 11, dy + 2),
                    (x + 8, dy + 2),
                ],
                dot,
            );
            if tab.muted {
                s.line(&[(x + 17, dy - 3), (x + 22, dy + 3)], 1, dot);
                s.line(&[(x + 17, dy + 3), (x + 22, dy - 3)], 1, dot)
            } else {
                s.line(&[(x + 18, dy - 4), (x + 21, dy), (x + 18, dy + 4)], 1, dot)
            }
        } else {
            s.rect(
                [x + 8, dy - 8, 16, 16],
                4,
                if i == a.at { field } else { base },
            );
            s.text(
                [x + 8, dy - 9, 16, 17],
                &host(&tab.link.url)
                    .unwrap_or("·")
                    .trim_start_matches("www.")
                    .chars()
                    .take(1)
                    .collect::<String>()
                    .to_uppercase(),
                11,
                400,
                dot,
                true,
            )
        }
        let label = if i == a.at && a.page.is_some() {
            if a.page == Some(ADD) && a.from == Some(GENERAL) {
                "Домашний сайт"
            } else {
                PAGES[a.page.unwrap()]
            }
        } else {
            &tab.link.label
        };
        s.text(
            [x + 30, 4, tw - 59, r - 4],
            label,
            12,
            400,
            if i == a.at { ink } else { dim },
            false,
        );
        s.icon([x + tw - 29, r / 2 - 9, 22, 22], Act::Close(i), a, dim);
        x += tw;
    }
    s.icon([x + 2, 4, 30, r - 5], Act::New, a, ink);
    s.drag = [x + 34, 0, w - 130 - x - 34, r];
    if a.private {
        s.text([w - 227, 1, 90, r], "Приватно", 12, 600, accent, true)
    }
    for (j, act) in [Act::Min, Act::Max, Act::Exit].into_iter().enumerate() {
        s.icon([w - 126 + 42 * j as i32, 0, 42, r - 1], act, a, ink)
    }
    for (i, act) in [Act::Back, Act::Forward, Act::Reload, Act::Home]
        .into_iter()
        .enumerate()
    {
        s.icon(
            [8 + 33 * i as i32, nav - 15, 31, 30],
            act,
            a,
            if a.home() && i < 3 { dim } else { ink },
        )
    }
    let len = w - 261;
    let bh = if compact { 25 } else { 28 };
    s.rect([148, nav - bh / 2, len, bh], 10, field);
    s.input = Some(([164, nav - 8, len - 54, 18], field, ink));
    s.icon([148 + len - 34, nav - 14, 29, 28], Act::Star, a, ink);
    for (i, act) in [Act::Panel(BOOK), Act::Do(6), Act::Do(21)]
        .into_iter()
        .enumerate()
    {
        s.icon([w - 105 + 33 * i as i32, nav - 15, 31, 30], act, a, ink)
    }
    if a.prefs.v[10] == 1 && !a.full {
        if a.prefs.stars.is_empty() {
            s.text(
                [20, t - 31, w - 40, 29],
                "Ctrl+D   Добавить страницу в закладки",
                12,
                400,
                dim,
                false,
            )
        }
        for (i, l) in a.prefs.stars.iter().take((w / 150) as usize).enumerate() {
            let r = [12 + i as i32 * 150, t - 29, 148, 26];
            s.hitbox(r, Act::Open(BOOK, i), a);
            s.text(r, &l.label, 13, 400, ink, true)
        }
    }
    if a.home() {
        let hh = h - t;
        let plain = a.prefs.v[6] == 2;
        let day = plain && light;
        let fg = if day { ink } else { 0xebedf5 };
        let sub = if day { dim } else { 0xa4abbd };
        let tile = if day { 0xffffff } else { 0x242732 };
        let edge = if day { 0xd5dbe7 } else { 0x393d49 };
        if plain {
            s.rect([0, t, w, hh], 0, if day { 0xf6f7fb } else { 0x191b22 });
        } else {
            landscape(&mut s, w, t, hh, a.prefs.v[6]);
        }
        let cy = t + hh * 41 / 100;
        let sw = 572.min(w - 88);
        let x = (w - sw) / 2;
        if a.prefs.v[8] > 0 {
            s.text(
                [w - 244, t + 20, 216, 29],
                &format!("{}    {}", a.date, a.time),
                13,
                400,
                fg,
                true,
            )
        }
        // Letter spacing is independent of the system font's kerning.
        for (j, ch) in "NOIVARD".chars().enumerate() {
            s.text(
                [w / 2 - 105 + j as i32 * 30, cy - 81, 30, 48],
                &ch.to_string(),
                31,
                400,
                fg,
                true,
            );
        }
        s.rect([x, cy, sw, 46], 16, edge);
        s.rect([x + 1, cy + 1, sw - 2, 44], 15, tile);
        s.rect([x + 18, cy + 15, 13, 13], 7, sub);
        s.rect([x + 19, cy + 16, 11, 11], 6, tile);
        s.line(&[(x + 29, cy + 26), (x + 34, cy + 31)], 1, sub);
        s.field = Some(([x + 46, cy + 14, sw - 99, 20], tile, fg));
        s.icon([x + sw - 41, cy + 7, 32, 32], Act::Go, a, fg);
        if a.prefs.v[9] > 0 {
            let count = (a.prefs.pins.len() + 1).min(8) as i32;
            let tw = ((w - 48) / count).min(82);
            let y = cy + 75;
            for i in 0..count {
                let cx = w / 2 - count * tw / 2 + tw * i + tw / 2;
                let r = [cx - 20, y, 40, 40];
                s.rect(r, 11, tile);
                if let Some(l) = a.prefs.pins.get(i as usize) {
                    s.hitbox(
                        [cx - tw / 2 + 2, y - 3, tw - 4, 66],
                        Act::Open(ADD, i as usize),
                        a,
                    );
                    match host(&l.url).unwrap_or("") {
                        "www.youtube.com" => {
                            s.rect([cx - 11, y + 12, 22, 16], 5, 0xff2944);
                            s.poly(
                                vec![(cx - 2, y + 16), (cx + 5, y + 20), (cx - 2, y + 24)],
                                0xffffff,
                            )
                        }
                        "mail.google.com" => {
                            for (dx, col) in [(-9, 0x5797ff), (9, 0x61c889)] {
                                s.line(&[(cx + dx, y + 27), (cx + dx, y + 14)], 3, col)
                            }
                            s.line(
                                &[(cx - 9, y + 14), (cx, y + 21), (cx + 9, y + 14)],
                                3,
                                0xf75954,
                            );
                        }
                        "github.com" => s.text(r, "</>", 15, 400, fg, true),
                        "chatgpt.com" => {
                            for j in 0..6 {
                                let pt = |k: f32| {
                                    let a = (j as f32 + k) * std::f32::consts::PI / 3.;
                                    (
                                        cx + (a.cos() * 10.).round() as i32,
                                        y + 20 + (a.sin() * 10.).round() as i32,
                                    )
                                };
                                s.line(
                                    &[
                                        pt(0.),
                                        pt(1.),
                                        (
                                            cx + (pt(2.).0 - cx) / 2,
                                            y + 20 + (pt(2.).1 - y - 20) / 2,
                                        ),
                                    ],
                                    2,
                                    if day { 0x108566 } else { 0x84dec2 },
                                );
                            }
                        }
                        "www.reddit.com" => {
                            s.rect([cx - 10, y + 10, 21, 21], 11, 0xf65b27);
                            s.text(r, "r", 17, 400, 0xffffff, true)
                        }
                        _ => s.text(
                            r,
                            &l.label.chars().take(1).collect::<String>().to_uppercase(),
                            18,
                            400,
                            fg,
                            true,
                        ),
                    }
                    s.text(
                        [cx - tw / 2 + 1, y + 44, tw - 2, 20],
                        &l.label,
                        12,
                        400,
                        fg,
                        true,
                    );
                } else {
                    s.icon(r, Act::Add, a, fg);
                    s.text(
                        [cx - tw / 2 + 1, y + 44, tw - 2, 20],
                        "Добавить",
                        12,
                        400,
                        sub,
                        true,
                    );
                }
            }
        }
        let b = [w - 132, h - 47, 112, 29];
        s.hitbox(b, Act::Panel(LOOK), a);
        s.text(b, "Оформление", 12, 400, fg, true);
    } else if let Some(page) = a.page {
        s.rect([0, t, w, h - t], 0, bg);
        let side = if w < 830 { 184 } else { 216 };
        s.rect([0, t, side, h - t], 0, base);
        let sy = t + 22;
        s.text(
            [24, sy, side - 42, 30],
            if a.private {
                "Приватное окно"
            } else {
                "NOIVARD"
            },
            17,
            400,
            ink,
            false,
        );
        let step = ((h - t - 91) / 10).clamp(24, 35);
        for (j, p) in [
            MENU, BOOK, HIST, GENERAL, LOOK, SMART, PRIV, SITES, FILES, ABOUT,
        ]
        .iter()
        .enumerate()
        {
            let y = sy + 49 + j as i32 * step;
            let b = [12, y, side - 24, step - 2];
            if page == *p {
                s.rect(b, 8, active)
            }
            s.hitbox(b, Act::Panel(*p), a);
            s.text(
                [24, y, side - 36, step - 2],
                PAGES[*p],
                13,
                400,
                if page == *p { accent } else { ink },
                false,
            )
        }
        let bw = (w - side - 58).min(820);
        let bx = side + (w - side - bw) / 2;
        s.text([bx, sy, bw - 42, 38], PAGES[page], 21, 400, ink, false);
        s.icon([bx + bw - 32, sy + 1, 32, 32], Act::Dismiss, a, ink);
        let mut rows: Vec<(String, String, Act)> = vec![];
        for (i, (name, group, opts, _)) in OPTS.iter().enumerate() {
            if *group == page {
                let v = a.prefs.v[i];
                let val = if opts.is_empty() {
                    if v == 1 {
                        "Вкл"
                    } else {
                        "Выкл"
                    }
                } else {
                    opts[v]
                };
                rows.push((name.to_string(), val.into(), Act::Set(i)))
            }
        }
        let mut y = sy + 60;
        let mut push = |label: &str, value: &str, op: usize| {
            rows.push((label.into(), value.into(), Act::Do(op)))
        };
        match page {
            MENU => {
                for (i, (n, v)) in [
                    ("Новая вкладка", "Ctrl+T"),
                    ("Новое окно", "Ctrl+N"),
                    ("Приватное окно", "Ctrl+Shift+N"),
                    ("Вернуть закрытую вкладку", "Ctrl+Shift+T"),
                    ("Печать", "Ctrl+P"),
                    ("Полный экран", "F11"),
                    ("Загрузки", "Ctrl+J"),
                    ("Сделать снимок страницы", "Ctrl+Shift+S"),
                ]
                .iter()
                .enumerate()
                {
                    push(n, v, i)
                }
            }
            GENERAL => push("Адрес домашнего сайта", &a.prefs.home, 8),
            PRIV => {
                push("Удалить cookies и данные сайтов", "Потребуется вход", 9);
                push("Очистить кэш", "", 10);
                push("Очистить историю", "", 11)
            }
            SMART => {
                push("Выгрузить фоновые вкладки", "Сейчас", 12);
                push(
                    "Вкладок в памяти",
                    &format!(
                        "{} из {}",
                        a.tabs.iter().filter(|t| t.live).count(),
                        a.tabs.len()
                    ),
                    99,
                )
            }
            SITES => push("Заблокировано за сеанс", &a.blocked.to_string(), 99),
            FILES => {
                push("Последние загрузки", "Ctrl+J", 6);
                push(
                    "Папка загрузок",
                    if a.prefs.folder.is_empty() {
                        "Системная"
                    } else {
                        &a.prefs.folder
                    },
                    13,
                );
                push("Открыть папку загрузок", "", 14);
                push("Экспорт закладок", "HTML", 15);
                push("Импорт закладок", "HTML", 16);
                push("Сбросить настройки", "", 17)
            }
            ABOUT => {
                push(
                    "NOIVARD Browser",
                    concat!(env!("CARGO_PKG_VERSION"), "  /  Windows x64"),
                    99,
                );
                push("Проверить обновления", &a.status, 20);
                push("NOIVARD Studio", "Репозиторий на GitHub", 22);
                push("Интерфейс", "Rust + Win32", 99);
                push("От запуска кода до отрисовки", &a.timing, 99);
                push("Веб-движок", "Microsoft WebView2", 99);

                push("Открыть папку профиля", "", 18)
            }
            ADD => {
                s.text(
                    [bx, y, bw, 25],
                    if a.from == Some(GENERAL) {
                        "Введите адрес домашней страницы"
                    } else {
                        "Введи адрес сайта. Название появится автоматически."
                    },
                    14,
                    400,
                    dim,
                    false,
                );
                y += 36;
                s.rect([bx, y, bw, 44], 9, field);
                s.field = Some(([bx + 12, y + 10, bw - 24, 25], field, ink));
                y += 60;
                push(
                    if a.from == Some(GENERAL) {
                        "Сохранить адрес"
                    } else {
                        "Добавить ярлык"
                    },
                    "Enter",
                    19,
                )
            }
            BOOK | HIST => {
                s.rect([bx, y, bw, 42], 10, field);
                s.field = Some(([bx + 14, y + 9, bw - 28, 25], field, ink));
                y += 58;
                let l = if page == BOOK {
                    &a.prefs.stars
                } else {
                    &a.prefs.history
                };
                if page == HIST && !l.is_empty() {
                    push("Очистить историю", "", 11)
                }
                for (i, e) in l.iter().enumerate() {
                    if a.filter.is_empty()
                        || format!("{} {}", e.label, e.url)
                            .to_lowercase()
                            .contains(&a.filter.to_lowercase())
                    {
                        rows.push((e.label.clone(), e.url.clone(), Act::Open(page, i)))
                    }
                }
            }
            _ => {}
        }
        let rh = if w < 850 || matches!(page, HIST | BOOK) {
            54
        } else {
            44
        };
        let cap = ((h - y - 48) / rh).max(1) as usize;
        s.maxscroll = rows.len().saturating_sub(cap);
        if rows.is_empty() {
            s.text(
                [bx, y, bw, 45],
                if page == BOOK {
                    "Сохранить текущий сайт можно через Ctrl+D"
                } else {
                    "Здесь пока пусто"
                },
                15,
                400,
                dim,
                false,
            )
        }
        for (label, value, act) in rows.iter().skip(a.scroll.min(s.maxscroll)).take(cap) {
            let b = [bx, y, bw, rh - 1];
            s.rect(b, 2, base);
            if *act != Act::Do(99) {
                s.hitbox(b, *act, a)
            }
            let small = w < 850 || matches!(act, Act::Open(..));
            let sw = if small { bw - 65 } else { bw * 58 / 100 };
            s.text(
                [bx + 16, y + 2, sw, if small { rh / 2 - 1 } else { rh - 8 }],
                label,
                13,
                400,
                ink,
                false,
            );
            if let Act::Open(p, i) = *act {
                s.icon([bx + bw - 43, y + 8, 31, 32], Act::Del(p, i), a, dim)
            }
            if let Act::Set(i) = *act {
                if OPTS[i].2.is_empty() && !small {
                    let x = bx + bw - 53;
                    let on = a.prefs.v[i] > 0;
                    s.rect([x, y + 13, 32, 17], 9, if on { accent } else { dim });
                    s.rect([x + if on { 17 } else { 2 }, y + 15, 13, 13], 7, base);
                    y += rh;
                    continue;
                }
            }
            if small {
                s.text(
                    [bx + 16, y + rh / 2 - 2, bw - 67, rh / 2 - 6],
                    value,
                    12,
                    400,
                    dim,
                    false,
                )
            } else {
                s.text(
                    [bx + sw + 22, y + 2, bw - sw - 40, rh - 8],
                    value,
                    13,
                    400,
                    if *act == Act::Do(99) { dim } else { accent },
                    false,
                )
            }
            y += rh;
        }
        if s.maxscroll > 0 {
            for (j, d) in [-1, 1].iter().enumerate() {
                let b = [bx + bw - 92 + j as i32 * 47, h - 42, 44, 29];
                s.rect(b, 8, base);
                s.hitbox(b, Act::Scroll(*d), a);
                s.text(b, if j == 0 { "↑" } else { "↓" }, 18, 400, ink, true)
            }
            s.text(
                [bx, h - 42, bw - 110, 30],
                &format!(
                    "{}–{}  /  {}",
                    a.scroll.min(s.maxscroll) + 1,
                    (a.scroll.min(s.maxscroll) + cap).min(rows.len()),
                    rows.len()
                ),
                12,
                400,
                dim,
                false,
            )
        }
    }
    if a.until > Instant::now() && !a.notice.is_empty() {
        let b = [
            w / 2 - 205,
            if a.page.is_none() && !a.home() {
                4
            } else {
                h - 51
            },
            410,
            34,
        ];
        s.rect(b, 12, 0x26344e);
        s.text(b, &a.notice, 14, 400, 0xebffff, true)
    }
    s
}
#[cfg(not(windows))]
include!("preview.rs");
