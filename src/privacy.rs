use super::{host, within, TRACKERS};
use std::{collections::HashSet, sync::OnceLock};

pub fn domains() -> &'static HashSet<&'static str> {
    static LIST: OnceLock<HashSet<&str>> = OnceLock::new();
    LIST.get_or_init(|| {
        include_str!("../assets/AdAway.txt")
            .lines()
            .filter_map(|row| {
                let mut cols = row.split_ascii_whitespace();
                if cols.next()? != "127.0.0.1" {
                    return None;
                }
                let h = cols.next()?;
                (h.contains('.')
                    && h.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b".-_".contains(&c)))
                .then_some(h)
            })
            .chain(TRACKERS.iter().copied())
            .collect()
    })
}
pub fn site(url: &str) -> Option<String> {
    host(url).map(|h| h.trim_end_matches('.').to_ascii_lowercase())
}
pub fn block(url: &str, origin: &str) -> bool {
    let Some(name) = site(url) else { return false };
    let mut suffix = name.as_str();
    loop {
        if domains().contains(suffix) {
            return !within(&site(origin).unwrap_or_default(), suffix);
        }
        let Some((_, next)) = suffix.split_once('.') else {
            return false;
        };
        suffix = next;
    }
}
pub fn filtered(url: &str, origin: &str, exceptions: &std::collections::BTreeSet<String>) -> bool {
    block(url, origin) && !site(origin).is_some_and(|h| exceptions.contains(&h))
}
