use std::{
    fs, io,
    path::Path,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Running,
    Paused,
    Done,
    Cancelled,
    Error(i32),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Command {
    Pause,
    Resume,
    Cancel,
    Reveal,
    Forget,
    Clear,
}

pub struct Entry {
    pub id: u64,
    pub tab: usize,
    pub path: String,
    pub received: u64,
    pub total: u64,
    pub state: State,
    pub resumable: bool,
    pub speed: u64,
    sample: (Instant, u64),
}
pub const FILTERS: [&str; 4] = ["Все файлы", "Активные", "Сохранённые", "Прерванные"];
impl Entry {
    pub fn matches(&self, filter: usize, q: &str) -> bool {
        (match filter {
            1 => self.active(),
            2 => self.state == State::Done,
            3 => !self.active() && self.state != State::Done,
            _ => true,
        }) && (q.is_empty() || self.path.to_lowercase().contains(q))
    }
    pub fn new(tab: usize, path: String) -> Self {
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        Self {
            id,
            tab,
            path,
            received: 0,
            total: 0,
            state: State::Running,
            resumable: false,
            speed: 0,
            sample: (Instant::now(), 0),
        }
    }
    pub fn active(&self) -> bool {
        self.state == State::Running || self.resumable
    }
    pub fn update(&mut self, state: State, can_resume: bool, received: u64, total: u64) {
        self.state = state;
        self.resumable = can_resume && matches!(state, State::Error(_) | State::Paused);
        self.total = total;
        self.received = received;
        let elapsed = self.sample.0.elapsed().as_secs_f64();
        if state != State::Running || elapsed >= 0.5 {
            self.speed = if state == State::Running {
                (received.saturating_sub(self.sample.1) as f64 / elapsed) as u64
            } else {
                0
            };
            self.sample = (Instant::now(), received);
        }
    }
    pub fn actions(&self) -> (Option<Command>, Command) {
        use Command::*;
        let first = match self.state {
            State::Running => Some(Pause),
            State::Done => Some(Reveal),
            _ if self.resumable => Some(Resume),
            _ => None,
        };
        (first, if self.active() { Cancel } else { Forget })
    }
    pub fn label(&self) -> String {
        use State::*;
        let size = bytes(self.received);
        let status = match self.state {
            Done => "Сохранено",
            Cancelled => "Отменено",
            Paused => "На паузе",
            Error(2) => "Нет доступа к папке",
            Error(3) => "Нет места на диске",
            Error(4) => "Слишком длинное имя",
            Error(5) => "Файл слишком большой",
            Error(6 | 8 | 9) => "Заблокировано защитой",
            Error(12..=16) => "Ошибка сети",
            Error(17..=25) => "Ошибка сервера",
            Error(_) => "Загрузка прервана",
            Running => {
                let mut text = if self.total > 0 {
                    format!(
                        "{}%  ·  {} из {}",
                        (self.received.saturating_mul(100) / self.total).min(100),
                        size,
                        bytes(self.total)
                    )
                } else {
                    format!("Загружено {size}")
                };
                if self.speed > 0 {
                    text += &format!("  ·  {}/с", bytes(self.speed));
                    if self.total > self.received {
                        let secs = (self.total - self.received).div_ceil(self.speed);
                        if secs >= 60 {
                            text += &format!("  ·  ≈ {} мин", secs.div_ceil(60));
                        } else {
                            text += &format!("  ·  ≈ {secs} с");
                        }
                    }
                }
                return text;
            }
        };
        format!("{status}  ·  {size}")
    }
}
pub fn bytes(n: u64) -> String {
    if n < 1024 {
        return format!("{n} Б");
    }
    let mut v = n as f64;
    for unit in ["КБ", "МБ", "ГБ", "ТБ"] {
        v /= 1024.;
        if v < 1024. || unit == "ТБ" {
            return format!("{v:.1} {unit}");
        }
    }
    unreachable!()
}

// One immutable record per completed file. Another window saving its profile cannot
// bring back removed entries. Never store source URLs or private downloads.
fn records(dir: &Path) -> Vec<u64> {
    let mut ids: Vec<u64> = fs::read_dir(dir.join("downloads"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| f.file_name().to_str()?.strip_suffix(".json")?.parse().ok())
        .collect();
    ids.sort_unstable_by(|a, b| b.cmp(a));
    ids
}
pub fn remember(dir: &Path, private: bool, e: &Entry) -> io::Result<()> {
    if private || e.state != State::Done || dir.as_os_str().is_empty() {
        return Ok(());
    }
    let folder = dir.join("downloads");
    fs::create_dir_all(&folder)?;
    let data = serde_json::json!({"path":e.path,"size":e.received});
    let tmp = folder.join(format!("{}.tmp", e.id));
    fs::write(&tmp, data.to_string())?;
    fs::rename(tmp, folder.join(format!("{}.json", e.id)))?;
    for id in records(dir).into_iter().skip(100) {
        forget(dir, id)?
    }
    Ok(())
}
pub fn forget(dir: &Path, id: u64) -> io::Result<()> {
    match fs::remove_file(dir.join("downloads").join(format!("{id}.json"))) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}
pub fn load(dir: &Path, private: bool) -> Vec<Entry> {
    if private || dir.as_os_str().is_empty() {
        return vec![];
    }
    records(dir)
        .into_iter()
        .take(100)
        .filter_map(|id| {
            let file = dir.join("downloads").join(format!("{id}.json"));
            if fs::metadata(&file).ok()?.len() > 256 * 1024 {
                return None;
            }
            let data: serde_json::Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
            let path = data["path"].as_str()?;
            if !Path::new(path).is_absolute() || path.contains('\0') {
                return None;
            }
            let mut e = Entry::new(0, path.into());
            e.id = id;
            let size = data["size"].as_u64()?;
            e.update(State::Done, false, size, size);
            Some(e)
        })
        .collect()
}

// The compact list only carries stable transfer IDs. A click is validated again
// against the current transfer state by Frame::transfer before it does anything.
#[path = "download_edge_mask.rs"]
pub(crate) mod edge_mask;
#[path = "download_layout.rs"]
pub(crate) mod fly_layout;
pub(crate) const RECENT_LIMIT: usize = 10;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FlyAction {
    Close,
    Full,
    Folder,
    HideSaved,
    Highlight(usize),
    Scroll(i32),
    Seek(usize),
    More(u64),
    Transfer(u64, Command),
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RecentRow {
    pub id: u64,
    pub name: String,
    pub state: State,
    pub percent: Option<u8>,
    pub status: String,
    pub compact_size: String,
    pub primary: Option<(FlyAction, &'static str)>,
    pub secondary: Option<(FlyAction, &'static str)>,
}

#[cfg(test)]
pub(crate) fn recent(entries: &[Entry], limit: usize) -> Vec<RecentRow> {
    page(entries, limit, 0, false).1
}
pub(crate) fn page(
    entries: &[Entry],
    limit: usize,
    start: usize,
    hide_saved: bool,
) -> (usize, Vec<RecentRow>) {
    let mut entries: Vec<_> = entries
        .iter()
        .filter(|e| !hide_saved || e.state != State::Done)
        .collect();
    // A running transfer should not disappear behind a newly completed record.
    entries.sort_by_key(|e| (!e.active(), std::cmp::Reverse(e.id)));
    let total = entries.len();
    let start = start.min(total.saturating_sub(limit));
    let rows = entries
        .into_iter()
        .skip(start)
        .take(limit.min(RECENT_LIMIT))
        .map(|e| {
            let name = crate::clean(e.path.rsplit(['/', '\\']).next().unwrap_or(""));
            let (first, extra) = e.actions();
            let primary = first.and_then(|cmd| {
                let label = match cmd {
                    Command::Pause => "Пауза",
                    Command::Resume => "Продолжить",
                    Command::Reveal => "Показать в папке",
                    _ => return None,
                };
                Some((FlyAction::Transfer(e.id, cmd), label))
            });
            RecentRow {
                id: e.id,
                name: if name.trim().is_empty() {
                    "Файл".into()
                } else {
                    name
                },
                state: e.state,
                percent: (e.active() && e.total != 0)
                    .then(|| ((u128::from(e.received) * 100 / u128::from(e.total)).min(100)) as u8),
                status: e.label(),
                compact_size: bytes(e.received),
                primary,
                // History management stays on the full page; the compact surface
                // offers cancel only for a live transfer, never deletes local files.
                secondary: (extra == Command::Cancel)
                    .then_some((FlyAction::Transfer(e.id, extra), "Отменить")),
            }
        })
        .collect();
    (total, rows)
}

#[cfg(test)]
mod flyout_tests {
    use super::*;
    fn entry(id: u64, state: State, resume: bool) -> Entry {
        let mut e = Entry::new(1, format!("C:\\Downloads\\Документ {id}.pdf"));
        e.id = id;
        e.update(state, resume, 80, 200);
        e
    }
    #[test]
    fn quick_list_prioritizes_active_keeps_stable_ids_and_never_executes_files() {
        let candidates = vec![
            entry(99, State::Done, false),
            entry(4, State::Paused, true),
            entry(7, State::Running, false),
            entry(22, State::Done, false),
        ];
        let rows = recent(&candidates, 12);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].name, "Документ 7.pdf");
        assert!(rows[0].status.starts_with("40%"));
        assert_eq!(
            rows[0].primary,
            Some((FlyAction::Transfer(7, Command::Pause), "Пауза"))
        );
        assert_eq!(
            rows[0].secondary,
            Some((FlyAction::Transfer(7, Command::Cancel), "Отменить"))
        );
        assert_eq!(
            rows[1].primary,
            Some((FlyAction::Transfer(4, Command::Resume), "Продолжить"))
        );
        assert_eq!(
            rows[2].primary,
            Some((FlyAction::Transfer(99, Command::Reveal), "Показать в папке"))
        );
        assert_eq!(rows[2].secondary, None);
        assert!(recent(&candidates, 0).is_empty());
    }
    #[test]
    fn compact_list_is_read_only_for_failed_files_and_displays_no_parent_paths() {
        let mut e = entry(8, State::Error(6), false);
        e.path = "/private/location/report\u{202e}.pdf".into();
        let rows = recent(&[e], 1);
        assert_eq!(rows[0].name, "report.pdf");
        assert!(rows[0].status.contains("Заблокировано защитой"));
        assert_eq!((rows[0].primary, rows[0].secondary), (None, None));
        assert!(recent(&[], RECENT_LIMIT).is_empty());
    }
}

#[cfg(test)]
mod progress_in_flyout {
    use super::*;
    #[test]
    fn unknown_size_and_finished_records_do_not_show_fake_progress() {
        let mut e = Entry::new(1, "test".into());
        e.update(State::Running, false, 17, 0);
        assert_eq!(recent(std::slice::from_ref(&e), 1)[0].percent, None);
        e.update(State::Running, false, u64::MAX, u64::MAX);
        assert_eq!(recent(std::slice::from_ref(&e), 1)[0].percent, Some(100));
        e.update(State::Done, false, 900, 1_000);
        assert_eq!(recent(&[e], 1)[0].percent, None);
    }
}

#[cfg(test)]
mod flyout_pages {
    use super::*;
    #[test]
    fn scrolling_keeps_last_entries_reachable_and_hiding_is_not_deletion() {
        let entries = (1..27)
            .map(|id| {
                let mut e = Entry::new(0, format!("doc-{id}.pdf"));
                e.id = id;
                e.update(
                    if id >= 12 {
                        State::Done
                    } else {
                        State::Running
                    },
                    false,
                    64,
                    64,
                );
                e
            })
            .collect::<Vec<_>>();
        let (total, tail) = page(&entries, 10, usize::MAX, false);
        assert_eq!(total, 26);
        assert_eq!(tail.len(), 10);
        assert_eq!(tail.last().unwrap().id, 12);
        let (remaining, only_active) = page(&entries, 10, usize::MAX, true);
        assert_eq!(remaining, 11);
        assert!(only_active.iter().all(|r| r.state == State::Running));
        assert_eq!(entries.len(), 26);
    }
}
