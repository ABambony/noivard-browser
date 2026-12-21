use super::*;
use crate::motion::mix;
#[path = "ext_panel.rs"]
mod ext_panel;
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
    let t = crate::studio_theme::for_app(a);
    Ink {
        fg: t.text,
        sub: t.soft,
        panel: t.panel,
        line: t.line,
        accent: t.accent,
        on: t.on_accent,
        well: t.well,
    }
}

#[path = "tab_finder.rs"]
mod tab_finder;
#[path = "chrome.rs"]
pub(crate) mod chrome;
#[path = "panels.rs"]
mod panels;
#[path = "rail.rs"]
mod rail;
#[path = "scroll.rs"]
mod scroll;
#[path = "shield_panel.rs"]
mod shield_panel;
pub type R = [i32; 4];
pub type C = u32;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Tab(usize),
    FinderFilter,
    FinderMute(usize),
    FinderOpen(usize),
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
    BookmarkFolder(usize),
    BookmarkParent,
    Organize(bookmark_manager::Cmd),
    SaveVisit(usize),
    CopyLink(usize, usize),
    UndoLink,
    SelectTransferFilter(usize),
    Extension(extensions::Cmd),
    CopyPath(u64),
    Customize,
    Style(usize, usize),
    Photo,
    ResetStart,
    Go,
    Add,
    Transfer(u64, downloads::Command),
    #[cfg(not(windows))]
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
    PauseShield,
    UpdateShield,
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
    Glyph(R, icons::Icon, C),
    Text(R, String, i32, i32, C, bool),
    SettingsText(R, String, i32, i32, C, bool),
}
pub struct Scene {
    pub setting_keys: Vec<(Act, usize, usize)>,
    pub extension_keys: Vec<(extensions::Cmd, Option<(usize, usize)>)>,
    extension_view: usize,
    setting_view: usize,
    pub list: Vec<Item>,
    pub hits: Vec<(R, Act)>,
    pub finder_target: Option<usize>,
    pub finder_height: Option<usize>,
    pub bookmark_search_target: Option<Act>,
    pub input: Option<(R, C, C)>,
    pub field: Option<(R, C, C)>,
    pub pin_name: Option<(R, C, C)>,
    pub drag: R,
    pub paint_height: i32,
    pub header: (usize, i32),
    pub address: R,
    pub start_search: Option<R>,
    pub overlay: bool,
    pub service_window: Option<R>,
    pub service_items: std::ops::Range<usize>,
    pub maxscroll: usize,
    pub bar: Option<scroll::Scrollbar>,
}
pub fn inside([x, y, w, h]: R, a: i32, b: i32) -> bool {
    a >= x && b >= y && a < x + w && b < y + h
}
impl Scene {
    pub(crate) fn extension_step(
        &self,
        current: Option<extensions::Cmd>,
        forward: bool,
        offset: usize,
    ) -> Option<(extensions::Cmd, usize)> {
        extensions::step_key(
            &self.extension_keys,
            current,
            forward,
            offset,
            self.extension_view,
        )
    }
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
    fn settings_text(&mut self, r: R, t: &str, size: i32, weight: i32, color: C, center: bool) {
        debug_assert!(matches!(weight, 400 | 600));
        self.list
            .push(Item::SettingsText(r, t.to_owned(), size, weight, color, center))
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
                } else {
                    crate::studio_theme::for_app(app).hover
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
        let col = if a == Act::Star && app.prefs.is_star(&app.tab().link.url) {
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
#[path = "settings.rs"]
mod settings;
#[cfg(windows)]
pub(crate) use settings::choose_anchor as settings_choice_anchor;
#[path = "service_layout.rs"]
mod service_layout;
use service_layout::page_icon;
#[cfg(test)]
#[path = "service_layout_tests.rs"]
mod service_layout_tests;
#[path = "start.rs"]
mod start;
pub fn render(a: &App, w: i32, h: i32) -> Scene {
    let mut s = Scene {
        setting_keys: Vec::new(),
        extension_keys: vec![],
        extension_view: 0,
        setting_view: 0,
        list: vec![],
        hits: vec![],
        bookmark_search_target: None,
        finder_target: None,
        finder_height: None,
        input: None,
        field: None,
        pin_name: None,
        drag: [0; 4],
        header: (0, 0),
        address: [0; 4],
        start_search: None,
        service_window: None,
        service_items: 0..0,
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
    let c = crate::studio_theme::for_app(a);
    let (bg, base, ink, dim, field, active, accent) =
        (c.bg, c.panel, c.text, c.soft, c.well, c.active, c.accent);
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
        let mut items = a
            .prefs
            .root_bookmarks()
            .take(((w - 24) / 150).max(1) as usize)
            .peekable();
        if items.peek().is_none() {
            s.text(
                [20, t - 31, w - 40, 29],
                "Ctrl+D   Добавить страницу в закладки",
                12,
                400,
                dim,
                false,
            )
        }
        for (column, (slot, l)) in items.enumerate() {
            let r = [12 + column as i32 * 150, t - 29, 148, 26];
            s.hitbox(r, Act::Open(BOOK, a.root_bookmark_route(slot)), a);
            s.text(r, &l.label, 13, 400, ink, true)
        }
    }
    let before = (s.list.len(), s.hits.len());
    let sheet = a.service_overlay();
    let show_home = a.home() || (sheet && a.tab().link.url.is_empty());
    if (a.page.is_none() || sheet) && a.tab().crashed {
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
    } else if show_home {
        start::home(&mut s, a, w - rail, h, t, rail);
        if rail > 0 {
            rail::shift_home(&mut s, rail, before);
        }
    }
    if sheet {
        // The owner remains painted, not interactive. Its native search edit
        // must never sit on top of a service field.
        s.hits.truncate(before.1);
        s.field = None;
        s.pin_name = None;
        s.start_search = None;
    }
    if rail > 0 {
        rail::render(&mut s, a, w, h, colors)
    }
    if let Some(pair) = a.pair() {
        rail::panes(&mut s, a, pair, w, h, colors)
    }
    if let Some(page) = a.page.filter(|p| *p <= ABOUT) {
        let deck = [rail, t, w - rail, h - t];
        let bounds = if sheet {
            service_layout::window(a, deck, w)
        } else {
            deck
        };
        let start = (s.list.len(), s.hits.len());
        settings::render(&mut s, a, &self::ink(a), bounds[2], bounds[3], page, sheet);
        service_layout::place(&mut s, start, bounds);
        if sheet {
            s.service_window = Some(bounds);
            s.service_items = start.0..s.list.len();
        }
    }
    if let Some(page) = a.page.filter(|p| *p > ABOUT) {
        let deck = [rail, t, w - rail, h - t];
        let bounds = if sheet {
            service_layout::window(a, deck, w)
        } else {
            deck
        };
        let [dx, dy, w, h] = bounds;
        let (start, hit_start) = (s.list.len(), s.hits.len());
        let t = if sheet { 31 } else { 0 };

        let p = self::ink(a);
        let (ink, dim, base, field, accent, line) =
            (p.fg, p.sub, p.panel, p.panel, p.accent, p.line);
        let compact = w < 720;
        let all_pages = [
            GENERAL, EXTENSIONS, DOWNLOADS, BOOK, HIST, READING, SETS, SHIELD, MENU,
        ];
        // Short task windows retain navigation between settings sections,
        // not a second copy of every command already available in the browser.
        let pages: &[usize] = if !sheet { &all_pages } else { &[] };
        let side = if pages.is_empty() {
            0
        } else if compact {
            145
        } else if w < 830 {
            166
        } else {
            212
        };
        if sheet {
            s.service_window = Some(bounds);
            s.list.push(Item::Clip([0, 0, w, h]));
            s.rect([0, 0, w, h], 10, p.line);
            s.rect([1, 1, w - 2, h - 2], 9, p.panel);
            s.rect([1, 30, w - 2, h - 31], 8, p.well);
            s.rect([9, 30, w - 18, 1], 0, p.line);
            s.list.push(Item::Image([13, 8, 18, 16], "mark"));
            s.text(
                [39, 2, w - 96, 28],
                if a.private {
                    "NOIVARD · Приватное окно"
                } else {
                    "NOIVARD"
                },
                12,
                600,
                p.sub,
                false,
            );
            hub::icon(
                &mut s,
                a,
                &p,
                [w - 37, 2, 32, 27],
                Act::Dismiss,
                icons::CLOSE,
                dim,
            );
        } else {
            s.rect([0, 0, w, h], 0, service_layout::canvas(a));
        }
        let sy = t + if sheet { 10 } else { 24 };
        if side > 0 {
            s.rect([0, 0, side, h], 0, p.panel);
            s.rect([side - 1, 0, 1, h], 0, mix(p.panel, p.line, 0.68));
            if !sheet {
                s.list
                    .push(Item::Image([20, sy + 3, 23, 21], "mark"));
                if !compact {
                    s.text(
                        [52, sy, side - 62, 30],
                        if a.private {
                            "Приватное окно"
                        } else {
                            "NOIVARD"
                        },
                        15,
                        620,
                        ink,
                        false,
                    );
                }
                s.text([19, sy + 41, side - 34, 19], "СЕРВИСЫ", 11, 600, dim, false);
            }
        }
        let nav_y = sy + if sheet { 5 } else { 70 };
        let gap = if pages.len() > 7 { 8 } else { 0 };
        let step = ((h - nav_y - gap - 12) / (pages.len() as i32).max(1)).clamp(22, 38);
        let position = |page: usize| {
            pages
                .iter()
                .position(|v| *v == if page == RULES { SHIELD } else { page })
                .map(|j| nav_y + j as i32 * step + if j >= 6 { gap } else { 0 })
        };
        if let Some(y) = position(page).or_else(|| a.from.and_then(position)) {
            let selected = a.motion.nav_y(y, position);
            s.rect(
                [12, selected, side - 24, step - 2],
                6,
                mix(base, accent, if light { 0.13 } else { 0.17 }),
            );
            s.rect([12, selected + 6, 2, (step - 14).max(1)], 1, accent);
        }
        for (j, p) in pages.iter().enumerate() {
            let y = position(*p).unwrap();
            if j == 6 {
                s.rect([18, y - 6, side - 36, 1], 0, mix(base, line, 0.67));
            }
            let b = [12, y, side - 24, step - 2];
            let selected = page == *p
                || (page == RULES && *p == SHIELD)
                || (page == ADD && a.from == Some(*p));
            let act = Act::Panel(*p);
            let heat = a.motion.heat(act);
            if heat > 0. && !selected {
                s.rect(b, 6, mix(base, accent, heat * 0.10));
            }
            s.hits.push((b, act));
            let dx = (heat * 2.) as i32;
            let icon = page_icon(*p);
            s.glyph(
                35 + dx,
                y + step / 2 - 1,
                17,
                icon,
                if selected { accent } else { dim },
            );
            s.text(
                [
                    if compact { 46 } else { 52 } + dx,
                    y,
                    side - if compact { 50 } else { 61 },
                    step - 2,
                ],
                if compact && *p == FILES {
                    "Файлы"
                } else if compact && *p == SMART {
                    "Скорость"
                } else if compact && *p == READING {
                    "Чтение"
                } else if compact && *p == SETS {
                    "Наборы"
                } else if *p == GENERAL {
                    "Настройки"
                } else if *p == PRIV {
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
        let (bx, bw) = service_layout::workspace(w, side, sheet);
        if page != DOWNLOADS {
            s.text(
                [bx, sy, bw - 42, 38],
                a.page_title(page),
                if sheet { 25 } else { 30 },
                620,
                ink,
                false,
            );
            if !sheet {
                hub::icon(
                    &mut s,
                    a,
                    &p,
                    [bx + bw - 34, sy + 1, 34, 34],
                    Act::Dismiss,
                    icons::CLOSE,
                    dim,
                );
            }
        }
        if page == DOWNLOADS {
            // The file library owns its title and filters, but not the frame.
            let deck_w = if sheet { w } else { (w - side).min(1136) };
            hub::library(&mut s, a, [side, t, deck_w, h - t], page, &p);
        } else if page == TABS {
            tab_finder::render(&mut s,a,[bx, sy+54, bw, h-sy-54],&p);
        } else if page == EXTENSIONS {
            ext_panel::render(&mut s, a, [bx, sy + 54, bw, h - sy - 54], &p);
        } else if page == SHIELD {
            shield_panel::render(&mut s, a, [bx, sy + 54, bw, h - sy - 54], &p)
        } else if matches!(page, READING | SETS | RULES) {
            panels::render(&mut s, a, [bx, sy + 54, bw, h - sy - 54], page, colors)
        } else if matches!(page, BOOK | HIST) {
            hub::library(&mut s, a, [bx, sy, bw, h - sy], page, &p);
        } else {
            let mut rows: Vec<(String, String, Act)> = vec![];
            let mut y = sy + 54;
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
                _ => {}
            }
            let rh = if w < 850 || matches!(page, HIST | BOOK | TABS) {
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
        if sheet {
            s.list.push(Item::EndClip);
        }
        service_layout::place(&mut s, (start, hit_start), [dx, dy, w, h]);
        if sheet {
            s.service_items = start..s.list.len();
        }
    }
    #[cfg(not(windows))]
    if !a.suggestions.list.is_empty() {
        let count = a.suggestions.list.len();
        let overlay = s
            .suggestion_anchor(suggestions::Field::Start)
            .filter(|_| a.suggestions.field == suggestions::Field::Start);
        let (x, y, width, rows) = if let Some([x, y, w, h]) = overlay {
            let below = y + h + 6;
            let above = y - 6;
            let (rows, up) = suggestions::fit_rows(s.paint_height - below, above, count, 8, SUGGEST_ROW);
            let height = 8 + rows as i32 * SUGGEST_ROW;
            let top = if up { above - height } else { below };
            if rows > 0 { s.rect([x, top, w, height], 16, base); }
            (x, top, w, rows)
        } else {
            let rows = (((s.paint_height - t - 8).max(0) / SUGGEST_ROW) as usize).min(count);
            let height = 8 + rows as i32 * SUGGEST_ROW;
            if s.field.is_some_and(|(r, _, _)| r[1] < t + height) {
                s.field = None
            }
            let width = (w - 360).max(380).min(w - rail);
            let x = ((w - width) / 2).max(rail);
            if rows > 0 { s.rect([rail, t, w - rail, height], 0, base); }
            (x, t, width, rows)
        };
        let first = a.suggestions.selected.map_or(0, |sel| (sel + 1).saturating_sub(rows));
        let theme = crate::studio_theme::for_app(a);
        for (vis, (i, item)) in a.suggestions.list.iter().enumerate().skip(first).take(rows).enumerate() {
            let top = y + 4 + vis as i32 * SUGGEST_ROW;
            let b = [x + 4, top, (width - 8).max(1), SUGGEST_ROW];
            s.hitbox(b, Act::Suggest(i), a);
            suggestion_row(&mut s.list, b, item, theme, if a.suggestions.selected == Some(i) { 1. } else { 0. }, false);
        }
    }

    if a.until > Instant::now() && !a.notice.is_empty() {
        let b = if let Some([x, y, cw, ch]) = s.service_window {
            let nw = cw.min(430) - 20;
            [x + (cw - nw) / 2, y + ch - 48, nw, 34]
        } else {
            [
                w / 2 - 205,
                if a.page.is_none() && !a.home() {
                    4
                } else {
                    h - 51
                },
                410,
                34,
            ]
        };
        s.rect(b, 16, c.text);
        if a.removed.is_some() || a.bookmark_undo.is_some() {
            s.text([b[0] + 16, b[1], 290, 34], &a.notice, 14, 500, c.bg, false);
            let undo = [b[0] + 300, b[1] + 3, 104, 28];
            s.hits.push((undo, Act::UndoLink));
            s.rect(undo, 14, c.bg);
            s.text(undo, "Вернуть", 13, 600, c.text, true);
        } else {
            s.text(b, &a.notice, 14, 400, c.bg, true)
        }
    }
    if s.service_window.is_some() {
        s.service_items.end = s.list.len();
    }
    s
}
pub(crate) const SUGGEST_ROW: i32 = 48;

// Used by the native popup and the static review renderer.
pub(crate) fn suggestion_row(
    out: &mut Vec<Item>, [x, y, w, h]: R, item: &suggestions::Suggestion,
    t: crate::studio_theme::Palette, hot: f32, pointer: bool,
) {
    use suggestions::Target;
    let (verb, glyph) = match item.target {
        Target::Tab(_) => ("К вкладке", icons::STACK),
        Target::Reading(_) => ("Читать", icons::READING),
        Target::Set(_) => ("Открыть набор", icons::STACK),
        Target::Search => ("Искать", icons::SEARCH),
        Target::Navigate => ("Открыть", match item.source {
            "Закладка" => icons::BOOKMARK,
            "История" => icons::HISTORY,
            "Ярлык" => icons::STAR,
            _ => icons::GLOBE,
        }),
    };
    let mid = y + h / 2;
    if hot > 0. || pointer {
        let heat = hot.max(if pointer { 0.42 } else { 0. });
        out.push(Item::Box([x, y, w, h], 9, mix(t.panel, t.hover, heat)));
    }
    let x_text = x + 40;
    let wide = w >= 310;
    let badge = if wide { 105 } else { 0 };
    let text_w = (w - 48 - badge).max(1);
    if matches!(item.target, Target::Navigate) {
        if let Some(name) = site_icon(&item.link.url) {
            out.push(Item::Image([x + 11, mid - 9, 18, 18], name));
        } else {
            out.push(Item::Glyph([x + 10, mid - 10, 20, 20], glyph, t.soft));
        }
    } else {
        out.push(Item::Glyph([x + 10, mid - 10, 20, 20], glyph, t.accent));
    }
    let label = if item.link.label.is_empty() {
        host(&item.link.url).unwrap_or(&item.link.url)
    } else {
        &item.link.label
    };
    let detail = clean(&item.detail);
    let secondary = match (wide, detail.is_empty(), item.target) {
        (true, _, Target::Search) => detail,
        (true, true, _) => item.source.to_string(),
        (true, false, _) => format!("{} · {detail}", item.source),
        (false, true, _) => format!("{verb} · {}", item.source),
        (false, false, _) => format!("{verb} · {} · {detail}", item.source),
    };
    out.push(Item::Text([x_text, y + 4, text_w, 22], label.into(), 14, 500, t.text, false));
    out.push(Item::Text([x_text, y + 25, text_w, 18], secondary, 12, 400, t.soft, false));
    if wide {
        let r = [x + w - 102, mid - 11, 94, 22];
        out.push(Item::Box(r, 11, mix(t.panel, t.accent, 0.09 + 0.08 * hot)));
        out.push(Item::Text(r, verb.into(), 12, 500, t.accent, true));
    }
}
#[cfg(test)]
mod suggestion_presentation_tests {
    use super::*;
    #[cfg(not(windows))]
    use suggestions::Field;
    use suggestions::{Suggestion, Target};

    #[test]
    fn suggestion_rows_distinguish_actions_and_never_show_search_destination_url() {
        let app = App::new(Prefs::default(), false, PathBuf::new());
        for (target, source, title, detail, url, action) in [
            (Target::Tab(12), "Вкладка", "Документация", "https://example.test/doc", "https://example.test/doc", "К вкладке"),
            (Target::Navigate, "Закладка", "Документация", "https://example.test/doc", "https://example.test/doc", "Открыть"),
            (Target::Search, "Поиск", "Искать «трек»", "Поисковик", "https://example.test/?opaque=internal", "Искать"),
            (Target::Set(19), "Набор вкладок", "Работа", "4 вкладки", "", "Открыть набор"),
        ] {
            for w in [235, 340, 720] {
                let row = Suggestion { target, link: Link::new(title, url), tab: None, source, detail: detail.into() };
                let t = crate::studio_theme::for_app(&app);
                let mut items = Vec::new();
                suggestion_row(&mut items, [3, 11, w, SUGGEST_ROW], &row, t, 0.7, false);
                let text: Vec<_> = items.iter().filter_map(|i| match i {
                    Item::Text([x, y, width, height], label, ..) => {
                        assert!(x + width <= 3 + w && y + height <= 11 + SUGGEST_ROW);
                        Some(label.as_str())
                    }
                    _ => None,
                }).collect();
                assert!(text.contains(&title) && text.iter().any(|s| s.contains(action)));
                assert!(text.iter().any(|s| s.contains(detail)));
                assert!(!text.iter().any(|s| s.contains("opaque=internal")));
            }
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn start_review_popup_only_registers_complete_nonoverlapping_rows() {
        let mut app = App::new(Prefs::default(), false, PathBuf::new());
        for i in 0..8 {
            app.prefs.stars.push(Link::new("Bookmark smoke", &format!("https://example.test/{i}")));
        }
        app.suggest(Field::Start, "bookmark");
        let count = app.suggestions.list.len();
        assert!(count > 3);
        app.suggestions.selected = Some(count - 1);
        for (w, h) in [(660, 510), (890, 542), (1160, 760)] {
            let scene = render(&app, w, h);
            let anchor = scene.suggestion_anchor(Field::Start).unwrap();
            let hits: Vec<_> = scene.hits.iter().filter_map(|(r, act)| match act {
                Act::Suggest(i) => Some((*r, *i)),
                _ => None,
            }).collect();
            assert!(hits.iter().any(|(_, i)| *i == count - 1));
            for ([x, y, width, h], _) in hits {
                assert!(x >= 0 && x + width <= w && y >= 0 && y + h <= scene.paint_height);
                assert!(y + h <= anchor[1] || y >= anchor[1] + anchor[3]);
            }
        }
    }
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
        15 => "Блокировать рекламные запросы и запросы трекеров",
        26 => "Выбирать папку перед каждой загрузкой",
        29 => "Проверять новые версии на GitHub",
        31 => "Размещать список вкладок сбоку",
        SHOW_RAIL_BUTTON => "Переключатель слева от вкладок. Без кнопки работает F9",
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
        49 => "В небольшом окне вместо отдельной вкладки",
        translate::PREF => "Для выделенного текста из обычного окна. Сервис откроется отдельно.",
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
