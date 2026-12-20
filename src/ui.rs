use super::*;
#[path = "panels.rs"]
mod panels;
#[path = "rail.rs"]
mod rail;
#[path = "scroll.rs"]
mod scroll;
pub type R = [i32; 4];
pub type C = u32;
pub const ACC: C = 0xdedee6;
pub const TOP: C = 0x111113;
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
    Transfer(u64, downloads::Command),
    Suggest(usize),
    SaveArticle,
    Article(u64),
    Mark(u64, bool),
    RemoveArticle(u64),
    SaveSet,
    RestoreSet(u64),
    RemoveSet(u64),
    AddRule,
    RemoveRule(usize),
    ToggleShield,
    CopyClean,
    CopyAddress,
    Split(Option<usize>),
    Swap,
    Divider,
    Collapse,
    SwitchEngine,
    RailScroll(i32),
}
pub enum Item {
    Clip(R),
    EndClip,
    #[cfg(windows)]
    Favicon(R, std::rc::Rc<win::graphics::Picture>),
    Image(R, &'static str),
    Box(R, i32, C),
    Glyph(R, icons::Icon, C),
    Text(R, String, i32, i32, C, bool),
}
pub struct Scene {
    pub list: Vec<Item>,
    pub hits: Vec<(R, Act)>,
    pub input: Option<(R, C, C)>,
    pub field: Option<(R, C, C)>,
    pub pin_name: Option<(R, C, C)>,
    pub drag: R,
    pub paint_height: i32,
    pub maxscroll: usize,
    pub bar: Option<scroll::Scrollbar>,
}
pub fn inside([x, y, w, h]: R, a: i32, b: i32) -> bool {
    a >= x && b >= y && a < x + w && b < y + h
}
impl Scene {
    fn site_image(&self, _app: &App, url: &str, r: R) -> Option<Item> {
        #[cfg(windows)]
        if let Some(pic) = _app.favicons.get(icon_origin(url)?) {
            return Some(Item::Favicon(r, pic.clone()));
        }
        site_icon(url).map(|name| Item::Image(r, name))
    }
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
    fn glyph(&mut self, x: i32, y: i32, size: i32, path: icons::Icon, col: C) {
        self.list.push(Item::Glyph(
            [x - size / 2, y - size / 2, size, size],
            path,
            col,
        ))
    }
    fn text(&mut self, r: R, t: &str, size: i32, weight: i32, color: C, center: bool) {
        self.list
            .push(Item::Text(r, t.to_owned(), size, weight, color, center))
    }
    fn hitbox(&mut self, r: R, a: Act, app: &App) {
        let i = self.hits.len() as i32;
        self.hits.push((r, a));
        if app.hover == i && a != Act::Go {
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
        let path = match a {
            Act::New | Act::Add => icons::PLUS,
            Act::Min => icons::MIN,
            Act::Max if app.max => icons::RESTORE,
            Act::Max => icons::MAX,
            Act::Back => icons::BACK,
            Act::Forward | Act::Go => icons::FORWARD,
            Act::Home => icons::HOME,
            Act::Star => icons::STAR,
            Act::Reload if !app.tab().busy => icons::RELOAD,
            Act::Do(6) => icons::DOWNLOAD,
            Act::Panel(READING) => icons::READING,
            Act::Panel(SETS) => icons::STACK,
            Act::Set(VERTICAL) | Act::Collapse => icons::RAIL,
            Act::Split(_) => icons::SPLIT,
            Act::Swap => icons::SWAP,
            Act::CopyClean => icons::COPY,
            Act::Do(26) => icons::SHIELD,
            Act::Panel(TABS) => icons::CHEVRON,
            Act::Panel(BOOK) => icons::BOOKMARK,
            Act::Do(21) => icons::MENU_LINES,
            _ => icons::CLOSE,
        };
        let col = if a == Act::Star && app.prefs.stars.iter().any(|e| e.url == app.tab().link.url) {
            0xe6a12d
        } else {
            col
        };
        let size = match a {
            Act::Min | Act::Max | Act::Exit | Act::Close(_) | Act::Del(..) => 16,
            Act::Go => 22,
            Act::Panel(TABS) => 18,
            _ => 20,
        };
        self.glyph(x, y, size, path, col)
    }
}
fn site_icon(url: &str) -> Option<&'static str> {
    Some(match host(url)?.trim_start_matches("www.") {
        "youtube.com" => "youtube",
        "mail.google.com" => "gmail",
        "chatgpt.com" => "chatgpt",
        "github.com" => "github",
        "reddit.com" => "reddit",
        "google.com" => "google",
        _ => return None,
    })
}
fn home(s: &mut Scene, a: &App, w: i32, h: i32, t: i32, accent: C) {
    let height = h - t;
    let small = height < 550;
    let fg = 0xf5f5f8;
    let sub = 0xbabac4;
    let theme = ["ice", "ember", "mono", "plain"][a.prefs.v[6]];
    s.rect([0, t, w, height], 0, 0x111114);
    if theme != "plain" {
        s.list.push(Item::Image([0, t, w, height], theme))
    }
    if a.prefs.v[8] > 0 {
        let x = w - if small { 138 } else { 152 };
        let y = t + if small { 12 } else { 32 };
        s.text(
            [x, y, 112, 35],
            &a.time,
            if small { 21 } else { 28 },
            500,
            fg,
            true,
        );
        s.text([x - 32, y + 35, 176, 19], &a.date, 12, 400, sub, true);
    }
    let cy = t + height * if small { 42 } else { 41 } / 100;
    let logo = if small {
        246
    } else {
        (w * 30 / 100).clamp(300, 386)
    };
    s.list.push(Item::Image(
        [
            (w - logo) / 2,
            cy - logo / 3 - if small { 8 } else { 20 },
            logo,
            logo / 3,
        ],
        "word",
    ));
    let sw = (w - 86).min(644);
    let x = (w - sw) / 2;
    let sh = if small { 50 } else { 60 };
    let mid = cy + sh / 2;
    let tile = 0x262629;
    s.rect(
        [x, cy, sw, sh],
        22,
        if a.finder_focus { accent } else { 0x46464c },
    );
    s.rect([x + 1, cy + 1, sw - 2, sh - 2], 21, tile);
    s.hitbox([x + 10, mid - 19, 40, 38], Act::SwitchEngine, a);
    if a.prefs.v[0] == 0 {
        s.list
            .push(Item::Image([x + 20, mid - 11, 22, 22], "google"))
    } else {
        s.glyph(x + 30, mid, 22, icons::SEARCH, sub);
    }
    s.field = Some(([x + 57, mid - 11, sw - 123, 23], tile, fg));
    let go = [x + sw - 49, mid - 19, 38, 38];
    s.rect(
        go,
        19,
        if a.hover == s.hits.len() as i32 {
            0xffffff
        } else {
            accent
        },
    );
    s.icon(go, Act::Go, a, 0x141416);
    if a.prefs.v[9] > 0 {
        let count = (a.prefs.pins.len() + 1).min(10) as i32;
        let tw = ((w - 36) / count).min(94);
        let size = (if small { 44 } else { 54 }).min(tw - 6);
        for i in 0..count {
            let cx = w / 2 - count * tw / 2 + tw * i + tw / 2;
            let y = cy + sh + if small { 18 } else { 34 };
            let link = a.prefs.pins.get(i as usize);
            let hover = a.hover == s.hits.len() as i32;
            s.hits.push((
                [cx - tw / 2 + 1, y - 5, tw - 2, size + 33],
                if link.is_some() {
                    Act::Open(ADD, i as usize)
                } else {
                    Act::Add
                },
            ));
            let y = y - if hover { 3 } else { 0 };
            let x = cx - size / 2;
            s.rect(
                [x, y, size, size],
                16,
                if hover { accent } else { 0x3b3b41 },
            );
            s.rect(
                [x + 1, y + 1, size - 2, size - 2],
                15,
                if hover { 0x38383e } else { tile },
            );
            let mid = y + size / 2;
            if let Some(l) = link {
                if let Some(item) = s.site_image(a, &l.url, [cx - 13, mid - 13, 26, 26]) {
                    s.list.push(item)
                } else {
                    s.text(
                        [x, y, size, size],
                        &l.label.chars().take(1).collect::<String>().to_uppercase(),
                        20,
                        600,
                        fg,
                        true,
                    )
                }
            } else {
                s.glyph(cx, mid, 24, icons::PLUS, sub)
            }
            s.text(
                [cx - tw / 2 + 2, y + size + 7, tw - 4, 22],
                link.map_or("Добавить", |l| l.label.as_str()),
                12,
                400,
                if hover { fg } else { 0xdadade },
                true,
            )
        }
    }
    if w >= 610 && a.prefs.v[VERTICAL] == 0 {
        for (i, (page, icon, label)) in [
            (READING, icons::READING, "Читать позже"),
            (SETS, icons::STACK, "Наборы"),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 24 + 132 * i as i32;
            let y = t + if small { 16 } else { 29 };
            let b = [x, y, if i == 0 { 126 } else { 100 }, 34];
            s.rect(b, 16, 0x26262b);
            s.hitbox(b, Act::Panel(page), a);
            s.glyph(x + 19, y + 17, 17, icon, fg);
            s.text([x + 35, y, b[2] - 38, 34], label, 12, 500, fg, false)
        }
    }
    let bottom = h - if small { 32 } else { 42 };
    s.list.push(Item::Image([26, bottom - 11, 24, 22], "mark"));
    s.text(
        [62, bottom - 10, 170, 20],
        "N O I V A R D   S T U D I O",
        10,
        600,
        0xd6d6dc,
        false,
    );
    let b = [w - 166, bottom - 18, 144, 36];
    s.rect(b, 18, 0x414146);
    s.rect([b[0] + 1, b[1] + 1, 142, 34], 17, 0x1c1c20);
    s.hitbox(b, Act::Panel(LOOK), a);
    s.glyph(w - 142, bottom, 20, icons::SLIDERS, fg);
    s.text(
        [w - 128, bottom - 12, 96, 24],
        "Оформление",
        12,
        400,
        fg,
        true,
    );
}
pub fn render(a: &App, w: i32, h: i32) -> Scene {
    let mut s = Scene {
        list: vec![],
        hits: vec![],
        input: None,
        field: None,
        pin_name: None,
        drag: [0; 4],
        paint_height: if a.rail(w) == 0
            && a.pair().is_none()
            && a.page.is_none()
            && !a.home()
            && !a.tab().crashed
        {
            (a.top() + a.suggestions.height()).min(h)
        } else {
            h
        },
        maxscroll: 0,
        bar: None,
    };
    let t = a.top();
    let light = a.prefs.v[5] == 1;
    let (bg, base, ink, dim, field, active, accent) = if light {
        (
            0xeceff5, 0xfafcfd, 0x172733, 0x50636b, 0xe8eff1, 0xdcebff, 0x265bb2,
        )
    } else {
        (
            TOP,
            0x242427,
            0xf5f5f8,
            0xb4b4be,
            0x141416,
            0x35353c,
            [0x76caff, 0xff773e, ACC, ACC][a.prefs.v[6]],
        )
    };
    let compact = a.prefs.v[7] > 0;
    let r = if compact { 28 } else { 38 };
    let nav = r + if compact { 16 } else { 21 };
    if t == 0 {
        return s;
    }
    s.rect([0, 0, w, t], 0, bg);
    s.rect([0, r, w, t - r], 0, base);
    let rail = a.rail(w);
    let colors = [ink, dim, base, field, accent, active, bg];
    s.icon(
        [6, 3, 32, r - 4],
        Act::Set(VERTICAL),
        a,
        if rail > 0 { accent } else { dim },
    );
    let capacity = a.capacity(w, h);
    if rail == 0 {
        let visible = capacity.min(a.tabs.len());
        let start = a.first.min(a.tabs.len() - visible);
        let tw = ((w - if a.private { 344 } else { 265 }) / visible as i32).min(218);
        let mut x = 44;
        for (i, tab) in a.tabs.iter().enumerate().skip(start).take(visible) {
            if i == a.at {
                s.rect([x, 4, tw - 2, r + 3], 10, base)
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
                s.list.push(Item::Image([x + 7, dy - 8, 18, 16], "mark"));
            } else if tab.muted || tab.playing {
                s.glyph(
                    x + 15,
                    dy,
                    18,
                    if tab.muted {
                        icons::MUTED
                    } else {
                        icons::AUDIO
                    },
                    dot,
                )
            } else if let Some(item) = s.site_image(a, &tab.link.url, [x + 7, dy - 8, 16, 16]) {
                s.list.push(item)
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
                13,
                400,
                if i == a.at { ink } else { dim },
                false,
            );
            s.icon([x + tw - 29, r / 2 - 9, 22, 22], Act::Close(i), a, dim);
            x += tw;
        }
        s.icon([x + 2, 4, 30, r - 5], Act::New, a, ink);
        s.icon([x + 34, 4, 28, r - 5], Act::Panel(TABS), a, dim);
        s.drag = [x + 64, 0, w - 130 - x - 64, r];
    } else {
        s.drag = [47, 0, w - 285, r];
        s.list.push(Item::Image([52, r / 2 - 8, 18, 16], "mark"));
        s.text([79, 0, 118, r], "NOIVARD", 14, 600, ink, false);
        s.text(
            [197, 0, w - 460, r],
            &a.tab().link.label,
            12,
            400,
            dim,
            true,
        );
        s.icon([w - 266, 3, 30, r - 5], Act::Panel(TABS), a, dim);
    }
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
        if i == 3 && a.prefs.v[38] == 0 {
            continue;
        }
        s.icon(
            [8 + 33 * i as i32, nav - 15, 31, 30],
            act,
            a,
            if a.home() && i < 3 { dim } else { ink },
        )
    }
    let controls = [
        (32, Act::Split(None)),
        (33, Act::Panel(READING)),
        (34, Act::Do(26)),
        (35, Act::Panel(BOOK)),
        (36, Act::Do(6)),
    ];
    let shown: Vec<_> = controls
        .into_iter()
        .filter(|(i, _)| a.prefs.v[*i] != 0)
        .collect();
    let right = w - 39 - 33 * shown.len() as i32;
    let len = right - 148 - 8;
    let mut shield_x = None;
    let mut download_x = None;
    for (j, (_, act)) in shown.into_iter().enumerate() {
        let x = right + j as i32 * 33;
        if act == Act::Do(26) {
            shield_x = Some(x);
        }
        if act == Act::Do(6) {
            download_x = Some(x);
        }
        s.icon(
            [x, nav - 15, 31, 30],
            act,
            a,
            if act == Act::Split(None) && a.pair().is_some() {
                accent
            } else {
                ink
            },
        );
    }
    s.icon([w - 39, nav - 15, 31, 30], Act::Do(21), a, ink);
    let bh = if compact { 25 } else { 33 };
    s.rect([148, nav - bh / 2, len, bh], 10, field);
    s.glyph(167, nav, 18, icons::SEARCH, dim);
    s.input = Some((
        [
            184,
            nav - 8,
            len - if a.prefs.v[37] > 0 { 74 } else { 42 },
            18,
        ],
        field,
        ink,
    ));
    if a.prefs.v[37] > 0 {
        s.icon([148 + len - 34, nav - 14, 29, 28], Act::Star, a, ink);
    }
    let shield_on = a.prefs.v[15] != 0
        && !privacy::site(&a.tab().link.url).is_some_and(|name| a.prefs.exceptions.contains(&name));
    if let Some(x) = shield_x {
        if shield_on {
            s.glyph(x + 15, nav, 20, icons::CHECK, accent);
        }
    }
    if a.tab_blocked > 0 && shield_on && shield_x.is_some() {
        let b = [shield_x.unwrap() + 14, nav - 15, 18, 14];
        s.rect(b, 7, if light { 0x176a54 } else { 0x9ce4c6 });
        s.text(
            b,
            &if a.tab_blocked > 99 {
                "99+".into()
            } else {
                a.tab_blocked.to_string()
            },
            10,
            700,
            base,
            true,
        );
    }
    let count = a.downloads.iter().filter(|e| e.active()).count();
    if count > 0 && download_x.is_some() {
        let r = [download_x.unwrap() + 16, nav - 15, 17, 15];
        s.rect(r, 7, if light { 0x205dd0 } else { 0x86d5ff });
        s.text(
            r,
            &if count > 9 {
                "9+".into()
            } else {
                count.to_string()
            },
            11,
            700,
            base,
            true,
        )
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
    let before = (s.list.len(), s.hits.len());
    if a.page.is_none() && a.tab().crashed {
        let x = (w + rail) / 2;
        let y = (h + t) / 2;
        s.rect([0, t, w, h - t], 0, bg);
        s.list.push(Item::Image([x - 24, y - 112, 48, 43], "mark"));
        s.text(
            [rail, y - 55, w - rail, 36],
            "Вкладка перестала отвечать",
            22,
            600,
            ink,
            true,
        );
        s.text(
            [rail, y - 11, w - rail, 26],
            "Можно открыть страницу заново. Несохранённые данные могли пропасть.",
            13,
            400,
            dim,
            true,
        );
        let b = [x - 110, y + 41, 220, 42];
        s.hitbox(b, Act::Do(29), a);
        s.rect(b, 12, accent);
        s.text(b, "Восстановить вкладку", 14, 600, base, true);
    } else if a.home() {
        home(
            &mut s,
            a,
            w - rail,
            h,
            t,
            [0x76caff, 0xff773e, ACC, ACC][a.prefs.v[6]],
        );
    } else if let Some(page) = a.page {
        let accent = if light {
            0x225ac6
        } else {
            [0x82d6ff, 0xffac80, 0xaac4ff, 0xaac4ff][a.prefs.v[6]]
        };
        let bg = if light { 0xf4f6fa } else { 0x15161a };
        let base = if light { 0xffffff } else { 0x222429 };
        let field = if light { 0xffffff } else { 0x1c1e23 };
        let active = if light { 0xdce8ff } else { 0x303a50 };
        let line = if light { 0xe1e5ed } else { 0x33363e };
        s.rect([0, t, w, h - t], 0, bg);
        let side = if w < 830 { 184 } else { 216 };
        s.rect(
            [0, t, side, h - t],
            0,
            if light { 0xffffff } else { 0x1c1d22 },
        );
        s.rect([side - 1, t, 1, h - t], 0, line);
        let sy = t + 22;
        s.text(
            [54, sy, side - 64, 30],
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
        s.list.push(Item::Image([21, sy + 2, 27, 24], "mark"));
        let step = ((h - t - 99) / 14).clamp(21, 41);
        for (j, p) in [
            GENERAL, LOOK, SMART, PRIV, SITES, FILES, ABOUT, MENU, BOOK, HIST, DOWNLOADS, READING,
            SETS, SHIELD,
        ]
        .iter()
        .enumerate()
        {
            let y = sy + 49 + j as i32 * step + if j >= 7 { 16 } else { 0 };
            if j == 7 {
                s.rect([20, y - 9, side - 40, 1], 0, line);
            }
            let b = [12, y, side - 24, step - 2];
            if page == *p || (page == RULES && *p == SHIELD) {
                s.rect(b, 8, active)
            }
            s.hitbox(b, Act::Panel(*p), a);
            let selected = page == *p || (page == RULES && *p == SHIELD);
            if selected {
                s.rect([12, y + 4, 3, step - 10], 2, accent)
            }
            let icon = match *p {
                MENU => icons::MENU_LINES,
                BOOK => icons::BOOKMARK,
                HIST => icons::HISTORY,
                DOWNLOADS => icons::DOWNLOAD,
                READING => icons::READING,
                SETS => icons::STACK,
                SHIELD => icons::SHIELD,
                GENERAL => icons::SLIDERS,
                LOOK => icons::PALETTE,
                SMART => icons::SPEED,
                PRIV => icons::LOCK,
                SITES => icons::GLOBE,
                FILES => icons::FOLDER,
                _ => icons::INFO,
            };
            s.glyph(
                31,
                y + step / 2 - 1,
                17,
                icon,
                if selected { accent } else { dim },
            );
            s.text(
                [49, y, side - 64, step - 2],
                if side < 200 && *p == PRIV {
                    "Приватность"
                } else if side < 200 && *p == SMART {
                    "Быстродействие"
                } else {
                    PAGES[*p]
                },
                if side < 200 { 13 } else { 14 },
                if selected { 600 } else { 400 },
                if page == *p || (page == RULES && *p == SHIELD) {
                    accent
                } else {
                    ink
                },
                false,
            )
        }
        let bw = (w - side - 58).min(820);
        let bx = side + (w - side - bw) / 2;
        let searching = page <= ABOUT && !a.filter.is_empty();
        s.text(
            [bx, sy, bw - 42, 38],
            if searching {
                "Результаты поиска"
            } else if page == ADD && a.edit_pin.is_some() {
                "Изменить ярлык"
            } else if page == ADD && a.from == Some(GENERAL) {
                "Домашний сайт"
            } else {
                PAGES[page]
            },
            26,
            600,
            ink,
            false,
        );
        s.icon([bx + bw - 32, sy + 1, 32, 32], Act::Dismiss, a, ink);
        if matches!(page, READING | SETS | SHIELD | RULES) {
            panels::render(&mut s, a, [bx, sy + 54, bw, h - sy - 54], page, colors)
        } else if page == DOWNLOADS {
            downloads_panel(
                &mut s,
                a,
                [bx, sy + 54, bw, h - sy - 54],
                [ink, dim, base, field, accent],
            );
        } else {
            let mut rows: Vec<(String, String, Act)> = vec![];
            for (i, (name, group, opts, _)) in OPTS.iter().enumerate() {
                if cfg!(feature = "preview") && i == 29 {
                    continue;
                }
                if if searching {
                    name.to_lowercase().contains(&a.filter)
                        || opts.iter().any(|s| s.to_lowercase().contains(&a.filter))
                } else {
                    *group == page
                } {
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
            let mut y = sy + 54;
            if page <= ABOUT {
                let hint = [
                    "Поиск, запуск и поведение браузера",
                    "Тема, новая вкладка и кнопки панели",
                    "Работа фоновых вкладок и звук",
                    "История, фильтрация и личные данные",
                    "Разрешения и отображение сайтов",
                    "Сохранение файлов и перенос закладок",
                    "Версия браузера и обновления",
                ][page];
                let count = format!("Найдено настроек во всех разделах — {}", rows.len());
                s.text(
                    [bx, sy + 42, bw, 23],
                    if searching { &count } else { hint },
                    14,
                    400,
                    dim,
                    false,
                );
                y += 26;
            }
            if page <= ABOUT {
                s.rect(
                    [bx, y, bw, 39],
                    10,
                    if a.finder_focus { accent } else { line },
                );
                s.rect([bx + 1, y + 1, bw - 2, 37], 9, field);
                s.glyph(bx + 21, y + 19, 18, icons::SEARCH, dim);
                s.field = Some(([bx + 40, y + 9, bw - 56, 22], field, ink));
                y += 54
            }
            let mut push = |label: &str, value: &str, op: usize| {
                rows.push((label.into(), value.into(), Act::Do(op)))
            };
            match page {
                _ if searching => {}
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
                    for (label, key, act) in [
                        ("Две страницы рядом", "F8", Act::Split(None)),
                        ("Читать позже", "Ctrl+Shift+L", Act::SaveArticle),
                        ("Сохранить набор вкладок", "Ctrl+Shift+D", Act::SaveSet),
                        (
                            "Копировать ссылку без меток",
                            "Ctrl+Shift+C",
                            Act::CopyClean,
                        ),
                    ] {
                        rows.push((label.into(), key.into(), act))
                    }
                }
                GENERAL => {
                    push("Адрес домашнего сайта", &a.prefs.home, 8);
                    push("Браузер по умолчанию", "Выбрать в Windows", 28)
                }
                PRIV => {
                    push(
                        "Свой фильтр",
                        &format!("Доменов: {}", a.prefs.blocked_domains.len()),
                        32,
                    );
                    push(
                        "Исключения фильтра",
                        &format!("Сайтов: {}", a.prefs.exceptions.len()),
                        27,
                    );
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
                    if !a.prefs.folder.is_empty() {
                        push("Вернуть системную папку", "Загрузки Windows", 31);
                    }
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
                    if cfg!(feature = "preview") {
                        push("Тестовая сборка", "Отдельный профиль · Без обновлений", 99);
                    } else {
                        push("Проверить обновления", &a.status, 20);
                    }
                    push("NOIVARD Studio", "Репозиторий на GitHub", 22);
                    push("Интерфейс", "Rust + Win32", 99);
                    push("От запуска кода до отрисовки", &a.timing, 99);
                    push("Веб-движок", "Microsoft WebView2", 99);

                    push("Лицензии компонентов", "Открыть", 30);
                    push("Открыть папку профиля", "", 18)
                }
                ADD => {
                    s.text(
                        [bx, y, bw, 25],
                        if a.from == Some(GENERAL) {
                            "Введите адрес домашней страницы"
                        } else {
                            "Адрес и название ярлыка"
                        },
                        14,
                        400,
                        dim,
                        false,
                    );
                    y += 36;
                    s.rect([bx, y, bw, 44], 9, field);
                    s.field = Some(([bx + 12, y + 10, bw - 24, 25], field, ink));
                    y += 54;
                    if a.from != Some(GENERAL) {
                        s.rect([bx, y, bw, 44], 9, field);
                        s.pin_name = Some(([bx + 12, y + 10, bw - 24, 25], field, ink));
                        y += 56;
                    }
                    push(
                        if a.from == Some(GENERAL) {
                            "Сохранить адрес"
                        } else if a.edit_pin.is_some() {
                            "Сохранить ярлык"
                        } else {
                            "Добавить ярлык"
                        },
                        "Enter",
                        19,
                    )
                }
                TABS => {
                    s.rect([bx, y, bw, 42], 10, field);
                    s.field = Some(([bx + 14, y + 9, bw - 28, 25], field, ink));
                    y += 58;
                    for (i, t) in a.matching_tabs() {
                        let prefix = if i == a.at {
                            "Текущая  ·  "
                        } else if t.pinned {
                            "Закреплена  ·  "
                        } else {
                            ""
                        };
                        rows.push((
                            format!("{prefix}{}", t.link.label),
                            t.link.url.clone(),
                            Act::Tab(i),
                        ));
                    }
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
            let rh = if page <= ABOUT {
                70
            } else if w < 850 || matches!(page, HIST | BOOK | TABS) {
                54
            } else {
                50
            };
            let view = s.begin_list(a, [bx, y, bw, h - y - 14], rows.len(), rh as usize);
            y = view.y;
            if rows.is_empty() {
                s.text(
                    [bx, y, bw, 45],
                    if !a.filter.is_empty() {
                        "Ничего не найдено"
                    } else if page == BOOK {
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
            for (idx, (label, value, act)) in
                rows.iter().enumerate().skip(view.start).take(view.count)
            {
                let b = [bx, y, bw, rh - 1];
                if page <= ABOUT {
                    let first = idx == 0;
                    let last = idx + 1 == rows.len();
                    let fill = if *act != Act::Do(99) && s.hits.len() as i32 == a.hover {
                        if light {
                            0xeff4fc
                        } else {
                            0x2c3039
                        }
                    } else {
                        base
                    };
                    s.rect([bx, y, bw, rh], if first || last { 14 } else { 0 }, fill);
                    if first && !last {
                        s.rect([bx, y + rh - 16, bw, 16], 0, fill);
                    }
                    if last && !first {
                        s.rect([bx, y, bw, 16], 0, fill);
                    }
                    if !last {
                        s.rect([bx + 18, y + rh - 1, bw - 36, 1], 0, line);
                    }
                } else {
                    s.rect(b, 10, base);
                }
                if *act != Act::Do(99) {
                    if page <= ABOUT {
                        s.hits.push((b, *act));
                    } else {
                        s.hitbox(b, *act, a)
                    }
                }
                if let Act::Set(i) = *act {
                    let toggle = OPTS[i].2.is_empty();
                    let width = if toggle {
                        42
                    } else {
                        (bw * 36 / 100).clamp(152, 242)
                    };
                    let x = bx + bw - width - 18;
                    let cy = y + rh / 2;
                    s.text(
                        [
                            bx + 18,
                            if w >= 850 { y + 9 } else { cy - 14 },
                            x - bx - 26,
                            28,
                        ],
                        label,
                        if w >= 850 { 15 } else { 14 },
                        600,
                        ink,
                        false,
                    );
                    let hint = match i {
                        0 => "Для поиска из адресной строки",
                        1 => "Что открыть после запуска",
                        5 => "Применяется ко всему интерфейсу",
                        6 => "Фирменные волны на стартовой странице",
                        7 => "Высота вкладок и адресной строки",
                        8 => "На стартовой странице",
                        9 => "Ярлыки сайтов на новой вкладке",
                        10 => "Под адресной строкой",
                        11 => "При выгрузке можно потерять текст в формах",
                        14 => "Сохранять посещённые страницы локально",
                        15 => "Блокировать запросы по спискам доменов",
                        26 => "Выбирать папку перед каждой загрузкой",
                        29 => "Проверять новые версии на GitHub",
                        31 => "Размещать список вкладок сбоку",
                        32 => "Открыть или закрыть пару страниц · F8",
                        33 => "Сохранённые материалы · Ctrl+Shift+L",
                        34 => "Отчёт блокировщика для текущего сайта",
                        35 => "Библиотека закладок · Ctrl+B",
                        36 => "Список и ход загрузок · Ctrl+J",
                        37 => "Сохранить страницу в закладки · Ctrl+D",
                        38 => "Перейти на стартовую страницу",
                        2 => "Переходы по ссылкам из других приложений",
                        3 => "Действие при закрытии единственной вкладки",
                        4 => "Страница для кнопки «Домой»",
                        12 => "Сокращает активность невидимых страниц",
                        13 => "Не выгружать страницы с воспроизведением",
                        16 => "Запрашивать разрешение на новое окно",
                        17 => "Встроенное хранение паролей WebView2",
                        18 => "Подставлять сохранённые данные форм",
                        19 => "Начальный масштаб для страниц",
                        20 => "Выполнение скриптов сайтов",
                        21 => "Загрузка изображений сайтов",
                        22 => "Доступ сайтов к камере",
                        23 => "Доступ сайтов к микрофону",
                        24 => "Доступ сайтов к местоположению",
                        25 => "Разрешение на уведомления сайтов",
                        27 => "Показывать подтверждение выхода",
                        28 => "Воспроизведение на неактивных страницах",
                        30 => "Защита от отслеживания движка сайтов",
                        _ => "",
                    };
                    if w >= 850 {
                        s.text(
                            [bx + 18, y + 35, x - bx - 26, 23],
                            if searching { PAGES[OPTS[i].1] } else { hint },
                            13,
                            400,
                            dim,
                            false,
                        );
                    }
                    if toggle {
                        let on = a.prefs.v[i] > 0;
                        s.rect(
                            [x, cy - 11, 42, 22],
                            11,
                            if on {
                                accent
                            } else if light {
                                0xb1b9c7
                            } else {
                                0x54545f
                            },
                        );
                        s.rect(
                            [x + if on { 23 } else { 3 }, cy - 8, 16, 16],
                            8,
                            if on && !light { bg } else { 0xffffff },
                        );
                    } else {
                        s.rect(
                            [x, cy - 16, width, 32],
                            8,
                            if light { 0xcdd4df } else { 0x47474f },
                        );
                        s.rect(
                            [x + 1, cy - 15, width - 2, 30],
                            7,
                            if light { 0xffffff } else { 0x303035 },
                        );
                        s.text(
                            [x + 11, cy - 14, width - 39, 28],
                            value,
                            14,
                            400,
                            ink,
                            false,
                        );
                        s.glyph(x + width - 18, cy, 16, icons::CHEVRON, ink)
                    }
                    y += rh;
                    continue;
                }
                let small = w < 850 || matches!(act, Act::Open(..) | Act::Tab(_));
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
            s.end_list(a, view);
        }
    }

    if rail > 0 {
        if a.home() {
            rail::shift_home(&mut s, rail, before)
        }
        rail::render(&mut s, a, w, h, colors)
    }
    if let Some(pair) = a.pair() {
        rail::panes(&mut s, a, pair, w, h, colors)
    }
    if !a.suggestions.list.is_empty() {
        let height = a.suggestions.height();
        if s.field.is_some_and(|(r, _, _)| r[1] < t + height) {
            s.field = None
        }
        let width = (w - 360).max(380).min(w - rail);
        let x = ((w - width) / 2).max(rail);
        s.rect([rail, t, w - rail, height], 0, base);
        for (i, item) in a.suggestions.list.iter().enumerate() {
            let y = t + 4 + i as i32 * 46;
            let b = [x, y, width, 44];
            if a.suggestions.selected == Some(i) {
                s.rect(b, 8, active)
            }
            s.hitbox(b, Act::Suggest(i), a);
            if let Some(item) = s.site_image(a, &item.link.url, [x + 13, y + 13, 18, 18]) {
                s.list.push(item)
            } else {
                s.glyph(
                    x + 22,
                    y + 22,
                    18,
                    if item.tab.is_some() {
                        icons::FORWARD
                    } else {
                        icons::SEARCH
                    },
                    dim,
                )
            }
            s.text(
                [x + 45, y + 2, width - 160, 21],
                &item.link.label,
                14,
                600,
                ink,
                false,
            );
            s.text(
                [x + 45, y + 22, width - 160, 19],
                &clean(&item.link.url),
                12,
                400,
                dim,
                false,
            );
            s.text(
                [x + width - 104, y, 100, 44],
                item.source,
                12,
                400,
                accent,
                true,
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
        s.rect(b, 12, 0x38383e);
        s.text(b, &a.notice, 14, 400, 0xffffff, true)
    }
    s
}
#[cfg(not(windows))]
include!("preview.rs");

fn downloads_panel(
    s: &mut Scene,
    a: &App,
    [x, y, w, h]: R,
    [ink, dim, base, field, accent]: [C; 5],
) {
    use downloads::{Command::*, State};
    let light = a.prefs.v[5] == 1;
    let highlight = if light { 0x1854b2 } else { 0x89ccff };
    let clear = a.downloads.iter().any(|e| !e.active());
    let width = w - if clear { 248 } else { 114 };
    s.rect([x, y, width, 38], 10, base);
    s.glyph(x + 19, y + 19, 18, icons::SEARCH, dim);
    s.field = Some(([x + 35, y + 8, width - 44, 23], base, ink));
    let folder = [x + width + 8, y, 106, 38];
    s.rect(folder, 10, base);
    s.hitbox(folder, Act::Do(14), a);
    s.glyph(folder[0] + 22, y + 19, 18, icons::FOLDER, accent);
    s.text([folder[0] + 40, y, 63, 38], "Папка", 14, 500, ink, false);
    if clear {
        let b = [x + w - 126, y, 126, 38];
        s.rect(b, 10, base);
        s.hitbox(b, Act::Transfer(0, Clear), a);
        s.text(b, "Очистить список", 13, 400, ink, true)
    }
    let mut entries: Vec<_> = a
        .downloads
        .iter()
        .filter(|e| e.path.to_lowercase().contains(&a.filter))
        .collect();
    entries.sort_by_key(|e| !e.active());
    if entries.is_empty() {
        let mid = y + 40 + (h - 40) / 2;
        let empty = a.filter.is_empty();
        s.glyph(
            x + w / 2,
            mid - 42,
            36,
            if empty {
                icons::DOWNLOAD
            } else {
                icons::SEARCH
            },
            dim,
        );
        s.text(
            [x, mid - 12, w, 28],
            if empty {
                "Пока нет загрузок"
            } else {
                "Файлы не найдены"
            },
            18,
            600,
            ink,
            true,
        );
        s.text(
            [x, mid + 18, w, 26],
            if !empty {
                "Попробуйте другое название"
            } else if a.private {
                "Список исчезнет при закрытии приватного окна"
            } else {
                "Здесь появятся скачанные файлы и ход загрузки"
            },
            13,
            400,
            dim,
            true,
        );
        return;
    }
    let view = s.begin_list(a, [x, y + 54, w, h - 102], entries.len(), 88);
    let (start, cap) = (view.start, view.count);
    for (i, e) in entries.iter().skip(start).take(cap).enumerate() {
        let y = view.y + i as i32 * 88;
        let (main, extra) = e.actions();
        let color = match e.state {
            State::Running => highlight,
            State::Done => {
                if light {
                    0x147352
                } else {
                    0x86dfb8
                }
            }
            State::Error(_) => {
                if light {
                    0xb5393a
                } else {
                    0xff9797
                }
            }
            _ => dim,
        };
        s.rect([x, y, w, 80], 12, base);
        s.rect([x + 12, y + 17, 42, 42], 11, field);
        s.glyph(
            x + 33,
            y + 38,
            24,
            match e.state {
                State::Paused => icons::PAUSE,
                State::Done => icons::DOCUMENT,
                _ => icons::DOWNLOAD,
            },
            color,
        );
        let name = e.path.rsplit(['/', '\\']).next().unwrap_or("");
        let label_w = w - if main.is_some() { 226 } else { 125 };
        s.text(
            [x + 66, y + 12, label_w, 23],
            &clean(name),
            15,
            600,
            ink,
            false,
        );
        s.text(
            [x + 66, y + 37, w - 125, 22],
            &e.label(),
            12,
            400,
            color,
            false,
        );
        if e.active() {
            s.rect([x + 66, y + 65, w - 85, 3], 2, field);
            if e.total > 0 {
                let done = ((w - 85) as f64 * (e.received as f64 / e.total as f64).min(1.)) as i32;
                if done > 0 {
                    s.rect([x + 66, y + 65, done, 3], 2, color)
                }
            }
        }
        if let Some(cmd) = main {
            let (text, icon) = match cmd {
                Reveal => ("В папке", icons::FOLDER),
                Pause => ("Пауза", icons::PAUSE),
                _ => ("Продолжить", icons::PLAY),
            };
            let b = [x + w - 159, y + 6, 113, 30];
            s.hitbox(b, Act::Transfer(e.id, cmd), a);
            s.glyph(b[0] + 15, y + 21, 17, icon, ink);
            s.text([b[0] + 30, y + 6, 83, 30], text, 13, 500, ink, false)
        }
        let b = [x + w - 40, y + 6, 30, 30];
        s.hitbox(b, Act::Transfer(e.id, extra), a);
        s.glyph(b[0] + 15, y + 21, 16, icons::CLOSE, dim)
    }
    s.end_list(a, view);
    let footer = y + h - 43;
    s.text(
        [x, footer, w - 110, 29],
        &format!(
            "{}–{}  /  {}{}",
            start + 1,
            (start + cap).min(entries.len()),
            entries.len(),
            if a.private {
                "   ·   Только в этом окне"
            } else {
                ""
            }
        ),
        13,
        400,
        dim,
        false,
    );
}
