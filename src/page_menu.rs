//! Page actions are a different surface from the browser's main menu.
use crate::{browser_menu::Row, icons, omnibox_readout, ui::Act, web, App};

const MAX_TABLEAU_URL: usize = 8192;
pub(crate) fn tableau_url(url: &str) -> bool {
    url.len() <= MAX_TABLEAU_URL && omnibox_readout::site_root(url).is_some()
}

// Match browser-normalized URLs without rewriting the user's saved URL.
// Paths (including trailing slash), queries and fragments otherwise stay exact.
fn tableau_key(url: &str) -> Option<String> {
    if !tableau_url(url) { return None; }
    let raw_origin = crate::icon_origin(url)?;
    let (scheme, raw_authority) = raw_origin.split_once("://")?;
    let scheme = if scheme.eq_ignore_ascii_case("http") { "http" } else { "https" };
    let raw_host = crate::host(url)?;
    let port_suffix = &raw_authority[raw_host.len()..];
    let authority = omnibox_readout::authority(url)?;
    let authority = authority.strip_prefix("http://").unwrap_or(&authority);
    let ascii = &authority[..authority.len().checked_sub(port_suffix.len())?];
    let mut key = format!("{scheme}://");
    if let Some(ipv6) = ascii.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        key.push_str(&format!("[{}]", ipv6.parse::<std::net::Ipv6Addr>().ok()?));
    } else {
        key.push_str(ascii);
    }
    if let Some(port) = port_suffix.strip_prefix(':') {
        let number = port.parse::<u16>().ok()?;
        if (scheme, number) != ("http", 80) && (scheme, number) != ("https", 443) {
            key.push_str(&format!(":{number}"));
        }
    }
    let rest = &url[raw_origin.len()..];
    if !rest.starts_with('/') { key.push('/'); }
    key.push_str(rest);
    Some(key)
}
pub(crate) fn already_on_tableau(prefs: &crate::Prefs, url: &str) -> bool {
    if prefs.pin_index(url, None).is_some() { return true; } // Keep legacy pin semantics.
    let Some(key) = tableau_key(url) else { return false; };
    prefs.pins.iter().any(|l| tableau_key(&l.url).as_ref() == Some(&key))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    pub tab: usize,
    pub url: String,
}
impl Target {
    pub(crate) fn current(a: &App) -> Option<Self> {
        let t = a.tab();
        (a.page.is_none() && t.live && !t.busy && !t.crashed && web(&t.link.url))
            .then(|| Self { tab: t.id, url: t.link.url.clone() })
    }
    pub(crate) fn matches(&self, a: &App) -> bool {
        Self::current(a).is_some_and(|v| v.tab == self.tab && v.url == self.url)
    }
}
pub(crate) fn rows(a: &App, committed: bool) -> Vec<Row> {
    use icons::*;
    let item = Row::command;
    let mut rows = vec![
        Row::header("СТРАНИЦА"),
        item("Изменить адрес", "Ctrl+L", LINK, Act::AddressFocus),
        item("Копировать адрес", "", COPY, Act::CopyAddress),
        item("Копировать без меток", "Ctrl+Shift+C", LINK, Act::CopyClean),
        item("Найти на странице", "", SEARCH, Act::Do(45)).enabled(!a.private),
        item(if a.prefs.is_star(&a.tab().link.url) { "Убрать из закладок" } else { "Добавить в закладки" }, "Ctrl+D", BOOKMARK, Act::Star),
        Row::branch(&format!("Масштаб страницы · {}%", a.tab().zoom), SEARCH, vec![
            item("Увеличить", "Ctrl++", PLUS, Act::Do(24)),
            item("Уменьшить", "Ctrl+−", MIN, Act::Do(25)),
            item("Сбросить масштаб", "Ctrl+0", RELOAD, Act::Do(23)),
        ]),
        item("Печать", "Ctrl+P", DOCUMENT, Act::Do(4)),
        item("Сохранить снимок", "Ctrl+Shift+S", DOCUMENT, Act::Do(7)),
    ];
    if committed && !a.private && Target::current(a).is_some() {
        rows.push(Row::header("Перевод выделенного: Ctrl+Alt+Y"));
        let pinned = already_on_tableau(&a.prefs, &a.tab().link.url);
        let full = a.prefs.pins.len() >= crate::MAX_PINS;
        let safe = tableau_url(&a.tab().link.url);
        let label = if pinned { "Уже на Табло" } else if full { "Нет места на Табло" }
            else if !safe { "Адрес не подходит для Табло" } else { "Добавить на Табло" };
        rows.insert(6, item(label, "", PIN, Act::PinToTableau).enabled(!pinned && !full && safe));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Link, Prefs, GENERAL};
    #[test]
    fn pin_key_deduplicates_engine_normalization_without_dropping_query_or_port() {
        for (left, right) in [
            ("https://BÜCHER.test:443/book?q=1#x", "https://xn--bcher-kva.test/book?q=1#x"),
            ("HTTP://EXAMPLE.TEST:080", "http://example.test/"),
            ("http://[2001:0DB8:0:0::2]:8080", "http://[2001:db8::2]:8080/"),
        ] {
            let a = tableau_key(left);
            let b = tableau_key(right);
            assert!(a.is_some());
            assert_eq!(a, b);
        }
        let base = tableau_key("https://example.test/path?a=1#part");
        for other in ["http://example.test/path?a=1#part", "https://example.test:8443/path?a=1#part",
            "https://example.test/path?a=2#part", "https://example.test/path?a=1#other",
            "https://example.test/path/?a=1#part"] {
            assert_ne!(base, tableau_key(other));
        }
    }

    #[test]
    fn tableau_is_only_offered_for_current_committed_ordinary_pages() {
        let mut a = App::new(Prefs::default(), false, Default::default());
        let url = "https://example.test/a";
        a.tabs[0].link = Link::new("Page", url);
        a.tabs[0].live = true;
        let row = |rows: Vec<Row>| rows.into_iter().find(|r| r.act == Some(Act::PinToTableau));
        assert!(row(rows(&a, false)).is_none());
        assert!(row(rows(&a, true)).unwrap().enabled);
        assert!(a.prefs.pin(Link::new("Original", url), None).is_ok());
        assert_eq!(row(rows(&a, true)).unwrap().label, "Уже на Табло");
        a.tabs[0].link.url = format!("https://example.test/{}", "x".repeat(MAX_TABLEAU_URL));
        assert!(!row(rows(&a, true)).unwrap().enabled);
        a.tabs[0].link.url = "https://user:pass@example.test/".into();
        assert!(row(rows(&a, true)).is_none());
        a.tabs[0].link.url = url.into();
        a.private = true;
        assert!(row(rows(&a, true)).is_none());
        a.private = false;
        a.tabs[0].busy = true;
        assert!(row(rows(&a, true)).is_none());
    }

    #[test]
    fn tableau_append_keeps_latest_disk_order_and_rejects_duplicate_full_private_and_stale() {
        use std::{fs, path::PathBuf, time::{SystemTime, UNIX_EPOCH}};
        struct Fixture(PathBuf);
        impl Drop for Fixture { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
        let dir = Fixture(std::env::temp_dir().join(format!("noivard-tableau-{}-{}",
            std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos())));
        fs::create_dir(&dir.0).unwrap();
        let mut seed = Prefs::default();
        seed.pins = vec![Link::new("Keep", "https://base.test/")];
        seed.v[9] = 0;
        let path = dir.0.join("profile.txt");
        fs::write(&path, seed.encode()).unwrap();
        let open = |url: &str| {
            let mut a = App::new(seed.clone(), false, dir.0.clone());
            a.tabs[0].link = Link::new("Real title", url);
            a.tabs[0].live = true;
            a
        };
        let mut a = open("https://one.test/a");
        let mut b = open("https://two.test/b");
        let target_a = Target::current(&a).unwrap();
        let target_b = Target::current(&b).unwrap();
        a.pin_page_to_tableau(&target_a).unwrap();
        b.pin_page_to_tableau(&target_b).unwrap();
        let saved = Prefs::load(&dir.0).unwrap();
        assert_eq!(saved.pins.iter().map(|l| l.url.as_str()).collect::<Vec<_>>(),
            ["https://base.test/", "https://one.test/a", "https://two.test/b"]);
        assert_eq!(saved.pins[2].label, "Real title");
        assert_eq!(saved.v[9], 1);
        let bytes = fs::read(&path).unwrap();
        let mut duplicate = open("https://TWO.test:443/b");
        let target = Target::current(&duplicate).unwrap();
        assert!(duplicate.pin_page_to_tableau(&target).is_err());
        b.tabs[0].link.url = "https://different.test/".into();
        assert!(b.pin_page_to_tableau(&target_b).is_err());
        duplicate.private = true;
        assert!(duplicate.pin_page_to_tableau(&target).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        let mut full = saved;
        full.pins = (0..crate::MAX_PINS).map(|i| Link::new("Tile", &format!("https://n{i}.test/"))).collect();
        fs::write(&path, full.encode()).unwrap();
        assert_eq!(a.pin_page_to_tableau(&target_a), Err("Все места заняты"));
        assert_eq!(Prefs::load(&dir.0).unwrap().pins, full.pins);
    }
    #[test]
    fn page_menu_never_retargets_to_navigation_or_hidden_invoker() {
        let mut a = App::new(Prefs::default(), false, Default::default());
        assert!(Target::current(&a).is_none());
        a.tabs[0].link = Link::new("Page", "https://example.test/a");
        a.tabs[0].live = true;
        let t = Target::current(&a).unwrap();
        assert!(t.matches(&a));
        a.tabs[0].link.url = "https://example.test/b".into();
        assert!(!t.matches(&a));
        a.tabs[0].link.url = t.url.clone();
        a.open_panel(GENERAL);
        assert!(!t.matches(&a));
        assert!(Target::current(&a).is_none());
        let labels = rows(&a, true);
        for act in [Act::AddressFocus, Act::CopyAddress, Act::Do(45), Act::Star, Act::Do(4), Act::Do(7)] {
            assert!(labels.iter().any(|r| r.act == Some(act) && r.enabled));
        }
    }
}
