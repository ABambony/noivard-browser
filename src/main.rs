#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]
mod cache;
mod clean_link;
mod downloads;
mod icons;
mod library;
mod motion;
mod privacy;
mod profile;
mod session;
mod suggestions;
mod workspace;
#[cfg(test)]
use privacy::block;
mod ui;
mod update;
#[cfg(windows)]
use std::path::Path;
#[cfg(windows)]
mod web;
#[cfg(windows)]
mod win;
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};
#[cfg(windows)]
use ui::*;
#[cfg(windows)]
fn main() {
    unsafe { win::start() }
}
#[cfg(not(windows))]
fn main() {
    ui::preview()
}
const GENERAL: usize = 0;
const LOOK: usize = 1;
const SMART: usize = 2;
const PRIV: usize = 3;
const SITES: usize = 4;
const FILES: usize = 5;
const ABOUT: usize = 6;
const BOOK: usize = 7;
const HIST: usize = 8;
const MENU: usize = 9;
const ADD: usize = 10;
const TABS: usize = 11;
const DOWNLOADS: usize = 12;

const READING: usize = 13;
const SETS: usize = 14;
const SHIELD: usize = 15;
const RULES: usize = 16;
const VERTICAL: usize = 31;
const PAGES: [&str; 17] = [
    "Основные",
    "Оформление",
    "Производительность",
    "Конфиденциальность",
    "Сайты",
    "Файлы и данные",
    "О браузере",
    "Закладки",
    "История",
    "Меню",
    "Новый ярлык",
    "Поиск по вкладкам",
    "Загрузки",
    "Список чтения",
    "Наборы вкладок",
    "Защита сайта",
    "Свой фильтр",
];
const ENGINES: [&str; 5] = ["Google", "DuckDuckGo", "Bing", "Яндекс", "Brave Search"];
const ZOOMS: [i32; 9] = [67, 75, 90, 100, 110, 125, 150, 175, 200];
const SLEEP: [u64; 5] = [0, 2, 5, 15, 30];
const MAX_PINS: usize = 18;
const OPTS: [(&str, usize, &[&str], usize); 49] = [
    ("Поисковая система", GENERAL, &ENGINES, 0),
    (
        "Если нет сохранённых вкладок",
        GENERAL,
        &["Новая вкладка", "Стартовая", "Домашний сайт"],
        1,
    ),
    (
        "Открывать новые ссылки",
        GENERAL,
        &["На переднем плане", "В фоне"],
        0,
    ),
    (
        "Последняя вкладка",
        GENERAL,
        &["Закрыть окно", "Открыть стартовую"],
        1,
    ),
    ("Домой", GENERAL, &["Новая вкладка", "Мой сайт"], 0),
    ("Цвет интерфейса", LOOK, &["Тёмный", "Светлый"], 0),
    (
        "Фон новой вкладки",
        LOOK,
        &["Лёд", "Огонь", "Графит", "Однотонный"],
        2,
    ),
    ("Размер панели", LOOK, &["Обычный", "Компактный"], 0),
    ("Часы и дата", LOOK, &[], 1),
    ("Быстрые ссылки", LOOK, &[], 1),
    ("Панель закладок", LOOK, &[], 0),
    (
        "Выгрузка вкладок через",
        SMART,
        &["Никогда", "2 мин", "5 мин", "15 мин", "30 мин"],
        0,
    ),
    ("Приостанавливать фоновые вкладки", SMART, &[], 1),
    ("Защищать вкладки со звуком", SMART, &[], 1),
    ("Записывать историю посещений", PRIV, &[], 1),
    ("Фильтр рекламы и трекеров", PRIV, &[], 1),
    ("Блокировать всплывающие окна", PRIV, &[], 1),
    ("Предлагать сохранение паролей", PRIV, &[], 0),
    ("Автозаполнение форм", PRIV, &[], 0),
    (
        "Масштаб страниц",
        SITES,
        &[
            "67%", "75%", "90%", "100%", "110%", "125%", "150%", "175%", "200%",
        ],
        3,
    ),
    ("JavaScript", SITES, &[], 1),
    ("Изображения", SITES, &[], 1),
    ("Камера", SITES, &["Спрашивать", "Запретить"], 0),
    ("Микрофон", SITES, &["Спрашивать", "Запретить"], 0),
    ("Местоположение", SITES, &["Спрашивать", "Запретить"], 0),
    ("Уведомления", SITES, &["Спрашивать", "Запретить"], 1),
    ("Спрашивать, куда сохранить файл", FILES, &[], 1),
    ("Подтверждать закрытие нескольких вкладок", GENERAL, &[], 1),
    ("Фоновый звук", SMART, &["Разрешить", "Отключить"], 0),
    ("Предлагать обновления с GitHub", ABOUT, &[], 1),
    (
        "Защита от слежки WebView2",
        PRIV,
        &["Отключена", "Базовая", "Сбалансированная", "Строгая"],
        2,
    ),
    ("Вертикальные вкладки", LOOK, &[], 0),
    ("Кнопка двух страниц рядом", LOOK, &[], 1),
    ("Кнопка списка чтения", LOOK, &[], 1),
    ("Кнопка защиты сайта", LOOK, &[], 1),
    ("Кнопка закладок", LOOK, &[], 1),
    ("Кнопка загрузок", LOOK, &[], 1),
    ("Звезда в адресной строке", LOOK, &[], 1),
    ("Кнопка домашней страницы", LOOK, &[], 1),
    ("Анимация интерфейса", LOOK, &[], 1),
    ("Форма ярлыков", LOOK, &["Квадрат", "Круг", "Табло"], 2),
    ("Размер ярлыков", LOOK, &["Мелкие", "Обычные", "Крупные"], 1),
    ("Подписи ярлыков", LOOK, &[], 1),
    ("Логотип на стартовой", LOOK, &[], 1),
    ("Кнопки библиотеки", LOOK, &[], 1),
    ("Стиль фона", LOOK, &["Сияние", "Волны"], 0),
    (
        "Тонировка обоев",
        LOOK,
        &["Лёгкая", "Средняя", "Сильная"],
        1,
    ),
    ("Ярлыков в ряду", LOOK, &["Авто", "6", "8", "9"], 0),
    (
        "Кэш сайтов на диске",
        SMART,
        &["Авто", "128 МБ", "512 МБ", "1 ГБ", "2 ГБ"],
        2,
    ),
];
#[derive(Clone, Debug, PartialEq)]
struct Link {
    label: String,
    url: String,
}
impl Link {
    fn new(label: &str, url: &str) -> Self {
        Self {
            label: clean(label).chars().take(120).collect(),
            url: url.to_string(),
        }
    }
}
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| {
            !c.is_control() && !matches!(*c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
        .collect()
}
fn host(s: &str) -> Option<&str> {
    let (scheme, rest) = s.split_once("://")?;
    if !(scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
        || s.chars().any(|c| c.is_control() || c == '\\')
    {
        return None;
    }
    let a = rest.split(['/', '?', '#']).next()?;
    if a.is_empty() || a.contains(['@', '%']) || a.contains(char::is_whitespace) {
        return None;
    }
    let (h, port) = if a.starts_with('[') {
        let i = a.find(']')?;
        a[1..i].parse::<std::net::Ipv6Addr>().ok()?;
        a.split_at(i + 1)
    } else {
        a.split_at(a.find(':').unwrap_or(a.len()))
    };
    if !port.is_empty() {
        port.strip_prefix(':')?.parse::<u16>().ok()?;
    }
    if h.is_empty() || h.starts_with('.') || h.contains("..") {
        None
    } else {
        Some(h)
    }
}
fn web(s: &str) -> bool {
    host(s).is_some()
}
fn address(s: &str) -> Option<String> {
    let s = s.trim();
    if web(s) {
        return Some(s.to_string());
    }
    let h = s.split(['/', '?', '#']).next()?.split(':').next()?;
    let local = h == "localhost"
        || s.starts_with("[::1]")
        || h.parse::<std::net::Ipv4Addr>()
            .is_ok_and(|i| i.is_loopback());
    if !local && !h.contains('.') {
        return None;
    }
    let url = format!("{}://{s}", if local { "http" } else { "https" });
    web(&url).then_some(url)
}
fn dest(s: &str, engine: usize) -> Option<String> {
    let s = s.trim();
    if s.is_empty() || s.len() > 32768 || s.chars().any(char::is_control) {
        return None;
    }
    if let Some(u) = address(s) {
        return Some(u);
    }
    let first = s.split('/').next()?;
    let operator = first.starts_with("site:")
        || first.starts_with("filetype:")
        || first.starts_with("intitle:")
        || first.contains("::")
        || first
            .split_once(':')
            .is_some_and(|(a, b)| a.parse::<u64>().is_ok() && b.parse::<u64>().is_ok());
    if !first.contains(' ')
        && ((first.contains(':') && !operator)
            || (first.contains('@') && !first.starts_with('@'))
            || s.contains("://"))
    {
        return None;
    }
    let mut url = [
        "https://www.google.com/search?q=",
        "https://duckduckgo.com/?q=",
        "https://www.bing.com/search?q=",
        "https://yandex.com/search/?text=",
        "https://search.brave.com/search?q=",
    ][engine]
        .to_owned();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            url.push(b as char)
        } else {
            url.push_str(&format!("%{b:02X}"))
        }
    }
    Some(url)
}
const TRACKERS: &[&str] = &[
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "google-analytics.com",
    "analytics.tiktok.com",
    "ads.twitter.com",
    "ads.linkedin.com",
    "adnxs.com",
    "scorecardresearch.com",
    "hotjar.com",
    "criteo.com",
    "taboola.com",
    "outbrain.com",
    "adsrvr.org",
    "quantserve.com",
    "pubmatic.com",
    "rubiconproject.com",
    "openx.net",
    "moatads.com",
    "ads.yahoo.com",
    "clarity.ms",
    "bat.bing.com",
    "analytics.pinterest.com",
    "adform.net",
    "casalemedia.com",
    "demdex.net",
    "smartadserver.com",
    "teads.tv",
    "yieldmo.com",
    "adroll.com",
    "segment.io",
    "advertising.com",
];
fn within(host: &str, name: &str) -> bool {
    let h = host.trim_end_matches('.');
    h == name || h.strip_suffix(name).is_some_and(|p| p.ends_with('.'))
}
#[derive(Clone, PartialEq)]
struct Prefs {
    v: [usize; OPTS.len()],
    blocked_domains: std::collections::BTreeSet<String>,
    exceptions: std::collections::BTreeSet<String>,
    wallpaper: String,
    pins: Vec<Link>,
    stars: Vec<Link>,
    history: Vec<Link>,
    home: String,
    folder: String,
    recent: Vec<(usize, library::SavedTab)>,
    session: Vec<Link>,
    tab_flags: Vec<(bool, bool)>,
    tab_zoom: Vec<i32>,
    layout: Option<([usize; 2], i32)>,
    selected: usize,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            blocked_domains: Default::default(),
            exceptions: Default::default(),
            v: std::array::from_fn(|i| OPTS[i].3),
            wallpaper: String::new(),
            pins: [
                ("YouTube", "www.youtube.com"),
                ("Gmail", "mail.google.com"),
                ("ChatGPT", "chatgpt.com"),
                ("GitHub", "github.com"),
                ("Reddit", "www.reddit.com"),
            ]
            .iter()
            .map(|(n, s)| Link::new(n, &format!("https://{s}/")))
            .collect(),
            stars: vec![],
            history: vec![],
            home: "https://www.google.com/".into(),
            folder: String::new(),
            recent: vec![],
            session: vec![],
            tab_flags: vec![],
            tab_zoom: vec![],
            layout: None,
            selected: 0,
        }
    }
}
impl Prefs {
    fn pin(&mut self, link: Link, edit: Option<usize>) -> Result<(), &'static str> {
        if !web(&link.url) {
            return Err("Сначала откройте сайт");
        }
        if self.pins.iter().enumerate().any(|(j, p)| {
            Some(j) != edit && p.url.trim_end_matches('/') == link.url.trim_end_matches('/')
        }) {
            return Err("Такая ссылка уже есть");
        }
        if let Some(i) = edit {
            *self.pins.get_mut(i).ok_or("Ярлык не найден")? = link;
        } else if self.pins.len() < MAX_PINS {
            self.pins.push(link);
        } else {
            return Err("Все места заняты");
        }
        self.v[9] = 1;
        Ok(())
    }
    fn reorder_pin(&mut self, i: usize, j: usize) {
        if i != j && i < self.pins.len() && j < self.pins.len() {
            let link = self.pins.remove(i);
            self.pins.insert(j, link);
        }
    }
    fn visit(&mut self, l: Link) {
        if self.v[14] == 0 || !web(&l.url) {
            return;
        }
        self.history.retain(|e| e.url != l.url);
        self.history.insert(0, l);
        self.history.truncate(500)
    }
    fn star(&mut self, l: Link) {
        if !web(&l.url) {
            return;
        }
        if let Some(i) = self.stars.iter().position(|e| e.url == l.url) {
            self.stars.remove(i);
        } else {
            self.stars.insert(0, l)
        }
    }
    fn encode(&self) -> String {
        let mut s = format!(
            "NOIVARD4\nS\t1\nH\t{}\nD\t{}\nA\t{}\n",
            clean(&self.home),
            clean(&self.folder),
            self.selected
        );
        if !self.wallpaper.is_empty() {
            s += &format!("W\t{}\n", clean(&self.wallpaper));
        }
        for (i, n) in self.v.iter().enumerate() {
            s += &format!("O\t{i}\t{n}\n")
        }
        for name in &self.blocked_domains {
            s += &format!("R\t{name}\n")
        }
        for name in &self.exceptions {
            s += &format!("X\t{name}\n")
        }
        for (kind, list) in [("P", &self.pins), ("B", &self.stars), ("V", &self.history)] {
            for l in list {
                if web(&l.url) {
                    s += &format!("{kind}\t{}\t{}\n", clean(&l.label), l.url)
                }
            }
        }
        self.encode_tabs(&mut s);
        s
    }
    fn encode_tabs(&self, out: &mut String) {
        let mut s = String::new();
        for link in &self.session {
            if web(&link.url) {
                s += &format!("T\t{}\t{}\n", clean(&link.label), link.url)
            } else if link.url.is_empty() {
                s += "N\n"
            }
        }
        for (index, t) in &self.recent {
            if web(&t.link.url) {
                s += &format!(
                    "C\t{index}\t{}\t{}\t{}\t{}\n",
                    t.zoom,
                    t.pinned as u8 + 2 * t.muted as u8,
                    clean(&t.link.label),
                    t.link.url
                )
            }
        }
        for (i, (pinned, muted)) in self.tab_flags.iter().enumerate() {
            if *pinned || *muted {
                s += &format!("F\t{i}\t{}\n", *pinned as u8 + 2 * (*muted as u8))
            }
        }
        for (i, z) in self.tab_zoom.iter().enumerate() {
            s += &format!("Z\t{i}\t{z}\n");
        }
        if let Some(([left, right], ratio)) = self.layout {
            s += &format!("L\t{left}\t{right}\t{ratio}\n");
        }
        out.push_str(&s);
    }
    fn decode(s: &str) -> Self {
        let mut p = Self::default();
        if !s.starts_with("VALE3\n") && !s.starts_with("NOIVARD4\n") {
            return p;
        }
        // Profiles from before shortcut shapes used the square grid. An
        // explicit choice below still wins, including an existing wide grid.
        p.v[40] = 0;
        p.pins.clear();
        for line in s.lines() {
            let mut a = line.split('\t');
            let kind = a.next().unwrap_or("");
            let k = a.next().unwrap_or("");
            let val = a.next().unwrap_or("");
            match kind {
                "H" if web(k) => p.home = k.into(),
                "R" if p.blocked_domains.len() < privacy::MAX_RULES => {
                    if let Some(name) = privacy::domain_rule(k) {
                        p.blocked_domains.insert(name);
                    }
                }
                "X" if !k.is_empty()
                    && privacy::site(&format!("https://{k}")).as_deref() == Some(k) =>
                {
                    p.exceptions.insert(k.to_owned());
                }
                "W" => p.wallpaper = clean(k),
                "D" => p.folder = clean(k),
                "N" => {
                    p.session.push(Link::new("Новая вкладка", ""));
                    p.tab_zoom.push(ZOOMS[p.v[19]]);
                    p.tab_flags.push((false, false));
                }
                "C" if p.recent.len() < 24 => {
                    if let (Ok(index), Ok(zoom), Some(flags), Some(label), Some(url)) = (
                        k.parse(),
                        val.parse::<i32>(),
                        a.next().and_then(|s| s.parse::<u8>().ok()),
                        a.next(),
                        a.next(),
                    ) {
                        if web(url) {
                            p.recent.push((
                                index,
                                library::SavedTab {
                                    link: Link::new(label, url),
                                    zoom: zoom.clamp(30, 400),
                                    pinned: flags & 1 != 0,
                                    muted: flags & 2 != 0,
                                },
                            ));
                        }
                    }
                }
                "A" => p.selected = k.parse().unwrap_or(0),
                "Z" => {
                    if let (Ok(i), Ok(z)) = (k.parse::<usize>(), val.parse::<i32>()) {
                        if let Some(zoom) = p.tab_zoom.get_mut(i) {
                            *zoom = z.clamp(30, 400);
                        }
                    }
                }
                "L" => {
                    if let (Ok(left), Ok(right), Some(ratio)) = (
                        k.parse::<usize>(),
                        val.parse::<usize>(),
                        a.next().and_then(|s| s.parse::<i32>().ok()),
                    ) {
                        p.layout = Some(([left, right], ratio.clamp(20, 80)));
                    }
                }
                "F" => {
                    if let (Ok(i), Ok(f)) = (k.parse::<usize>(), val.parse::<u8>()) {
                        if let Some(flags) = p.tab_flags.get_mut(i) {
                            *flags = (f & 1 != 0, f & 2 != 0)
                        }
                    }
                }
                "O" => {
                    if let (Ok(i), Ok(v)) = (k.parse::<usize>(), val.parse::<usize>()) {
                        if i < OPTS.len() && v < OPTS[i].2.len().max(2) {
                            p.v[i] = v
                        }
                    }
                }
                _ if web(val) => {
                    let l = Link::new(k, val);
                    match kind {
                        "P" if p.pins.len() < MAX_PINS => p.pins.push(l),
                        "B" => p.stars.push(l),
                        "V" if p.history.len() < 500 => p.history.push(l),
                        "T" => {
                            p.session.push(l);
                            p.tab_zoom.push(ZOOMS[p.v[19]]);
                            p.tab_flags.push((false, false))
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        // Old versions wrote both defaults into every profile, even untouched ones.
        if !s.lines().any(|line| line == "S\t1") {
            p.v[3] = 1;
            if p.v[1] == 0 && p.v[14] != 0 {
                p.v[1] = 1;
            }
        }
        if p.v[14] == 0 {
            p.recent.clear();
        }
        p.layout = p.layout.filter(|([l, r], _)| {
            l != r && *l < p.session.len() && *r < p.session.len() && [*l, *r].contains(&p.selected)
        });
        p
    }
}
struct Tab {
    id: usize,
    link: Link,
    live: bool,
    crashed: bool,
    busy: bool,
    can_back: bool,
    can_forward: bool,
    pinned: bool,
    muted: bool,
    playing: bool,
    zoom: i32,
    last: Instant,
}
impl Tab {
    fn new(id: usize, zoom: i32) -> Self {
        Self {
            id,
            link: Link::new("Новая вкладка", ""),
            live: false,
            crashed: false,
            busy: false,
            can_back: false,
            can_forward: false,
            pinned: false,
            muted: false,
            playing: false,
            zoom,
            last: Instant::now(),
        }
    }
    fn crashed(&mut self) {
        self.live = false;
        self.busy = false;
        self.playing = false;
        self.crashed = true;
    }
    fn sleepy(&self, p: &Prefs) -> bool {
        self.live
            && !self.pinned
            && !self.busy
            && !(self.playing && p.v[13] > 0)
            && p.v[11] > 0
            && self.last.elapsed() >= Duration::from_secs(SLEEP[p.v[11]] * 60)
    }
}
// Scope cached icons to the full origin, including the port and protocol.
fn icon_origin(url: &str) -> Option<&str> {
    host(url)?;
    let (scheme, s) = url.split_once("://")?;
    let len = s.split(['/', '?', '#']).next()?.len();
    Some(&url[..scheme.len() + 3 + len])
}
fn valid_icon(png: &[u8]) -> bool {
    png.len() >= 24
        && png.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")
        && png[16..24]
            .chunks_exact(4)
            .all(|v| (1..=512).contains(&u32::from_be_bytes(v.try_into().unwrap())))
}
struct App {
    library: library::Library,
    split: Option<[usize; 2]>,
    ratio: i32,
    rail_start: usize,
    rail_collapsed: bool,
    rail_anchor: usize,
    report: Vec<privacy::BlockedHost>,
    tab_blocked: u64,
    #[cfg(windows)]
    favicons: std::collections::HashMap<String, std::rc::Rc<win::graphics::Picture>>,
    suggestions: suggestions::Suggestions,
    downloads: Vec<downloads::Entry>,
    #[cfg(windows)]
    primary: Option<fs::File>,
    #[cfg(windows)]
    secondary: bool,
    cache_info: String,
    baseline: Prefs,
    prefs: Prefs,
    tabs: Vec<Tab>,
    at: usize,
    next: usize,
    page: Option<usize>,
    from: Option<usize>,
    edit_pin: Option<usize>,
    scroll: usize,
    first: usize,
    closed: Vec<(usize, library::SavedTab)>,
    link_sort: [usize; 2],
    transfer_filter: usize,
    bookmark_edit: Option<Link>,
    removed: Option<(usize, usize, Link)>,
    filter: String,
    notice: String,
    until: Instant,
    private: bool,
    max: bool,
    full: bool,
    time: String,
    date: String,
    timing: String,
    updating: bool,
    status: String,
    blocked: u64,
    hover: i32,
    finder_focus: bool,
    address_focus: bool,
    customize: bool,
    pin_drag: Option<(usize, i32, i32)>,
    motion: motion::Motion,
    dir: PathBuf,
}
impl App {
    fn fail_pages(&mut self, id: usize, all: bool) -> Vec<usize> {
        if !self.tabs.iter().any(|t| t.id == id && t.live) {
            return vec![];
        }
        self.tabs
            .iter_mut()
            .filter(|t| t.live && (all || id == t.id))
            .map(|t| {
                t.crashed();
                t.id
            })
            .collect()
    }
    fn new(prefs: Prefs, private: bool, dir: PathBuf) -> Self {
        let mut a = Self {
            library: library::Library::open(&dir, private),
            split: None,
            ratio: 50,
            rail_start: 0,
            rail_collapsed: false,
            rail_anchor: 0,
            report: vec![],
            tab_blocked: 0,
            #[cfg(windows)]
            primary: None,
            #[cfg(windows)]
            secondary: false,
            cache_info: "Подсчёт…".into(),
            baseline: prefs.clone(),
            #[cfg(windows)]
            favicons: Default::default(),
            suggestions: Default::default(),
            downloads: vec![],
            tabs: vec![],
            at: 0,
            next: 0,
            page: None,
            from: None,
            edit_pin: None,
            scroll: 0,
            first: 0,
            closed: vec![],
            link_sort: [0; 2],
            transfer_filter: 0,
            bookmark_edit: None,
            removed: None,
            filter: String::new(),
            notice: String::new(),
            until: Instant::now(),
            private,
            max: false,
            full: false,
            time: "10:24".into(),
            date: "воскресенье, 20 декабря".into(),
            timing: "".into(),
            updating: false,
            status: "Проверить сейчас".into(),
            blocked: 0,
            hover: -1,
            finder_focus: false,
            address_focus: false,
            customize: false,
            pin_drag: None,
            motion: Default::default(),
            dir,
            prefs,
        };
        if !private {
            if a.prefs.v[14] != 0 {
                a.closed = a.prefs.recent.clone();
            }
            for (i, link) in a.prefs.session.clone().into_iter().enumerate() {
                a.add(link, false);
                if let Some(&zoom) = a.prefs.tab_zoom.get(i) {
                    a.tabs[i].zoom = zoom;
                }
                if let Some(&(pinned, muted)) = a.prefs.tab_flags.get(i) {
                    a.tabs[i].pinned = pinned;
                    a.tabs[i].muted = muted
                }
            }
            a.at = a.prefs.selected.min(a.tabs.len().saturating_sub(1));
            if let Some((pair, ratio)) = a.prefs.layout {
                if pair.contains(&a.at) && pair.iter().all(|&i| i < a.tabs.len()) {
                    a.split = Some(pair.map(|i| a.tabs[i].id));
                    a.ratio = ratio;
                }
            }
        }
        if a.tabs.is_empty() {
            let link = if !private && a.prefs.v[1] == 2 {
                Link::new("Домой", &a.prefs.home)
            } else {
                Link::new("Новая вкладка", "")
            };
            a.add(link, true)
        }
        a
    }
    fn add(&mut self, l: Link, select: bool) {
        self.next += 1;
        let mut t = Tab::new(self.next, ZOOMS[self.prefs.v[19]]);
        t.link = l;
        self.tabs.push(t);
        if select {
            self.select(self.tabs.len() - 1)
        }
    }
    fn push_closed(recent: &mut Vec<(usize, library::SavedTab)>, index: usize, tab: &Tab) {
        if !web(&tab.link.url) {
            return;
        }
        if recent.len() >= 24 {
            recent.remove(0);
        }
        recent.push((
            index,
            library::SavedTab {
                link: tab.link.clone(),
                zoom: tab.zoom,
                pinned: tab.pinned,
                muted: tab.muted,
            },
        ));
    }
    fn remember_closed(&mut self, index: usize, tab: Tab) {
        Self::push_closed(&mut self.closed, index, &tab);
    }
    fn reopen(&mut self) -> bool {
        let Some((index, saved)) = self.closed.pop() else {
            return false;
        };
        if self.tabs.len() == 1 && self.home() && !self.tab().pinned {
            self.next += 1;
            let mut tab = Tab::new(self.next, saved.zoom);
            tab.link = saved.link;
            tab.pinned = saved.pinned;
            tab.muted = saved.muted;
            self.tabs[0] = tab;
            self.select(0);
            return true;
        }
        let boundary = self.tabs.iter().take_while(|t| t.pinned).count();
        let at = if saved.pinned {
            index.min(boundary)
        } else {
            index.clamp(boundary, self.tabs.len())
        };
        self.next += 1;
        let mut tab = Tab::new(self.next, saved.zoom);
        tab.link = saved.link;
        tab.pinned = saved.pinned;
        tab.muted = saved.muted;
        let current = self.at;
        self.tabs.insert(at, tab);
        if at <= current {
            self.at += 1;
        }
        self.select(at);
        true
    }
    fn duplicates(&self, keep: usize) -> Vec<usize> {
        let mut seen = std::collections::HashSet::new();
        let protected = |i: usize, t: &Tab| {
            i == keep
                || t.pinned
                || t.playing
                || self.split.is_some_and(|s| s.contains(&t.id))
                || self.downloads.iter().any(|d| d.tab == t.id && d.active())
        };
        for (i, t) in self.tabs.iter().enumerate() {
            if protected(i, t) {
                seen.insert(&t.link.url);
            }
        }
        self.tabs
            .iter()
            .enumerate()
            .filter_map(|(i, t)| {
                (!protected(i, t) && web(&t.link.url) && !seen.insert(&t.link.url)).then_some(i)
            })
            .collect()
    }
    fn bulk_close_targets(&self, keep: usize, right_only: bool) -> Vec<usize> {
        self.tabs
            .iter()
            .enumerate()
            .filter_map(|(i, t)| (!t.pinned && i != keep && (!right_only || i > keep)).then_some(i))
            .collect()
    }
    fn move_tab(&mut self, i: usize, j: usize) {
        if i >= self.tabs.len()
            || j >= self.tabs.len()
            || i == j
            || self.tabs[i].pinned != self.tabs[j].pinned
        {
            return;
        }
        let current = self.tab().id;
        let t = self.tabs.remove(i);
        self.tabs.insert(j, t);
        self.at = self.tabs.iter().position(|t| t.id == current).unwrap();
    }
    fn select(&mut self, i: usize) {
        self.customize = false;
        self.pin_drag = None;
        self.suggestions = Default::default();
        if i >= self.tabs.len() {
            return;
        }
        if let Some(t) = self.tabs.get_mut(self.at) {
            t.last = Instant::now()
        }
        self.at = i;
        self.page = None;
        self.filter.clear();
        self.scroll = 0;
    }
    fn note(&mut self, s: &str) {
        self.removed = None;
        self.notice = s.into();
        self.until = Instant::now() + Duration::from_secs(3)
    }
    fn save(&mut self) {
        if self.private {
            return;
        }
        if self.checkpoint().is_err() {
            self.note("Не удалось записать профиль")
        }
    }
    fn checkpoint(&mut self) -> std::io::Result<()> {
        self.checkpoint_window(false)
    }
    fn meaningful_window(&self) -> bool {
        !self.private
            && (self
                .tabs
                .iter()
                .filter(|tab| tab.link.url.is_empty())
                .take(2)
                .count()
                > 1
                || self.tabs.iter().any(|tab| {
                    web(&tab.link.url)
                        || (tab.link.url.is_empty()
                            && (tab.pinned || tab.muted || tab.zoom != ZOOMS[self.prefs.v[19]]))
                }))
    }
    fn checkpoint_on_exit(&mut self, last_tab_closed: bool) -> std::io::Result<()> {
        #[cfg(windows)]
        if self.secondary && !last_tab_closed && self.meaningful_window() {
            // If the original window has already closed, its OS sharing lock
            // is gone and this meaningful window can become the last session.
            // Never replace another live window's session, and never promote
            // a fresh auxiliary window just for opening or autosaving it.
            if let Some(lock) = win::restart::primary(&self.dir) {
                self.primary = Some(lock);
                self.secondary = false;
            }
        }
        self.checkpoint_window(last_tab_closed)
    }
    fn checkpoint_window(&mut self, last_tab_closed: bool) -> std::io::Result<()> {
        if self.private {
            return Ok(());
        }
        #[cfg(windows)]
        if self.secondary {
            // A secondary window may save shared settings, but cannot
            // replace the ordinary tab session while it has no lock.
            return self.persist();
        }
        let mut snapshot = Prefs::default();
        snapshot.v = self.prefs.v;
        self.capture_tabs(&mut snapshot, last_tab_closed);
        self.prefs.take_tabs(snapshot);
        self.persist()
    }
    fn capture_tabs(&self, p: &mut Prefs, last_tab_closed: bool) {
        p.session.clear();
        p.tab_flags.clear();
        p.tab_zoom.clear();
        p.layout = None;
        p.selected = 0;
        p.recent.clear();
        if self.private {
            return;
        }
        if p.v[14] != 0 {
            p.recent = self.closed.clone();
        }
        if last_tab_closed {
            // Ctrl+W on the only tab is not the same as closing the window.
            // Don't reopen that site on launch; keep it in Ctrl+Shift+T.
            if p.v[14] != 0 {
                Self::push_closed(&mut p.recent, self.at, self.tab());
            }
            return;
        }
        let mut sides = [None; 2];
        for (i, t) in self.tabs.iter().enumerate() {
            if web(&t.link.url) || t.link.url.is_empty() {
                if let Some(side) = self
                    .split
                    .and_then(|pair| pair.iter().position(|&id| id == t.id))
                {
                    sides[side] = Some(p.session.len());
                }
                p.tab_zoom.push(t.zoom);
                if i == self.at {
                    p.selected = p.session.len()
                }
                p.session.push(t.link.clone());
                p.tab_flags.push((t.pinned, t.muted));
            }
        }
        if let [Some(l), Some(r)] = sides {
            if self.split.is_some_and(|pair| pair.contains(&self.tab().id)) {
                p.layout = Some(([l, r], self.ratio));
            }
        }
    }
    fn startup_link(&mut self, url: &str, fresh: bool) {
        let link = Link::new("Сайт", url);
        if fresh && self.tabs.len() == 1 && self.home() && !self.tab().pinned {
            self.tabs[self.at].link = link;
        } else {
            self.add(link, true);
        }
    }
    fn tab(&self) -> &Tab {
        &self.tabs[self.at]
    }
    fn home(&self) -> bool {
        self.page.is_none() && self.tab().link.url.is_empty()
    }
    fn top(&self) -> i32 {
        (if self.full && self.page.is_none() && !self.home() {
            0
        } else {
            if self.prefs.v[7] == 1 {
                68
            } else {
                92
            }
        }) + if self.prefs.v[10] > 0 && !self.full {
            30
        } else {
            0
        }
    }
    fn matching_tabs(&self) -> impl Iterator<Item = (usize, &Tab)> {
        self.tabs.iter().enumerate().filter(|(_, t)| {
            self.filter.is_empty()
                || t.link.label.to_lowercase().contains(&self.filter)
                || t.link.url.to_lowercase().contains(&self.filter)
        })
    }
    fn page_title(&self, page: usize) -> &'static str {
        match (page, self.from) {
            (ADD, Some(BOOK)) if self.bookmark_edit.is_some() => "Изменить закладку",
            (ADD, Some(BOOK)) => "Новая закладка",
            (ADD, Some(GENERAL)) => "Домашний сайт",
            (ADD, _) if self.edit_pin.is_some() => "Изменить ярлык",
            _ => PAGES[page],
        }
    }
    fn listed_links(&self, page: usize) -> Vec<(usize, &Link)> {
        let list = if page == BOOK {
            &self.prefs.stars
        } else {
            &self.prefs.history
        };
        let mut rows: Vec<_> = list
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                self.filter.is_empty()
                    || l.label.to_lowercase().contains(&self.filter)
                    || l.url.to_lowercase().contains(&self.filter)
            })
            .collect();
        match self.link_sort[page - BOOK] {
            1 => rows.sort_by_cached_key(|(_, l)| l.label.to_lowercase()),
            2 => rows.sort_by_cached_key(|(_, l)| {
                host(&l.url)
                    .unwrap_or("")
                    .trim_start_matches("www.")
                    .to_lowercase()
            }),
            _ => {}
        }
        rows
    }
    fn store_bookmark(&mut self, link: Link) -> Result<(), &'static str> {
        if !web(&link.url) {
            return Err("Проверьте адрес");
        }
        let index = match self.bookmark_edit.as_ref() {
            Some(old) => Some(
                self.prefs
                    .stars
                    .iter()
                    .position(|v| v == old)
                    .ok_or("Закладка была изменена или удалена")?,
            ),
            None => None,
        };
        if self
            .prefs
            .stars
            .iter()
            .enumerate()
            .any(|(i, v)| Some(i) != index && v.url == link.url)
        {
            return Err("Этот адрес уже есть в закладках");
        }
        if let Some(i) = index {
            self.prefs.stars[i] = link
        } else {
            self.prefs.stars.insert(0, link);
        }
        Ok(())
    }
    fn restore_link(&mut self) {
        if let Some((p, i, link)) = self.removed.take() {
            let list = if p == BOOK {
                &mut self.prefs.stars
            } else {
                &mut self.prefs.history
            };
            if !list.iter().any(|e| e.url == link.url) {
                list.insert(i.min(list.len()), link);
                if p == HIST {
                    list.truncate(500);
                }
            }
            self.notice.clear();
        }
    }
    fn open_panel(&mut self, i: usize) {
        self.bookmark_edit = None;
        self.transfer_filter = 0;
        self.customize = false;
        self.pin_drag = None;
        if matches!(i, READING | SETS) {
            if let Err(msg) = self.library.refresh() {
                self.note(msg)
            }
        }
        // Read disk only when opening the list so other windows see removals too.
        if i == DOWNLOADS && !self.private && !self.dir.as_os_str().is_empty() {
            self.downloads.retain(|e| e.state != downloads::State::Done);
            self.downloads
                .extend(downloads::load(&self.dir, self.private));
            self.downloads.sort_by_key(|e| std::cmp::Reverse(e.id));
        }
        self.suggestions = Default::default();
        self.edit_pin = None;
        self.from = None;
        self.page = Some(i);
        self.full = false;
        self.scroll = 0;
        self.filter.clear()
    }
}
fn export(list: &[Link]) -> String {
    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('"', "&quot;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let mut out=String::from("<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n");
    for l in list {
        if web(&l.url) {
            out += &format!("<DT><A HREF=\"{}\">{}</A>\n", esc(&l.url), esc(&l.label))
        }
    }
    out += "</DL><p>";
    out
}
fn import(list: &mut Vec<Link>, s: &str) -> usize {
    let decode = |s: &str| {
        s.replace("&quot;", "\"")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&")
    };
    let before = list.len();
    for line in s.lines() {
        let low = line.to_ascii_lowercase();
        let Some(pos) = low.find("href=\"") else {
            continue;
        };
        let Some((url, t)) = line[pos + 6..].split_once('"') else {
            continue;
        };
        let url = decode(url);
        if web(&url) && !list.iter().any(|l| l.url == url) {
            let title = t
                .split_once('>')
                .and_then(|(_, s)| s.split('<').next())
                .unwrap_or(&url);
            list.push(Link::new(&decode(title), &url))
        }
        if list.len() >= 10000 {
            break;
        }
    }
    list.len() - before
}

#[cfg(test)]
mod tests;
