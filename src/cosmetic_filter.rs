// Both packaged and updated EasyList text must pass this same restricted grammar.
// The browser supplies all CSS declarations; source text is never executable.
use std::collections::HashMap;

pub const MAX_SELECTORS: usize = 128;
const GENERIC: &[&str] = &[
    "ins.adsbygoogle[data-ad-client]",
    "ins.adsbygoogle[data-ad-slot]",
    ".google-ad",
    "#google-ad",
    ".adsbygoogle-wrapper",
    ".adsbygoogle-box",
    "#GoogleAdsense",
];

fn domain(s: &str) -> bool {
    s.len() <= 253
        && s.contains('.')
        && s.rsplit('.')
            .next()
            .is_some_and(|x| x.bytes().all(|b| b.is_ascii_alphabetic()))
        && s.split('.').all(|s| {
            !s.is_empty()
                && s.len() <= 63
                && !s.starts_with('-')
                && !s.ends_with('-')
                && s.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        })
}

pub fn selector(s: &str) -> bool {
    if GENERIC.contains(&s) {
        return true;
    }
    let name = s
        .strip_prefix("div")
        .or_else(|| s.strip_prefix("aside"))
        .or_else(|| s.strip_prefix("section"))
        .unwrap_or(s);
    let Some(id) = name.strip_prefix(['#', '.']) else {
        return false;
    };
    if id.len() < 3
        || id.len() > 64
        || !id.as_bytes()[0].is_ascii_alphabetic()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return false;
    }
    let l = id.to_ascii_lowercase();
    if [
        "login",
        "log-in",
        "signin",
        "sign-in",
        "captcha",
        "security",
        "cookie",
        "consent",
        "paywall",
        "checkout",
        "paygate",
        "subscription",
        "subscribe",
        "dialog",
        "overlay",
        "modal",
        "popup",
        "video",
        "player",
        "audio",
        "warning",
        "notification",
    ]
    .iter()
    .any(|word| l.contains(word))
    {
        return false;
    }
    [
        "ad-",
        "ad_",
        "ads-",
        "ads_",
        "adslot",
        "adsense",
        "adunit",
        "adcontainer",
        "adwrapper",
        "advertisement",
        "advertising-",
        "adbanner",
        "taboola-",
        "outbrain-",
    ]
    .iter()
    .any(|x| l.starts_with(x))
        || [
            "-ad",
            "_ad",
            "-ad-slot",
            "_ad_slot",
            "-advertisement",
            "_advertisement",
        ]
        .iter()
        .any(|x| l.ends_with(x))
}

// TSV carries only a validated domain/unscoped marker, optional exclusion sign,
// and a selector. A sorted deterministic representation makes release diffs easy.
// This representation is never accepted directly from a remote list.
#[allow(dead_code)]
pub fn compile(text: &str) -> String {
    compile_bounded(text, usize::MAX).expect("unbounded bundled conversion")
}

pub fn compile_bounded(text: &str, max_rows: usize) -> Option<String> {
    let mut rows = std::collections::BTreeSet::new();
    let mut conditional = 0u32;
    for line in text.lines().map(str::trim) {
        if rows.len() > max_rows {
            return None;
        }
        if line.starts_with("!#if ") {
            conditional += 1;
            continue;
        }
        if line == "!#endif" {
            conditional = conditional.saturating_sub(1);
            continue;
        }
        if conditional > 0 || line.starts_with(['!', '[']) {
            continue;
        }
        let (scope, sel, sign) = if let Some((d, s)) = line.split_once("#@#") {
            (d, s, "-")
        } else if let Some((d, s)) = line.split_once("##") {
            (d, s, "+")
        } else {
            continue;
        };
        if !selector(sel) {
            continue;
        }
        if scope.is_empty() {
            if GENERIC.contains(&sel) {
                rows.insert(format!("*\t{sign}\t{sel}\n"));
            }
            continue;
        }
        let scopes: Vec<_> = scope.split(',').collect();
        if scopes.is_empty()
            || scopes.len() > 96
            || !scopes.iter().all(|s| domain(s.trim_start_matches('~')))
        {
            continue;
        }
        let pos: Vec<_> = scopes
            .iter()
            .copied()
            .filter(|s| !s.starts_with('~'))
            .collect();
        if pos.is_empty() {
            if sign != "+" || !GENERIC.contains(&sel) {
                continue;
            }
            rows.insert(format!("*\t+\t{sel}\n"));
        } else {
            for s in pos {
                rows.insert(format!("{s}\t{sign}\t{sel}\n"));
            }
        }
        // Conservative: an excluded host suppresses the same selector when it
        // was also offered by a separate rule. Never turn a negated scope into a hide.
        for s in scopes.into_iter().filter_map(|x| x.strip_prefix('~')) {
            rows.insert(format!("{s}\t-\t{sel}\n"));
        }
    }
    (rows.len() <= max_rows).then(|| rows.into_iter().collect())
}
#[derive(Default)]
struct Scope {
    hide: Vec<String>,
    allow: Vec<String>,
}
pub struct Filters(HashMap<String, Scope>);
impl Filters {
    pub fn load(data: &str) -> Self {
        let mut rows = HashMap::<_, Scope>::new();
        for row in data.lines() {
            let mut fields = row.splitn(3, '\t');
            if let (Some(d), Some(sign), Some(s)) = (fields.next(), fields.next(), fields.next()) {
                if (d == "*" || domain(d)) && selector(s) {
                    let scope = rows.entry(d.to_owned()).or_default();
                    match sign {
                        "+" => scope.hide.push(s.to_owned()),
                        "-" => scope.allow.push(s.to_owned()),
                        _ => (),
                    }
                }
            }
        }
        Self(rows)
    }

    pub fn matching(&self, host: &str) -> Vec<&str> {
        if !domain(host) {
            return Vec::new();
        }
        let mut labels = vec![host];
        labels.extend(host.match_indices('.').map(|(i, _)| &host[i + 1..]));
        labels.push("*");
        let scopes = labels
            .into_iter()
            .filter_map(|k| self.0.get(k))
            .collect::<Vec<_>>();
        let all_allow = scopes
            .iter()
            .flat_map(|s| s.allow.iter().map(String::as_str))
            .collect::<std::collections::BTreeSet<_>>();
        let mut seen = std::collections::BTreeSet::new();
        scopes
            .iter()
            .flat_map(|s| s.hide.iter().map(String::as_str))
            .filter(|s| !all_allow.contains(s) && seen.insert(*s))
            .take(MAX_SELECTORS)
            .collect()
    }
}
