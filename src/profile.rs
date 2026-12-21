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
            && self.layout == old.layout
            && self.v[1] == 1
        {
            self.recent = other.recent;
            self.session = other.session;
            self.selected = other.selected;
            self.tab_flags = other.tab_flags;
            self.tab_zoom = other.tab_zoom;
            self.layout = other.layout;
        }
        if self.v[1] != 1 {
            self.take_tabs(Prefs::default());
        }
        if self.v[14] == 0 {
            self.recent.clear();
        }
        merge_links(&mut self.stars, &old.stars, other.stars);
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
fn lock(dir: &Path) -> io::Result<fs::File> {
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
    pub(super) fn persist(&mut self) -> io::Result<()> {
        #[cfg(windows)]
        let _guard = lock(&self.dir)?;
        let path = self.dir.join("profile.txt");
        let mut changed_on_disk = false;
        if path.try_exists()? {
            let disk = Prefs::load(&self.dir)?;
            if disk != self.baseline {
                changed_on_disk = true;
                self.prefs.merge(&self.baseline, disk)
            }
        }
        if changed_on_disk || self.prefs != self.baseline || !path.exists() {
            session::atomic(&path, self.prefs.encode().as_bytes())?;
        }
        self.baseline = self.prefs.clone();
        Ok(())
    }
}
