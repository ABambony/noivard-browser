// Only trusted tables built into this executable are ever deserialized.
use super::privacy::Rules;
use adblock::{request::Request, Engine};
use std::sync::OnceLock;

fn table(bytes: &[u8]) -> Option<Engine> {
    let mut engine = Engine::default();
    engine.deserialize(bytes).ok()?;
    Some(engine)
}
fn network() -> Option<&'static Engine> {
    static E: OnceLock<Option<Engine>> = OnceLock::new();
    E.get_or_init(|| table(include_bytes!(concat!(env!("OUT_DIR"), "/network.dat"))))
        .as_ref()
}
fn popups() -> Option<&'static Engine> {
    static E: OnceLock<Option<Engine>> = OnceLock::new();
    E.get_or_init(|| table(include_bytes!(concat!(env!("OUT_DIR"), "/popup.dat"))))
        .as_ref()
}

// Branch on the runtime's resource context, not a filename extension. Requests
// classified DOCUMENT are never blocked as top-level navigations; only an
// explicitly identified native iframe/frame destination is considered.
pub fn resource(k: i32, dest: &str) -> Option<&'static str> {
    Some(match k {
        1 if dest.eq_ignore_ascii_case("iframe") || dest.eq_ignore_ascii_case("frame") => {
            "subdocument"
        }
        0 | 1 => return None,
        2 => "stylesheet",
        3 => "image",
        4 => "media",
        5 => "font",
        6 => "script",
        7 | 8 | 10 => "xmlhttprequest",
        9 => "media",
        11 => "websocket",
        12 => "other",
        13 => "other",
        14 => "ping",
        15 => "csp_report",
        _ => "other",
    })
}

// Do not retain full URLs, headers, search queries or cookies. The source passed
// to the ABP matcher is the top-level host; its embedded PSL resolves party.
pub fn blocked(rules: &Rules, url: &str, origin: &str, kind: &str, method: &str) -> Option<String> {
    blocked_with(
        rules,
        url,
        origin,
        kind,
        method,
        super::shield_runtime::active().as_deref(),
    )
}

pub(super) fn blocked_with(
    rules: &Rules,
    url: &str,
    origin: &str,
    kind: &str,
    method: &str,
    active: Option<&super::shield_runtime::Prepared>,
) -> Option<String> {
    if origin.is_empty() || rules.exceptions.contains(origin) {
        return None;
    }
    let host = super::privacy::site(url)?;
    let req = Request::new(
        url,
        &format!("https://{origin}/"),
        if kind == "popup" { "document" } else { kind },
        method,
    )
    .ok()?;
    let e = match active {
        Some(data) => Some(if kind == "popup" {
            &data.popups
        } else {
            &data.network
        }),
        None if kind == "popup" => popups(),
        None => network(),
    };
    let hosts_match = rules.blocked_host(url, origin);
    // Host-file hits are independent of the ABP engine. If only a host rule
    // matched, still ask the engine for its site-specific allowlist.
    let check = e.map(|e| e.check_network_request_subset(&req, false, hosts_match.is_some()));
    if check.as_ref().is_some_and(|result| result.should_block()) {
        return Some(host);
    }
    // A deliberate per-user block outranks list exceptions, but never the
    // current site's opt-out. A list exception overrides the bundled hosts list.
    if rules.custom_blocked(&host, origin) {
        return Some(host);
    }
    if check.is_some_and(|result| result.exception.is_some()) {
        return None;
    }
    hosts_match
}

#[cfg(test)]
mod tests {
    use super::*;
    fn verdict(target: &str, source: &str, ty: &str) -> bool {
        blocked(&Rules::default(), target, source, ty, "GET").is_some()
    }
    #[test]
    fn pinned_engines_load_and_real_site_specific_filter_has_scope() {
        assert!(network().is_some() && popups().is_some());
        assert!(verdict("https://b-cdn.net/asset.js", "bunkr.cr", "script"));
        assert!(!verdict(
            "https://b-cdn.net/asset.js",
            "clean.example",
            "script"
        ));
        assert!(!verdict(
            "https://bunkr.cr/ordinary/article.html",
            "bunkr.cr",
            "xmlhttprequest"
        ));
        let mut r = Rules::default();
        r.exceptions.insert("bunkr.cr".into());
        assert!(blocked(
            &r,
            "https://b-cdn.net/asset.js",
            "bunkr.cr",
            "script",
            "GET"
        )
        .is_none());
        assert!(blocked(&r, "https://b-cdn.net/asset.js", "", "script", "GET").is_none());
    }
    #[test]
    fn custom_hosts_and_request_types_preserve_legitimate_content() {
        let mut r = Rules::default();
        r.blocked.insert("privacy-test.example".into());
        assert!(blocked(
            &r,
            "https://child.privacy-test.example/logo.svg",
            "news.example",
            "image",
            "GET"
        )
        .is_some());
        assert!(blocked(
            &r,
            "https://child.privacy-test.example/logo.svg",
            "privacy-test.example",
            "image",
            "GET"
        )
        .is_none());
        r.exceptions.insert("news.example".into());
        assert!(blocked(
            &r,
            "https://child.privacy-test.example/logo.svg",
            "news.example",
            "image",
            "GET"
        )
        .is_none());
        assert!(verdict(
            "http://127.0.0.1:17836/adanalytics.js?on",
            "127.0.0.1",
            "script"
        ));
        assert!(!verdict(
            "http://127.0.0.1:17836/article-main.js?on",
            "127.0.0.1",
            "script"
        ));
        // The snapshot's generic /adanalytics.js rule is script-only.
        assert!(!verdict(
            "https://clean.example/adanalytics.js",
            "clean.example",
            "font"
        ));
        assert!(table(b"invalid packaged snapshot").is_none());
    }
    #[test]
    fn upstream_allowlist_overrides_legacy_hosts_but_not_user_override() {
        let url = "https://doubleclick.net/ddm/probe.gif";
        let mut r = Rules::default();
        assert!(r.blocked_host(url, "history.com").is_some());
        assert!(blocked(&r, url, "history.com", "image", "GET").is_none());
        assert!(blocked(&r, url, "clean.example", "image", "GET").is_some());
        r.blocked.insert("doubleclick.net".into());
        assert!(blocked(&r, url, "history.com", "image", "GET").is_some());
    }
    #[test]
    fn bounded_context_no_script_rewrite_or_navigation_interception() {
        assert_eq!(resource(1, "document"), None);
        assert_eq!(resource(1, ""), None);
        assert_eq!(resource(1, "iframe"), Some("subdocument"));
        assert_eq!(resource(1, "frame"), Some("subdocument"));
        assert_eq!(resource(8, ""), Some("xmlhttprequest"));
        assert!(!verdict(
            "https://clean.example/news",
            "opener.example",
            "popup"
        ));
        assert!(verdict(
            "https://ads-unit.example/earn.php?z=42",
            "opener.example",
            "popup"
        ));
        assert!(verdict(
            "https://ads-unit.example/adanalytics.js",
            "ads-unit.example",
            "script"
        ));
    }
}
