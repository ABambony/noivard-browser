// Online and cached updates enter only as bounded UTF-8 source text. Do not
// deserialize remote buffers. Each immutable revision contains *all* tables.
#[path = "filter_rules.rs"]
mod filter_rules;

use crate::cosmetic_filter::{compile_bounded, Filters};
use adblock::{
    lists::{parse_filter, ParsedLine},
    Engine,
};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, RwLock,
};

pub(crate) struct Prepared {
    pub(super) network: Engine,
    pub(super) popups: Engine,
    pub(super) no_cosmetic: Engine,
    pub(super) selectors: Filters,
}

pub(crate) fn prepare(easylist: &str, easyprivacy: &str) -> Result<Prepared, &'static str> {
    let mut network = String::new();
    let mut popups = String::new();
    let mut except = String::new();

    // The installer also authenticates the source address, checks list identity,
    // version, and download completeness. Bound the compiler even for cached text.
    for source in [easylist, easyprivacy] {
        if source.len() > 16 * 1024 * 1024
            || !source.starts_with("[Adblock")
            || !source
                .lines()
                .enumerate()
                .all(|(i, l)| i < 250_000 && l.len() <= 32_768)
            || source
                .bytes()
                .any(|b| (b < 32 && !matches!(b, b'\t' | b'\r' | b'\n')) || b == 127)
        {
            return Err("Неверный формат или размер списка");
        }
        let start = network.len();
        filter_rules::collect(source, &mut network, &mut popups);
        // A header, comments, exceptions or ignored directives alone do not
        // form usable protection. Require an actual parseable positive rule
        // in *each* source before replacing the currently working pair.
        if !network[start..].lines().any(|r| {
            !r.starts_with("@@")
                && !r.contains("$badfilter")
                && matches!(
                    parse_filter(r, false, filter_rules::options()),
                    Ok(ParsedLine::Network(_))
                )
        }) {
            return Err("Не найдены рабочие сетевые правила");
        }
        filter_rules::cosmetic_site_exceptions(source, &mut except);
    }
    let selectors = compile_bounded(easylist, 120_000).ok_or("Слишком много правил оформления")?;
    if selectors.is_empty() || popups.is_empty() {
        return Err("Отсутствуют правила для элементов страницы или всплывающих окон");
    }
    Ok(Prepared {
        network: filter_rules::engine(network),
        popups: filter_rules::engine(popups),
        no_cosmetic: filter_rules::engine(except),
        selectors: Filters::load(&selectors),
    })
}

// Compile/verify off-thread. Only a pointer replacement is done under the lock;
// in-flight readers finish using their own Arc, never a mix of two revisions.
#[derive(Default)]
struct Store {
    active: RwLock<Option<Arc<Prepared>>>,
    generation: AtomicU64,
}

impl Store {
    fn install(&self, prepared: Prepared) {
        let new = Arc::new(prepared);
        let previous = {
            let mut slot = self.active.write().unwrap_or_else(|e| e.into_inner());
            let old = slot.replace(new);
            self.generation.fetch_add(1, Ordering::Release);
            old
        };
        drop(previous);
    }
    fn active(&self) -> Option<Arc<Prepared>> {
        self.active
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

static ACTIVE: Store = Store {
    active: RwLock::new(None),
    generation: AtomicU64::new(0),
};

pub(crate) fn install(prepared: Prepared) {
    ACTIVE.install(prepared);
}
pub(crate) fn active() -> Option<Arc<Prepared>> {
    ACTIVE.active()
}
pub(crate) fn generation() -> u64 {
    ACTIVE.generation.load(Ordering::Acquire)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cosmetic, network_shield, privacy::Rules};
    const ADS: &str = "[Adblock Plus 2.0]\n! Title: EasyList\n||img.fixture.invalid^$image,domain=news.fixture.invalid\n||promo.fixture.invalid^$popup\nnews.fixture.invalid##.ad-banner\nnews.fixture.invalid##+js(ignored)\nnews.fixture.invalid##.ad-slot{color:red}\n@@||news.fixture.invalid/clean^$elemhide\n||replacement.fixture.invalid^$redirect-rule=ignored\n";
    const TRACK: &str =
        "[Adblock Plus 1.1]\n! Title: EasyPrivacy\n||track.fixture.invalid^$script\n";
    fn request(data: &Prepared, ty: &str, url: &str, host: &str) -> bool {
        network_shield::blocked_with(&Rules::default(), url, host, ty, "GET", Some(data)).is_some()
    }
    #[test]
    fn live_pair_routes_scoped_requests_popups_and_guarded_cosmetics() {
        let data = prepare(ADS, TRACK).unwrap();
        let host = "news.fixture.invalid";
        assert!(request(
            &data,
            "image",
            "https://img.fixture.invalid/x",
            host
        ));
        assert!(!request(
            &data,
            "image",
            "https://img.fixture.invalid/x",
            "unrelated.invalid"
        ));
        assert!(request(
            &data,
            "script",
            "https://track.fixture.invalid/tracker",
            host
        ));
        assert!(request(
            &data,
            "popup",
            "https://promo.fixture.invalid/offer",
            host
        ));
        assert!(!request(
            &data,
            "script",
            "https://promo.fixture.invalid/offer",
            host
        ));
        assert!(!request(
            &data,
            "script",
            "https://replacement.fixture.invalid/y",
            host
        ));
        let css =
            cosmetic::sheet_with(host, "https://news.fixture.invalid/home", Some(&data)).unwrap();
        assert!(
            css.contains(".ad-banner")
                && css.contains("display:none!important")
                && !css.contains("ignored")
                && !css.contains("color:red")
        );
        assert!(
            cosmetic::sheet_with(host, "https://news.fixture.invalid/clean", Some(&data)).is_none()
        );
    }
    #[test]
    fn official_packaged_text_follows_offline_update_path_without_live_network() {
        let data = prepare(
            include_str!("../assets/filters/easylist.txt"),
            include_str!("../assets/filters/easyprivacy.txt"),
        )
        .unwrap();
        assert!(request(
            &data,
            "script",
            "https://b-cdn.net/fixture.js",
            "bunkr.cr"
        ));
        assert!(!request(
            &data,
            "script",
            "https://b-cdn.net/fixture.js",
            "unrelated.example"
        ));
        assert!(request(
            &data,
            "popup",
            "https://ads-unit.example/earn.php?z=42",
            "opener.example"
        ));
        assert!(
            cosmetic::sheet_with("news.example", "https://news.example/", Some(&data))
                .unwrap()
                .contains("ins.adsbygoogle")
        );
        assert!(cosmetic::sheet_with("jetzt.de", "https://jetzt.de", Some(&data)).is_none());
    }

    #[test]
    fn failed_pair_cannot_mutate_live_readers_and_swap_retires_all_tables() {
        let store = Store::default();
        store.install(prepare(ADS, TRACK).unwrap());
        let old = store.active().unwrap();
        for bad in [
            "<html>temporarily unavailable",
            "[Adblock Plus 1.1]\n! No rules",
            "[Adblock Plus 1.1]\n||x.invalid^\0",
        ] {
            assert!(prepare(ADS, bad).is_err());
            assert!(Arc::ptr_eq(&old, &store.active().unwrap()));
        }
        let revised = prepare(
            &ADS.replace("img.fixture.invalid", "new.fixture.invalid")
                .replace(".ad-banner", ".ad-unit"),
            &TRACK.replace("track.fixture.invalid", "newtrack.fixture.invalid"),
        )
        .unwrap();
        store.install(revised);
        let new = store.active().unwrap();
        assert_eq!(store.generation.load(Ordering::Acquire), 2);
        assert!(request(
            &old,
            "image",
            "https://img.fixture.invalid/x",
            "news.fixture.invalid"
        ));
        assert!(!request(
            &new,
            "image",
            "https://img.fixture.invalid/x",
            "news.fixture.invalid"
        ));
        assert!(request(
            &new,
            "script",
            "https://newtrack.fixture.invalid/x",
            "news.fixture.invalid"
        ));
        assert_eq!(
            new.selectors.matching("news.fixture.invalid"),
            vec![".ad-unit"]
        );
        assert!(compile_bounded(ADS, 0).is_none());
    }
}
