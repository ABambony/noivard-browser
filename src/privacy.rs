use super::{host, within, TRACKERS};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::OnceLock,
};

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
pub const MAX_RULES: usize = 1000;

// Accept plain hostnames or copied HTTP(S) links. Persist only the canonical
// host. The runtime supplies IDNs as ASCII (xn--...) in resource URLs.
pub fn domain_rule(input: &str) -> Option<String> {
    let input = input.trim();
    let name = if input.contains("://") {
        site(input)?
    } else {
        input
            .strip_suffix('.')
            .unwrap_or(input)
            .to_ascii_lowercase()
    };
    if name == "localhost" || name.parse::<std::net::Ipv4Addr>().is_ok() {
        return Some(name);
    }
    if let Some(ip) = name.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        return Some(format!("[{}]", ip.parse::<std::net::Ipv6Addr>().ok()?));
    }
    if name.len() > 253
        || !name.contains('.')
        || name.rsplit('.').next()?.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    name.split('.')
        .all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
        .then_some(name)
}

// Transient, per WebView. Never serialized with preferences or session tabs.
#[derive(Default)]
pub struct SitePauses {
    tabs: HashMap<usize, (String, std::time::Instant)>,
}
impl SitePauses {
    pub fn paused(&self, id: usize, site: &str, now: std::time::Instant) -> bool {
        self.tabs
            .get(&id)
            .is_some_and(|(host, until)| host == site && *until > now)
    }
    pub fn toggle(&mut self, id: usize, site: &str, now: std::time::Instant) -> bool {
        if site.is_empty() || self.paused(id, site, now) {
            self.close(id);
            return false;
        }
        self.tabs.insert(
            id,
            (site.to_owned(), now + std::time::Duration::from_secs(600)),
        );
        true
    }
    pub fn navigate(&mut self, id: usize, site: &str) {
        if self.tabs.get(&id).is_some_and(|(host, _)| host != site) {
            self.close(id);
        }
    }
    pub fn close(&mut self, id: usize) {
        self.tabs.remove(&id);
    }
    pub fn expire(&mut self, now: std::time::Instant) -> Vec<usize> {
        let mut expired = Vec::new();
        self.tabs.retain(|id, (_, until)| {
            if *until > now {
                true
            } else {
                expired.push(*id);
                false
            }
        });
        expired
    }
}

#[derive(Default)]
pub struct Rules {
    pub exceptions: BTreeSet<String>,
    pub blocked: BTreeSet<String>,
}
impl Rules {
    pub fn custom_blocked(&self, host: &str, origin: &str) -> bool {
        if self.exceptions.contains(origin) {
            return false;
        }
        let mut suffix = host;
        loop {
            if self.blocked.contains(suffix) {
                return !within(origin, suffix);
            }
            let Some((_, next)) = suffix.split_once('.') else {
                return false;
            };
            suffix = next;
        }
    }
    // 'origin' is the normalized top-level host. Keep third-party-only
    // matching even for custom hosts so navigating to a site remains possible.
    pub fn blocked_host(&self, url: &str, origin: &str) -> Option<String> {
        if self.exceptions.contains(origin) {
            return None;
        }
        let name = site(url)?;
        let mut suffix = name.as_str();
        loop {
            if self.blocked.contains(suffix) || domains().contains(suffix) {
                if !within(origin, suffix) {
                    return Some(name);
                }
                // Broader suffixes also contain this origin.
                return None;
            }
            let (_, next) = suffix.split_once('.')?;
            suffix = next;
        }
    }
}
#[cfg(test)]
pub fn block(url: &str, origin: &str) -> bool {
    Rules::default()
        .blocked_host(url, &site(origin).unwrap_or_default())
        .is_some()
}
#[cfg(test)]
pub fn filtered(url: &str, origin: &str, exceptions: &BTreeSet<String>) -> bool {
    Rules {
        exceptions: exceptions.clone(),
        ..Rules::default()
    }
    .blocked_host(url, &site(origin).unwrap_or_default())
    .is_some()
}

// Keep the report strictly per navigation, without paths, parameters or headers.
// Bound memory under repeated requests to unique generated host names.
const MAX_HOSTS: usize = 64;
const KINDS: [&str; 9] = [
    "Скрипты",
    "Запросы",
    "Изображения",
    "Медиа",
    "Стили",
    "Шрифты",
    "Маяки",
    "Прочее",
    "Всплывающие окна",
];
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockedHost {
    pub host: String,
    pub count: u64,
    pub kinds: Vec<(&'static str, u64)>,
}

#[derive(Default)]
struct Buckets([u64; KINDS.len()]);
impl Buckets {
    fn record(&mut self, context: i32) {
        // COREWEBVIEW2_WEB_RESOURCE_CONTEXT, WebView2 SDK.
        let index = match context {
            6 => 0,
            7 | 8 | 10 | 11 => 1,
            3 => 2,
            4 | 9 => 3,
            2 => 4,
            5 => 5,
            14 => 6,
            -1 => 8,
            _ => 7,
        };
        self.0[index] = self.0[index].saturating_add(1);
    }
    fn row(&self, host: String) -> BlockedHost {
        let mut kinds: Vec<_> = KINDS
            .into_iter()
            .zip(self.0)
            .filter(|(_, count)| *count > 0)
            .collect();
        kinds.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        BlockedHost {
            host,
            count: self.0.into_iter().fold(0, u64::saturating_add),
            kinds,
        }
    }
}

#[derive(Default)]
pub struct Counters {
    pub total: u64,
    hosts: HashMap<String, Buckets>,
    others: Buckets,
}
impl Counters {
    pub fn record(&mut self, host: String, context: i32) {
        self.total = self.total.saturating_add(1);
        if host.len() <= 253 && (self.hosts.len() < MAX_HOSTS || self.hosts.contains_key(&host)) {
            self.hosts.entry(host).or_default().record(context);
        } else {
            self.others.record(context);
        }
    }
    pub fn report(&self) -> Vec<BlockedHost> {
        let mut rows: Vec<_> = self
            .hosts
            .iter()
            .map(|(host, stats)| stats.row(host.clone()))
            .collect();
        rows.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.host.cmp(&b.host)));
        if self.others.0.iter().any(|n| *n > 0) {
            rows.push(self.others.row("Другие домены".into()))
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn temporary_pause_is_exact_local_reversible_and_expires() {
        use std::time::{Duration, Instant};
        let mut pauses = SitePauses::default();
        let now = Instant::now();
        assert!(pauses.toggle(5, "news.example", now));
        assert!(pauses.paused(5, "news.example", now));
        assert!(!pauses.paused(6, "news.example", now));
        assert!(!pauses.paused(5, "cdn.news.example", now));
        pauses.navigate(5, "news.example");
        assert!(pauses.paused(5, "news.example", now + Duration::from_secs(599)));
        let end = now + Duration::from_secs(600);
        assert!(!pauses.paused(5, "news.example", end)); // even before UI ticks
        assert_eq!(pauses.expire(end), [5]);
        assert!(pauses.toggle(5, "news.example", now));
        assert!(!pauses.toggle(5, "news.example", now));
        assert!(pauses.toggle(5, "news.example", now));
        pauses.navigate(5, "other.example");
        pauses.navigate(5, "news.example");
        assert!(!pauses.paused(5, "news.example", now));
        assert!(pauses.toggle(5, "news.example", now));
        pauses.close(5);
        assert!(!pauses.paused(5, "news.example", now));
        assert!(!pauses.toggle(5, "", now));
    }

    #[test]
    fn normalize_custom_domains() {
        for (input, want) in [
            ("  ADs.Example.Org. ", "ads.example.org"),
            (
                "https://CDN.Example.org.:8443/track.js?key=secret#token",
                "cdn.example.org",
            ),
            ("http://[0:0:0:0:0:0:0:1]:8000/", "[::1]"),
            ("127.0.0.1", "127.0.0.1"),
            ("LOCALHOST", "localhost"),
        ] {
            assert_eq!(domain_rule(input).as_deref(), Some(want))
        }
        for input in [
            "",
            "foo",
            "*.example.org",
            "//host.test",
            "ftp://host.test",
            "host.test/path",
            "host.test..",
            "-a.test",
            "a-.test",
            "a..b",
            "https://a@b.test/",
            "https://a.b:90909/",
            "example.org\tB",
            "127.0.0.999",
        ] {
            assert!(domain_rule(input).is_none(), "{input}")
        }
        assert!(domain_rule(&format!("{}.example.org", "a".repeat(64))).is_none())
    }
    #[test]
    fn scoped_third_party_rules() {
        let mut rules = Rules::default();
        rules.blocked.insert("metrics.example".into());
        let req = "https://cdn.Metrics.Example./script?secret=value";
        assert_eq!(
            rules.blocked_host(req, "app.example").as_deref(),
            Some("cdn.metrics.example")
        );
        assert!(rules
            .blocked_host("https://metrics.example", "app.example")
            .is_some());
        assert!(rules.blocked_host(req, "metrics.example").is_none());
        assert!(rules.blocked_host(req, "cdn.metrics.example").is_none());
        assert!(rules
            .blocked_host("https://notmetrics.example", "app.example")
            .is_none());
        rules.exceptions.insert("app.example".into());
        assert!(rules.blocked_host(req, "app.example").is_none());
        assert!(rules.blocked_host(req, "sub.app.example").is_some());
    }
    #[test]
    fn report_is_bounded_sorted_and_counts_by_type() {
        let mut stats = Counters::default();
        for n in 0..MAX_HOSTS + 7 {
            stats.record(format!("a{n}.example.org"), 6)
        }
        stats.record("a2.example.org".into(), 3);
        stats.record("a2.example.org".into(), 6);
        let report = stats.report();
        assert_eq!(report.len(), MAX_HOSTS + 1);
        assert_eq!(report[0].host, "a2.example.org");
        assert_eq!(report[0].kinds, [("Скрипты", 2), ("Изображения", 1)]);
        assert_eq!(report.last().unwrap().count, 7);
        assert_eq!(stats.total, (MAX_HOSTS + 9) as u64);
        assert_eq!(report.iter().map(|r| r.count).sum::<u64>(), stats.total);
    }
}
