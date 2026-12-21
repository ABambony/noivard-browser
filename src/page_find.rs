//! Local, bounded text matching. Typed search text is never a WebView argument.
use serde_json::{json, Value};

pub(crate) const MAX_QUERY: usize = 160;
pub(crate) const MAX_REPLY: usize = 240_000;
const MAX_TEXT: usize = 36_000;
const MAX_NODE: usize = 4096;
const MAX_NODES: usize = 512;
const MAX_HITS: usize = 5;
const CONTEXT: usize = 24;
const SNIPPET: usize = 138;

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Ticket {
    pub(crate) tab: usize,
    pub(crate) controller: u64,
    pub(crate) generation: u64,
    pub(crate) url: String,
}
pub(crate) struct Hit {
    pub(crate) snippet: String,
    anchor: Value,
}
pub(crate) struct Results {
    pub(crate) document: f64,
    pub(crate) hits: Vec<Hit>,
    pub(crate) cut: bool,
}
pub(crate) fn valid_query(typed: &str) -> Option<&str> {
    let q = typed.trim();
    (!q.is_empty()
        && q.len() <= MAX_QUERY * 4
        && q.encode_utf16().count() <= MAX_QUERY
        && !q.chars().any(char::is_control))
    .then_some(q)
}
pub(crate) fn scan_args() -> Value {
    json!({"mode":"scan"})
}
pub(crate) fn reveal_args(doc: f64, hit: &Hit) -> Value {
    json!({"mode":"reveal","doc":doc,"anchor":hit.anchor})
}
pub(crate) fn revealed(value: &str) -> bool {
    value.len() <= 256
        && serde_json::from_str::<Value>(value)
            .ok()
            .and_then(|v| v["ok"].as_bool())
            == Some(true)
}

fn before(s: &str, limits: usize) -> &str {
    let i = s
        .char_indices()
        .rev()
        .nth(limits.saturating_sub(1))
        .map_or(0, |(i, _)| i);
    &s[i..]
}
fn after(s: &str, limits: usize) -> &str {
    let i = s.char_indices().nth(limits).map_or(s.len(), |(i, _)| i);
    &s[..i]
}
struct Fold {
    text: String,
    // Each logical boundary uses the original UTF-8 and UTF-16 offsets.
    boundaries: Vec<(usize, usize, usize)>,
}
impl Fold {
    fn new(text: &str) -> Self {
        let mut f = Self {
            text: String::new(),
            boundaries: Vec::new(),
        };
        let mut utf16 = 0;
        for (at, c) in text.char_indices() {
            f.boundaries.push((f.text.len(), at, utf16));
            f.text.extend(c.to_lowercase());
            utf16 += c.len_utf16();
        }
        f.boundaries.push((f.text.len(), text.len(), utf16));
        f
    }
    fn locate(&self, index: usize) -> Option<(usize, usize)> {
        let i = self.boundaries.binary_search_by_key(&index, |b| b.0).ok()?;
        Some((self.boundaries[i].1, self.boundaries[i].2))
    }
}
pub(crate) fn match_snapshot(result: &str, input: &str) -> Option<Results> {
    let query = valid_query(input)?.to_lowercase();
    if result.len() > MAX_REPLY * 3 {
        return None;
    }
    let value: Value = serde_json::from_str(result).ok()?;
    let document = value
        .get("doc")?
        .as_f64()
        .filter(|v| v.is_finite() && *v > 0.)?;
    let nodes = value.get("nodes")?.as_array()?;
    if nodes.len() > MAX_NODES {
        return None;
    }
    let mut remaining = MAX_TEXT;
    let mut out = Results {
        document,
        hits: vec![],
        cut: value["cut"].as_bool()?,
    };
    for node in nodes {
        let Some(text) = node["text"].as_str() else {
            out.cut = true;
            continue;
        };
        let units = text.encode_utf16().count();
        if units > MAX_NODE || units > remaining {
            out.cut = true;
            continue;
        }
        remaining -= units;
        let path = node["path"].as_array()?;
        if path.is_empty()
            || path.len() > 24
            || path.iter().any(|i| i.as_u64().is_none_or(|n| n > 4096))
        {
            out.cut = true;
            continue;
        }
        let matched = Fold::new(text);
        for (at, part) in matched.text.match_indices(&query) {
            let (Some((begin, start)), Some((end, stop))) =
                (matched.locate(at), matched.locate(at + part.len()))
            else {
                continue;
            };
            if start >= stop || stop > MAX_NODE {
                continue;
            }
            if out.hits.len() == MAX_HITS {
                out.cut = true;
                return Some(out);
            }
            let lead = before(&text[..begin], CONTEXT);
            let tail = after(&text[end..], CONTEXT);
            let phrase = &text[begin..end];
            let combined = format!("{lead}{phrase}{tail}");
            let snippet: String = crate::clean(&combined)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            let snippet = if snippet.chars().count() > SNIPPET {
                format!("{}…", after(&snippet, SNIPPET - 1))
            } else {
                snippet
            };
            out.hits.push(Hit {
                snippet,
                anchor: json!({"path":path,"start":start,"end":stop,
                "phrase":phrase,"before":lead,"after":tail}),
            });
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typed_query_is_matched_in_rust_and_never_serialized_for_scan_or_reveal() {
        let data=json!({"doc":12345.0,"nodes":[{"path":[2,7],"text":"Сначала 🐈 МУЗЫКА потом"}],"cut":false}).to_string();
        let p = match_snapshot(&data, "музыка").unwrap();
        assert_eq!(p.hits.len(), 1);
        assert_eq!(p.hits[0].snippet, "Сначала 🐈 МУЗЫКА потом");
        assert_eq!(scan_args(), json!({"mode":"scan"}));
        let reveal = reveal_args(p.document, &p.hits[0]);
        assert_eq!(reveal["anchor"]["phrase"], "МУЗЫКА");
        assert_eq!(reveal["anchor"]["start"], 11);
        assert_eq!(reveal["anchor"]["end"], 17);
        assert!(!reveal.to_string().contains("музыка"));
        assert!(reveal["query"].is_null());
        assert!(match_snapshot(&data, "absent query")
            .unwrap()
            .hits
            .is_empty());
    }
    #[test]
    fn malformed_or_excessive_snapshot_and_query_do_not_expand_work() {
        assert!(valid_query(&"🦊".repeat(81)).is_none());
        assert!(valid_query("bad\rquery").is_none());
        assert!(match_snapshot(r#"{"doc":0,"nodes":[],"cut":false}"#, "a").is_none());
        let data=json!({"doc":1,"nodes":[{"path":[4097],"text":"a"},{"path":[1],"text":"a ".repeat(80)}],"cut":false}).to_string();
        let p = match_snapshot(&data, "a").unwrap();
        assert_eq!(p.hits.len(), MAX_HITS);
        assert!(p.cut);
        assert!(!revealed(r#"{"ok":"true"}"#));
        assert!(revealed(r#"{"ok":true}"#));
    }
}
