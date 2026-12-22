// Native, non-activating tooltips for the custom-drawn client area.
// Each region follows the same DPI transform as its on-screen hit target.
use super::*;

#[link(name = "comctl32")]
extern "system" {
    fn InitCommonControlsEx(classes: *const [u32; 2]) -> i32;
}

#[repr(C)]
struct ToolInfo {
    size: u32,
    flags: u32,
    owner: H,
    id: usize,
    rect: Rect,
    instance: H,
    text: W,
    param: H,
    reserved: H,
}

const ADD_TOOL: u32 = 0x400 + 50;
const DELETE_TOOL: u32 = 0x400 + 51;
const SET_MAX_WIDTH: u32 = 0x400 + 24;

#[derive(PartialEq)]
struct Tip {
    bounds: [i32; 4],
    text: Vec<u16>,
}

pub(super) struct Tips {
    window: H,
    owner: H,
    tools: Vec<Tip>,
    width: i32,
}

impl Tips {
    pub(super) unsafe fn new(owner: H) -> Self {
        // ICC_BAR_CLASSES includes tooltips_class32.
        let window = if InitCommonControlsEx(&[8, 4]) != 0 {
            CreateWindowExW(
                0x08000008, // WS_EX_NOACTIVATE | WS_EX_TOPMOST
                wide("tooltips_class32").as_ptr(),
                std::ptr::null(),
                0x80000002, // WS_POPUP | TTS_NOPREFIX (preserve '&' in titles)
                0,
                0,
                0,
                0,
                owner,
                0,
                GetModuleHandleW(std::ptr::null()),
                0,
            )
        } else {
            0
        };
        Self {
            window,
            owner,
            tools: Vec::new(),
            width: 0,
        }
    }

    unsafe fn register(&self, msg: u32, tips: &[Tip]) {
        for (i, tip) in tips.iter().enumerate() {
            let [l, t, r, b] = tip.bounds;
            let mut info = ToolInfo {
                size: size_of::<ToolInfo>() as u32,
                flags: 0x110, // TTF_SUBCLASS | TTF_TRANSPARENT
                owner: self.owner,
                id: i + 1,
                rect: Rect { l, t, r, b },
                instance: 0,
                text: tip.text.as_ptr(),
                param: 0,
                reserved: 0,
            };
            SendMessageW(self.window, msg, 0, &mut info as *mut ToolInfo as H);
        }
    }

    pub(super) unsafe fn sync(&mut self, a: &App, scene: &Scene) {
        if self.window == 0 {
            return;
        }
        let mut next: Vec<Tip> = Vec::new();
        let top = a.top();
        let overlay = a.suggestions.height();
        for (idx, &([x, y, w, h], act)) in scene.hits.iter().take(192).enumerate() {
            // The suggestion panel hides the top of the rail and new tab page.
            if overlay > 0 && y < top + overlay && y + h > top {
                continue;
            }
            let Some(label) = caption(a, act) else {
                continue;
            };
            let mut end = x + w;
            if let Act::Tab(i) = act {
                // The close button is inside the tab and owns the trailing edge.
                if let Some(([left, ..], Act::Close(j))) = scene.hits.get(idx + 1) {
                    if i == *j {
                        end = end.min(*left);
                    }
                }
            }
            let [l, t, r, b] = [x, y, end, y + h].map(px);
            if l >= r
                || t >= b
                || next.iter().any(|tip| {
                    let [x, y, right, bottom] = tip.bounds;
                    x < r && right > l && y < b && bottom > t
                })
            {
                continue;
            }
            next.push(Tip {
                bounds: [l, t, r, b],
                text: wide(&label),
            });
        }
        let width = px(330);
        if width != self.width {
            SendMessageW(self.window, SET_MAX_WIDTH, 0, width as H);
            self.width = width;
        }
        // Keep UTF-16 buffers alive until native tools are detached. Leaving
        // unchanged tools alone also preserves hover delays during timer ticks.
        if self.tools != next {
            self.register(DELETE_TOOL, &self.tools);
            self.tools = next;
            self.register(ADD_TOOL, &self.tools);
        }
    }
}

impl Drop for Tips {
    fn drop(&mut self) {
        if self.window != 0 {
            unsafe {
                DestroyWindow(self.window);
            }
        }
    }
}

fn caption(a: &App, act: Act) -> Option<String> {
    use downloads::Command;
    Some(
        match act {
            Act::Open(ADD, i) => {
                let link = a.prefs.pins.get(i)?;
                let site = host(&link.url)?;
                return Some(if i < 9 {
                    format!("{}\r\n{site}  ·  Alt+{}", link.label, i + 1)
                } else {
                    format!("{}\r\n{site}", link.label)
                });
            }
            Act::FinderFilter => "Только вкладки с воспроизведением · Ctrl+M",
            Act::FinderMute(id) => if a.tabs.iter().find(|t|t.id == id)?.muted { "Снять заглушение · Shift+Enter" } else { "Заглушить вкладку · Shift+Enter" },
            Act::FinderOpen(id) => return a.tabs.iter().find(|t| t.id == id).map(|t| t.link.label.clone()),
            Act::CopyPath(_) => "Копировать путь",
            Act::ClearFilter => "Очистить поиск  ·  Esc",
            Act::Do(46) => "Действия со страницей",
        Act::FocusFilter => "Поиск  ·  Ctrl+F",
            Act::Bookmark(Some(_)) => "Изменить закладку",
            Act::SaveVisit(i)
                if a.prefs
                    .stars
                    .iter()
                    .any(|b| a.prefs.history.get(i).is_some_and(|l| l.url == b.url)) =>
            {
                "Убрать из закладок"
            }
            Act::SaveVisit(_) => "Добавить в закладки",
            Act::CopyLink(..) => "Копировать адрес",
            Act::Del(BOOK, _) => "Удалить закладку",
            Act::Del(HIST, _) => "Удалить из истории",
            Act::Add => "Добавить ярлык",
            Act::Tab(i) => {
                let tab = a.tabs.get(i)?;
                let title = tab.link.label.as_str();
                if let Some(n) = tab.group.and_then(|id| a.group_name(id)) {
                    return Some(format!("{title}\r\nГруппа: {n}"));
                }
                return Some(match host(&tab.link.url) {
                    Some(site) if title != site => {
                        format!("{title}\r\n{}", site.chars().take(160).collect::<String>())
                    }
                    _ => title.to_owned(),
                });
            }
            Act::Close(i) if i == a.at => "Закрыть вкладку  ·  Ctrl+W",
            Act::Close(_) => "Закрыть вкладку",
            Act::Mute(i) if a.tabs.get(i).is_some_and(|t| t.muted) => "Включить звук",
            Act::Mute(_) => "Выключить звук",
            Act::ClearAddress => "Очистить строку",
            Act::Panel(SHIELD) => "Сведения о сайте и защита",
            Act::Do(23) => "Сбросить масштаб  ·  Ctrl+0",
            Act::Do(43) if a.game_mode_active() => "Выключить режим для игр в этом окне",
            Act::Do(43) => "Включить режим для игр только в этом окне",
            Act::New => "Новая вкладка  ·  Ctrl+T",
            Act::Min => "Свернуть окно",
            Act::Max if a.max => "Восстановить размер окна",
            Act::Max => "Развернуть окно",
            Act::Exit => "Закрыть окно  ·  Alt+F4",
            Act::Back => "Назад  ·  Alt+←",
            Act::Forward => "Вперёд  ·  Alt+→",
            Act::Reload if a.tab().busy => "Остановить загрузку страницы",
            Act::Reload => "Обновить страницу  ·  F5",
            Act::Home => "Домой  ·  Alt+Home",
            Act::Star if a.prefs.is_star(&a.tab().link.url) => {
                "Убрать из корня закладок  ·  Ctrl+D"
            }
            Act::Star => "Добавить в корень закладок  ·  Ctrl+D",
            Act::Panel(BOOK) => "Закладки  ·  Ctrl+B",
            Act::Panel(TABS) => "Поиск по вкладкам  ·  Ctrl+Shift+A",
            Act::Panel(READING) => "Список чтения\r\nЧитать позже  ·  Ctrl+Shift+L",
            Act::Panel(SETS) => "Наборы вкладок\r\nСохранить набор  ·  Ctrl+Shift+D",
            Act::Do(6) => "Загрузки  ·  Ctrl+J",
            Act::LibraryMenu => "Библиотека  ·  Alt+B",
            Act::Panel(GENERAL) => "Настройки  ·  Ctrl+,",
            Act::GroupsMenu => "Группы вкладок  ·  Alt+G",
            Act::RestoreSetWindow(_) => "Открыть набор в отдельном окне",
            Act::Do(21) => "Меню NOIVARD  ·  Alt+F",
            Act::PauseShield => "Только для этой вкладки: до смены сайта или на 10 минут",
            Act::ToggleShield => "Добавить или убрать исключение для сайта",
            Act::UpdateShield => "Проверить EasyList и EasyPrivacy без обновления браузера",
            Act::UtilityRailMode(1) => "Закрепить боковую панель",
            Act::UtilityRailMode(2) => "Открепить · показать при наведении",
            Act::Do(26) => "Защита сайта · быстрое меню\r\nКопировать ссылку без меток  ·  Ctrl+Shift+C",
            Act::Dismiss => "Закрыть панель  ·  Esc",
            Act::Set(VERTICAL) if a.prefs.v[VERTICAL] != 0 => "Горизонтальные вкладки  ·  F9",
            Act::Set(VERTICAL) => "Вертикальные вкладки  ·  F9",
            Act::Collapse if a.rail_collapsed => "Развернуть панель вкладок",
            Act::Collapse => "Свернуть панель вкладок",
            Act::RailScroll(d) if d < 0 => "Предыдущие вкладки",
            Act::RailScroll(_) => "Следующие вкладки",
            Act::Split(_) if a.pair().is_some() => "Вернуться к одной странице  ·  F8",
            Act::Split(_) => "Две страницы рядом  ·  F8",
            Act::Swap => "Поменять страницы местами",
            Act::Divider => "Перетащите, чтобы изменить ширину страниц",
            Act::Customize => "Настроить новую вкладку",
            Act::Do(34) | Act::SwitchEngine => "Выбрать поисковую систему",
            Act::Go => "Перейти  ·  Enter",
            Act::SaveArticle => "Читать позже  ·  Ctrl+Shift+L",
            Act::SaveSet => "Сохранить набор вкладок  ·  Ctrl+Shift+D",
            Act::Mark(_, true) => "Отметить прочитанным",
            Act::Mark(_, false) => "Отметить непрочитанным",
            Act::RemoveArticle(_) => "Убрать из списка чтения",
            Act::RemoveSet(_) => "Удалить набор вкладок",
            Act::RemoveRule(_) => "Удалить правило",
            Act::CopyClean => "Копировать ссылку без меток  ·  Ctrl+Shift+C",
            Act::Do(14) => "Открыть папку загрузок",
            Act::Transfer(_, Command::Clear) => "Очистить список, не удаляя файлы",
            Act::Transfer(_, Command::Pause) => "Поставить на паузу",
            Act::Transfer(_, Command::Resume) => "Продолжить загрузку",
            Act::Transfer(_, Command::Forget) => "Убрать из списка, сохранив файл",
            Act::Transfer(_, Command::Cancel) => "Отменить загрузку",
            Act::Transfer(_, Command::Reveal) => "Показать файл в Проводнике",
            _ => return None,
        }
        .to_owned(),
    )
}
