use super::*;
use std::{collections::HashMap, io, path::Path};

impl Prefs {
    // Prefer a native profile. Import the 0.2 JSON only on first launch.
    pub(super) fn load(dir: &Path) -> io::Result<Self> {
        Self::load_with_theme(dir, || {
            use io::Read;
            let hint = std::env::current_exe()
                .ok()?
                .with_file_name("initial-theme.txt");
            let mut name = String::new();
            fs::File::open(hint)
                .ok()?
                .take(8)
                .read_to_string(&mut name)
                .ok()?;
            Some(name)
        })
    }
    // The installer's choice is a default, never an override or a profile write.
    pub(super) fn load_with_theme(
        dir: &Path,
        hint: impl FnOnce() -> Option<String>,
    ) -> io::Result<Self> {
        let mut prefs = Self::load_flat(dir, hint)?;
        match bookmark_tree::load(dir) {
            Ok(tree) => prefs.bookmark_tree = tree,
            Err(_) => prefs.bookmark_tree_unavailable = true,
        }
        Ok(prefs)
    }
    pub(super) fn load_flat(dir: &Path, hint: impl FnOnce() -> Option<String>) -> io::Result<Self> {
        match fs::read_to_string(dir.join("profile.txt")) {
            Ok(s) if s.starts_with("NOIVARD4\n") || s.starts_with("VALE3\n") => {
                return Ok(Self::decode(&s))
            }
            Ok(_) => return Err(io::ErrorKind::InvalidData.into()),
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            Err(_) => {}
        }
        let mut p = Self::default();
        let data = match fs::read(dir.join("preferences.json")) {
            Ok(v) => v,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                // Preview starts compact on a new profile only. Existing
                // installed and Preview settings retain their chosen density.
                if cfg!(feature = "preview") {
                    p.v[7] = 1;
                }
                p.v[6] = match hint().as_deref() {
                    Some("ice") => 0,
                    Some("ember") => 1,
                    Some("mono") => 2,
                    _ => p.v[6],
                };
                return Ok(p);
            }
            Err(e) => return Err(e),
        };
        let v: serde_json::Value = serde_json::from_slice(&data)?;
        p.v[40] = 0; // The legacy JSON profile predates the wide board.
        for (key, list, limit) in [
            ("pins", &mut p.pins, super::MAX_PINS),
            ("stars", &mut p.stars, usize::MAX),
            ("history", &mut p.history, 500),
        ] {
            if let Some(items) = v[key].as_array() {
                *list = items
                    .iter()
                    .filter_map(|item| {
                        let u = item["url"].as_str()?;
                        web(u).then(|| Link::new(item["title"].as_str().unwrap_or(u), u))
                    })
                    .take(limit)
                    .collect()
            }
        }
        p.v[0] = ENGINES
            .iter()
            .position(|name| v["search"] == *name)
            .unwrap_or(0);
        p.v[6] = match v["theme"].as_str() {
            Some("ice") => 0,
            Some("ember") => 1,
            _ => 2,
        };
        p.v[14] = v["remember"].as_bool().unwrap_or(true) as usize;
        p.v[15] = v["protect"].as_bool().unwrap_or(true) as usize;
        Ok(p)
    }
    fn merge(&mut self, old: &Self, mut other: Self) {
        for (i, v) in self.v.iter_mut().enumerate() {
            if *v == old.v[i] {
                *v = other.v[i]
            }
        }
        for added in self.blocked_domains.difference(&old.blocked_domains) {
            other.blocked_domains.insert(added.clone());
        }
        for removed in old.blocked_domains.difference(&self.blocked_domains) {
            other.blocked_domains.remove(removed);
        }
        self.blocked_domains = other.blocked_domains;
        for added in self.exceptions.difference(&old.exceptions) {
            other.exceptions.insert(added.clone());
        }
        for removed in old.exceptions.difference(&self.exceptions) {
            other.exceptions.remove(removed);
        }
        self.exceptions = other.exceptions;
        if self.folder == old.folder {
            self.folder = other.folder
        }
        if self.home == old.home {
            self.home = other.home
        }
        if self.wallpaper == old.wallpaper {
            self.wallpaper = other.wallpaper;
        }
        if self.pins == old.pins {
            self.pins = other.pins
        }
        if self.session == old.session
            && self.recent == old.recent
            && self.selected == old.selected
            && self.tab_flags == old.tab_flags
            && self.tab_zoom == old.tab_zoom
            && self.tab_groups == old.tab_groups
            && self.layout == old.layout
        {
            self.recent = other.recent;
            self.session = other.session;
            self.selected = other.selected;
            self.tab_flags = other.tab_flags;
            self.tab_zoom = other.tab_zoom;
            self.tab_groups = other.tab_groups;
            self.layout = other.layout;
        }
        if self.v[14] == 0 {
            self.recent.clear();
        }
        // Flat/manual and imported root entries use separate files. Resolve
        // any race between the two sources in favor of the saved root record;
        // the same URL inside another folder is a distinct placement.
        let saved_flat: std::collections::HashSet<_> = other
            .stars
            .iter()
            .filter_map(|link| bookmark_import::key(&link.url))
            .collect();
        let saved_tree: std::collections::HashSet<_> = other
            .bookmark_tree
            .iter()
            .filter_map(bookmark_tree::Entry::link)
            .filter_map(|link| bookmark_import::key(&link.url))
            .collect();
        merge_links(&mut self.stars, &old.stars, other.stars);
        if !other.bookmark_tree_unavailable {
            bookmark_tree::merge_edits(
                &mut self.bookmark_tree,
                &old.bookmark_tree,
                other.bookmark_tree,
            );
            let imported: std::collections::HashSet<_> = self
                .bookmark_tree
                .iter()
                .filter_map(bookmark_tree::Entry::link)
                .filter_map(|link| bookmark_import::key(&link.url))
                .collect();
            self.stars.retain(|link| {
                !bookmark_import::key(&link.url).is_some_and(|k| {
                    imported.contains(&k) && saved_tree.contains(&k) && !saved_flat.contains(&k)
                })
            });
            let flat: std::collections::HashSet<_> = self
                .stars
                .iter()
                .filter_map(|link| bookmark_import::key(&link.url))
                .collect();
            self.bookmark_tree.retain(|entry| {
                !entry
                    .link()
                    .and_then(|link| bookmark_import::key(&link.url))
                    .is_some_and(|k| flat.contains(&k))
            });
        }
        self.bookmark_tree_unavailable = other.bookmark_tree_unavailable;
        merge_links(&mut self.history, &old.history, other.history);
        self.history.truncate(500);
    }
}
// An unchanged row in a stale window must never restore a deleted bookmark or visit.
fn merge_links(local: &mut Vec<Link>, old: &[Link], disk: Vec<Link>) {
    if *local == old {
        *local = disk;
        return;
    }
    if disk == old {
        return;
    }
    let seen: HashMap<_, _> = old.iter().map(|l| (&l.url, l)).collect();
    let present: HashMap<_, _> = local.iter().map(|l| (&l.url, l)).collect();
    let mut merged: Vec<_> = local
        .iter()
        .filter(|l| !seen.contains_key(&l.url))
        .cloned()
        .collect();
    merged.extend(
        disk.into_iter()
            .filter_map(|l| match (seen.get(&l.url), present.get(&l.url)) {
                // Keep a local rename when another window added unrelated links.
                // A concurrent removal or edit on disk takes precedence.
                (Some(&before), Some(&here)) if before == &l && before != here => {
                    Some(here.clone())
                }
                (Some(_), Some(_)) | (None, None) => Some(l),
                _ => None,
            }),
    );
    *local = merged
}

#[cfg(windows)]
pub(super) fn lock(dir: &Path) -> io::Result<fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    for i in 0..20 {
        match fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .share_mode(0)
            .open(dir.join("profile.lock"))
        {
            Err(e) if e.raw_os_error() == Some(32) && i < 19 => {
                std::thread::sleep(Duration::from_millis(10))
            }
            other => return other,
        }
    }
    unreachable!()
}
impl App {
    // The save dialog and overwrite confirmation may remain open while
    // another window imports bookmarks. Export from the latest local view.
    pub(super) fn export_bookmarks(&self, path: &Path, overwrite: bool) -> io::Result<()> {
        let (stars, tree) = self.current_bookmarks()?;
        bookmark_tree::export_to(path, &stars, &tree, overwrite)
    }
    pub(super) fn current_bookmarks(&self) -> io::Result<(Vec<Link>, Vec<bookmark_tree::Entry>)> {
        if self.private || self.dir.as_os_str().is_empty() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        #[cfg(windows)]
        let _guard = lock(&self.dir)?;
        let (next, _) = self.merged_bookmark_prefs()?;
        Ok((next.stars, next.bookmark_tree))
    }
    pub(super) fn refresh_import_preview(
        &mut self,
        plan: &mut bookmark_import::ImportPlan,
    ) -> io::Result<()> {
        if self.private || self.dir.as_os_str().is_empty() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        #[cfg(windows)]
        let _guard = lock(&self.dir)?;
        let (next, disk) = self.merged_bookmark_prefs()?;
        plan.refresh(&next.stars, &next.bookmark_tree);
        self.prefs.stars = next.stars;
        self.prefs.bookmark_tree = next.bookmark_tree;
        self.prefs.bookmark_tree_unavailable = false;
        self.baseline.stars = disk.stars;
        self.baseline.bookmark_tree = disk.bookmark_tree;
        self.baseline.bookmark_tree_unavailable = false;
        Ok(())
    }
    fn merged_bookmark_prefs(&self) -> io::Result<(Prefs, Prefs)> {
        let disk = self.disk_prefs()?;
        if disk.bookmark_tree_unavailable {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut next = self.prefs.clone();
        if disk != self.baseline {
            next.merge(&self.baseline, disk.clone());
        }
        Ok((next, disk))
    }
    // Recheck against the latest profile under the ordinary Windows writer
    // lock. A second window may add the equivalent URL while approval is open.
    // Do not claim success or leave a partially imported list on I/O failure.
    pub(super) fn save_confirmed_import(
        &mut self,
        mut plan: bookmark_import::ImportPlan,
    ) -> io::Result<bookmark_tree::ImportCounts> {
        if self.private || self.dir.as_os_str().is_empty() {
            return Err(io::Error::from(io::ErrorKind::PermissionDenied));
        }
        #[cfg(windows)]
        let _guard = lock(&self.dir)?;
        let (next, disk) = self.merged_bookmark_prefs()?;
        plan.refresh(&next.stars, &next.bookmark_tree);
        let added = plan.counts;
        if !added.empty() {
            bookmark_tree::save(&self.dir, &plan.entries)?;
        }
        // Sync the merged view even when a second window already imported
        // every new entry. Keep unrelated unsaved choices outside baseline.
        self.prefs.bookmark_tree = plan.entries;
        self.prefs.stars = next.stars;
        self.prefs.bookmark_tree_unavailable = false;
        self.baseline.stars = disk.stars;
        self.baseline.bookmark_tree = if added.empty() {
            disk.bookmark_tree
        } else {
            self.prefs.bookmark_tree.clone()
        };
        self.baseline.bookmark_tree_unavailable = false;
        Ok(added)
    }

    // Organizer positions are snapshot-local. Refuse stale commands without
    // guessing which same-named sibling the user meant. Keep other preferences.
    pub(super) fn commit_organizer(&mut self, expected:&bookmark_manager::Snapshot, next:&bookmark_manager::Snapshot) -> Result<(), &'static str>{
        use bookmark_manager::{SAVE, STALE};
        if self.private || self.dir.as_os_str().is_empty() {return Err(bookmark_manager::PRIVATE)}
        #[cfg(windows)]
        let _guard = lock(&self.dir).map_err(|_|SAVE)?;
        let mut disk=self.disk_prefs().map_err(|_|SAVE)?;
        if disk.bookmark_tree_unavailable{return Err("Файл папок недоступен")}
        if !expected.matches(&disk) || !expected.matches(&self.prefs) {
            let (fresh,latest)=self.merged_bookmark_prefs().map_err(|_|SAVE)?;
            self.prefs.stars=fresh.stars;self.prefs.bookmark_tree=fresh.bookmark_tree;
            self.baseline.stars=latest.stars;self.baseline.bookmark_tree=latest.bookmark_tree;
            return Err(STALE)
        }
        let flat_changed=next.flat!=expected.flat;
        let tree_changed=next.tree!=expected.tree;
        let path=self.dir.join("profile.txt");
        let original=disk.encode();
        disk.stars=next.flat.clone();
        // When crossing the two legacy stores, persist the destination before
        // removing the source. Even a crash between writes can only duplicate a
        // placement. Roll the additive write back on an ordinary I/O error.
        let flat_first=flat_changed && next.flat.len()>expected.flat.len();
        if flat_first {session::atomic(&path,disk.encode().as_bytes()).map_err(|_|SAVE)?;}
        if tree_changed {
            if bookmark_tree::save(&self.dir,&next.tree).is_err(){
                if flat_first{let _=session::atomic(&path,original.as_bytes());}return Err(SAVE)
            }
        }
        if flat_changed && !flat_first && session::atomic(&path,disk.encode().as_bytes()).is_err(){
            if tree_changed{let _=bookmark_tree::save(&self.dir,&expected.tree);} return Err(SAVE)
        }
        self.prefs.stars=next.flat.clone();self.prefs.bookmark_tree=next.tree.clone();
        self.baseline.stars=next.flat.clone();self.baseline.bookmark_tree=next.tree.clone();
        Ok(())
    }

    // Apply only previewed fields against the newest file under the ordinary
    // profile lock. Do not commit stale tabs, credentials or other pending UI
    // edits by writing a full in-memory profile snapshot.
    pub(crate) fn save_imported_prefs(
        &mut self, plan: &prefs_migration::ImportPlan,
    ) -> Result<usize, &'static str> {
        const FAILED: &str = "Не удалось сохранить настройки NOIVARD";
        if self.private || self.dir.as_os_str().is_empty() {
            return Err("Импорт настроек доступен в обычном окне");
        }
        #[cfg(windows)]
        let _guard = lock(&self.dir).map_err(|_| FAILED)?;
        let disk = self.disk_prefs().map_err(|_| FAILED)?;
        let mut next = disk.clone();
        let n = plan.apply(&mut next)?;
        // An unpersisted same-window change to a previewed field also
        // invalidates the plan; unrelated changes are left on both sides.
        let mut local = self.prefs.clone();
        plan.apply(&mut local)?;
        if n == 0 {
            return Ok(0);
        }
        session::atomic(&self.dir.join("profile.txt"), next.encode().as_bytes())
            .map_err(|_| FAILED)?;
        for (i, (&before, &after)) in disk.v.iter().zip(&next.v).enumerate() {
            if before != after {
                self.prefs.v[i] = local.v[i];
                self.baseline.v[i] = after;
            }
        }
        if disk.home != next.home {
            self.prefs.home = local.home;
            self.baseline.home = next.home;
        }
        Ok(n)
    }

    pub(crate) fn disk_prefs(&self) -> io::Result<Prefs> {
        if self.dir.join("profile.txt").try_exists()? {
            return Prefs::load(&self.dir);
        }
        let mut disk = self.baseline.clone();
        if self.dir.join(bookmark_tree::FILE).try_exists()? {
            match bookmark_tree::load(&self.dir) {
                Ok(t) => {
                    disk.bookmark_tree = t;
                    disk.bookmark_tree_unavailable = false;
                }
                Err(_) => disk.bookmark_tree_unavailable = true,
            }
        }
        Ok(disk)
    }

    pub(crate) fn pin_page_to_tableau(&mut self, target: &page_menu::Target) -> Result<(), &'static str> {
        const WRITE_FAILED: &str = "Не удалось сохранить ярлык";
        if self.private || self.dir.as_os_str().is_empty() || !target.matches(self) || !page_menu::tableau_url(&target.url) {
            return Err("Эту страницу нельзя добавить на Табло");
        }
        let label = self.tab().link.label.trim();
        let url = &target.url;
        let link = Link::new(if label.is_empty() { host(url).unwrap_or("Сайт") } else { label }, url);
        #[cfg(windows)]
        let _guard = lock(&self.dir).map_err(|_| WRITE_FAILED)?;
        // Other windows can already have filled the board or changed its
        // order. Read/validate/append under one profile lock; never overwrite
        // their tile edits from this frame's stale prefs.
        let mut disk = self.disk_prefs().map_err(|_| WRITE_FAILED)?;
        let result = if page_menu::already_on_tableau(&disk, url) { Err("Такая ссылка уже есть") }
            else { disk.pin(link, None) };
        if result.is_ok() {
            session::atomic(&self.dir.join("profile.txt"), disk.encode().as_bytes()).map_err(|_| WRITE_FAILED)?;
        }
        self.prefs.pins.clone_from(&disk.pins);
        self.baseline.pins = disk.pins;
        if result.is_ok() || self.prefs.v[9] == self.baseline.v[9] {
            self.prefs.v[9] = disk.v[9];
            self.baseline.v[9] = disk.v[9];
        }
        result
    }
    pub(super) fn persist(&mut self) -> io::Result<()> {
        self.persist_with_tabs(None)
    }

    pub(super) fn persist_with_tabs(&mut self, closed: Option<bool>) -> io::Result<()> {
        if self.private {
            return Ok(());
        }
        #[cfg(windows)]
        let _guard = lock(&self.dir)?;
        let path = self.dir.join("profile.txt");
        let mut next = self.prefs.clone();
        let disk = self.disk_prefs()?;
        let changed = disk != self.baseline;
        let history_was_enabled = disk.v[14] != 0;
        let saved_tree = disk.bookmark_tree.clone();
        let tree_changed_elsewhere = disk.bookmark_tree_unavailable || saved_tree != self.baseline.bookmark_tree;
        let nested_edits_dropped = tree_changed_elsewhere &&
            !next.bookmark_tree.iter().filter(|e|e.folder().is_some())
                .eq(self.baseline.bookmark_tree.iter().filter(|e|e.folder().is_some()));
        if tree_changed_elsewhere {
            // A form/undo may retain a path even after an autosave refreshes
            // the baseline. Do not silently retarget it to a new same-name folder.
            if self.page==Some(ADD) && self.from==Some(BOOK) &&
                (self.bookmark_target.as_ref().is_some_and(|l|!l.dir.is_empty()) ||
                    (self.bookmark_edit.is_none() && !self.bookmark_dir.is_empty())) {
                self.bookmark_edit_stale=true;
            }
            if self.bookmark_undo.as_ref().is_some_and(|(l,_)|!l.dir.is_empty()) {self.bookmark_undo=None;}
        }
        if changed {
            next.merge(&self.baseline, disk);
        }
        // Settings and tab history must agree under the same writer lock.
        // A stale normal window cannot bring back historical copies after
        // another window switches history off.
        let remember = history_was_enabled && next.v[14] != 0;
        if !remember {
            next.recent.clear();
            recovery::forget_previous_locked(&self.dir)?;
        }
        if let Some(closed) = closed {
            recovery::checkpoint_locked(&self.dir, &next, closed, remember, self.recovery_ungroup_pending)?;
        }
        if !next.bookmark_tree_unavailable && next.bookmark_tree != saved_tree {
            bookmark_tree::save(&self.dir, &next.bookmark_tree)?;
        }
        if changed || next != self.baseline || !path.exists() {
            session::atomic(&path, next.encode().as_bytes())?;
        }
        self.prefs = next;
        self.baseline = self.prefs.clone();
        if nested_edits_dropped {
            self.note("Папки изменились в другом окне. Повторите действие.");
        }
        if self.prefs.v[14] == 0 {
            self.closed.clear();
        }
        Ok(())
    }
}
