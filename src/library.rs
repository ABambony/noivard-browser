// User-saved articles and tab sets are independent of automatic session restore.
use super::{tab_migration, ZOOMS, clean, web, App, Link, Tab};
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

type Result<T = ()> = std::result::Result<T, &'static str>;
const INVALID: &str = "Не удалось прочитать библиотеку";
const WRITE_ERROR: &str = "Не удалось сохранить библиотеку";
const MISSING: &str = "Запись уже удалена в другом окне";
const MAX_BYTES: usize = 16 * 1024 * 1024;

pub struct Article {
    pub id: u64,
    pub link: Link,
    pub read: bool,
}

#[derive(Clone, PartialEq)]
pub struct SavedTab {
    pub link: Link,
    pub pinned: bool,
    pub muted: bool,
    pub zoom: i32,
    // Only used by the current window's reopen stack, not saved sets.
    pub(crate) group: Option<crate::tab_groups::Id>,
}

pub struct TabSet {
    pub id: u64,
    pub name: String,
    pub tabs: Vec<SavedTab>,
    pub selected: usize,
    // Indices in tabs, in visual left/right order. Runtime IDs are window-local.
    pub split: Option<([usize; 2], i32)>,
}

#[derive(Default)]
pub struct Library {
    pub reading: Vec<Article>,
    pub sets: Vec<TabSet>,
    path: Option<PathBuf>,
    last_id: u64,
}

impl Library {
    pub fn open(dir: &Path, private: bool) -> Self {
        let mut data = Self::default();
        if !private && !dir.as_os_str().is_empty() {
            data.path = Some(dir.join("library.json"));
            let _ = data.refresh();
        }
        data
    }

    pub fn refresh(&mut self) -> Result {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let mut data = if path.try_exists().map_err(|_| INVALID)? {
            if fs::metadata(path).map_err(|_| INVALID)?.len() > MAX_BYTES as u64 {
                return Err(INVALID);
            }
            let bytes = fs::read(path).map_err(|_| INVALID)?;
            let json: Value = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
            Self::decode(&json).ok_or(INVALID)?
        } else {
            Self::default()
        };
        data.path = self.path.take();
        *self = data;
        Ok(())
    }

    // Reject malformed files in full. Never save a partially decoded library.
    fn decode(json: &Value) -> Option<Self> {
        if json["version"] != 1 {
            return None;
        }
        let last_id = json["last_id"].as_u64()?;
        let mut ids = HashSet::new();
        let mut id = |row: &Value| {
            let id = row["id"].as_u64()?;
            (id > 0 && id <= last_id && ids.insert(id)).then_some(id)
        };
        let link = |row: &Value| {
            let url = row["url"].as_str()?;
            let label = row["label"].as_str()?;
            web(url).then(|| Link::new(label, url))
        };
        let mut data = Self {
            last_id,
            ..Default::default()
        };
        for row in json["reading"].as_array()? {
            data.reading.push(Article {
                id: id(row)?,
                link: link(row)?,
                read: row["read"].as_bool()?,
            })
        }
        for row in json["sets"].as_array()? {
            let mut tabs = Vec::new();
            for t in row["tabs"].as_array()? {
                tabs.push(SavedTab {
                    link: link(t)?,
                    pinned: t["pinned"].as_bool()?,
                    muted: t["muted"].as_bool()?,
                    zoom: t["zoom"].as_i64()?.clamp(30, 400) as i32,
                    group: None,
                });
            }
            let selected = usize::try_from(row["selected"].as_u64()?).ok()?;
            if selected >= tabs.len() {
                return None;
            }
            // Old sets have no layout. Ignore an unusable layout without losing the tabs.
            let split = row.get("split").and_then(|layout| {
                let left = usize::try_from(layout["left"].as_u64()?).ok()?;
                let right = usize::try_from(layout["right"].as_u64()?).ok()?;
                let ratio = layout["ratio"].as_i64()?.clamp(20, 80) as i32;
                (left != right
                    && left < tabs.len()
                    && right < tabs.len()
                    && [left, right].contains(&selected))
                .then_some(([left, right], ratio))
            });
            data.sets.push(TabSet {
                id: id(row)?,
                name: clean(row["name"].as_str()?),
                tabs,
                selected,
                split,
            });
        }
        Some(data)
    }

    fn persist(&self, path: &Path) -> Result {
        let reading: Vec<_> = self
            .reading
            .iter()
            .map(|e| {
                json!({
                    "id": e.id, "read": e.read,
                    "label": e.link.label, "url": e.link.url
                })
            })
            .collect();
        let sets: Vec<_> = self
            .sets
            .iter()
            .map(|set| {
                let tabs: Vec<_> = set
                    .tabs
                    .iter()
                    .map(|t| {
                        json!({
                            "label": t.link.label, "url": t.link.url,
                            "pinned": t.pinned, "muted": t.muted, "zoom": t.zoom
                        })
                    })
                    .collect();
                let split = set.split.map(
                    |([left, right], ratio)| json!({"left": left, "right": right, "ratio": ratio}),
                );
                json!({
                    "id": set.id, "name": set.name, "split": split,
                    "selected": set.selected, "tabs": tabs
                })
            })
            .collect();
        let bytes = json!({
            "version": 1, "last_id": self.last_id,
            "reading": reading, "sets": sets
        })
        .to_string();
        if bytes.len() > MAX_BYTES {
            return Err("В библиотеке недостаточно места");
        }
        let tmp = path.with_extension("tmp");
        let write = || {
            let mut f = fs::File::create(&tmp)?;
            f.write_all(bytes.as_bytes())?;
            f.sync_all()?;
            drop(f);
            fs::rename(&tmp, path)
        };
        write().map_err(|_| {
            let _ = fs::remove_file(tmp);
            WRITE_ERROR
        })
    }

    // Apply one user action to the newest on-disk state under an exclusive lock.
    // A stale window cannot undo a deletion or change the wrong row by index.
    fn edit(&mut self, apply: impl FnOnce(&mut Self) -> Result) -> Result {
        let Some(path) = self.path.clone() else {
            return apply(self);
        };
        #[cfg(windows)]
        let _guard = lock(&path)?;
        #[cfg(not(windows))]
        let _guard = {
            static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
            LOCK.lock().map_err(|_| WRITE_ERROR)?
        };
        let mut updated = Self {
            path: Some(path.clone()),
            ..Default::default()
        };
        updated.refresh()?;
        if let Err(e) = apply(&mut updated) {
            self.refresh()?;
            return Err(e);
        }
        updated.persist(&path)?;
        *self = updated;
        Ok(())
    }

    fn next_id(&mut self) -> Result<u64> {
        self.last_id = self.last_id.checked_add(1).ok_or(INVALID)?;
        Ok(self.last_id)
    }

    pub fn add(&mut self, link: Link) -> Result {
        if !web(&link.url) {
            return Err("Сначала откройте страницу");
        }
        self.edit(|data| {
            let id = if let Some(i) = data.reading.iter().position(|e| e.link.url == link.url) {
                data.reading.remove(i).id
            } else {
                data.next_id()?
            };
            data.reading.insert(
                0,
                Article {
                    id,
                    link,
                    read: false,
                },
            );
            Ok(())
        })
    }

    pub fn mark(&mut self, id: u64, read: bool) -> Result {
        self.edit(|data| {
            data.reading
                .iter_mut()
                .find(|e| e.id == id)
                .ok_or(MISSING)?
                .read = read;
            data.reading.sort_by_key(|e| e.read);
            Ok(())
        })
    }

    pub fn remove(&mut self, id: u64) -> Result {
        self.edit(|data| {
            let i = data
                .reading
                .iter()
                .position(|e| e.id == id)
                .ok_or(MISSING)?;
            data.reading.remove(i);
            Ok(())
        })
    }

    pub fn save_set(
        &mut self,
        name: &str,
        tabs: &[Tab],
        at: usize,
        split: Option<([usize; 2], i32)>,
    ) -> Result {
        let mut saved = Vec::new();
        let mut selected = None;
        let mut panes = [None; 2];
        for (i, t) in tabs.iter().enumerate().filter(|(_, t)| web(&t.link.url)) {
            if i == at {
                selected = Some(saved.len())
            }
            if let Some((ids, _)) = split {
                if let Some(side) = ids.iter().position(|&id| id == t.id) {
                    panes[side] = Some(saved.len());
                }
            }
            saved.push(SavedTab {
                link: t.link.clone(),
                pinned: t.pinned,
                muted: t.muted,
                zoom: t.zoom,
                group: None,
            });
        }
        if saved.is_empty() {
            return Err("Нет открытых сайтов для сохранения");
        }
        let split = split.and_then(|(_, ratio)| {
            let pair = [panes[0]?, panes[1]?];
            pair.contains(&selected?)
                .then_some((pair, ratio.clamp(20, 80)))
        });
        let selected = selected.unwrap_or(0);
        let name = clean(name);
        let name = [
            name.trim(),
            saved[selected].link.label.trim(),
            "Набор вкладок",
        ]
        .into_iter()
        .find(|v| !v.is_empty())
        .unwrap();
        let base: String = name.chars().take(120).collect();
        self.edit(|data| {
            let names: HashSet<_> = data
                .sets
                .iter()
                .map(|set| set.name.to_lowercase())
                .collect();
            let mut name = base.clone();
            let mut n = 2;
            while names.contains(&name.to_lowercase()) {
                name = format!("{base} ({n})");
                n += 1;
            }
            let id = data.next_id()?;
            data.sets.insert(
                0,
                TabSet {
                    id,
                    name,
                    tabs: saved,
                    selected,
                    split,
                },
            );
            Ok(())
        })
    }

    pub fn remove_set(&mut self, id: u64) -> Result {
        self.edit(|data| {
            let i = data.sets.iter().position(|e| e.id == id).ok_or(MISSING)?;
            data.sets.remove(i);
            Ok(())
        })
    }
}

#[cfg(windows)]
fn lock(path: &Path) -> Result<fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    for _ in 0..20 {
        match fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .share_mode(0)
            .open(path.with_extension("lock"))
        {
            Ok(f) => return Ok(f),
            Err(e) if e.raw_os_error() == Some(32) => {
                std::thread::sleep(std::time::Duration::from_millis(10))
            }
            Err(_) => return Err(WRITE_ERROR),
        }
    }
    Err("Библиотека занята другим окном")
}

impl App {
    /// Store selected links in the regular window's library. The temporary
    /// tabs here are data for save_set, never attached to the App or WebView.
    pub(crate) fn save_imported_tabs(&mut self, plan: tab_migration::Plan) -> Result<usize> {
        if self.private || self.dir.as_os_str().is_empty() {
            return Err("Импорт вкладок доступен в обычном окне");
        }
        if plan.links.is_empty() || plan.links.len() > tab_migration::MAX_TABS ||
            plan.links.iter().any(|l| tab_migration::checked_url(&l.url).is_none()) {
            return Err("В списке нет допустимых вкладок");
        }
        let tabs: Vec<Tab> = plan.links.into_iter().enumerate().map(|(i, link)| {
            let mut tab = Tab::new(i + 1, ZOOMS[self.prefs.v[19]]);
            tab.link = link;
            tab
        }).collect();
        self.library.save_set(&plan.suggested_name, &tabs, 0, None)?;
        Ok(tabs.len())
    }
}

// Leave existing tabs open. The caller wakes the visible page or pair.
pub fn restore(a: &mut App, id: u64) -> Result {
    restore_into(a, id, false)
}

pub fn restore_new_window(a: &mut App, id: u64) -> Result {
    if a.private || a.tabs.len() != 1 || !a.home() || a.tab().pinned || a.tab().group.is_some() {
        return Err("Набору нужно отдельное пустое обычное окно");
    }
    restore_into(a, id, true)
}

fn restore_into(a: &mut App, id: u64, replace_blank: bool) -> Result {
    a.library.refresh()?;
    let set = a.library.sets.iter().find(|s| s.id == id).ok_or(MISSING)?;
    if replace_blank {
        a.tabs.clear();
    }
    let start = a.tabs.len();
    for saved in &set.tabs {
        a.next += 1;
        let mut tab = Tab::new(a.next, saved.zoom);
        tab.link = saved.link.clone();
        tab.pinned = saved.pinned;
        tab.muted = saved.muted;
        a.tabs.push(tab);
    }
    if let Some((pair, ratio)) = set.split {
        a.split = Some(pair.map(|index| a.tabs[start + index].id));
        a.ratio = ratio;
    }
    a.select(start + set.selected);
    let current = a.tab().id;
    a.tabs.sort_by_key(|t| !t.pinned);
    a.at = a.tabs.iter().position(|t| t.id == current).unwrap();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Prefs;

    fn profile() -> PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::time::{SystemTime, UNIX_EPOCH};
        // Windows may report the same timestamp in concurrent tests.
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "noivard-library-{}-{nonce}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&dir).unwrap();
        dir
    }

    fn link(n: &str) -> Link {
        Link::new(n, &format!("https://example.org/{n}"))
    }

    #[test]
    fn stale_windows_preserve_other_actions_and_do_not_undo_deletions() {
        let dir = profile();
        let mut a = Library::open(&dir, false);
        let mut b = Library::open(&dir, false);
        a.add(link("One")).unwrap();
        let one = a.reading[0].id;
        b.add(link("Two")).unwrap();
        let two = b.reading[0].id;
        a.mark(two, true).unwrap();
        assert_eq!(a.reading[0].id, one);
        assert!(a.reading[1].read);
        b.remove(one).unwrap();
        assert_eq!(a.mark(one, false), Err(MISSING));
        assert_eq!(a.reading.len(), 1);
        assert!(a.reading[0].read);
        b.add(link("Two")).unwrap();
        let reopened = Library::open(&dir, false);
        assert_eq!(reopened.reading.len(), 1);
        assert_eq!(reopened.reading[0].id, two);
        assert!(!reopened.reading[0].read);
        fs::remove_dir_all(dir).unwrap()
    }

    #[test]
    fn saved_sets_keep_order_flags_and_active_tab_without_discarding_work() {
        let dir = profile();
        let mut a = App::new(Prefs::default(), false, dir.clone());
        assert!(a.library.save_set("", &a.tabs, 0, None).is_err());
        a.add(link("One"), false);
        a.tabs[1].pinned = true;
        a.add(link("Two"), true);
        a.tabs[2].zoom = 130;
        a.tabs[2].muted = true;
        a.add(link("Three"), false);
        a.library.save_set("", &a.tabs, a.at, None).unwrap();
        a.library.save_set(" two ", &a.tabs, a.at, None).unwrap();
        let mut b = App::new(Prefs::default(), false, dir.clone());
        assert_eq!(b.library.sets[0].name, "two (2)");
        assert_eq!(b.library.sets[1].name, "Two");
        assert_eq!(b.library.sets[1].selected, 1);
        let id = b.library.sets[0].id;
        b.tabs[0].link = link("Existing");
        restore(&mut b, id).unwrap();
        let order: Vec<_> = b.tabs.iter().map(|t| t.link.label.as_str()).collect();
        assert_eq!(order, ["One", "Existing", "Two", "Three"]);
        assert!(b.tabs[0].pinned);
        assert_eq!(b.tab().link, link("Two"));
        assert_eq!(b.tab().zoom, 130);
        assert!(b.tab().muted);
        assert!(b.tabs.iter().all(|t| !t.live));
        assert_eq!(b.tabs.iter().map(|t| t.id).collect::<HashSet<_>>().len(), 4);
        a.library.remove_set(id).unwrap();
        assert_eq!(restore(&mut b, id), Err(MISSING));
        assert_eq!(b.tabs.len(), 4);
        fs::remove_dir_all(dir).unwrap()
    }

    #[test]
    fn saved_split_maps_filtered_indices_to_fresh_ids_before_pinning() {
        let dir = profile();
        let mut a = App::new(Prefs::default(), false, dir.clone());
        a.add(link("Right"), true);
        a.tabs[1].pinned = true;
        a.add(Link::new("Blank", ""), false);
        a.add(link("Left"), false);
        let pair = [a.tabs[3].id, a.tabs[1].id];
        a.library
            .save_set("Pair", &a.tabs, a.at, Some((pair, 37)))
            .unwrap();
        let mut b = App::new(Prefs::default(), false, dir.clone());
        b.add(link("Existing"), true);
        let set = &b.library.sets[0];
        assert_eq!(set.split, Some(([1, 0], 37)));
        let id = set.id;
        let previous = b.next;
        restore(&mut b, id).unwrap();
        let ids = b.split.unwrap();
        assert!(ids.iter().all(|id| *id > previous));
        assert!(b.tabs[0].pinned);
        assert_eq!(b.tabs[0].id, ids[1]);
        assert_eq!(b.tab().id, ids[1]);
        assert_eq!(b.tabs.last().unwrap().id, ids[0]);
        assert_eq!(b.tabs.last().unwrap().link, link("Left"));
        assert_eq!(b.ratio, 37);
        fs::remove_dir_all(dir).unwrap()
    }

    #[test]
    fn legacy_or_invalid_split_metadata_does_not_prevent_reopening_tabs() {
        let mut data = json!({
            "version":1, "last_id":1, "reading":[],
            "sets":[{"id":1,"name":"Legacy","selected":0,"tabs":[
                {"url":"https://example.org/", "label":"One", "pinned":false, "muted":false, "zoom":100}
            ]}]
        });
        assert_eq!(Library::decode(&data).unwrap().sets[0].split, None);
        data["sets"][0]["split"] = json!({"left":0,"right":99,"ratio":50});
        assert_eq!(Library::decode(&data).unwrap().sets[0].split, None);
    }

    #[test]
    fn ordinary_sets_ignore_missing_or_background_pairs_and_preserve_existing_split() {
        let mut a = App::new(Prefs::default(), true, PathBuf::new());
        a.add(link("Left"), true);
        a.add(link("Right"), false);
        a.add(link("Other"), false);
        let pair = [a.tabs[1].id, a.tabs[2].id];
        for (at, ids) in [
            (0, pair),
            (3, pair),
            (1, [pair[0], a.tabs[0].id]),
            (1, [pair[0]; 2]),
        ] {
            a.library
                .save_set("Ordinary", &a.tabs, at, Some((ids, 44)))
                .unwrap();
            assert!(a.library.sets[0].split.is_none());
        }
        a.split = Some(pair);
        a.ratio = 65;
        let id = a.library.sets[0].id;
        restore(&mut a, id).unwrap();
        assert_eq!(a.split, Some(pair));
        assert_eq!(a.ratio, 65);
        assert_eq!(a.tab().link, link("Left"));
    }

    #[test]
    fn private_library_is_usable_and_never_reads_or_writes_profile() {
        let dir = profile();
        Library::open(&dir, false).add(link("Public")).unwrap();
        let file = dir.join("library.json");
        let bytes = fs::read(&file).unwrap();
        let mut a = App::new(Prefs::default(), true, dir.clone());
        assert!(a.library.reading.is_empty());
        a.add(link("Secret"), true);
        a.library.add(a.tab().link.clone()).unwrap();
        a.library.save_set("", &a.tabs, a.at, None).unwrap();
        let id = a.library.sets[0].id;
        restore(&mut a, id).unwrap();
        assert_eq!(a.tab().link, link("Secret"));
        assert_eq!(fs::read(file).unwrap(), bytes);
        fs::remove_dir_all(dir).unwrap()
    }

    #[test]
    fn failed_write_keeps_existing_entries_in_memory_and_on_disk() {
        let dir = profile();
        let mut a = Library::open(&dir, false);
        a.add(link("Saved")).unwrap();
        fs::create_dir(dir.join("library.tmp")).unwrap();
        assert_eq!(a.remove(a.reading[0].id), Err(WRITE_ERROR));
        assert_eq!(a.reading[0].link, link("Saved"));
        assert_eq!(Library::open(&dir, false).reading[0].link, link("Saved"));
        fs::remove_dir_all(dir).unwrap()
    }

    #[test]
    fn invalid_library_is_not_silently_overwritten() {
        let dir = profile();
        let file = dir.join("library.json");
        let broken=br#"{"version":1,"last_id":1,"sets":[],"reading":[{"id":1,"url":"file:///bad","label":"Unsafe","read":false}]}"#;
        fs::write(&file, broken).unwrap();
        let mut a = Library::open(&dir, false);
        assert!(a.reading.is_empty());
        assert_eq!(a.add(link("New")), Err(INVALID));
        assert_eq!(fs::read(file).unwrap(), broken);
        fs::remove_dir_all(dir).unwrap()
    }
}
