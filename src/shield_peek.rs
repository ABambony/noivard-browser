//! Read the live page and the existing local filter state, not session history.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Enabled,
    Disabled,
    Excepted,
    Paused,
}

pub struct View {
    pub site: String,
    pub blocked: u64,
    tab: usize,
    url: String,
    status: Status,
    private: bool,
}

impl View {
    pub fn caption(&self) -> &'static str {
        match self.status {
            Status::Enabled => "Фильтр включён",
            Status::Disabled => "Фильтр выключен",
            Status::Excepted => "Сайт в исключениях",
            Status::Paused => "Пауза на этой вкладке",
        }
    }
    pub fn is_paused(&self) -> bool { self.status == Status::Paused }
    pub fn pause_action(&self) -> Option<&'static str> {
        match self.status {
            Status::Enabled => Some("Пауза на 10 минут"),
            Status::Paused => Some("Возобновить фильтрацию"),
            _ => None,
        }
    }
    pub fn can_apply_pause(&self, a: &App, paused: bool) -> bool {
        self.pause_action().is_some() && self.matches(a, paused)
    }
    pub(crate) fn matches(&self, a: &App, paused: bool) -> bool {
        current(a, paused).is_some_and(|(tab, site, status)|
                a.private == self.private && tab.id == self.tab && tab.link.url == self.url
                    && site == self.site && status == self.status)
    }
}

use crate::{
    browser_menu::Row,
    icons::{self, BACK, CHECK, COPY, DOCUMENT, ELLIPSIS, INFO, LINK, LOCK, PAUSE, PLAY, SLIDERS, TRASH},
    ui::Act,
};

pub(crate) fn section(label: &str, subtitle: &str, icon: icons::Icon) -> Vec<Row> {
    vec![
        Row::site_header(label, subtitle, icon),
        Row::command("Назад", "", BACK, Act::ShieldBack).site_row("", false, false),
    ]
}
fn action(label: &str, icon: icons::Icon, act: Act) -> Row {
    Row::command(label, "", icon, act).site_row("", false, false)
}
fn name(view: &View) -> String {
    site_controls::origin_for(&view.url).and_then(|o| o.split_once("://").map(|(_, authority)| authority.to_string()))
        .unwrap_or_else(|| view.site.clone())
}
pub(crate) fn rows(
    a: &App, view: Option<&View>, report: &[privacy::BlockedHost],
    site_tools: Option<(&site_controls::Scope, bool)>,
) -> Vec<Row> {
    let label = view.map_or_else(|| "Защита сайта".into(), name);
    let mut main = vec![Row::site_header(&label,
        view.map_or("Откройте сайт для проверки защиты", View::caption), icons::SHIELD)];
    let mut more = section("Дополнительно", &label, SLIDERS);
    if let Some(view) = view {
        if let Some(origin) = site_controls::origin_for(&view.url) {
            // A scheme indicator is not a certificate or safety claim.
            let scheme = if origin.starts_with("https://") { "HTTPS" } else { "HTTP" };
            main.push(Row::site_fact("Протокол подключения", LINK, scheme));
        }
        let mut filter = section("Блокировки", view.caption(), icons::SHIELD);
        filter.push(Row::site_fact("Заблокировано на странице", CHECK, &view.blocked.to_string()));
        if let Some(label) = view.pause_action() {
            filter.push(action(label, if view.is_paused() { PLAY } else { PAUSE }, Act::PauseShield));
        }
        for item in report {
            let kinds = item.kinds.iter().filter(|(_, count)| *count > 0).take(3)
                .map(|(name, count)| format!("{name}: {count}")).collect::<Vec<_>>().join(" · ");
            filter.push(Row::site_fact(&item.host, icons::SHIELD, &item.count.to_string()));
            if !kinds.is_empty() { filter.push(Row::site_fact(&kinds, INFO, "")); }
        }
        main.push(Row::branch("Блокировки на странице", icons::SHIELD, filter)
            .site_row(&view.blocked.to_string(), false, false));
        if let Some((scope, permissions)) = site_tools.filter(|(scope, _)| scope.matches(a)) {
            main.push(Row::command("Очистить данные (без cookies)…", "", TRASH, Act::SiteControl(site_controls::Command::ClearStorage))
                .site_row("", false, true));
            if permissions {
                main.push(Row::command("Разрешения", "", LOCK, Act::SitePermissionStatus)
                    .site_row("", true, false));
            } else {
                more.push(Row::site_fact("Разрешения WebView2", LOCK, "Недоступны"));
            }
            debug_assert_eq!(site_controls::origin_for(&view.url).as_deref(), Some(scope.origin()));
        }
        more.push(action(
            if view.status == Status::Excepted { "Убрать сайт из исключений" }
            else if a.private { "Отключить фильтр для сайта" }
            else { "Добавить сайт в исключения" }, icons::SHIELD, Act::ToggleShield,
        ));
        more.push(action("Копировать исходный адрес", COPY, Act::CopyAddress));
        more.push(action("Копировать ссылку без меток", LINK, Act::CopyClean));
    }
    more.push(action("Параметры фильтра", SLIDERS, Act::Panel(PRIV)));
    more.push(action("Свои правила", DOCUMENT, Act::Panel(RULES)));
    main.push(Row::branch("Дополнительно", ELLIPSIS, more).site_row("", view.is_some(), false));
    main
}

fn current(a: &App, paused: bool) -> Option<(&Tab, String, Status)> {
    if a.page.is_some() { return None; }
    let t = a.tab();
    if !t.live || t.crashed || t.busy { return None; }
    let site = privacy::site(&t.link.url)?;
    let status = if a.prefs.v[15] == 0 { Status::Disabled }
        else if a.prefs.exceptions.contains(&site) { Status::Excepted }
        else if paused { Status::Paused }
        else { Status::Enabled };
    Some((t, site, status))
}

pub fn view(a: &App, paused: bool, blocked: u64) -> Option<View> {
    let (tab, site, status) = current(a, paused)?;
    Some(View { site, blocked, tab: tab.id, url: tab.link.url.clone(), status, private: a.private })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_root_and_submenus_keep_controls_without_duplicating_blocks() {
        for private in [false, true] {
            let mut a = App::new(Prefs::default(), private, PathBuf::new());
            assert!(rows(&a, None, &[], None).iter().all(|r|r.act != Some(ui::Act::ToggleShield)));
            a.tabs[0].link = Link::new("Tab", "https://example.test:8443/old");
            a.tabs[0].live = true;
            let snapshot = view(&a, false, 7).unwrap();
            let scope = site_controls::Scope::current(&a);
            let deck = rows(&a, Some(&snapshot), &[], scope.as_ref().map(|s| (s, true)));
            assert!(deck[0].is_site_header());
            assert_eq!(deck[0].label, "example.test:8443");
            assert!(deck[0].accepts_point([22,22,337,54], 337, 32));
            assert!(!deck[0].accepts_point([22,22,337,54], 70, 32));
            assert!(browser_menu::total(&deck) <= 280);
            assert_eq!(deck.iter().filter(|r|r.act == Some(Act::SitePermissionStatus)).count(), usize::from(!private));
            assert_eq!(deck.iter().filter(|r|r.act == Some(Act::SiteControl(site_controls::Command::ClearStorage))).count(), usize::from(!private));
            let filter = &deck.iter().find(|r|r.label == "Блокировки на странице").unwrap().children;
            assert!(filter.iter().any(|r| r.act == Some(Act::PauseShield)));
            assert_eq!(filter[1].act, Some(Act::ShieldBack));
            let more = deck.last().unwrap();
            assert_eq!(more.label, "Дополнительно");
            for act in [Act::ToggleShield, Act::CopyAddress, Act::Panel(PRIV), Act::Panel(RULES)] {
                assert!(more.children.iter().any(|r| r.act == Some(act)));
            }
            assert!(!more.children.iter().any(|r|r.act == Some(Act::Panel(SHIELD))));
            a.tabs[0].link.url = "https://example.test:8443/new".into();
            assert!(!snapshot.matches(&a, false));
        }
    }

    #[test]
    fn quick_shield_is_site_scoped_and_only_reuses_an_available_pause() {
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        assert!(view(&a, false, 0).is_none());
        a.tabs[0].link = Link::new("Test", "https://fixture.test/private/path?search=secret");
        a.tabs[0].live = true;
        let v = view(&a, false, 5).unwrap();
        assert_eq!(v.site, "fixture.test");
        assert_eq!(v.blocked, 5);
        assert_eq!((v.caption(), v.pause_action()), ("Фильтр включён", Some("Пауза на 10 минут")));
        assert!(v.can_apply_pause(&a, false));
        assert!(!v.can_apply_pause(&a, true));
        let paused = view(&a, true, 5).unwrap();
        assert!(paused.can_apply_pause(&a, true));
        assert_eq!(paused.pause_action(), Some("Возобновить фильтрацию"));

        a.prefs.exceptions.insert(v.site.clone());
        assert!(view(&a, false, 5).unwrap().pause_action().is_none());
        assert!(!v.can_apply_pause(&a, false));
        a.prefs.exceptions.clear();
        a.prefs.v[15] = 0;
        assert!(view(&a, false, 5).unwrap().pause_action().is_none());
        a.prefs.v[15] = 1;
        a.tabs[0].link = Link::new("Other", "https://fixture.test/another");
        assert!(!v.can_apply_pause(&a, false));
        a.tabs[0].link = Link::new("Test", "https://fixture.test/private/path?search=secret");
        a.private = true;
        assert!(!v.can_apply_pause(&a, false));
        let private = view(&a, false, 0).unwrap();
        assert!(private.can_apply_pause(&a, false));
        a.open_panel(SHIELD);
        assert!(view(&a, true, 5).is_none());
        assert!(!private.can_apply_pause(&a, false));
    }
}
