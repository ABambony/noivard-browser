//! Only tab state is handed to the new executable. Never import preferences
//! from a restart file or accept a path from the command line.
use super::*;
use std::{
    io::{self, Write},
    path::Path,
};

pub fn atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&temp)?;
    let result = (|| {
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        replace_synced(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
// Publish the flushed temporary file in the same directory without a delete-then-rename gap.
#[cfg(windows)]
fn replace_synced(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
    }
    let wide = |p: &Path| {
        p.as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>()
    };
    let (from, to) = (wide(from), wide(to));
    // MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 1 | 8) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
#[cfg(not(windows))]
fn replace_synced(from: &Path, to: &Path) -> io::Result<()> {
    fs::rename(from, to)?;
    let parent = to
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::File::open(parent)?.sync_all()
}
impl Prefs {
    pub fn take_tabs(&mut self, p: Self) {
        self.session = p.session;
        self.layout = p.layout;
        self.selected = p.selected;
        self.tab_zoom = p.tab_zoom;
        self.tab_flags = p.tab_flags;
        self.tab_groups = p.tab_groups;
        self.recent = p.recent;
    }
}
pub fn restart_path(dir: &Path, group: u32, pid: u32) -> PathBuf {
    dir.join(format!("restart-{group}-{pid}.tabs"))
}
impl App {
    pub fn stage_restart(&mut self, group: u32) -> io::Result<()> {
        if self.private || self.downloads.iter().any(|d| d.active()) {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        self.checkpoint()?;
        let mut p = Prefs::default();
        p.v = self.prefs.v;
        self.capture_tabs(&mut p, false);
        let mut data = format!("NOIVARD4\nS\t1\nA\t{}\n", p.selected);
        p.encode_tabs(&mut data);
        data += "END\n";
        if data.len() > 32 * 1024 * 1024 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        atomic(
            &restart_path(&self.dir, group, std::process::id()),
            data.as_bytes(),
        )
    }
    pub fn resume(prefs: Prefs, dir: PathBuf, group: u32, pid: u32) -> io::Result<Self> {
        let path = restart_path(&dir, group, pid);
        let meta = fs::symlink_metadata(&path)?;
        if !meta.is_file() || meta.len() > 32 * 1024 * 1024 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let data = fs::read_to_string(&path)?;
        if !data.starts_with("NOIVARD4\nS\t1\n") || !data.ends_with("\nEND\n") {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let tabs = Prefs::decode(&data);
        if tabs.session.is_empty() || tabs.selected >= tabs.session.len() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut startup = prefs.clone();
        startup.take_tabs(tabs);
        let mut a = Self::new(startup, false, dir);
        a.prefs = prefs.clone();
        a.baseline = prefs;
        fs::remove_file(path)?;
        Ok(a)
    }
}
pub fn siblings(dir: &Path, group: u32) -> Vec<u32> {
    let prefix = format!("restart-{group}-");
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| {
            let name = f.file_name();
            let pid = name
                .to_str()?
                .strip_prefix(&prefix)?
                .strip_suffix(".tabs")?
                .parse::<u32>()
                .ok()?;
            (pid != group && pid != 0).then_some(pid)
        })
        .collect()
}
pub fn prune(dir: &Path) {
    for f in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = f.file_name();
        let Some((a, b)) = name
            .to_str()
            .and_then(|s| s.strip_prefix("restart-"))
            .and_then(|s| s.strip_suffix(".tabs"))
            .and_then(|s| s.split_once('-'))
        else {
            continue;
        };
        if a.parse::<u32>().is_ok()
            && b.parse::<u32>().is_ok()
            && f.metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|m| m.elapsed().ok())
                .is_some_and(|d| d.as_secs() > 86400)
        {
            let _ = fs::remove_file(f.path());
        }
    }
}
