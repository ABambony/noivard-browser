use super::*;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Field {
    #[default]
    Address,
    Start,
}
impl Field {
    pub fn available(self, a: &App) -> bool {
        !a.full
            && match self {
                Self::Address => a.page.is_none() || service_page(&a.tab().link.url).is_some(),
                Self::Start => a.home() && !a.customize && !a.tab().crashed,
            }
    }
}

// Prefer a full list below the field; otherwise use the side that fits more
// complete rows. Keep the edit itself outside the suggestion popup.
pub fn fit_rows(below: i32, above: i32, count: usize, chrome: i32, row: i32) -> (usize, bool) {
    let fit = |space: i32| (((space - chrome).max(0) / row) as usize).min(count);
    let (down, up) = (fit(below), fit(above));
    if up > down {
        (up, true)
    } else {
        (down, false)
    }
}
const MAX_ROWS: usize = 7;
const MAX_SHORTCUTS: usize = 6;
const MAX_QUERY: usize = 512;
const MAX_TERMS: usize = 24;
const MAX_BOOKMARK_PROBES: usize = 10_000;
const MAX_TAB_PROBES: usize = 1024;
const MATCH_URL_BYTES: usize = 768;
const MATCH_TITLE_BYTES: usize = 480;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Navigate,
    Shortcut,
    Tab(usize),
    Reading(u64),
    Set(u64),
    Search,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub link: Link,
    // Kept as a cheap compatibility hint for the headless renderer.
    pub tab: Option<usize>,
    pub source: &'static str,
    pub detail: String,
    pub target: Target,
}
impl Suggestion {
    fn new(target: Target, link: Link, source: &'static str, detail: String) -> Self {
        Self {
            tab: match target {
                Target::Tab(id) => Some(id),
                _ => None,
            },
            target,
            link,
            source,
            detail,
        }
    }
}
#[derive(Default)]
pub struct Suggestions {
    pub field: Field,
    pub input: String,
    pub list: Vec<Suggestion>,
    pub selected: Option<usize>,
}
impl Suggestions {
    pub fn height(&self) -> i32 {
        if cfg!(windows) || self.list.is_empty() {
            0
        } else {
            8 + self.list.len() as i32 * 48
        }
    }
    pub fn from(&self, field: Field) -> bool {
        !self.list.is_empty() && self.field == field
    }
    pub fn step(&mut self, dir: i32) {
        // Include the unmodified address in the keyboard cycle. In a
        // scrollable popup pass all selectable rows, including offscreen ones.
        let n = self.list.len() as i64;
        let prev = self
            .selected
            .filter(|&i| (i as i64) < n)
            .map_or(n, |i| i as i64);
        let next = (prev + i64::from(dir)).rem_euclid(n + 1);
        self.selected = (next < n).then_some(next as usize);
    }
}

fn prefix(s: &str, max: usize) -> &str {
    let mut end = s.len().min(max);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}
struct Work(usize);
impl Work {
    fn charge(&mut self, cost: usize) -> bool {
        if let Some(left) = self.0.checked_sub(cost) {
            self.0 = left;
            true
        } else {
            false
        }
    }
}
fn bounded_host(url: &str) -> Option<&str> {
    let (scheme, tail) = url.split_once("://")?;
    let end = tail.find(['/', '?', '#']).unwrap_or(tail.len());
    host(&url[..scheme.len() + 3 + end])
}
fn fold(input: &str) -> String {
    if input.is_ascii() {
        return input.to_ascii_lowercase();
    }
    input
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| if c == 'ё' { 'е' } else { c })
        .collect()
}
fn word_cost(s: &str, term: &str) -> u8 {
    // Every term must match, but order and field need not be the same.
    if s == term {
        return 0;
    }
    if s.starts_with(term) {
        return 1;
    }
    if !s.contains(term) {
        return u8::MAX;
    }
    let mut prefix = false;
    for word in s.split(|c: char| !c.is_alphanumeric() && c != '_') {
        if word == term {
            return 2;
        }
        prefix |= word.starts_with(term);
    }
    if prefix {
        3
    } else {
        4
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Match {
    phrase: u8,
    worst: u8,
    total: u16,
}
struct Query<'a> {
    phrase: &'a str,
    terms: Vec<&'a str>,
}
impl Query<'_> {
    fn score(&self, label: &str, address: Option<&str>, work: &mut Work) -> Option<Match> {
        let shown_title = prefix(label, MATCH_TITLE_BYTES);
        let exact_title = shown_title.len() == label.len();
        let label = fold(shown_title);
        let url = prefix(address.unwrap_or(""), MATCH_URL_BYTES);
        // Charge before touching the contents of a long address. Both source
        // and text caps make work independent of the original URL length.
        if !work.charge((1 + label.len() + 2 * url.len()) * self.terms.len()) {
            return (exact_title && label == self.phrase).then_some(Match {
                phrase: 1,
                worst: 0,
                total: 0,
            });
        }
        let domain = if address.is_some() {
            fold(bounded_host(url)?)
        } else {
            String::new()
        };
        let url = fold(url);
        let domain = domain.trim_start_matches("www.");
        let q = self.phrase;
        let mut score = Match {
            phrase: if domain == q || url == q {
                0
            } else if label == q {
                1
            } else if domain.starts_with(q) {
                2
            } else if label.starts_with(q) {
                3
            } else if url.starts_with(q) {
                4
            } else if label.contains(q) {
                5
            } else if url.contains(q) {
                6
            } else {
                7
            },
            worst: 0,
            total: 0,
        };
        if score.phrase <= 1 {
            return Some(score);
        }
        for term in &self.terms {
            let rank = word_cost(&label, term)
                .min(word_cost(domain, term))
                .min(word_cost(&url, term));
            if rank == u8::MAX {
                return None;
            }
            score.worst = score.worst.max(rank);
            score.total += u16::from(rank);
        }
        Some(score)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Rank {
    matched: Match,
    source: u8,
    order: usize,
}
enum MatchItem<'a> {
    Link(&'a Link, Target, &'static str),
    Set(&'a library::TabSet),
}
struct Hit<'a> {
    key: Identity,
    rank: Rank,
    item: MatchItem<'a>,
}
#[derive(PartialEq, Eq)]
enum Identity {
    Url(String),
    Set(u64),
}
fn keep<'a>(out: &mut Vec<Hit<'a>>, hit: Hit<'a>, cap: usize) {
    // Keep the global best distinct candidates, not a capped bucket per
    // source. A higher-ranking alias can replace an earlier canonical URL.
    if let Some(i) = out.iter().position(|o| o.key == hit.key) {
        if hit.rank < out[i].rank {
            out[i] = hit;
        }
        return;
    }
    if out.len() < cap {
        out.push(hit);
        return;
    }
    let Some((idx, low)) = out.iter().enumerate().max_by_key(|(_, h)| h.rank) else {
        return;
    };
    if hit.rank < low.rank {
        out[idx] = hit;
    }
}
fn add_link<'a>(
    out: &mut Vec<Hit<'a>>,
    q: &Query<'_>,
    cap: usize,
    link: &'a Link,
    target: Target,
    source: &'static str,
    source_rank: u8,
    order: usize,
    work: &mut Work,
) {
    if link.url.len() > 8192 {
        return;
    }
    let Some(matched) = q.score(&link.label, Some(&link.url), work) else {
        return;
    };
    let rank = Rank {
        matched,
        source: source_rank,
        order,
    };
    if out.len() == cap && out.iter().all(|h| h.rank <= rank) {
        return;
    }
    // Do not echo tokenized login/authorization locations when a local
    // source happens to contain them. Typed navigation is not changed.
    let Some(canonical) = tab_migration::checked_url(&link.url) else {
        return;
    };
    keep(
        out,
        Hit {
            key: Identity::Url(canonical),
            rank,
            item: MatchItem::Link(link, target, source),
        },
        cap,
    );
}
fn search_row(raw: &str, engine: usize) -> Option<Suggestion> {
    if address(raw).is_some()
        || raw.contains("://")
        || (!raw.chars().any(char::is_whitespace) && raw.contains(['/', '\\']))
    {
        return None;
    }
    let url = dest(raw, engine)?;
    let mut chars = raw.chars();
    let mut caption: String = chars.by_ref().take(100).collect();
    if chars.next().is_some() {
        caption.push('…');
    }
    let link = Link::new(&format!("Искать «{caption}»"), &url);
    Some(Suggestion::new(
        Target::Search,
        link,
        "Поиск",
        ENGINES[engine].into(),
    ))
}

impl App {
    /// Open only a deliberately requested, idle address field. A typed draft
    /// remains a draft, and a private window never reads ordinary profile pins.
    pub fn address_shortcuts(&mut self, input: &str) {
        self.suggestions = Suggestions::default();
        if self.private
            || self.prefs.v[ADDRESS_SHORTCUTS] == 0
            || !Field::Address.available(self)
            || input.len() > MAX_QUERY
            || (!input.is_empty() && input != self.tab().link.url)
        {
            return;
        }
        let mut keys = std::collections::HashSet::new();
        let list = self
            .prefs
            .pins
            .iter()
            .take(MAX_PINS)
            .filter_map(|link| {
                let key = tab_migration::checked_url(&link.url)?;
                if !keys.insert(key) {
                    return None;
                }
                let domain = bounded_host(&link.url)?;
                Some(Suggestion::new(
                    Target::Shortcut,
                    link.clone(),
                    "Быстрый доступ",
                    domain.into(),
                ))
            })
            .take(MAX_SHORTCUTS)
            .collect();
        self.suggestions = Suggestions {
            input: input.into(),
            list,
            ..Default::default()
        };
    }

    pub fn suggest(&mut self, field: Field, input: &str) {
        if field == Field::Address && input.is_empty() {
            self.address_shortcuts(input);
            return;
        }
        self.suggestions = Suggestions {
            field,
            ..Default::default()
        };
        if !field.available(self) {
            return;
        }
        let raw = input.trim();
        if input.len() <= MAX_QUERY {
            self.suggestions.input = input.into();
        }
        if raw.is_empty() || input.len() > MAX_QUERY || raw.chars().any(char::is_control) {
            return;
        }
        let search = search_row(raw, self.prefs.v[0]);
        let cap = MAX_ROWS - usize::from(search.is_some());
        let phrase = fold(&raw.split_whitespace().collect::<Vec<_>>().join(" "));
        let terms = phrase
            .split_whitespace()
            .take(MAX_TERMS + 1)
            .collect::<Vec<_>>();
        if terms.len() > MAX_TERMS {
            self.suggestions.list.extend(search);
            return;
        }
        let q = Query {
            phrase: &phrase,
            terms,
        };
        let tabs = self
            .tabs
            .iter()
            .filter(|t| t.id != self.tab().id)
            .take(MAX_TAB_PROBES);
        let mut best = Vec::with_capacity(cap);
        let mut live_budget = Work(1_600_000);
        for (i, t) in tabs.clone().enumerate() {
            add_link(
                &mut best,
                &q,
                cap,
                &t.link,
                Target::Tab(t.id),
                "Вкладка",
                0,
                i,
                &mut live_budget,
            );
        }
        // Private windows may contain stale in-memory Prefs. None of those
        // ordinary profile sources may be read through this surface.
        if !self.private {
            let stars = self.prefs.stars.iter().take(MAX_BOOKMARK_PROBES);
            let nested = bookmark_tree::links(&self.prefs.bookmark_tree).take(MAX_BOOKMARK_PROBES);
            for (part, bookmarks) in [
                (0, Box::new(stars) as Box<dyn Iterator<Item = &Link>>),
                (1, Box::new(nested)),
            ] {
                let mut budget = Work(4_000_000);
                for (i, l) in bookmarks.enumerate() {
                    add_link(
                        &mut best,
                        &q,
                        cap,
                        l,
                        Target::Navigate,
                        "Закладка",
                        1,
                        part * MAX_BOOKMARK_PROBES + i,
                        &mut budget,
                    );
                }
            }
            let mut pins_budget = Work(128_000);
            for (i, l) in self.prefs.pins.iter().take(MAX_PINS).enumerate() {
                add_link(
                    &mut best,
                    &q,
                    cap,
                    l,
                    Target::Navigate,
                    "Ярлык",
                    2,
                    i,
                    &mut pins_budget,
                );
            }
            let mut reading_budget = Work(900_000);
            for (i, a) in self.library.reading.iter().take(2048).enumerate() {
                add_link(
                    &mut best,
                    &q,
                    cap,
                    &a.link,
                    Target::Reading(a.id),
                    "Список чтения",
                    3,
                    i,
                    &mut reading_budget,
                );
            }
            let mut set_budget = Work(450_000);
            for (i, set) in self
                .library
                .sets
                .iter()
                .take(1024)
                .enumerate()
                .filter(|(_, s)| !s.tabs.is_empty())
            {
                if let Some(matched) = q.score(&set.name, None, &mut set_budget) {
                    keep(
                        &mut best,
                        Hit {
                            key: Identity::Set(set.id),
                            rank: Rank {
                                matched,
                                source: 4,
                                order: i,
                            },
                            item: MatchItem::Set(set),
                        },
                        cap,
                    );
                }
            }
            if self.prefs.v[14] != 0 {
                let mut budget = Work(1_000_000);
                for (i, l) in self.prefs.history.iter().take(500).enumerate() {
                    add_link(
                        &mut best,
                        &q,
                        cap,
                        l,
                        Target::Navigate,
                        "История",
                        5,
                        i,
                        &mut budget,
                    );
                }
            }
        }
        // Only resolve aliases for URLs that actually made the list, without
        // scanning full paths (or parsing auth query strings) on unrelated tabs.
        let domains = best
            .iter()
            .filter_map(|hit| match &hit.item {
                MatchItem::Link(l, ..) => bounded_host(prefix(&l.url, MATCH_URL_BYTES)).map(fold),
                _ => None,
            })
            .collect::<Vec<_>>();
        let mut open = std::collections::HashMap::<String, &Tab>::new();
        if !domains.is_empty() {
            for t in tabs {
                if !bounded_host(prefix(&t.link.url, MATCH_URL_BYTES))
                    .is_some_and(|d| domains.contains(&fold(d)))
                {
                    continue;
                }
                if let Some(key) = tab_migration::checked_url(&t.link.url) {
                    if !best
                        .iter()
                        .any(|hit| matches!(&hit.key, Identity::Url(v) if v==&key))
                    {
                        continue;
                    }
                    open.entry(key)
                        .and_modify(|old| {
                            if t.last > old.last {
                                *old = t;
                            }
                        })
                        .or_insert(t);
                }
            }
        }
        best.sort_unstable_by_key(|h| h.rank);
        let mut list = best
            .into_iter()
            .map(|hit| match hit.item {
                MatchItem::Link(l, target, source) => {
                    let current = match &hit.key {
                        Identity::Url(key) => open.get(key),
                        _ => None,
                    };
                    if let Some(t) = current {
                        Suggestion::new(
                            Target::Tab(t.id),
                            Link::new(&l.label, &t.link.url),
                            "Вкладка",
                            t.link.url.clone(),
                        )
                    } else {
                        Suggestion::new(target, l.clone(), source, l.url.clone())
                    }
                }
                MatchItem::Set(set) => Suggestion::new(
                    Target::Set(set.id),
                    Link::new(&set.name, ""),
                    "Набор вкладок",
                    format!("Вкладок: {}", set.tabs.len()),
                ),
            })
            .collect::<Vec<_>>();
        // Explicit search is a fallback, not an implicit selection that
        // steals Enter from what the user typed.
        list.extend(search);
        self.suggestions.list = list;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app() -> App {
        App::new(Prefs::default(), false, PathBuf::new())
    }
    fn l(title: &str, url: &str) -> Link {
        Link::new(title, url)
    }
    fn local(a: &App) -> &[Suggestion] {
        let rows = &a.suggestions.list;
        if rows.last().is_some_and(|r| r.target == Target::Search) {
            &rows[..rows.len() - 1]
        } else {
            rows
        }
    }
    #[test]
    fn address_shortcuts_only_use_pins_and_preserve_explicit_selection() {
        let mut a = app();
        let current = "https://work.example/current";
        a.tabs[0].link = l("Текущая страница", current);
        a.prefs.pins = vec![
            l("Опасная запись", "https://example.test/?access_token=private"),
            l("Первый", "https://docs.example:443/path#section"),
            l("Дубликат", "https://docs.example/path#section"),
            l("Второй", "https://board.example/board?view=full"),
        ];
        for i in 0..9 {
            a.prefs.pins.push(l("Следующий", &format!("https://example.test/{i}")));
        }
        a.prefs.history = vec![l("История не входит", "https://history.example/")];
        a.address_shortcuts(current);
        let rows = &a.suggestions.list;
        assert_eq!(rows.len(), MAX_SHORTCUTS);
        assert!(rows.iter().all(|row| row.target == Target::Shortcut));
        assert!(rows.iter().all(|row| !row.detail.contains('/') && !row.detail.contains('?')));
        assert_eq!(rows[0].link.label, "Первый");
        assert_eq!(rows[1].link.url, "https://board.example/board?view=full");
        assert_eq!(a.suggestions.input, current);
        assert_eq!(a.suggestions.selected, None);
        assert!(!a.tab().live);
        a.suggestions.step(1);
        assert_eq!(a.suggestions.selected, Some(0));
        a.suggestions.step(-1);
        assert_eq!(a.suggestions.selected, None);

        a.address_shortcuts("черновик");
        assert!(a.suggestions.list.is_empty());
        a.suggest(Field::Address, "первый");
        assert!(a.suggestions.list.iter().any(|r| r.target == Target::Navigate));
        assert!(!a.suggestions.list.iter().any(|r| r.target == Target::Shortcut));
        a.suggest(Field::Address, "");
        assert_eq!(a.suggestions.list.len(), MAX_SHORTCUTS);
    }

    #[test]
    fn address_shortcuts_are_absent_in_private_fullscreen_and_when_disabled() {
        let mut a = app();
        a.prefs.pins = vec![l("Личный ярлык", "https://private.example/")];
        a.private = true;
        a.suggest(Field::Address, "");
        assert!(a.suggestions.list.is_empty());
        a.private = false;
        a.full = true;
        a.address_shortcuts("");
        assert!(a.suggestions.list.is_empty());
        a.full = false;
        a.prefs.v[ADDRESS_SHORTCUTS] = 0;
        a.address_shortcuts("");
        assert!(a.suggestions.list.is_empty());
        a.prefs.v[ADDRESS_SHORTCUTS] = 1;
        a.suggest(Field::Start, "");
        assert!(a.suggestions.list.is_empty(), "Start already renders these pins");
        a.address_shortcuts("");
        assert_eq!(a.suggestions.list.len(), 1);
    }

    #[test]
    fn omnibox_multiword_prefix_matches_in_any_order_and_requires_all_terms() {
        let mut a = app();
        a.prefs
            .visit(l("Вёрстка CSS: справочник", "https://docs.example/guide"));
        a.prefs.visit(l("Вёрстка: идеи", "https://fonts.example/"));
        a.prefs
            .visit(l("Автоматизация", "https://css.example/docs-layout"));
        a.prefs.visit(l(
            "Как CSS помогает с вёрсткой",
            "https://design.example/notes",
        ));
        a.suggest(Field::Address, "  сПР   веР  css  ");
        assert_eq!(a.suggestions.input, "  сПР   веР  css  ");
        assert_eq!(
            local(&a)
                .iter()
                .map(|r| r.link.url.as_str())
                .collect::<Vec<_>>(),
            ["https://docs.example/guide"]
        );
        a.suggest(Field::Start, "css вер");
        assert_eq!(local(&a).len(), 2);
        a.suggest(Field::Address, "doc css");
        assert_eq!(
            local(&a)
                .iter()
                .map(|r| r.link.url.as_str())
                .collect::<Vec<_>>(),
            [
                "https://docs.example/guide",
                "https://css.example/docs-layout"
            ]
        );
    }
    #[test]
    fn omnibox_keeps_best_global_unique_candidates_before_reserving_fallback() {
        let mut a = app();
        for i in 0..30 {
            // Alternate canonical equivalents after unrelated weaker rows.
            let url = if i % 2 == 0 {
                "HTTPS://rust.example:443"
            } else {
                "https://rust.example/"
            };
            a.prefs.stars.push(l("Rust language", url));
        }
        for i in 0..10 {
            a.prefs.stars.push(l(
                &format!("Less useful Rust {i}"),
                &format!("https://uniques.example/{i}"),
            ));
        }
        a.prefs.visit(l("Rust", "https://specific.example/"));
        a.suggest(Field::Address, "rust");
        assert_eq!(a.suggestions.list.len(), MAX_ROWS);
        assert_eq!(local(&a)[0].link.url, "https://specific.example/");
        assert_eq!(local(&a)[1].link.url, "HTTPS://rust.example:443");
        assert_eq!(
            local(&a)
                .iter()
                .filter(|r| bookmark_import::key(&r.link.url).as_deref()
                    == Some("https://rust.example/"))
                .count(),
            1
        );
        assert_eq!(a.suggestions.list.last().unwrap().target, Target::Search);
    }
    #[test]
    fn omnibox_uses_existing_tab_id_when_only_bookmark_alias_matches_and_reordering_changes_indices(
    ) {
        let mut a = app();
        a.add(l("Document without alias", "https://docs.example"), false);
        let id = a.tabs[1].id;
        a.add(l("Unrelated", "https://elsewhere.example/"), false);
        a.prefs
            .stars
            .push(l("Memo under unique title", "https://DOCS.Example:443/"));
        a.prefs
            .visit(l("Memo under unique title", "https://docs.example/"));
        a.suggest(Field::Address, "unique memo");
        let r = local(&a).first().unwrap().clone();
        assert_eq!(r.target, Target::Tab(id));
        assert_eq!(r.link.url, "https://docs.example");
        assert_eq!(r.source, "Вкладка");
        a.move_tab(1, 2);
        assert_eq!(a.tabs[2].id, id);
        a.suggest(Field::Address, "unique memo");
        assert_eq!(local(&a)[0].target, Target::Tab(id));
    }
    #[test]
    fn omnibox_library_results_are_actionable_but_excluded_from_private_even_if_stale() {
        let mut a = app();
        a.library
            .add(l("Книга Наброски", "https://reading.example/book"))
            .unwrap();
        a.add(l("Independent site", "https://sets.example/"), false);
        a.library
            .save_set("Наброски проекта", &a.tabs, 0, None)
            .unwrap();
        a.prefs
            .visit(l("Наброски из истории", "https://history.example/"));
        a.prefs.v[14] = 0;
        for f in [Field::Address, Field::Start] {
            a.suggest(f, "наброски");
            assert!(local(&a)
                .iter()
                .any(|r| r.target == Target::Reading(a.library.reading[0].id)
                    && r.link.url == "https://reading.example/book"));
            assert!(local(&a)
                .iter()
                .any(|r| r.target == Target::Set(a.library.sets[0].id)
                    && r.link.url.is_empty()
                    && r.detail == "Вкладок: 1"));
            assert!(!local(&a).iter().any(|r| r.source == "История"));
        }
        a.prefs
            .stars
            .push(l("Наброски закладки", "https://stars.example/"));
        a.prefs
            .pins
            .push(l("Наброски ярлыка", "https://pins.example/"));
        a.prefs.bookmark_tree.push(bookmark_tree::Entry::Folder {
            name: "Папка".into(),
            children: vec![bookmark_tree::Entry::Bookmark(l(
                "Наброски папки",
                "https://folder.example/",
            ))],
        });
        a.private = true;
        a.prefs.v[14] = 1; // Even stale regular state must not be consulted.
        a.add(
            l("Наброски приватной вкладки", "https://private.example/"),
            false,
        );
        let private_tab = a.tabs.last().unwrap().id;
        for f in [Field::Address, Field::Start] {
            a.suggest(f, "наброски");
            assert_eq!(
                local(&a).iter().map(|r| r.target).collect::<Vec<_>>(),
                [Target::Tab(private_tab)]
            );
        }
        a.private = false;
        a.suggest(Field::Address, "sets.example/");
        assert!(local(&a)
            .iter()
            .all(|r| !matches!(r.target, Target::Set(_))));
    }
    #[test]
    fn omnibox_expensive_source_keeps_late_exact_and_leaves_room_for_other_sources() {
        let mut a = app();
        let q = "one two three four five six seven eight nine ten eleven twelve";
        let many = (0..MAX_BOOKMARK_PROBES - 1).map(|i| {
            bookmark_tree::Entry::Bookmark(l(
                "Uninformative",
                &format!("https://huge.example/{i}/{}", "p".repeat(7900)),
            ))
        });
        a.prefs.bookmark_tree = vec![bookmark_tree::Entry::Folder {
            name: "Synthetic large folder".into(),
            children: many
                .chain([bookmark_tree::Entry::Bookmark(l(
                    q,
                    "https://exact.example/",
                ))])
                .collect(),
        }];
        a.prefs
            .pins
            .push(l(&format!("{q} companion"), "https://shortcut.example/"));
        let t = Instant::now();
        a.suggest(Field::Address, q);
        eprintln!("10,000 long-link synthetic profile: {:?}", t.elapsed());
        assert_eq!(
            local(&a)
                .iter()
                .map(|r| r.link.url.as_str())
                .collect::<Vec<_>>(),
            ["https://exact.example/", "https://shortcut.example/"]
        );
        let phrase = fold(q);
        let q = Query {
            phrase: &phrase,
            terms: phrase.split_whitespace().collect(),
        };
        let mut depleted = Work(0);
        assert!(q
            .score(
                "Not the exact title",
                Some("https://other.example/"),
                &mut depleted
            )
            .is_none());
        assert!(q
            .score(&phrase, Some("https://other.example/"), &mut depleted)
            .is_some());
    }
    #[test]
    fn omnibox_search_option_is_literal_explicit_and_never_used_for_supported_urls() {
        let mut a = app();
        a.prefs.v[0] = 3;
        a.suggest(Field::Address, "  поиск & Яндекс  ");
        assert_eq!(a.suggestions.selected, None);
        let row = a.suggestions.list.last().unwrap();
        assert_eq!(row.target, Target::Search);
        assert_eq!(row.detail, ENGINES[3]);
        assert_eq!(row.link.label, "Искать «поиск & Яндекс»");
        assert_eq!(row.link.url, dest("поиск & Яндекс", 3).unwrap());
        for raw in [
            "example.test/a",
            "http://localhost:8010",
            "noivard://bookmarks",
            "https://user:secret@example.test/",
            "C:\\users\\fixture",
            "person@example.test",
        ] {
            a.suggest(Field::Address, raw);
            assert!(
                a.suggestions
                    .list
                    .iter()
                    .all(|r| r.target != Target::Search),
                "{raw}"
            );
        }
        a.prefs.visit(l(
            "Plain label",
            "https://app.test/callback?access_token=fixture",
        ));
        a.suggest(Field::Address, "plain label");
        assert!(local(&a).is_empty());
        a.suggest(Field::Address, "site:example.test query");
        assert_eq!(a.suggestions.list.last().unwrap().target, Target::Search);
    }
}
