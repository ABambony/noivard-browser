//! Folder storage is separate from the legacy flat profile, so an older
//! browser can still read/write its settings without erasing imported folders.
use super::{bookmark_import::key, Link};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{self, Read, Write},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

pub const MAX_DEPTH: usize = 24;
pub const MAX_NODES: usize = 10_000;
const MAX_FILE: usize = 64 * 1024 * 1024;
pub const FILE: &str = "bookmark-folders-v1.json";

#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Folder { name: String, children: Vec<Entry> },
    Bookmark(Link),
}
// Folder name plus occurrence index; IDs are relative to a parent. Case and
// repeated sibling names are preserved. Bookmarks elsewhere can share URLs.
pub type Dir = Vec<(String, usize)>;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Location {
    pub dir: Dir,
    pub position: usize,
}
impl Entry {
    pub fn folder(&self) -> Option<(&str, &[Entry])> {
        match self {
            Self::Folder { name, children } => Some((name, children)),
            _ => None,
        }
    }
    pub fn link(&self) -> Option<&Link> {
        match self {
            Self::Bookmark(link) => Some(link),
            _ => None,
        }
    }
}
pub fn name(raw: &str) -> String {
    let text: String = crate::clean(raw).chars().take(120).collect();
    let text = text.trim();
    if text.is_empty() {
        "Без названия".into()
    } else {
        text.into()
    }
}
pub fn children<'a>(mut rows: &'a [Entry], dir: &Dir) -> Option<&'a [Entry]> {
    for (name, n) in dir {
        rows = rows
            .iter()
            .filter_map(Entry::folder)
            .filter(|(s, _)| *s == name)
            .nth(*n)?
            .1;
    }
    Some(rows)
}
pub fn children_mut<'a>(mut rows: &'a mut Vec<Entry>, dir: &Dir) -> Option<&'a mut Vec<Entry>> {
    for (wanted, n) in dir {
        rows = rows
            .iter_mut()
            .filter_map(|e| match e {
                Entry::Folder { name, children } if name == wanted => Some(children),
                _ => None,
            })
            .nth(*n)?;
    }
    Some(rows)
}
pub fn visit<'a>(
    rows: &'a [Entry],
    dir: &mut Dir,
    f: &mut impl FnMut(&Dir, usize, &'a Entry, Option<usize>),
) {
    let mut names = HashMap::<&str, usize>::new();
    for (i, e) in rows.iter().enumerate() {
        if let Some((name, sub)) = e.folder() {
            let n = names.entry(name).or_default();
            f(dir, i, e, Some(*n));
            dir.push((name.to_owned(), *n));
            *n += 1;
            visit(sub, dir, f);
            dir.pop();
        } else {
            f(dir, i, e, None);
        }
    }
}
pub fn links(rows: &[Entry]) -> impl Iterator<Item = &Link> {
    let mut stack = vec![rows.iter()];
    std::iter::from_fn(move || loop {
        match stack.last_mut()?.next() {
            Some(Entry::Bookmark(link)) => return Some(link),
            Some(Entry::Folder { children, .. }) => stack.push(children.iter()),
            None => {
                stack.pop();
            }
        }
    })
}
pub fn count(rows: &[Entry]) -> usize {
    rows.iter()
        .map(|e| 1 + e.folder().map_or(0, |(_, c)| count(c)))
        .sum()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImportCounts {
    pub bookmarks: usize,
    pub folders: usize,
}
impl ImportCounts {
    pub fn empty(self) -> bool {
        self.bookmarks == 0 && self.folders == 0
    }
}
#[derive(Default)]
pub struct MergeStats {
    pub counts: ImportCounts,
    pub duplicates: usize,
    pub over_limit: usize,
}
// Existing entries never move. New sibling entries append in source order.
// On repeat import the nth equal-name folder refers to that same folder.
pub fn import(base: &mut Vec<Entry>, src: &[Entry], flat: &[Link]) -> MergeStats {
    fn insert(
        out: &mut Vec<Entry>,
        src: &[Entry],
        flat: &[Link],
        budget: &mut usize,
        stats: &mut MergeStats,
    ) {
        let mut urls: HashSet<String> = flat
            .iter()
            .chain(out.iter().filter_map(Entry::link))
            .filter_map(|l| key(&l.url))
            .collect();
        let mut occurrences: HashMap<&str, usize> = HashMap::new();
        let mut slots: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, e) in out.iter().enumerate() {
            if let Some((n, _)) = e.folder() {
                slots.entry(n.to_owned()).or_default().push(i);
            }
        }
        for e in src {
            match e {
                Entry::Folder { name, children } => {
                    let n = occurrences.entry(name).or_default();
                    let indices = slots.entry(name.clone()).or_default();
                    let slot = if let Some(&i) = indices.get(*n) {
                        i
                    } else if *budget > 0 {
                        *budget -= 1;
                        stats.counts.folders += 1;
                        let i = out.len();
                        indices.push(i);
                        out.push(Entry::Folder {
                            name: name.clone(),
                            children: Vec::new(),
                        });
                        i
                    } else {
                        stats.over_limit += 1 + count(children);
                        *n += 1;
                        continue;
                    };
                    *n += 1;
                    let Entry::Folder { children: dest, .. } = &mut out[slot] else {
                        unreachable!()
                    };
                    insert(dest, children, &[], budget, stats);
                }
                Entry::Bookmark(l) => {
                    let Some(k) = key(&l.url) else {
                        continue;
                    };
                    if urls.contains(&k) {
                        stats.duplicates += 1;
                    } else if *budget > 0 {
                        urls.insert(k);
                        *budget -= 1;
                        stats.counts.bookmarks += 1;
                        out.push(e.clone());
                    } else {
                        stats.over_limit += 1;
                    }
                }
            }
        }
    }
    let mut stats = MergeStats::default();
    let mut budget = MAX_NODES.saturating_sub(flat.len().saturating_add(count(base)));
    insert(base, src, flat, &mut budget, &mut stats);
    stats
}

// Root links can merge by URL. Nested positions belong to one tree revision.
pub fn merge_edits(local: &mut Vec<Entry>, baseline: &[Entry], mut disk: Vec<Entry>) {
    if *local == baseline {
        *local = disk;
        return;
    }
    if disk == baseline {
        return;
    }
    fn identities(rows: &[Entry]) -> Vec<(String, usize, bool)> {
        let mut seen = HashMap::new();
        rows.iter()
            .map(|e| {
                let (name, folder) = match e {
                    Entry::Bookmark(l) => (key(&l.url).unwrap_or_else(|| l.url.clone()), false),
                    Entry::Folder { name, .. } => (name.clone(), true),
                };
                let n = seen.entry((name.clone(), folder)).or_insert(0);
                let id = (name, *n, folder);
                *n += 1;
                id
            })
            .collect()
    }
    let old: HashMap<_, _> = identities(baseline).into_iter().zip(baseline).collect();
    let mut current: HashMap<_, _> = identities(local).into_iter().zip(local.iter()).collect();
    let ids = identities(&disk);
    let mut next = Vec::new();
    for (id, mut item) in ids.into_iter().zip(disk.drain(..)) {
        let was = old.get(&id).copied();
        let here = current.remove(&id);
        if id.2 {
            // Both windows changed the tree. A whole path can be replaced by
            // rename + reimport, reusing its name AND the very same child URL.
            // No persisted folder ID exists in v1. An old editor must not replay
            // an ordinal-based edit (including undo) into a replacement folder.
            // Root links are independently keyed by URL and still merge below.
            next.push(item);
            continue;
        }
        match (was, here, &mut item) {
            (Some(_), None, _) => {} // explicit deletion
            (Some(was), Some(here), node) if was == node => next.push(here.clone()),
            _ => next.push(item),
        }
    }
    // Use original local order, never HashMap iteration order.
    next.extend(
        identities(local)
            .into_iter()
            .zip(local.iter())
            .filter_map(|(id, e)| {
                (!id.2 && !old.contains_key(&id) && current.contains_key(&id)).then(|| e.clone())
            }),
    );
    *local = next;
}
fn to_json(entry: &Entry) -> Value {
    match entry {
        Entry::Folder { name, children } => {
            json!({"name":name,"children":children.iter().map(to_json).collect::<Vec<_>>()})
        }
        Entry::Bookmark(l) => json!({"label":l.label,"url":l.url}),
    }
}
fn bad() -> io::Error {
    io::ErrorKind::InvalidData.into()
}
// Bound the number of allocations before constructing serde_json::Value.
// Count syntax only outside quoted strings, even in unknown fields.
fn bounded_json(bytes: &[u8]) -> bool {
    let mut tokens = 0;
    let mut depth = 0usize;
    let mut string = false;
    let mut escaped = false;
    for &b in bytes {
        if string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                string = false;
            }
            continue;
        }
        match b {
            b'"' => string = true,
            b'{' | b'[' => {
                depth += 1;
                if depth > MAX_DEPTH * 2 + 4 {
                    return false;
                }
                tokens += 1;
            }
            b'}' | b']' => {
                let Some(next) = depth.checked_sub(1) else {
                    return false;
                };
                depth = next;
            }
            b',' | b':' => tokens += 1,
            _ => {}
        }
        if tokens > MAX_NODES * 6 + 16 {
            return false;
        }
    }
    !string && depth == 0
}
pub fn load(dir: &Path) -> io::Result<Vec<Entry>> {
    let f = match fs::File::open(dir.join(FILE)) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let meta = f.metadata()?;
    if !meta.is_file() || meta.len() > MAX_FILE as u64 {
        return Err(bad());
    }
    let mut bytes = Vec::new();
    f.take(MAX_FILE as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_FILE || !bounded_json(&bytes) {
        return Err(bad());
    }
    let value: Value = serde_json::from_slice(&bytes)?;
    if value["version"].as_u64() != Some(1) {
        return Err(bad());
    }
    fn parse(v: &Value, depth: usize, budget: &mut usize) -> io::Result<Vec<Entry>> {
        if depth > MAX_DEPTH {
            return Err(bad());
        }
        let mut entries = Vec::new();
        for e in v.as_array().ok_or_else(bad)? {
            *budget = budget.checked_sub(1).ok_or_else(bad)?;
            if let Some(sub) = e.get("children") {
                let n = e["name"].as_str().ok_or_else(bad)?;
                entries.push(Entry::Folder {
                    name: name(n),
                    children: parse(sub, depth + 1, budget)?,
                });
            } else {
                let url = e["url"]
                    .as_str()
                    .filter(|u| key(u).is_some())
                    .ok_or_else(bad)?;
                let label = e["label"].as_str().ok_or_else(bad)?;
                entries.push(Entry::Bookmark(Link::new(label, url)));
            }
        }
        Ok(entries)
    }
    let mut budget = MAX_NODES;
    parse(&value["entries"], 0, &mut budget)
}
pub fn save(dir: &Path, tree: &[Entry]) -> io::Result<()> {
    if count(tree) > MAX_NODES {
        return Err(bad());
    }
    let bytes = serde_json::to_vec(
        &json!({"version":1,"entries":tree.iter().map(to_json).collect::<Vec<_>>()}),
    )?;
    if bytes.len() > MAX_FILE {
        return Err(bad());
    }
    write_atomic(&dir.join(FILE), &bytes, true)
}

// Extension checks and overwrite permission are separate from serialization.
pub fn export_to(path: &Path, flat: &[Link], tree: &[Entry], overwrite: bool) -> io::Result<()> {
    if !path
        .extension()
        .and_then(|x| x.to_str())
        .is_some_and(|x| x.eq_ignore_ascii_case("html") || x.eq_ignore_ascii_case("htm"))
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    write_atomic(path, export(flat, tree).as_bytes(), overwrite)
}
fn write_atomic(path: &Path, data: &[u8], overwrite: bool) -> io::Result<()> {
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let folder = path
        .parent()
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    loop {
        let n = SERIAL.fetch_add(1, Ordering::Relaxed);
        let temp = folder.join(format!(".noivard-bookmarks-{}-{n}.tmp", std::process::id()));
        let mut file = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
        {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        let r = (|| {
            file.write_all(data)?;
            file.sync_all()?;
            drop(file);
            if overwrite {
                fs::rename(&temp, path)
            } else {
                publish_new(&temp, path)
            }
        })();
        let _ = fs::remove_file(&temp);
        return r;
    }
}
#[cfg(not(windows))]
fn publish_new(temp: &Path, path: &Path) -> io::Result<()> {
    fs::hard_link(temp, path)
}
#[cfg(windows)]
fn publish_new(temp: &Path, path: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
    }
    let a: Vec<_> = temp.as_os_str().encode_wide().chain([0]).collect();
    let b: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    if unsafe { MoveFileExW(a.as_ptr(), b.as_ptr(), 0) } != 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
pub fn export(flat: &[Link], tree: &[Entry]) -> String {
    fn esc(s: &str) -> String {
        crate::clean(s)
            .replace('&', "&amp;")
            .replace('"', "&quot;")
            .replace('\'', "&#39;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }
    fn bookmark(out: &mut String, l: &Link) {
        if key(&l.url).is_some() {
            *out += &format!("<DT><A HREF=\"{}\">{}</A>\n", esc(&l.url), esc(&l.label));
        }
    }
    fn entries(out: &mut String, tree: &[Entry]) {
        for e in tree {
            match e {
                Entry::Folder { name, children } => {
                    *out += &format!("<DT><H3>{}</H3>\n<DL><p>\n", esc(name));
                    entries(out, children);
                    *out += "</DL><p>\n";
                }
                Entry::Bookmark(l) => bookmark(out, l),
            }
        }
    }
    let mut out=String::from("<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n");
    for l in flat {
        bookmark(&mut out, l);
    }
    entries(&mut out, tree);
    out += "</DL><p>";
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{bookmark_import::plan, App, Prefs};
    use std::path::PathBuf;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("noivard-tree-{}-{name}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        d
    }
    const DOC:&[u8]=r#"<!DOCTYPE NETSCAPE-Bookmark-file-1><DL>
        <DT><H3>Тема &lt;фото&gt; &amp; видео</H3><DL>
        <DT><A HREF="https://a.test/test?one=1&amp;two=2">чай &quot;и&quot; кофе</A>
        <DT><H3>Дальше</H3><DL><DT><A HREF="https://a.test/test?one=1&amp;two=2">Повтор в другой папке</A></DL>
        <DT><A HREF="https://A.test:443/test?one=1&amp;two=2">лишнее</A></DL>
        <DT><A HREF="https://after.test/">После папки</A>
        <DT><H3>Тема &lt;фото&gt; &amp; видео</H3><DL></DL>
        </DL>"#.as_bytes();

    #[test]
    fn markup_roundtrip_preserves_empty_and_same_named_folders_and_mixed_order() {
        let p = plan(DOC, &[], &[]).unwrap();
        assert_eq!(
            p.counts,
            ImportCounts {
                bookmarks: 3,
                folders: 3
            }
        );
        assert_eq!(p.duplicates, 1);
        assert!(p.entries[0].folder().is_some());
        assert!(p.entries[1].link().is_some());
        assert!(p.entries[2].folder().unwrap().1.is_empty());
        let formatted = export(&[], &p.entries);
        assert!(formatted.contains("Тема &lt;фото&gt; &amp; видео"));
        let q = plan(formatted.as_bytes(), &[], &[]).unwrap();
        assert_eq!(q.entries, p.entries);
        let repeat = plan(formatted.as_bytes(), &[], &p.entries).unwrap();
        assert!(repeat.counts.empty());
        assert_eq!(repeat.duplicates, 3);
    }
    #[test]
    fn imported_folders_persist_with_flat_profile_untouched_and_actions_remain_local() {
        let d = tmp("legacy");
        let profile = d.join("profile.txt");
        let flat = "NOIVARD4\nS\t1\nB\tСтарое\tHTTPS://after.test:443/\n";
        fs::write(&profile, flat).unwrap();
        let mut a = App::new(Prefs::load(&d).unwrap(), false, d.clone());
        let p = plan(DOC, &a.prefs.stars, &a.prefs.bookmark_tree).unwrap();
        assert_eq!(
            a.save_confirmed_import(p).unwrap(),
            ImportCounts {
                bookmarks: 2,
                folders: 3
            }
        );
        assert_eq!(fs::read_to_string(&profile).unwrap(), flat);
        let loaded = Prefs::load(&d).unwrap();
        assert_eq!(
            loaded.stars,
            [Link::new("Старое", "HTTPS://after.test:443/")]
        );
        assert_eq!(loaded.bookmark_tree, a.prefs.bookmark_tree);
        assert!(a.bookmark_enter(0));
        let index = a.listed_links(crate::BOOK)[0].0;
        assert!(a
            .link_at(crate::BOOK, index)
            .unwrap()
            .label
            .starts_with("чай"));
        a.delete_folder_bookmark(index);
        assert!(a.listed_links(crate::BOOK).is_empty());
        a.restore_link();
        assert_eq!(a.listed_links(crate::BOOK).len(), 1);
        assert!(a.bookmark_enter(1));
        assert_eq!(a.bookmark_dir.len(), 2);
        assert_eq!(
            a.listed_links(crate::BOOK)[0].1.label,
            "Повтор в другой папке"
        );
        a.filter = "старое".into();
        assert_eq!(a.listed_links(crate::BOOK)[0].1.label, "Старое");
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn a_newer_or_corrupted_tree_is_never_replaced_and_flat_preferences_still_work() {
        let d = tmp("version-guard");
        let both = b"{\"version\":2,\"entries\":[]}";
        fs::write(d.join(FILE), both).unwrap();
        let p = Prefs::load(&d).unwrap();
        assert!(p.bookmark_tree_unavailable);
        let mut a = App::new(p, false, d.clone());
        assert!(a
            .save_confirmed_import(plan(DOC, &[], &[]).unwrap())
            .is_err());
        a.prefs.star(Link::new("Старое", "https://flat.test/"));
        a.persist().unwrap();
        assert_eq!(fs::read(d.join(FILE)).unwrap(), both);
        assert_eq!(Prefs::load(&d).unwrap().stars.len(), 1);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn html_export_does_not_clobber_paths_and_never_emits_markup_from_labels() {
        let d = tmp("export");
        let target = d.join("Export.html");
        let p = plan(DOC, &[], &[]).unwrap();
        let flat = vec![Link::new("<script>&'\"</script>", "https://local.test/")];
        assert!(export_to(&d.join("Export.txt"), &flat, &p.entries, true).is_err());
        fs::write(&target, "original").unwrap();
        assert!(export_to(&target, &flat, &p.entries, false).is_err());
        assert_eq!(fs::read_to_string(&target).unwrap(), "original");
        export_to(&target, &flat, &p.entries, true).unwrap();
        let s = fs::read_to_string(&target).unwrap();
        assert!(!s.contains("<script>"));
        assert!(s.contains("&lt;script&gt;&amp;&#39;&quot;"));
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn depth_cap_rejects_the_whole_document() {
        let mut h = "<!DOCTYPE NETSCAPE-Bookmark-file-1><DL>".to_string();
        for _ in 0..=MAX_DEPTH {
            h += "<DT><H3>Глубже</H3><DL>";
        }
        for _ in 0..=MAX_DEPTH + 1 {
            h += "</DL>";
        }
        assert!(plan(h.as_bytes(), &[], &[]).is_err());
    }
}
