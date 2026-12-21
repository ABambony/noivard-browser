use super::{cosmetic_filter::Filters, privacy};
use adblock::{request::Request, Engine};
use std::{collections::BTreeSet, sync::OnceLock};

const CSS_SCRIPT: &str = include_str!("cosmetic.js");
const GUARDS: &str = ":where(div,aside,section,ins,span):not([role=dialog],[role=alertdialog],[aria-modal=true],[role=main]):not(:has(form,dialog,[role=dialog],[role=alertdialog],input,textarea,video,audio))";

fn selectors() -> &'static Filters {
    static FILTERS: OnceLock<Filters> = OnceLock::new();
    FILTERS.get_or_init(|| Filters::load(include_str!(concat!(env!("OUT_DIR"), "/cosmetic.tsv"))))
}
fn upstream_excepted(url: &str) -> bool {
    static E: OnceLock<Option<Engine>> = OnceLock::new();
    let e = E.get_or_init(|| {
        let mut e = Engine::default();
        e.deserialize(include_bytes!(concat!(env!("OUT_DIR"), "/no-cosmetic.dat")))
            .ok()?;
        Some(e)
    });
    covered_by(url, e.as_ref())
}

fn covered_by(url: &str, e: Option<&Engine>) -> bool {
    let Some(e) = e else {
        return true;
    }; // On bad bundled data, remove less.
    Request::new(url, url, "document", "GET")
        .map_or(true, |r| e.check_network_request(&r).should_block())
}

// Transfer only an exact origin to the page, never its URL, query, or state.
pub(super) fn origin(url: &str) -> Option<String> {
    if !super::web(url) {
        return None;
    }
    let (scheme, rest) = url.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    let authority = rest.split(['/', '?', '#']).next()?.to_ascii_lowercase();
    let authority = if scheme == "https" {
        authority.strip_suffix(":443")
    } else {
        authority.strip_suffix(":80")
    }
    .unwrap_or(&authority);
    Some(format!("{scheme}://{authority}"))
}

pub(super) fn sheet(url: &str, enabled: bool, exceptions: &BTreeSet<String>) -> Option<String> {
    if !enabled {
        return None;
    }
    let host = privacy::site(url)?;
    let first = host.split('.').next()?;
    if exceptions.contains(&host)
        || matches!(
            first,
            "accounts"
                | "auth"
                | "billing"
                | "checkout"
                | "login"
                | "oauth"
                | "payment"
                | "secure"
                | "signin"
                | "verify"
        )
        || host.ends_with(".local")
        || host.ends_with(".internal")
    {
        return None;
    }
    sheet_with(
        host.as_str(),
        url,
        super::shield_runtime::active().as_deref(),
    )
}

pub(super) fn sheet_with(
    host: &str,
    url: &str,
    active: Option<&super::shield_runtime::Prepared>,
) -> Option<String> {
    let selectors = active
        .map(|data| &data.selectors)
        .unwrap_or_else(|| selectors());
    let selected = selectors.matching(host);
    if selected.is_empty()
        || match active {
            Some(data) => covered_by(url, Some(&data.no_cosmetic)),
            None => upstream_excepted(url),
        }
    {
        return None;
    }
    // Filter data selects only the element; declarations are fixed application
    // code. :has is anchored to each narrow class/ID and runs at most 128 rules.
    Some(format!(
        ":is({}){GUARDS}{{display:none!important}}",
        selected.join(",")
    ))
}

pub(super) fn payload(origin: &str, css: &str, sequence: u32) -> String {
    format!(
        "{}({},{},{sequence});",
        CSS_SCRIPT.trim(),
        serde_json::to_string(origin).unwrap(),
        serde_json::to_string(css).unwrap()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cosmetic_filter;
    #[test]
    fn vetted_selectors_never_interpret_attributes_or_remote_resources() {
        let src = "safe.example##.ads-sidebar\nsafe.example##.ad-player\nsafe.example##.ad-overlay\nsafe.example##*\nsafe.example##.ad-slot{display:block;background:url(https://remote.example/x)}\nsafe.example##+js(alert)\nsafe.example#?#.ad-placeholder:has-text(paywall)\nsafe.example##.ad-slot,[id]\nsafe.example##[id^=ad-]\nsafe.example##.ad-spot>div\nsafe.example##.ad-block\nsub.safe.example#@#.ad-block\nsafe.example,~sub.safe.example##.ads-banner\n!#if never\nsafe.example##.ad-skipped\n!#endif";
        let data = cosmetic_filter::compile(src);
        let rules = Filters::load(&data);
        assert_eq!(
            rules.matching("safe.example"),
            [".ad-block", ".ads-banner", ".ads-sidebar"]
        );
        assert_eq!(rules.matching("sub.safe.example"), [".ads-sidebar"]);
        assert!(rules.matching("unrelated.example").is_empty());
    }
    #[test]
    fn bundled_policy_obeys_off_exceptions_sensitive_hosts_and_origin() {
        let e = BTreeSet::new();
        assert!(sheet("https://news.example/path", true, &e)
            .unwrap()
            .contains("ins.adsbygoogle"));
        assert!(!sheet("https://news.example", true, &e)
            .unwrap()
            .contains("url("));
        assert!(sheet("https://news.example", false, &e).is_none());
        assert!(sheet(
            "https://news.example",
            true,
            &BTreeSet::from(["news.example".to_owned()])
        )
        .is_none());
        for url in [
            "https://jetzt.de",
            "https://accounts.example",
            "http://127.0.0.1",
            "http://nas.local",
            "file:///private.html",
            "about:blank",
        ] {
            assert!(sheet(url, true, &e).is_none(), "{url}");
        }
        assert_eq!(
            origin("HTTPS://UPPER.EXAMPLE:443/private?token=secret").as_deref(),
            Some("https://upper.example")
        );
        assert_eq!(
            origin("http://test.example:8080/sub").as_deref(),
            Some("http://test.example:8080")
        );
        let cmd = payload("https://example.com", "#ad{display:none}", 123);
        assert!(
            cmd.contains("123")
                && cmd.contains("style.textContent = css")
                && !cmd.contains("nonce=")
        );
    }
}
