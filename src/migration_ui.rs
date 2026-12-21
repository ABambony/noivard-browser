// Settings commands for explicitly selected data; no source profile discovery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    History,
    Tabs,
    Prefs,
}
impl Kind {
    pub(crate) const ALL: [Self; 3] = [Self::History, Self::Tabs, Self::Prefs];
    pub(crate) fn command(self) -> usize {
        match self {
            Self::History => 40,
            Self::Tabs => 41,
            Self::Prefs => 42,
        }
    }
    pub(crate) fn from_command(k: usize) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.command() == k)
    }
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::History => "Импорт истории",
            Self::Tabs => "Импорт вкладок",
            Self::Prefs => "Импорт настроек",
        }
    }
    pub(crate) fn format_label(self) -> &'static str {
        match self {
            Self::History => "History / places.sqlite",
            Self::Tabs => "TXT / HTML",
            Self::Prefs => "Preferences",
        }
    }
    pub(crate) fn setting_hint(self) -> &'static str {
        match self {
            Self::History => {
                "History (Chromium) или places.sqlite (Firefox). Закройте исходный браузер."
            }
            Self::Tabs => "TXT или HTML-экспорт ссылок. Сохранить в набор, не открывая страницы.",
            Self::Prefs => "Файл Preferences (Chromium). Перед записью покажем изменения.",
        }
    }
    pub(crate) fn file_filter(self) -> &'static str {
        match self {
            Self::History => "История (History, places.sqlite)\0History;places.sqlite\0",
            Self::Tabs => "Список вкладок (TXT, HTML)\0*.txt;*.html;*.htm\0",
            Self::Prefs => "Настройки (Preferences)\0Preferences\0",
        }
    }
    pub(crate) fn disabled(self, private: bool, history_recording: bool) -> Option<&'static str> {
        if private {
            Some("Для импорта откройте обычное окно")
        } else if self == Self::History && !history_recording {
            Some("Для импорта включите запись истории")
        } else {
            None
        }
    }
}
