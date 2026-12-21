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
