//! On-demand, per-controller Chromium history. Never saved in profile/session.
use super::*;
use std::collections::BTreeSet;

pub const MAX_REPLY: usize = 512 * 1024;
const MAX_ENTRIES: usize = 512;
const MENU_LIMIT: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction { Back, Forward }
impl Direction {
    pub fn act(self) -> ui::Act { match self { Self::Back => ui::Act::Back, Self::Forward => ui::Act::Forward } }
    pub fn available(self, tab: &Tab) -> bool {
        match self { Self::Back => tab.can_back, Self::Forward => tab.can_forward }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target { pub tab: usize, pub source: String, pub direction: Direction }
impl Target {
    pub fn current(a: &App, direction: Direction) -> Option<Self> {
        let t = a.tab();
        (a.page.is_none() && t.live && !t.busy && !t.crashed && web(&t.link.url)
            && direction.available(t)).then(|| Self { tab: t.id, source: t.link.url.clone(), direction })
    }
    pub fn valid(&self, a: &App) -> bool {
        let t = a.tab();
        a.page.is_none() && t.id == self.tab && t.link.url == self.source
            && t.live && !t.crashed && !t.busy && self.direction.available(t)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry { id: i32, title: String, source: String, authority: String }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot { current: i32, entries: Vec<Entry> }

impl Snapshot {
    pub fn parse(raw: &str, target: &Target) -> Option<Self> {
        if raw.len() > MAX_REPLY { return None; }
        let wire: serde_json::Value = serde_json::from_str(raw).ok()?;
        let entries = wire.get("entries")?.as_array()?;
        let current_index = usize::try_from(wire.get("currentIndex")?.as_u64()?).ok()?;
        if entries.len() > MAX_ENTRIES { return None; }
        let mut unique = BTreeSet::new();
        let mut parsed = Vec::with_capacity(entries.len());
        for e in entries {
            let id = i32::try_from(e.get("id")?.as_i64()?).ok()?;
            if id <= 0 || !unique.insert(id) { return None; }
            parsed.push((id, e.get("url")?.as_str()?, e.get("title")?.as_str()?));
        }
        let &(current, current_source, _) = parsed.get(current_index)?;
        if current_source != target.source { return None; }
        let relative: Box<dyn Iterator<Item = &(i32, &str, &str)>> = match target.direction {
            Direction::Back => Box::new(parsed[..current_index].iter().rev()),
            Direction::Forward => Box::new(parsed[(current_index + 1)..].iter()),
        };
        let entries = relative.filter_map(|&(id, url, title)| {
            // Restrict destinations to validated HTTP(S). Do not show their URL
            // details. A site may control the document title, so show validated
            // authority before that title and discard obvious URL-shaped titles.
            let domain = omnibox_readout::authority(url)?;
            let title: String = clean(title).trim().chars().take(95).collect();
            let title = if title == url || title.contains("://") { String::new() } else { title };
            Some(Entry { id, source: url.into(), title, authority: domain })
        }).take(MENU_LIMIT).collect();
        Some(Self { current, entries })
    }
    pub fn menu(&self, direction: Direction) -> Vec<browser_menu::Row> {
        use browser_menu::Row;
        use ui::Act;
        let mut rows = vec![Row::header(match direction {
            Direction::Back => "НАЗАД · ЭТА ВКЛАДКА",
            Direction::Forward => "ВПЕРЁД · ЭТА ВКЛАДКА",
        })];
        rows.extend(self.entries.iter().map(|e| {
            let label = if e.title.is_empty() { e.authority.clone() }
                else { format!("{} · {}", e.authority, e.title) };
            Row::command(&label, "", icons::HISTORY, Act::HistoryEntry(e.id))
        }));
        rows
    }
    pub fn has_entries(&self) -> bool { !self.entries.is_empty() }
    pub fn still_offers(&self, now: &Self, id: i32) -> bool {
        self.current == now.current && self.entries.iter().find(|e| e.id == id)
            .is_some_and(|old| now.entries.iter().any(|e| e.id == id && e.source == old.source))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn target(direction: Direction) -> Target {
        Target { direction, tab: 1, source: "https://example.test/a".into() }
    }
    fn raw(index: usize) -> String {
        json!({"currentIndex":index,"entries":[
            {"id":10,"url":"https://example.test/a","title":"First visit"},
            {"id":11,"url":"https://example.test/b","title":"B\tTitle"},
            {"id":12,"url":"https://example.test/a","title":"Current"},
            {"id":13,"url":"file:///private.txt","title":"PRIVATE"},
            {"id":14,"url":"https://example.test/c?q=sensitive","title":""},
            {"id":15,"url":"https://password@example.test/b","title":"Credentials"},
        ]}).to_string()
    }
    #[test]
    fn returns_real_distinct_entries_in_engine_direction_without_private_url_labels() {
        let back = Snapshot::parse(&raw(2), &target(Direction::Back)).unwrap();
        assert_eq!(back.entries.iter().map(|e| (e.id, e.title.as_str())).collect::<Vec<_>>(), [(11, "BTitle"), (10, "First visit")]);
        let forward = Snapshot::parse(&raw(2), &target(Direction::Forward)).unwrap();
        assert_eq!(forward.entries, [Entry { id: 14, title: String::new(), source: "https://example.test/c?q=sensitive".into(), authority: "example.test".into() }]);
        assert!(back.still_offers(&back, 10));
        assert!(!back.still_offers(&forward, 10));
        // Same URL, different native history occurrence must not give permission.
        let moved = Snapshot::parse(&raw(0), &target(Direction::Back)).unwrap();
        assert!(!back.still_offers(&moved, 10));
    }
    #[test]
    fn rejects_inconsistent_source_duplicate_ids_and_protocol_errors() {
        assert!(Snapshot::parse(&raw(1), &target(Direction::Back)).is_none());
        assert!(Snapshot::parse(&raw(2).replace("\"id\":10", "\"id\":11"), &target(Direction::Back)).is_none());
        assert!(Snapshot::parse(&raw(9), &target(Direction::Back)).is_none());
        assert!(Snapshot::parse(r#"{"error":{"message":"unsupported"}}"#, &target(Direction::Back)).is_none());
    }
}
