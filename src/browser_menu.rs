//! The browser command deck. Data, row geometry and paint are shared by
//! the native owned popup and the synthetic source-scene exporter.
use crate::{icons, motion::mix, studio_theme::Palette, ui::{Act, Item, R}, *};

pub(crate) const EDGE: i32 = 22;
pub(crate) const WIDTH: i32 = 366;
pub(crate) const SITE_WIDTH: i32 = 381;
pub(crate) const GAP: i32 = 4;
pub(crate) const PAD: i32 = 14;
pub(crate) const BACK: &str = "Назад в меню";

#[derive(Clone)]
enum SiteRow {
    Header(String),
    Body { value: String, rule: bool, danger: bool },
}
#[derive(Clone)]
pub(crate) struct Row {
    pub label: String,
    pub key: &'static str,
    pub icon: icons::Icon,
    pub act: Option<Act>,
    pub children: Vec<Row>,
    pub enabled: bool,
    pub checked: bool,
    pub title: bool,
    site: Option<SiteRow>,
}
impl Row {
    pub(crate) fn header(label: &str) -> Self {
        Self { label: label.into(), key: "", icon: &[], act: None, children: vec![], enabled: false, checked: false, title: true, site: None }
    }
    pub(crate) fn command(label: &str, key: &'static str, icon: icons::Icon, act: Act) -> Self {
        Self { act: Some(act), key, icon, enabled: true, title: false, ..Self::header(label) }
    }
    pub(crate) fn branch(label: &str, icon: icons::Icon, children: Vec<Self>) -> Self {
        Self { icon, children, enabled: true, title: false, ..Self::header(label) }
    }
    pub(crate) fn back() -> Self {
        Self { icon: icons::BACK, enabled: true, title: false, ..Self::header(BACK) }
    }
    pub(crate) fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
    pub(crate) fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }
    pub(crate) fn site_header(label: &str, secondary: &str, icon: icons::Icon) -> Self {
        let mut row = Self::command(label, "Esc", icon, Act::ShieldClose);
        row.site = Some(SiteRow::Header(secondary.into()));
        row
    }
    pub(crate) fn site_row(mut self, value: &str, rule: bool, danger: bool) -> Self {
        self.site = Some(SiteRow::Body { value: value.into(), rule, danger });
        self
    }
    pub(crate) fn site_fact(label: &str, icon: icons::Icon, value: &str) -> Self {
        Self { title: false, icon, ..Self::header(label) }.site_row(value, false, false)
    }
    pub(crate) fn is_site_header(&self) -> bool {
        matches!(self.site, Some(SiteRow::Header(_)))
    }
    pub(crate) fn accepts_point(&self, rect: R, x: i32, y: i32) -> bool {
        let b = if self.is_site_header() { site_close_rect(rect) } else { rect };
        (b[0]..b[0] + b[2]).contains(&x) && (b[1]..b[1] + b[3]).contains(&y)
    }
    pub(crate) fn height(&self) -> i32 {
        match self.site {
            Some(SiteRow::Header(_)) => 54,
            Some(SiteRow::Body { rule: true, .. }) => 39,
            Some(SiteRow::Body { .. }) => 33,
            None if self.title => 26,
            None => 32,
        }
    }
}
pub(crate) fn rows(a: &App) -> Vec<Row> {
    use icons::*;
    let item = Row::command;
    let mut menu = vec![
        Row::header("СОЗДАТЬ"),
        item("Новая вкладка", "Ctrl+T", PLUS, Act::New),
        item("Новое окно", "Ctrl+N", MAX, Act::Do(1)),
        item("Приватное окно", "Ctrl+Shift+N", LOCK, Act::Do(2)),
        Row::branch("Вкладки и рабочие наборы", STACK, vec![
            item("Вернуть вкладку", "Ctrl+Shift+T", RELOAD, Act::Do(3)).enabled(!a.closed.is_empty()),
            item("Группы вкладок", "Alt+G", STACK, Act::GroupsMenu),
            item("Найти вкладку", "Ctrl+Shift+A", SEARCH, Act::Panel(TABS)),
            item("Поиск по страницам", "Ctrl+Shift+F", SEARCH, Act::Do(44)).enabled(!a.private),
            item("Две страницы рядом", "F8", SPLIT, Act::Split(None)),
            item("Вертикальные вкладки", "F9", RAIL, Act::Set(VERTICAL)).checked(a.prefs.v[VERTICAL] != 0),
            item("Сохранить набор", "Ctrl+Shift+D", DOCUMENT, Act::SaveSet),
            item("Открыть набор", "", FOLDER, Act::Panel(SETS)),
        ]),
        Row::branch("Боковая панель", RAIL, vec![
            item("Закреплена", "", PIN, Act::UtilityRailMode(1)).checked(a.prefs.v[UTILITY_RAIL] == 1),
            item("При наведении", "", RAIL, Act::UtilityRailMode(2)).checked(a.prefs.v[UTILITY_RAIL] == 2),
            item("Выключена", "", CLOSE, Act::UtilityRailMode(0)).checked(a.prefs.v[UTILITY_RAIL] == 0),
            Row::header("ЗНАЧКИ"),
            item("Домой", "", HOME, Act::Set(38)).checked(a.prefs.v[38] != 0),
            item("Библиотека", "", LIBRARY, Act::Set(LIBRARY_BUTTON)).checked(a.prefs.v[LIBRARY_BUTTON] != 0),
            item("Закладки", "", BOOKMARK, Act::Set(35)).checked(a.prefs.v[35] != 0),
            item("Список чтения", "", READING, Act::Set(33)).checked(a.prefs.v[33] != 0),
        ]),
        Row::header("БИБЛИОТЕКА"),
        item("История", "Ctrl+H", HISTORY, Act::Panel(HIST)),
        item("Загрузки", "Ctrl+J", DOWNLOAD, Act::Do(6)),
        item("Закладки", "Ctrl+B", BOOKMARK, Act::Panel(BOOK)),
        item("Список чтения", "", READING, Act::Panel(crate::READING)),
        Row::header("СТРАНИЦА И БРАУЗЕР"),
        Row::branch(&format!("Масштаб страницы · {}%", a.tab().zoom), SEARCH, vec![
            item("Увеличить", "Ctrl++", PLUS, Act::Do(24)),
            item("Уменьшить", "Ctrl+−", MIN, Act::Do(25)),
            item("Сбросить масштаб", "Ctrl+0", RELOAD, Act::Do(23)),
            item("Полный экран", "F11", MAX, Act::Do(5)),
        ]),
        Row::branch("Действия со страницей", DOCUMENT, vec![
            item("Читать позже", "Ctrl+Shift+L", READING, Act::SaveArticle),
            item("Ссылка без меток", "Ctrl+Shift+C", LINK, Act::CopyClean),
            item(if a.prefs.v[10] == 0 { "Показать панель закладок" } else { "Скрыть панель закладок" },
                "Ctrl+Shift+B", BOOKMARK, Act::Set(10)),
            item("Печать", "Ctrl+P", DOCUMENT, Act::Do(4)),
            item("Снимок страницы", "Ctrl+Shift+S", DOCUMENT, Act::Do(7)),
        ]),
        item("Настройки", "Ctrl+,", SLIDERS, Act::Panel(GENERAL)),
        Row::branch("Инструменты и сведения", INFO, vec![
            item("Расширения", "", STACK, Act::Panel(EXTENSIONS)),
            item("Режим для игр", "", SPEED, Act::Do(43))
                .enabled(a.game_mode_available()).checked(a.game_mode_active()),
            item("Производительность", "", SPEED, Act::Panel(SMART)),
            item("О NOIVARD и обновления", "", INFO, Act::Panel(ABOUT)),
        ]),
    ];
    let can_quit = cfg!(feature = "preview") && !a.private && !a.recovery_copy;
    #[cfg(all(windows, not(test)))]
    let can_quit = can_quit && a.ordinary.is_some();
    if can_quit { menu.push(item("Выйти из всех окон", "Ctrl+Shift+Q", CLOSE, Act::ExitAll)); }
    menu.push(item(if cfg!(feature = "preview") { "Закрыть окно" } else { "Выход" }, "Ctrl+Shift+W", CLOSE, Act::Exit));
    menu
}
pub(crate) fn next_enabled(len: usize, hot: usize, direction: i32, enabled: impl Fn(usize) -> bool) -> Option<usize> {
    if len == 0 { return None; }
    if hot >= len {
        return if direction < 0 { (0..len).rev().find(|&i| enabled(i)) }
            else { (0..len).find(|&i| enabled(i)) };
    }
    (1..=len).map(|n| (hot as i32 + n as i32 * direction).rem_euclid(len as i32) as usize)
        .find(|&i| enabled(i))
}

pub(crate) fn total<'a>(rows: impl IntoIterator<Item = &'a Row>) -> i32 {
    rows.into_iter().map(Row::height).sum::<i32>() + EDGE * 2
}
/// The shield card centers over its actual leading anchor; the renderer
/// and the native owner use the same placement before viewport clamping.
pub(crate) fn centered_anchor(left: i32, right: i32, popup_width: i32) -> i32 {
    left + (right - left) / 2 - popup_width / 2
}
pub(crate) fn fit(height: i32, below: i32, above: i32) -> (i32, bool) {
    if below >= height || below >= above { (below, false) } else { (above, true) }
}
pub(crate) fn frame(list: &mut Vec<Item>, [x, y, w, h]: R, p: Palette) {
    list.push(Item::Box([x, y, w, h], 18, mix(p.panel, p.line, 0.62)));
    list.push(Item::Box([x + 1, y + 1, w - 2, h - 2], 17, p.panel));
}
fn site_close_rect([x, y, w, _]: R) -> R { [x + w - 34, y + 3, 29, 29] }
fn paint_site_row(list: &mut Vec<Item>, rect: R, row: &Row, p: Palette, hot: f32) {
    let [x, y, w, h] = rect;
    match row.site.as_ref().unwrap() {
        SiteRow::Header(secondary) => {
            list.push(Item::Glyph([x + 8, y + 9, 21, 21], row.icon, p.accent));
            list.push(Item::Text([x + 39, y + 4, w - 79, 24], row.label.clone(), 15, 600, p.text, false));
            list.push(Item::Text([x + 39, y + 25, w - 79, 17], secondary.clone(), 12, 400, p.soft, false));
            let b = site_close_rect(rect);
            if hot > 0. { list.push(Item::Box(b, 8, mix(p.panel, p.hover, hot))); }
            list.push(Item::Glyph([b[0] + 8, b[1] + 8, 13, 13], icons::CLOSE,
                mix(p.soft, p.text, hot)));
            list.push(Item::Box([x + 6, y + h - 3, w - 12, 1], 0, p.line));
        }
        SiteRow::Body { value, rule, danger } => {
            let top = y + if *rule { 6 } else { 0 };
            if *rule { list.push(Item::Box([x + 6, y + 2, w - 12, 1], 0, p.line)); }
            if hot > 0. {
                let hover = if *danger { mix(p.hover, p.danger, 0.15) } else { p.hover };
                list.push(Item::Box([x + 2, top + 1, w - 4, 31], 7, mix(p.panel, hover, hot)));
            }
            let ink = if *danger { p.danger } else { p.text };
            let glyph = if *danger { p.danger } else { p.soft };
            list.push(Item::Glyph([x + 8, top + 8, 17, 17], row.icon, glyph));
            let branch = !row.children.is_empty() || row.act == Some(Act::SitePermissionStatus);
            let tail = if value.is_empty() { 0 } else { (value.chars().count() as i32 * 8 + 6).min(127) };
            let arrow = if branch { 17 } else { 0 };
            let value_x = x + w - 8 - arrow - tail;
            list.push(Item::Text([x + 38, top, (value_x - x - 43).max(10), 33], row.label.clone(), 13, 400, ink, false));
            if tail > 0 {
                list.push(Item::Text([value_x, top, tail, 33], value.clone(), 12, 400, p.soft, true));
            }
            if branch {
                list.push(Item::Glyph([x + w - 19, top + 10, 13, 13], icons::FORWARD, p.soft));
            }
        }
    }
}
pub(crate) fn paint_row(list: &mut Vec<Item>, [x, y, w, h]: R, row: &Row, p: Palette, hot: f32) {
    if row.site.is_some() {
        paint_site_row(list, [x, y, w, h], row, p, hot);
        return;
    }
    if row.title {
        list.push(Item::Text([x + 11, y, w - 22, h], row.label.clone(), 10, 650, p.soft, false));
        return;
    }
    let danger = matches!(row.act, Some(Act::Exit | Act::ExitAll));
    let tint = if danger { p.danger } else { p.accent };
    if hot > 0. {
        list.push(Item::Box([x, y + 1, w, h - 2], 9,
            mix(p.panel, if danger { mix(p.panel, tint, 0.19) } else { p.hover }, hot)));
    }
    let text = if row.enabled { p.text } else { mix(p.soft, p.panel, 0.40) };
    let icon = if row.checked { icons::DONE } else { row.icon };
    let icon_ink = if !row.enabled { text } else if row.checked { p.accent } else { p.soft };
    list.push(Item::Glyph([x + 11, y + (h - 17) / 2, 17, 17], icon, icon_ink));
    let trail = if !row.children.is_empty() { 25 } else if row.key.is_empty() { 8 } else { (row.key.chars().count() as i32 * 6 + 19).max(37) };
    list.push(Item::Text([x + 39, y, (w - 42 - trail).max(12), h], row.label.clone(), 14, 400, text, false));
    if !row.children.is_empty() {
        list.push(Item::Glyph([x + w - 23, y + (h - 15) / 2, 15, 15], icons::FORWARD, p.soft));
    } else if !row.key.is_empty() {
        let key = [x + w - trail - 4, y + 5, trail - 4, h - 10];
        list.push(Item::Box(key, 6, if row.enabled { mix(p.panel, p.line, 0.22) } else { p.panel }));
        list.push(Item::Text(key, row.key.into(), 11, 400, if row.enabled { p.soft } else { text }, true));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keyboard_enters_a_neutral_menu_in_either_direction_and_settings_is_not_highlighted() {
        let enabled = |i| [1, 3].contains(&i);
        assert_eq!(next_enabled(5, usize::MAX, 1, enabled), Some(1));
        assert_eq!(next_enabled(5, usize::MAX, -1, enabled), Some(3));
        assert_eq!(next_enabled(5, 3, 1, enabled), Some(1));
        let mut out = Vec::new();
        let theme = crate::studio_theme::for_mode(false, 3, false);
        let r = Row::command("Настройки", "Ctrl+,", icons::SLIDERS, Act::Panel(GENERAL));
        paint_row(&mut out, [20, 20, 300, 32], &r, theme, 0.);
        assert!(!out.iter().any(|i| matches!(i, Item::Box(rect, ..) if rect[2] == 300)));
    }

    #[test]
    fn site_header_keeps_both_text_lines_clear_of_close_at_supported_sizes() {
        for width in [295, SITE_WIDTH - EDGE * 2] {
            for light in [false, true] {
                let rect = [22, 22, width, 54];
                let row = Row::site_header("long.example.test:8443", "HTTP · Status text for the whole site", icons::SHIELD);
                let mut painted = vec![];
                paint_row(&mut painted, rect, &row, crate::studio_theme::for_mode(light, 3, false), 1.0);
                let close = site_close_rect(rect);
                assert_eq!(painted.iter().filter(|it| matches!(it, Item::Text(..))).count(), 2);
                assert!(painted.iter().all(|it| match it {
                    Item::Text(r, ..) => r[0] + r[2] <= close[0],
                    _ => true,
                }));
                assert!(row.accepts_point(rect, close[0] + 14, close[1] + 14));
                assert!(!row.accepts_point(rect, close[0] - 1, close[1] + 14));
            }
        }
    }

    #[test]
    fn shield_anchor_centers_on_the_actual_button_even_after_dpi_scaling() {
        for dpi in [96, 120, 144, 168, 192] {
            let px = |dp| (dp * dpi + 48) / 96;
            let (x, r, w) = (px(129), px(153), px(WIDTH));
            let at = centered_anchor(x, r, w);
            assert_eq!(at + w / 2, x + (r - x) / 2);
        }
    }
    #[test]
    fn browser_menu_uses_best_available_side_on_small_monitor() {
        assert_eq!(fit(548, 620, 130), (620, false));
        assert_eq!(fit(548, 200, 290), (290, true));
        assert_eq!(fit(548, 308, 102), (308, false));
    }
    #[test]
    fn browser_menu_keeps_same_actions_grouped_once_and_private_checks() {
        let flatten = |rows: &[Row]| {
            rows.iter().flat_map(|r| std::iter::once(r).chain(r.children.iter()))
                .filter_map(|r| r.act.map(|a| (a, r.enabled)))
                .collect::<Vec<_>>()
        };
        for private in [false, true] {
            let a = App::new(Prefs::default(), private, PathBuf::new());
            let rows = rows(&a);
            assert_eq!(rows.iter().filter(|r|r.title).count(), 3);
            assert!(rows.iter().filter(|r| r.title).all(|r| !r.enabled));
            assert!(total(&rows) <= if cfg!(feature = "preview") && !private { 620 } else { 590 });
            let acts = flatten(&rows);
            let expected = [
                Act::New, Act::Do(1), Act::Do(2), Act::Do(3), Act::Split(None),
                Act::Set(VERTICAL), Act::SaveSet, Act::Panel(SETS), Act::Panel(TABS),
                Act::SaveArticle, Act::Panel(crate::READING), Act::CopyClean, Act::Panel(HIST), Act::Do(6),
                Act::Panel(BOOK), Act::Set(10), Act::Do(23), Act::Do(24), Act::Do(25),
                Act::Do(5), Act::Do(4), Act::Do(7), Act::Panel(EXTENSIONS), Act::Do(43),
                Act::Panel(GENERAL), Act::Panel(SMART), Act::Panel(ABOUT), Act::Exit,
                Act::Do(44), Act::GroupsMenu, Act::UtilityRailMode(0), Act::UtilityRailMode(1), Act::UtilityRailMode(2),
                Act::Set(38), Act::Set(LIBRARY_BUTTON), Act::Set(35), Act::Set(33),
            ];
            let quit_all = cfg!(feature = "preview") && !private;
            assert_eq!(acts.len(), expected.len() + usize::from(quit_all));
            assert_eq!(acts.iter().filter(|(act, _)| *act == Act::ExitAll).count(), usize::from(quit_all));
            for action in expected { assert_eq!(acts.iter().filter(|(act, _)| *act == action).count(), 1, "{action:?}"); }
            assert!(acts.contains(&(Act::Do(44), !private)));
            assert!(acts.contains(&(Act::Do(3), false)));
            assert_eq!(rows.last().unwrap().act, Some(Act::Exit));
            for direct in [Act::Panel(GENERAL), Act::Panel(HIST), Act::Panel(BOOK), Act::Do(6)] {
                assert!(rows.iter().any(|r| r.act == Some(direct)));
            }
        }
    }
}
