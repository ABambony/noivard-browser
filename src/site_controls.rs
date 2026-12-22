//! User-initiated changes for the active WebView2 origin. No cookie or
//! profile-wide fallback, no read of another site's permission settings.
use super::*;

const STORAGE_TYPES: &str = "local_storage,indexeddb,cache_storage";
pub const DATA_METHOD: &str = "Storage.clearDataForOrigin";
pub const TIMEOUT: Duration = Duration::from_secs(12);
pub const MAX_RULES_TO_FILTER: u32 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Permission { Camera = 2, Microphone = 1, Location = 3, Notifications = 4 }
impl Permission {
    pub const ALL: [Self; 4] = [Self::Camera, Self::Microphone, Self::Location, Self::Notifications];
    pub fn label(self) -> &'static str {
        match self { Self::Camera => "Камера", Self::Microphone => "Микрофон",
            Self::Location => "Геолокация", Self::Notifications => "Уведомления" }
    }
    pub fn preference(self) -> usize {
        match self { Self::Camera => 22, Self::Microphone => 23, Self::Location => 24, Self::Notifications => 25 }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Rule { Default = 0, Block = 2 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command { ClearStorage, Permission(Permission, Rule) }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scope {
    pub page: page_menu::Target,
    origin: String,
}
impl Scope {
    pub fn current(a: &App) -> Option<Self> {
        if a.private { return None; }
        let page = page_menu::Target::current(a)?;
        let origin = origin_for(&page.url)?;
        Some(Self { page, origin })
    }
    pub fn matches(&self, a: &App) -> bool { Self::current(a).as_ref() == Some(self) }
    pub fn origin(&self) -> &str { &self.origin }
    pub fn storage_json(&self) -> String {
        serde_json::json!({ "origin": self.origin(), "storageTypes": STORAGE_TYPES }).to_string()
    }
    pub fn confirmation(&self, cmd: Command) -> String {
        let origin = self.origin();
        match cmd {
            Command::ClearStorage => format!(
                "Очистить данные только для {origin}?\n\nБудут удалены localStorage, IndexedDB и кэш самого сайта (Cache Storage). Другие вкладки с тем же адресом сайта могут потерять локальные данные. Cookies, история и данные других адресов не удаляются. Страница не перезагрузится."
            ),
            Command::Permission(kind, rule) => {
                let change = if rule == Rule::Block { "Сохранить запрет" } else { "Сбросить сохранённое правило" };
                format!("{change} для разрешения «{}»?\n\nТолько {origin}. Общая политика браузера и Windows не меняется. Уже выданный доступ может потребовать перезагрузки страницы.", kind.label())
            }
        }
    }
}
/// Scheme + validated ASCII host + effective port, never a path or
/// a shared parent domain. Used for both explicit requests and native rule keys.
pub fn origin_for(url: &str) -> Option<String> {
    let root = omnibox_readout::site_root(url)?;
    let (scheme, authority) = root.strip_suffix('/')?.split_once("://")?;
    let hostname = host(&root)?;
    let h = if let Some(ip) = hostname.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        format!("[{}]", ip.parse::<std::net::Ipv6Addr>().ok()?)
    } else { hostname.to_owned() };
    let suffix = &authority[hostname.len()..];
    let non_default = match suffix.strip_prefix(':') {
        Some(port) => {
            let port = port.parse::<u16>().ok()?;
            (!matches!((scheme, port), ("https", 443) | ("http", 80))).then_some(port)
        }
        None => None,
    };
    Some(match non_default {
        Some(port) => format!("{scheme}://{h}:{port}"),
        None => format!("{scheme}://{h}"),
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saved { Default, Allowed, Blocked }
#[derive(Debug, PartialEq, Eq)]
pub struct PermissionStates([Option<Saved>; 4], bool);
impl PermissionStates {
    pub fn new() -> Self { Self([None; 4], false) }
    pub fn unavailable() -> Self { Self([None; 4], true) }
    pub fn insert(&mut self, kind: i32, value: i32) -> Option<()> {
        let Some(i) = Permission::ALL.iter().position(|&p| p as i32 == kind) else { return Some(()); };
        let state = match value {
            0 => Saved::Default, 1 => Saved::Allowed, 2 => Saved::Blocked, _ => return None,
        };
        if self.0[i].is_some_and(|old| old != state) { return None; }
        self.0[i] = Some(state);
        Some(())
    }
    pub fn rows(&self, a: &App, scope: &Scope) -> Vec<browser_menu::Row> {
        use browser_menu::Row;
        use icons::*;
        use ui::Act;
        if !scope.matches(a) { return vec![]; }
        let mut rows = shield_peek::section("Сохранённые разрешения", scope.origin(), LOCK);
        for (i, &kind) in Permission::ALL.iter().enumerate() {
            let state = if self.1 { "Неизвестно" }
            else { match self.0[i].unwrap_or(Saved::Default) {
                Saved::Default => "По умолчанию",
                Saved::Allowed => "Разрешено",
                Saved::Blocked => "Запрещено",
            } };
            let mut actions = shield_peek::section(kind.label(), scope.origin(), LOCK);
            actions.push(Row::site_fact("Сохранённое правило", INFO, state));
            if a.prefs.v[kind.preference()] != 0 {
                actions.push(Row::site_fact("Действует общий запрет браузера", INFO, ""));
            }
            actions.push(Row::command("Запретить", "", LOCK,
                Act::SiteControl(Command::Permission(kind, Rule::Block))).site_row("", true, false));
            actions.push(Row::command("По умолчанию", "", RELOAD,
                Act::SiteControl(Command::Permission(kind, Rule::Default))).site_row("", false, false));
            rows.push(Row::branch(kind.label(), LOCK, actions).site_row(state, false, false));
        }
        rows
    }

}
pub fn confirmed_storage_reply(text: &str) -> bool {
    // This CDP command has no result members. An error payload, malformed
    // reply, or unknown representation cannot be announced as success.
    text.len() <= 4096 && serde_json::from_str::<serde_json::Value>(text).ok()
        .and_then(|v| v.as_object().map(|o| o.is_empty())).unwrap_or(false)
}
#[derive(Debug)]
pub struct Pending {
    pub scope: Scope,
    pub command: Command,
    pub tag: u64,
    pub since: Instant,
}
impl Pending {
    pub fn result(&self, tag: u64, ok: bool) -> Option<String> {
        if tag != self.tag { return None; }
        let site = self.scope.origin();
        Some(match self.command {
            Command::ClearStorage if ok => format!("Данные {site} очищены. Cookies не тронуты"),
            Command::ClearStorage => format!("Не удалось подтвердить очистку данных {site}"),
            Command::Permission(kind, Rule::Block) if ok => format!("{}: запрет сохранён для {site}", kind.label()),
            Command::Permission(kind, Rule::Default) if ok => format!("{}: правило сброшено для {site}", kind.label()),
            Command::Permission(kind, _) => format!("{}: не удалось подтвердить изменение для {site}", kind.label()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn page(url: &str) -> App {
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        a.tabs[0].live = true;
        a.tabs[0].link = Link::new("Page", url);
        a
    }
    #[test]
    fn storage_uses_exact_native_origin_and_no_cookie_or_other_bucket() {
        for (url, origin) in [
            ("http://EXAMPLE.test:8123/public?secret=1", "http://example.test:8123"),
            ("https://[2001:DB8::1]:444/page", "https://[2001:db8::1]:444"),
            ("https://bücher.example/a#b", "https://xn--bcher-kva.example"),
            ("https://api.example.test/a", "https://api.example.test"),
        ] {
            let a = page(url);
            let scope = Scope::current(&a).unwrap();
            let value: serde_json::Value = serde_json::from_str(&scope.storage_json()).unwrap();
            assert_eq!(value["origin"], origin);
            assert_eq!(value["storageTypes"], "local_storage,indexeddb,cache_storage");
            assert_eq!(value.as_object().unwrap().len(), 2);
            let confirm = scope.confirmation(Command::ClearStorage);
            assert!(confirm.contains(origin) && confirm.contains("Cookies") && !confirm.contains("secret"));
        }
    }

    #[test]
    fn excludes_private_internal_unloaded_and_changed_tabs_including_same_origin_paths() {
        for url in ["noivard://settings", "file:///fixture", "https://user:pass@example.com", "https://safe.test:80000/a"] {
            assert!(Scope::current(&page(url)).is_none(), "{url}");
        }
        let mut a = page("https://example.test/old");
        let scope = Scope::current(&a).unwrap();
        a.tabs[0].link.url = "https://example.test/new".into();
        assert!(!scope.matches(&a));
        a.tabs[0].link.url = scope.page.url.clone();
        a.tabs[0].busy = true;
        assert!(!scope.matches(&a));
        a.tabs[0].busy = false;
        a.private = true;
        assert!(!scope.matches(&a));
        assert!(PermissionStates::new().rows(&a, &scope).is_empty());
        a.private = false;
        a.open_panel(PRIV);
        assert!(!scope.matches(&a));
    }

    #[test]
    fn native_rule_status_distinguishes_saved_override_and_effective_global_policy() {
        let a = page("https://origin.example.test:8443/page");
        let scope = Scope::current(&a).unwrap();
        assert_eq!(origin_for("https://origin.example.test:443/").as_deref(), Some("https://origin.example.test"));
        assert_ne!(origin_for("http://origin.example.test:8443/").as_deref(), Some(scope.origin()));
        assert_ne!(origin_for("https://other.origin.example.test:8443/").as_deref(), Some(scope.origin()));
        let mut states = PermissionStates::new();
        assert_eq!(states.insert(Permission::Camera as i32, 1), Some(()));
        assert_eq!(states.insert(Permission::Notifications as i32, 2), Some(()));
        assert_eq!(states.insert(Permission::Notifications as i32, 1), None);
        let rows = states.rows(&a, &scope);
        assert!(rows[0].is_site_header());
        assert_eq!(rows[1].act, Some(ui::Act::ShieldBack));
        let camera = &rows.iter().find(|r| r.label == "Камера").unwrap().children;
        let notifications = &rows.iter().find(|r| r.label == "Уведомления").unwrap().children;
        assert!(camera.iter().any(|r| r.label == "Сохранённое правило"));
        assert!(notifications.iter().any(|r| r.label == "Действует общий запрет браузера"));
        assert_eq!(rows.iter().flat_map(|r| r.children.iter()).filter(|row|
            matches!(row.act, Some(ui::Act::SiteControl(Command::Permission(..))))).count(), 8);
        let unavailable = PermissionStates::unavailable().rows(&a, &scope);
        assert_eq!(unavailable.iter().flat_map(|r| r.children.iter()).filter(|row|
            matches!(row.act, Some(ui::Act::SiteControl(Command::Permission(..))))).count(), 8);
    }

    #[test]
    fn unknown_native_permissions_and_invalid_async_completions_fail_closed() {
        let a = page("https://host.example.test/a");
        let scope = Scope::current(&a).unwrap();
        let view = shield_peek::view(&a, false, 0).unwrap();
        assert!(!shield_peek::rows(&a, Some(&view), &[], Some((&scope, false)))
            .iter().any(|row| row.act == Some(ui::Act::SitePermissionStatus)));
        assert!(confirmed_storage_reply("{}"));
        for raw in ["", "{bad}", "null", "{\"error\":\"unsupported\"}", "{\"unrecognized\":5}"] {
            assert!(!confirmed_storage_reply(raw));
        }
        let pending = Pending { scope, command: Command::ClearStorage, tag: 12, since: Instant::now() };
        assert!(pending.result(13, true).is_none());
        assert!(pending.result(12, false).unwrap().contains("Не удалось подтвердить"));
        assert!(pending.result(12, true).unwrap().contains("Cookies не тронуты"));
    }
}
