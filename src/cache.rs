//! WebView2 owns HTTP validation, storage and eviction. Never copy page
//! responses or delete Chromium's live cache files ourselves.
use super::*;
use std::{io, path::Path, sync::mpsc, thread, time::SystemTime};

pub fn arguments(existing: &str, mode: usize) -> String {
    let size = match mode {
        1 => 128,
        2 => 512,
        3 => 1024,
        4 => 2048,
        _ => return existing.into(),
    };
    if existing
        .split_whitespace()
        .any(|f| f.split('=').next() == Some("--disk-cache-size"))
    {
        return existing.into();
    }
    format!(
        "{} --disk-cache-size={}",
        existing,
        size as u64 * 1024 * 1024
    )
    .trim()
    .to_owned()
}
const MAX_ICON: usize = 64 * 1024;
const MAX_FILES: usize = 128;
const TTL: Duration = Duration::from_secs(30 * 86400);

fn folder(dir: &Path) -> PathBuf {
    dir.join("SiteIcons")
}
fn files(dir: &Path) -> Vec<(SystemTime, PathBuf)> {
    let mut list: Vec<_> = fs::read_dir(folder(dir))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name();
            let stem = name.to_str()?.strip_suffix(".icon")?;
            if stem.len() != 16
                || !stem.bytes().all(|c| c.is_ascii_hexdigit())
                || !e.file_type().ok()?.is_file()
            {
                return None;
            }
            Some((e.metadata().ok()?.modified().ok()?, e.path()))
        })
        .collect();
    list.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    list
}
fn read(path: &Path) -> Option<(String, Vec<u8>)> {
    use std::io::Read;
    let mut buf = Vec::new();
    fs::File::open(path)
        .ok()?
        .take((MAX_ICON + 1026) as u64)
        .read_to_end(&mut buf)
        .ok()?;
    let n = buf.iter().position(|&b| b == b'\n')?;
    if n > 1024 {
        return None;
    }
    let origin = std::str::from_utf8(&buf[..n]).ok()?;
    let png = &buf[n + 1..];
    (icon_origin(origin) == Some(origin) && png.len() <= MAX_ICON && valid_icon(png))
        .then(|| (origin.to_owned(), png.to_vec()))
}
fn put(dir: &Path, origin: &str, png: &[u8]) -> io::Result<()> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    if origin.len() > 1024
        || icon_origin(origin) != Some(origin)
        || png.len() > MAX_ICON
        || !valid_icon(png)
    {
        return Ok(());
    }
    let mut hash = DefaultHasher::new();
    origin.hash(&mut hash);
    let path = folder(dir).join(format!("{:016x}.icon", hash.finish()));
    let data = [origin.as_bytes(), b"\n", png].concat();
    if fs::metadata(&path).is_ok_and(|m| m.len() == data.len() as u64)
        && fs::read(&path).ok().as_ref() == Some(&data)
    {
        return Ok(());
    }
    fs::create_dir_all(folder(dir))?;
    session::atomic(&path, &data)?;
    for (_, path) in files(dir).into_iter().skip(MAX_FILES) {
        let _ = fs::remove_file(path);
    }
    Ok(())
}
fn size(path: &Path, depth: usize) -> u64 {
    if depth == 0 {
        return 0;
    }
    let Ok(m) = fs::symlink_metadata(path) else {
        return 0;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return 0;
        }
    }
    if m.is_symlink() {
        return 0;
    }
    if m.is_file() {
        return m.len();
    }
    fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| size(&e.path(), depth - 1))
        .sum()
}
pub enum Task {
    Put(String, Vec<u8>),
    Measure,
    Clear,
}
pub enum ResultItem {
    Icons(Vec<(String, Vec<u8>)>),
    Size(String),
}
pub struct Worker {
    pub tx: mpsc::Sender<Task>,
    pub rx: mpsc::Receiver<ResultItem>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Worker {
    pub fn start(a: &App) -> Option<Self> {
        if a.private || a.dir.as_os_str().is_empty() {
            return None;
        }
        let dir = a.dir.clone();
        let enabled = a.prefs.v[14] != 0;
        let (tx, requests) = mpsc::channel();
        let (out, rx) = mpsc::channel();
        let worker = thread::spawn(move || {
            let mut icons = Vec::new();
            for (i, (time, path)) in files(&dir).into_iter().enumerate() {
                if enabled && i < MAX_FILES && time.elapsed().is_ok_and(|age| age < TTL) {
                    if let Some(item) = read(&path) {
                        icons.push(item);
                        continue;
                    }
                }
                let _ = fs::remove_file(path);
            }
            let _ = out.send(ResultItem::Icons(icons));
            for task in requests {
                match task {
                    Task::Put(origin, png) => {
                        let _ = put(&dir, &origin, &png);
                    }
                    Task::Clear => {
                        for (_, path) in files(&dir) {
                            let _ = fs::remove_file(path);
                        }
                    }
                    Task::Measure => {
                        let bytes = size(&dir.join("Web/EBWebView/Default/Cache"), 6)
                            + size(&folder(&dir), 2);
                        let _ = out.send(ResultItem::Size(downloads::bytes(bytes)));
                    }
                }
            }
        });
        Some(Self {
            tx,
            rx,
            worker: Some(worker),
        })
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        let (unused, _) = mpsc::channel();
        drop(std::mem::replace(&mut self.tx, unused));
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flags_preserve_host_settings() {
        assert_eq!(arguments("--x", 2), "--x --disk-cache-size=536870912");
        assert_eq!(arguments("--x", 0), "--x");
        assert_eq!(
            arguments("--disk-cache-size=123", 4),
            "--disk-cache-size=123"
        );
    }
    #[test]
    fn icons_are_limited_origin_scoped_and_private_safe() {
        let dir = crate::tests::test_dir("icons");
        let png = include_bytes!("../assets/mark.png");
        assert!(valid_icon(png));
        let mut blob = png[..24].to_vec();
        blob.extend_from_slice(&png[24..png.len().min(MAX_ICON)]);
        put(&dir, "https://host.org:9000", &blob).unwrap();
        put(&dir, "https://host.org:9000/path", &blob).unwrap();
        put(&dir, "http://host.org", b"invalid").unwrap();
        assert_eq!(files(&dir).len(), 1);
        let a = App::new(Prefs::default(), true, dir.clone());
        assert!(Worker::start(&a).is_none());
        let a = App::new(Prefs::default(), false, dir.clone());
        let w = Worker::start(&a).unwrap();
        match w.rx.recv().unwrap() {
            ResultItem::Icons(icons) => {
                assert_eq!(icons, vec![("https://host.org:9000".into(), blob)])
            }
            _ => panic!(),
        }
        w.tx.send(Task::Clear).unwrap();
        drop(w);
        assert!(files(&dir).is_empty());
        fs::remove_dir_all(dir).unwrap();
    }
}
