use super::*;
use crate::motion::mix;
#[path = "hub.rs"]
mod hub;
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

#[path = "chrome.rs"]
pub(crate) mod chrome;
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
    Mute(usize),
    Move(i32),
    AddressFocus,
    ClearAddress,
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
    ClearFilter,
    FocusFilter,
    SortLinks(usize),
    Bookmark(Option<usize>),
    SaveVisit(usize),
    CopyLink(usize, usize),
    UndoLink,
    TransferFilter,
    CopyPath(u64),
    Customize,
    Style(usize, usize),
    Photo,
    ResetStart,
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
    Backdrop(R, usize, bool, usize, String, usize),
    Image(R, &'static str),
    Box(R, i32, C),
    TabFace(R, C),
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
    pub header: (usize, i32),
    pub address: R,
    pub start_search: Option<R>,
    pub overlay: bool,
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
    pub fn suggestion_anchor(&self, field: suggestions::Field) -> Option<R> {
        match field {
            suggestions::Field::Address => (self.address[2] > 0).then_some(self.address),
            suggestions::Field::Start => self.start_search,
        }
    }
    pub fn start_pin_shortcut(
        &self,
        key: usize,
        alt: bool,
        control: bool,
        shift: bool,
    ) -> Option<Act> {
        if !alt || control || shift || !(0x31..=0x39).contains(&key) {
            return None;
        }
        let act = Act::Open(ADD, key - 0x31);
        // Use the same current hit target as a click, not merely a saved pin:
        // the grid may be hidden, in customization, or behind another view.
        self.hits
            .iter()
            .enumerate()
            .any(|(i, &([x, y, w, h], candidate))| {
                candidate == act
                    && w > 0
                    && h > 0
                    && y + h <= self.paint_height
                    && self.hit(x + w / 2, y + h / 2) == i as i32
            })
            .then_some(act)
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
pub(crate) fn site_icon(url: &str) -> Option<&'static str> {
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
#[path = "start.rs"]
mod start;
pub fn render(a: &App, w: i32, h: i32) -> Scene {
    let mut s = Scene {
        list: vec![],
        hits: vec![],
        input: None,
        field: None,
        pin_name: None,
        drag: [0; 4],
        header: (0, 0),
        address: [0; 4],
        start_search: None,
        overlay: !a.notice.is_empty() && a.page.is_none() && !a.home(),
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
    if t == 0 {
        return s;
    }
    let rail = a.rail(w);
    let colors = [ink, dim, base, field, accent, active, bg];
    chrome::render(&mut s, a, w, h);
    s.header = (
        s.list.len(),
        a.top() - if a.prefs.v[10] == 1 { 30 } else { 0 },
    );
    if a.prefs.v[10] == 1 && !a.full {
        s.rect([0, t - 30, w, 30], 0, base);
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
        start::home(&mut s, a, w - rail, h, t, rail);
    } else if let Some(page) = a.page {
        let p = self::ink(a);
        let (ink, dim, base, field, accent, line) =
            (p.fg, p.sub, p.panel, p.panel, p.accent, p.line);
        let side = if w < 830 { 184 } else { 216 };
        s.list.push(Item::Backdrop(
            [0, t, w, h - t],
            a.prefs.v[6],
            light,
            2,
            String::new(),
            0,
        ));
        s.rect([10, t + 12, side - 10, h - t - 24], 20, line);
        s.rect([11, t + 13, side - 12, h - t - 26], 19, p.panel);
        let sy = t + 22;
        s.text(
            [61, sy, side - 68, 30],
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
        s.list.push(Item::Image([26, sy + 2, 27, 24], "mark"));
        let step = ((h - t - 99) / 14).clamp(21, 41);
        let pages = [
            GENERAL, LOOK, SMART, PRIV, SITES, FILES, ABOUT, MENU, BOOK, HIST, DOWNLOADS, READING,
            SETS, SHIELD,
        ];
        let position = |page: usize| {
            pages
                .iter()
                .position(|v| *v == if page == RULES { SHIELD } else { page })
                .map(|j| sy + 49 + j as i32 * step + if j >= 7 { 16 } else { 0 })
        };
        if let Some(y) = position(page).or_else(|| a.from.and_then(position)) {
            let selected = a.motion.nav_y(y, position);
            s.rect(
                [17, selected, side - 24, step - 2],
                (step / 2 - 1).min(14),
                mix(base, accent, if light { 0.12 } else { 0.19 }),
            );
            s.rect([17, selected + 5, 3, step - 12], 2, accent);
        }
        for (j, p) in pages.iter().enumerate() {
            let y = position(*p).unwrap();
            if j == 7 {
                s.rect([29, y - 9, side - 49, 1], 0, line);
            }
            let b = [17, y, side - 24, step - 2];
            let selected = page == *p
                || (page == RULES && *p == SHIELD)
                || (page == ADD && a.from == Some(*p));
            let act = Act::Panel(*p);
            let heat = a.motion.heat(act);
            if heat > 0. && !selected {
                s.rect(b, 12, mix(base, accent, heat * 0.10));
            }
            s.hits.push((b, act));
            let dx = (heat * 3.) as i32;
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
                35 + dx,
                y + step / 2 - 1,
                17,
                icon,
                if selected { accent } else { dim },
            );
            s.text(
                [52 + dx, y, side - 61, step - 2],
                if *p == PRIV {
                    "Приватность"
                } else if *p == SMART {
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
            } else {
                a.page_title(page)
            },
            26,
            600,
            ink,
            false,
        );
        hub::icon(
            &mut s,
            a,
            &p,
            [bx + bw - 34, sy + 1, 34, 34],
            Act::Dismiss,
            icons::CLOSE,
            dim,
        );
        if matches!(page, READING | SETS | SHIELD | RULES) {
            panels::render(&mut s, a, [bx, sy + 54, bw, h - sy - 54], page, colors)
        } else if matches!(page, BOOK | HIST | DOWNLOADS) {
            hub::library(&mut s, a, [bx, sy, bw, h - sy], page, &p);
        } else {
            let mut rows: Vec<(String, String, Act)> = vec![];
            for (i, (name, group, opts, _)) in OPTS.iter().enumerate() {
                if cfg!(feature = "preview") && i == 29 {
                    continue;
                }
                if if searching {
                    name.to_lowercase().contains(&a.filter)
                        || setting_hint(i).to_lowercase().contains(&a.filter)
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
                hub::search(&mut s, a, &p, [bx, y, bw, 40]);
                y += 54;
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
                    push("Очистить кэш", &a.cache_info, 10);
                    push("Очистить историю", "", 11)
                }
                SMART => {
                    push("Очистить кэш сайтов", &a.cache_info, 10);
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
                        push(
                            if a.updating {
                                "Отменить обновление"
                            } else {
                                "Проверить обновления"
                            },
                            &a.status,
                            20,
                        );
                        push("Скачать вручную", "Последний релиз на GitHub", 33);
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
                        } else if a.from == Some(BOOK) {
                            "Адрес и название закладки"
                        } else {
                            "Адрес и название ярлыка"
                        },
                        14,
                        400,
                        dim,
                        false,
                    );
                    y += 36;
                    hub::card(&mut s, &p, [bx, y, bw, 44], 0.);
                    s.glyph(bx + 23, y + 22, 18, icons::LINK, accent);
                    s.field = Some(([bx + 44, y + 10, bw - 60, 25], field, ink));
                    y += 54;
                    if a.from != Some(GENERAL) {
                        hub::card(&mut s, &p, [bx, y, bw, 44], 0.);
                        s.glyph(bx + 23, y + 22, 18, icons::PEN, accent);
                        s.pin_name = Some(([bx + 44, y + 10, bw - 60, 25], field, ink));
                        y += 56;
                    }
                    push(
                        if a.from == Some(GENERAL) {
                            "Сохранить адрес"
                        } else if a.from == Some(BOOK) {
                            "Сохранить закладку"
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
                let row_y = y;
                y += rh;
                let y = row_y + a.motion.row_offset(idx - view.start);
                let b = [bx, y, bw, rh - 7];
                let heat = a.motion.heat(*act);
                if *act == Act::Do(19) {
                    hub::button(
                        &mut s,
                        a,
                        &p,
                        [bx, y, 216, 40],
                        *act,
                        icons::DONE,
                        label,
                        true,
                    );
                    hub::button(
                        &mut s,
                        a,
                        &p,
                        [bx + 228, y, 110, 40],
                        Act::Dismiss,
                        icons::CLOSE,
                        "Отмена",
                        false,
                    );
                    continue;
                }
                let actionable = *act != Act::Do(99);
                hub::card(&mut s, &p, b, if actionable { heat } else { 0. });
                if actionable {
                    s.hits.push((b, *act));
                }
                if let Act::Set(i) = *act {
                    let toggle = OPTS[i].2.is_empty();
                    let width = if toggle {
                        42
                    } else {
                        (bw * 36 / 100).clamp(152, 242)
                    };
                    let x = bx + bw - width - 18;
                    let cy = y + (rh - 7) / 2;
                    let left = if w >= 850 { bx + 62 } else { bx + 15 };
                    if w >= 850 {
                        hub::setting_icon(&mut s, &p, bx + 32, cy, i, heat);
                    }

                    s.text(
                        [
                            left,
                            if w >= 850 { y + 7 } else { cy - 14 },
                            x - left - 8,
                            28,
                        ],
                        label,
                        if w >= 850 { 15 } else { 14 },
                        600,
                        ink,
                        false,
                    );
                    let hint = setting_hint(i);
                    if w >= 850 {
                        s.text(
                            [left, y + 32, x - left - 8, 23],
                            if searching { PAGES[OPTS[i].1] } else { hint },
                            13,
                            400,
                            dim,
                            false,
                        );
                    }
                    if toggle {
                        let k = a.motion.toggle(i, a.prefs.v[i] != 0);
                        let off = if light { 0x9da8be } else { 0x555e74 };
                        s.rect([x, cy - 12, 44, 24], 12, mix(off, accent, k));
                        let pulse = (a.motion.pulse(*act) * 2.) as i32;
                        s.rect(
                            [
                                x + 3 + (20. * k).round() as i32 - pulse / 2,
                                cy - 9,
                                18 + pulse,
                                18,
                            ],
                            9,
                            mix(0xffffff, p.on, k),
                        );
                    } else {
                        s.rect([x, cy - 17, width, 34], 12, mix(line, accent, heat));
                        s.rect([x + 1, cy - 16, width - 2, 32], 11, p.well);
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
    #[cfg(not(windows))]
    if !a.suggestions.list.is_empty() {
        let height = a.suggestions.height();
        let (x, y, width) = if let Some([x, y, w, h]) = s
            .suggestion_anchor(suggestions::Field::Start)
            .filter(|_| a.suggestions.field == suggestions::Field::Start)
        {
            let below = y + h + 6;
            let top = if below + height <= s.paint_height {
                below
            } else {
                y - height - 6
            };
            s.rect([x, top, w, height], 16, base);
            (x, top, w)
        } else {
            if s.field.is_some_and(|(r, _, _)| r[1] < t + height) {
                s.field = None
            }
            let width = (w - 360).max(380).min(w - rail);
            let x = ((w - width) / 2).max(rail);
            s.rect([rail, t, w - rail, height], 0, base);
            (x, t, width)
        };
        for (i, item) in a.suggestions.list.iter().enumerate() {
            let y = y + 4 + i as i32 * 46;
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
        s.rect(b, 16, 0x303443);
        if a.removed.is_some() {
            s.text(
                [b[0] + 16, b[1], 290, 34],
                &a.notice,
                14,
                500,
                0xffffff,
                false,
            );
            let undo = [b[0] + 300, b[1] + 3, 104, 28];
            s.hits.push((undo, Act::UndoLink));
            s.rect(undo, 14, 0xabbcff);
            s.text(undo, "Вернуть", 13, 600, 0x1b2035, true);
        } else {
            s.text(b, &a.notice, 14, 400, 0xffffff, true)
        }
    }
    s
}
#[cfg(not(windows))]
include!("preview.rs");

fn setting_hint(i: usize) -> &'static str {
    match i {
        0 => "Для поиска из адресной строки",
        1 => "Прошлые вкладки восстанавливаются автоматически",
        5 => "Применяется ко всему интерфейсу",
        6 => "Палитра стартовой страницы и панели",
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
        39 => "Переходы во вкладках, на стартовой и в меню",
        40 => "Квадратные, круглые или широкие кнопки",
        41 => "На небольшом экране размер подстраивается",
        42 => "Показывать названия под значками сайтов",
        43 => "Показывать NOIVARD над строкой поиска",
        44 => "Список чтения и наборы на стартовой",
        45 => "Плавные переливы или классический фон",
        46 => "Для своего фото на стартовой странице",
        48 => "Лимит WebView2 после перезапуска всех окон",
        47 => "Максимум в одной строке на широком экране",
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
    }
}
