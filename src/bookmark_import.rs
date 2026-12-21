//! Local, explicit bookmark-file import. Nothing in this module discovers a
//! browser profile, opens a URL, or interprets markup as executable content.
use super::bookmark_tree::{self, Entry, ImportCounts, MAX_DEPTH, MAX_NODES};
use super::{host, Link};
use std::{fs::File, io::Read, path::Path};

pub const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_URL: usize = 8192;
pub const DEFAULT_APPS: &str = "ms-settings:defaultapps";
pub const DEFAULT_NOIVARD: &str = "ms-settings:defaultapps?registeredAppUser=NOIVARD%20Browser";

// The chooser never writes associations. A portable preview points at the
// general list and must not direct users to a different installed copy.
pub fn default_apps_handoff(preview: bool, mut launch: impl FnMut(&str) -> bool) -> bool {
    (!preview && launch(DEFAULT_NOIVARD)) || launch(DEFAULT_APPS)
}

#[derive(Debug, Default)]
pub struct ImportPlan {
    source: Vec<Entry>,
    pub entries: Vec<Entry>,
    pub counts: ImportCounts,
    pub duplicates: usize,
    pub invalid: usize,
    pub over_limit: usize,
}
#[derive(Default)]
struct Parse {
    invalid: usize,
    nodes: usize,
}
pub(crate) fn key(s: &str) -> Option<String> {
    if s.len() > MAX_URL || s.chars().any(|c| c.is_control() || c.is_whitespace()
        || matches!(c, '"' | '<' | '>' | '\\' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')) {
        return None;
    }
    let h = host(s)?;
    if !h.starts_with('[')
        && !h
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return None;
    }
    let (scheme, after) = s.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    let split = after.find(['/', '?', '#']).unwrap_or(after.len());
    let (authority, rest) = after.split_at(split);
    let port_text = &authority[h.len()..];
    let mut id = format!("{}://{}", scheme, h.to_lowercase());
    if let Some(port) = port_text.strip_prefix(':') {
        let port = port.parse::<u16>().ok()?;
        if !(scheme == "http" && port == 80 || scheme == "https" && port == 443) {
            id.push_str(&format!(":{port}"));
        }
    }
    if !rest.starts_with('/') {
        id.push('/');
    }
    id.push_str(rest);
    Some(id)
}
impl Parse {
    fn charge(&mut self) -> Result<(), &'static str> {
        self.nodes += 1;
        if self.nodes > MAX_NODES * 2 {
            return Err("Слишком много записей в файле закладок");
        }
        Ok(())
    }
    fn link(&mut self, label: &str, url: &str) -> Result<Option<Entry>, &'static str> {
        self.charge()?;
        let url = url.trim();
        if key(url).is_none() {
            self.invalid += 1;
            return Ok(None);
        }
        let label: String = label
            .chars()
            .filter(|c| !c.is_control() || c.is_whitespace())
            .take(512)
            .collect();
        let label = label.split_whitespace().collect::<Vec<_>>().join(" ");
        Ok(Some(Entry::Bookmark(Link::new(
            if label.is_empty() { url } else { &label },
            url,
        ))))
    }
}
impl ImportPlan {
    pub fn refresh(&mut self, flat: &[Link], now: &[Entry]) {
        let mut entries = now.to_vec();
        let stats = bookmark_tree::import(&mut entries, &self.source, flat);
        self.counts = stats.counts;
        self.duplicates = stats.duplicates;
        self.over_limit = stats.over_limit;
        self.entries = entries;
    }
    pub fn summary(&self) -> String {
        format!(
            "Закладки: {}. Папки: {}. Повторы: {}. Неподдерживаемые адреса: {}. Сверх лимита: {}.",
            self.counts.bookmarks,
            self.counts.folders,
            self.duplicates,
            self.invalid,
            self.over_limit
        )
    }
}

pub fn read_selected(
    path: &Path,
    current: &[Link],
    tree: &[Entry],
) -> Result<ImportPlan, &'static str> {
    let file = File::open(path).map_err(|_| "Не удалось открыть файл закладок")?;
    let info = file
        .metadata()
        .map_err(|_| "Не удалось проверить файл закладок")?;
    if !info.is_file() {
        return Err("Выберите файл, а не папку");
    }
    if info.len() > MAX_BYTES as u64 {
        return Err("Файл закладок больше 16 МиБ");
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Не удалось прочитать файл закладок")?;
    plan(&bytes, current, tree)
}
const FORMAT: &str = "Нужен HTML-экспорт закладок или файл Bookmarks из Chromium";
pub fn plan(bytes: &[u8], current: &[Link], tree: &[Entry]) -> Result<ImportPlan, &'static str> {
    if bytes.len() > MAX_BYTES {
        return Err("Файл закладок больше 16 МиБ");
    }
    let s = std::str::from_utf8(bytes)
        .map_err(|_| "Сохраните файл закладок в UTF-8")?
        .trim_start_matches('\u{feff}')
        .trim_start();
    let mut parse = Parse::default();
    let source = if s.starts_with('{') {
        json(s, &mut parse)?
    } else {
        html(s, &mut parse)?
    };
    let mut result = ImportPlan {
        source,
        invalid: parse.invalid,
        ..ImportPlan::default()
    };
    result.refresh(current, tree);
    Ok(result)
}

fn json(s: &str, parse: &mut Parse) -> Result<Vec<Entry>, &'static str> {
    // Bound allocation amplification before materializing a Value for an
    // unrelated JSON. Commas/brackets inside strings do not consume budget.
    let (mut quoted, mut escaped, mut tokens) = (false, false, 0usize);
    for b in s.bytes() {
        if quoted {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                quoted = false;
            }
        } else if b == b'"' {
            quoted = true;
        } else if matches!(b, b'{' | b'[' | b',') {
            tokens += 1;
            if tokens > 500_000 {
                return Err("Слишком много записей в файле закладок");
            }
        }
    }
    use serde_json::Value;
    fn walk(v: &Value, parse: &mut Parse, depth: usize) -> Result<Vec<Entry>, &'static str> {
        if depth > MAX_DEPTH {
            return Err("Слишком много уровней вложенности папок");
        }
        let mut out = Vec::new();
        for item in v.get("children").and_then(Value::as_array).ok_or(FORMAT)? {
            match item.get("type").and_then(Value::as_str) {
                Some("folder") => {
                    parse.charge()?;
                    let n =
                        bookmark_tree::name(item.get("name").and_then(Value::as_str).unwrap_or(""));
                    out.push(Entry::Folder {
                        name: n,
                        children: walk(item, parse, depth + 1)?,
                    });
                }
                Some("url") => {
                    if let Some(link) = parse.link(
                        item.get("name").and_then(Value::as_str).unwrap_or(""),
                        item.get("url").and_then(Value::as_str).unwrap_or(""),
                    )? {
                        out.push(link);
                    }
                }
                _ => {
                    parse.charge()?;
                    parse.invalid += 1;
                }
            }
        }
        Ok(out)
    }
    let value: Value =
        serde_json::from_str(s).map_err(|_| "Не удалось разобрать файл Bookmarks")?;
    let roots = value
        .get("roots")
        .and_then(Value::as_object)
        .ok_or(FORMAT)?;
    let mut found = false;
    let mut out = Vec::new();
    for name in ["bookmark_bar", "other", "synced", "mobile"] {
        if let Some(folder) = roots.get(name) {
            if folder.get("type").and_then(Value::as_str) != Some("folder") {
                return Err(FORMAT);
            }
            out.extend(walk(folder, parse, 0)?);
            found = true;
        }
    }
    if found {
        Ok(out)
    } else {
        Err(FORMAT)
    }
}

fn decode(s: &str) -> String {
    let mut rest = s;
    let mut out = String::with_capacity(s.len());
    while let Some((prefix, tail)) = rest.split_once('&') {
        out.push_str(prefix);
        // Known export entities are short. Never scan to the end for each '&'.
        let stop = tail
            .bytes()
            .take(14)
            .position(|b| !b.is_ascii_alphanumeric() && b != b'#');
        let ch = stop.filter(|i| tail.as_bytes()[*i] == b';').and_then(|i| {
            let entity = &tail[..i];
            match entity {
                "amp" | "AMP" => Some('&'),
                "quot" | "QUOT" => Some('"'),
                "apos" => Some('\''),
                "lt" | "LT" => Some('<'),
                "gt" | "GT" => Some('>'),
                "nbsp" => Some('\u{a0}'),
                _ => {
                    let n = entity.strip_prefix('#')?;
                    let v = if let Some(x) = n.strip_prefix('x').or_else(|| n.strip_prefix('X')) {
                        u32::from_str_radix(x, 16).ok()?
                    } else {
                        n.parse().ok()?
                    };
                    char::from_u32(v)
                }
            }
        });
        if let (Some(i), Some(ch)) = (stop, ch) {
            out.push(ch);
            rest = &tail[i + 1..];
        } else {
            out.push('&');
            rest = tail;
        }
    }
    out.push_str(rest);
    out
}

fn tag_end(s: &[u8]) -> Option<usize> {
    let mut quoted = 0;
    for (i, &b) in s.iter().enumerate() {
        if quoted != 0 {
            if b == quoted {
                quoted = 0;
            }
        } else if matches!(b, b'\'' | b'"') {
            quoted = b;
        } else if b == b'>' {
            return Some(i);
        }
    }
    None
}
fn href(mut s: &str) -> Option<&str> {
    loop {
        s = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
        let n = s
            .find(|c: char| c.is_ascii_whitespace() || matches!(c, '=' | '/'))
            .unwrap_or(s.len());
        if n == 0 {
            return None;
        }
        let name = &s[..n];
        s = s[n..].trim_start_matches(|c: char| c.is_ascii_whitespace());
        let Some(v) = s.strip_prefix('=') else {
            continue;
        };
        let v = v.trim_start_matches(|c: char| c.is_ascii_whitespace());
        let (value, tail) = if matches!(v.as_bytes().first(), Some(b'\'' | b'"')) {
            v[1..].split_once(v.as_bytes()[0] as char)?
        } else {
            v.split_at(v.find(|c: char| c.is_ascii_whitespace()).unwrap_or(v.len()))
        };
        if name.eq_ignore_ascii_case("href") {
            return Some(value);
        }
        s = tail;
    }
}
fn html(s: &str, parse: &mut Parse) -> Result<Vec<Entry>, &'static str> {
    const HEADER: &[u8] = b"<!DOCTYPE NETSCAPE-Bookmark-file-1>";
    if !s
        .as_bytes()
        .get(..HEADER.len())
        .is_some_and(|h| h.eq_ignore_ascii_case(HEADER))
    {
        return Err(FORMAT);
    }
    let mut s = &s[HEADER.len()..];
    let mut groups: Vec<(Option<String>, Vec<Entry>)> = Vec::new();
    let mut output = None;
    let mut title: Option<String> = None;
    let mut next_folder: Option<String> = None;
    let mut anchor: Option<(Option<&str>, String)> = None;
    let mut raw: Option<&[u8]> = None;
    while !s.is_empty() {
        if let Some(end) = raw.take() {
            let Some(i) = s
                .as_bytes()
                .windows(end.len())
                .position(|part| part.eq_ignore_ascii_case(end))
            else {
                return Err(FORMAT);
            };
            s = &s[i + end.len()..];
        }
        let Some((chars, tail)) = s.split_once('<') else {
            break;
        };
        if let Some(buf) = anchor.as_mut().map(|(_, l)| l).or(title.as_mut()) {
            for ch in chars.chars() {
                if buf.len() >= 2048 {
                    break;
                }
                buf.push(ch);
            }
        }
        if let Some(comment) = tail.strip_prefix("!--") {
            let (_, next) = comment.split_once("-->").ok_or(FORMAT)?;
            s = next;
            continue;
        }
        let end = tag_end(tail.as_bytes()).ok_or(FORMAT)?;
        let tag = tail[..end].trim();
        s = &tail[end + 1..];
        let (tag, attrs) = tag.split_at(
            tag.find(|c: char| c.is_ascii_whitespace())
                .unwrap_or(tag.len()),
        );
        if tag.eq_ignore_ascii_case("script") {
            raw = Some(b"</script>");
        } else if tag.eq_ignore_ascii_case("style") {
            raw = Some(b"</style>");
        } else if tag.eq_ignore_ascii_case("dl") {
            if groups.len() > MAX_DEPTH || title.is_some() || anchor.is_some() || output.is_some() {
                return Err(FORMAT);
            }
            if !groups.is_empty() && next_folder.is_none() {
                return Err(FORMAT);
            }
            groups.push((next_folder.take(), Vec::new()));
        } else if tag.eq_ignore_ascii_case("/dl") {
            if title.is_some() || anchor.is_some() || next_folder.is_some() {
                return Err(FORMAT);
            }
            let (name, children) = groups.pop().ok_or(FORMAT)?;
            if let Some((_, parent)) = groups.last_mut() {
                parent.push(Entry::Folder {
                    name: name.ok_or(FORMAT)?,
                    children,
                });
            } else {
                output = Some(children);
            }
        } else if tag.eq_ignore_ascii_case("h3") && !groups.is_empty() {
            if anchor.is_some() || title.is_some() || next_folder.is_some() {
                return Err(FORMAT);
            }
            title = Some(String::new());
        } else if tag.eq_ignore_ascii_case("/h3") && !groups.is_empty() {
            parse.charge()?;
            next_folder = Some(bookmark_tree::name(&decode(&title.take().ok_or(FORMAT)?)));
        } else if tag.eq_ignore_ascii_case("a") && !groups.is_empty() {
            if title.is_some() || anchor.is_some() || next_folder.is_some() {
                return Err(FORMAT);
            }
            anchor = Some((href(attrs), String::new()));
        } else if tag.eq_ignore_ascii_case("/a") {
            if let Some((url, label)) = anchor.take() {
                if let Some(url) = url.filter(|u| u.len() <= MAX_URL * 6) {
                    if let Some(link) = parse.link(&decode(&label), &decode(url))? {
                        groups.last_mut().ok_or(FORMAT)?.1.push(link);
                    }
                } else {
                    parse.charge()?;
                    parse.invalid += 1;
                }
            }
        }
    }
    if !groups.is_empty()
        || title.is_some()
        || next_folder.is_some()
        || anchor.is_some()
        || raw.is_some()
    {
        Err(FORMAT)
    } else {
        output.ok_or(FORMAT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn html_doc(body: &str) -> String {
        format!("\u{feff}<!DOCTYPE NETSCAPE-Bookmark-file-1>\r\n<DL><p>{body}</DL><p>")
    }
    #[test]
    fn mixed_html_nested_folders_labels_and_duplicate_identity() {
        let old = vec![Link::new("Старое название", "https://one.test/")];
        let h = html_doc(
            r#"<!-- <A HREF="https://skip.test/">skip</A> --><DT><H3>Работа</H3>
            <DL><p><DT><a DATA_NOTE='a > b' NAME=x
            HrEf = 'HTTPS://ONE.test:443'>повтор</a><DT><A HREF="https://two.test/a?b=1&amp;c=2">Сайт &#x2116; <B>2</B></A>
            <DT><a href=https://two.test/a?b=1&amp;c=2>дубль</a><a href="https://two.test/a?b=1&amp;c=2#section">раздел</a></DL><p>
            <style>.a{content:'<a href="https://skip.test">Не импортировать</a>'}</style>"#,
        );
        let got = plan(h.as_bytes(), &old, &[]).unwrap();
        assert_eq!(got.duplicates, 1);
        assert_eq!(got.invalid, 0);
        assert_eq!(
            got.counts,
            ImportCounts {
                bookmarks: 3,
                folders: 1
            }
        );
        let (_, children) = got.entries[0].folder().unwrap();
        assert_eq!(
            children[1].link().unwrap(),
            &Link::new("Сайт № 2", "https://two.test/a?b=1&c=2")
        );
        assert!(children[2].link().unwrap().url.ends_with("#section"));
        assert_eq!(old[0].label, "Старое название");
    }
    #[test]
    fn unsafe_urls_are_skipped_and_no_extra_scheme_is_interpreted() {
        let h = html_doc(
            r##"<A HREF="javascript:alert(1)">ignore</A>
            <A HREF="file:///x">no</A><A HREF="data:text/html,hi">no</A>
            <A HREF="https://user:password@one.test">no</A>
            <A HREF="https://one.test/&#10;A">no</A>
            <A HREF="https://[::1]:3000/A">local v6</A>
            <A HREF="https://example.test/A">A</A><A HREF="https://example.test/a">a</A>
            <script><a href="https://skip.test">Skip</a></script>"##,
        );
        let got = plan(h.as_bytes(), &[], &[]).unwrap();
        assert_eq!(
            (got.counts.bookmarks, got.invalid, got.duplicates),
            (3, 5, 0)
        );
    }
    #[test]
    fn chromium_file_is_scoped_to_bookmark_roots_and_flattened_in_order() {
        let data = r#"{"roots":{"other":{"type":"folder","children":[{"type":"url","name":"Другое","url":"https://other.test"}]},
         "bookmark_bar":{"type":"folder","children":[{"name":"Work","type":"folder","children":[
         {"name":"Один","type":"url","url":"https://one.test"},{"name":"Next","type":"url","url":"https://next.test"}]}]}},
         "logins":[{"url":"https://not-a-bookmark.test"}],"sync_metadata":"ignored"}"#;
        let got = plan(data.as_bytes(), &[], &[]).unwrap();
        let (_, children) = got.entries[0].folder().unwrap();
        assert_eq!(
            children
                .iter()
                .map(|e| e.link().unwrap().label.as_str())
                .collect::<Vec<_>>(),
            ["Один", "Next"]
        );
        assert_eq!(got.entries[1].link().unwrap().label, "Другое");
    }
    #[test]
    fn reject_unrelated_invalid_and_truncated_files_atomically() {
        for data in [
            r#"<html><a href="https://one.test">news</a></html>"#,
            "[]",
            "{}",
            r#"{"roots":{"bogus":{"type":"folder","children":[]}}}"#,
            r#"{"roots":{"bookmark_bar":{"type":"url","url":"https://one.test"}}}"#,
            r#"{"roots":{"bookmark_bar":{"type":"folder","children":[{"type":"url","url":"https://one.test"},{"type":"folder","children":false}]}}}"#,
            r#"<!DOCTYPE NETSCAPE-Bookmark-file-1><DL><A HREF="https://one.test">title</A>"#,
        ] {
            assert!(plan(data.as_bytes(), &[], &[]).is_err());
        }
        assert!(plan(&[0xff], &[], &[]).is_err());
        assert!(plan(&vec![0; MAX_BYTES + 1], &[], &[]).is_err());
        assert!(plan(html_doc("").as_bytes(), &[], &[])
            .unwrap()
            .counts
            .empty());
    }
    #[test]
    fn full_profile_never_adds_one_more_and_recheck_preserves_recent_changes() {
        let source =
            html_doc(r#"<a href="https://one.test">One</a><a href="https://two.test">Two</a>"#);
        let full = vec![Link::new("Old", "https://old.test"); MAX_NODES];
        let got = plan(source.as_bytes(), &full, &[]).unwrap();
        assert_eq!((got.counts.bookmarks, got.over_limit), (0, 2));
        let mut p = plan(source.as_bytes(), &[], &[]).unwrap();
        p.refresh(
            &[Link::new("Added elsewhere", "https://ONE.test:443/")],
            &[],
        );
        assert_eq!((p.counts.bookmarks, p.duplicates), (1, 1));
    }
    #[test]
    fn picker_reads_regular_file_and_preview_roundtrips_synthetic_profile() {
        let dir =
            std::env::temp_dir().join(format!("noivard-bookmarks-unit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(read_selected(&dir, &[], &[]).is_err());
        let path = dir.join("Bookmarks");
        std::fs::write(&path,br#"{"roots":{"bookmark_bar":{"type":"folder","children":[{"type":"url","name":"N","url":"https://migration.test/"}]}}}"#).unwrap();
        let result = read_selected(&path, &[], &[]).unwrap();
        bookmark_tree::save(&dir, &result.entries).unwrap();
        assert_eq!(bookmark_tree::load(&dir).unwrap(), result.entries);
        std::fs::remove_file(dir.join(bookmark_tree::FILE)).unwrap();
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn default_link_targets_the_installers_per_user_registered_name() {
        let setup = include_str!("../installer/setup.nsi");
        assert!(setup
            .contains(r#"WriteRegStr HKCU "Software\RegisteredApplications" "NOIVARD Browser""#));
        assert_eq!(
            DEFAULT_NOIVARD,
            format!("{DEFAULT_APPS}?registeredAppUser=NOIVARD%20Browser")
        );
    }
}
