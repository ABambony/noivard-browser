//! Two-phase update handoff. Only a verified installer is ever launched.
//! Other windows must checkpoint before any of them may exit.
use super::*;
use std::{
    os::windows::fs::OpenOptionsExt,
    process,
    thread,
};
pub const PREPARE: u32 = 0x8067;
const OFFER: &str = "NOIVARD.Restart.Offer";
const READY: &str = "NOIVARD.Restart.Ready";
const BUSY: &str = "NOIVARD.Restart.Busy";
#[link(name = "user32")]
extern "system" {
    fn FindWindowExW(parent: H, prev: H, cls: W, name: W) -> H;
    fn GetWindowThreadProcessId(h: H, pid: *mut u32) -> u32;
    fn SetPropW(h: H, key: W, value: H) -> i32;
    fn GetPropW(h: H, key: W) -> H;
    fn RemovePropW(h: H, key: W) -> H;
}
#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(rights: u32, inherit: i32, pid: u32) -> H;
    fn QueryFullProcessImageNameW(proc: H, flags: u32, buf: *mut u16, len: *mut u32) -> i32;
    fn CloseHandle(h: H) -> i32;
    fn CreateEventW(attr: H, manual: i32, initial: i32, name: W) -> H;
    fn OpenEventW(access: u32, inherit: i32, name: W) -> H;
    fn WaitForSingleObject(h: H, ms: u32) -> u32;
    fn GetLastError() -> u32;
}
struct Handle(H);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
unsafe fn same_app(h: H, pid: u32) -> bool {
    let mut actual = 0;
    if pid == 0 || GetWindowThreadProcessId(h, &mut actual) == 0 || actual != pid {
        return false;
    }
    let proc = Handle(OpenProcess(0x1000, 0, pid));
    let mut buf = [0u16; 32768];
    let mut len = buf.len() as u32;
    proc.0 != 0
        && QueryFullProcessImageNameW(proc.0, 0, buf.as_mut_ptr(), &mut len) != 0
        && std::env::current_exe().is_ok_and(|p| {
            p.to_string_lossy()
                .eq_ignore_ascii_case(&String::from_utf16_lossy(&buf[..len as usize]))
        })
}
unsafe fn others(owner: H) -> Vec<H> {
    let mut h = 0;
    let mut all = vec![];
    let cls = wide("NOIVARDWindow");
    loop {
        h = FindWindowExW(0, h, cls.as_ptr(), std::ptr::null());
        if h == 0 {
            break;
        }
        if h != owner {
            all.push(h)
        }
        if all.len() > 256 {
            break;
        }
    }
    all
}
pub unsafe fn busy(h: H, blocked: bool) {
    if blocked {
        SetPropW(h, wide(BUSY).as_ptr(), 1);
    } else {
        RemovePropW(h, wide(BUSY).as_ptr());
    }
}
pub unsafe fn blocked(h: H) -> bool {
    others(h)
        .iter()
        .any(|&peer| GetPropW(peer, wide(BUSY).as_ptr()) != 0)
}
fn event_name(pid: u32) -> Vec<u16> {
    wide(&format!(r"Local\NOIVARD.Restart.{pid}"))
}

pub unsafe fn peer(h: H, a: &mut App, owner: H, pid: u32) -> bool {
    if a.private
        || owner == h
        || GetPropW(owner, wide(OFFER).as_ptr()) != pid as H
        || !same_app(owner, pid)
    {
        return false;
    }
    let gate = Handle(OpenEventW(0x100000, 0, event_name(pid).as_ptr()));
    if gate.0 == 0 || a.stage_restart(pid).is_err() {
        return false;
    }
    // Remain quiescent while the coordinator checks the other snapshots.
    let ok =
        SetPropW(h, wide(READY).as_ptr(), pid as H) != 0 && WaitForSingleObject(gate.0, 6800) == 0;
    RemovePropW(h, wide(READY).as_ptr());
    if !ok {
        let _ = fs::remove_file(session::restart_path(&a.dir, pid, process::id()));
    }
    ok
}
pub unsafe fn coordinate(
    h: H,
    a: &mut App,
    launch: impl FnOnce() -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    const ERROR: &str = "Не все окна готовы. Повторите обновление позже";
    let pid = process::id();
    let gate = Handle(CreateEventW(0, 1, 0, event_name(pid).as_ptr()));
    if gate.0 == 0 || GetLastError() == 183 {
        return Err(ERROR);
    }
    let windows = others(h);
    if windows.len() > 256 || blocked(h) {
        return Err(ERROR);
    }
    a.stage_restart(pid)
        .map_err(|_| "Не удалось сохранить вкладки для перезапуска")?;
    let result = (|| {
        if SetPropW(h, wide(OFFER).as_ptr(), pid as H) == 0 {
            return Err(ERROR);
        }
        let start = Instant::now();
        for &w in &windows {
            let mut other = 0;
            GetWindowThreadProcessId(w, &mut other);
            if !same_app(w, other) || PostMessageW(w, PREPARE, h, pid as H) == 0 {
                return Err(ERROR);
            }
        }
        let ready = wide(READY);
        while !windows
            .iter()
            .all(|&w| GetPropW(w, ready.as_ptr()) == pid as H)
        {
            if start.elapsed() > Duration::from_secs(2) {
                return Err(ERROR);
            }
            thread::sleep(Duration::from_millis(15));
        }
        let current = others(h);
        if current.len() != windows.len() || !windows.iter().all(|w| current.contains(w)) {
            return Err(ERROR);
        }
        launch()?;
        // NSIS signals only after validating the installed version, acquiring
        // the installer mutex and opening a handle to the parent process.
        if WaitForSingleObject(gate.0, 3500) != 0 {
            return Err("Установщик не подтвердил запуск. Повторите позже");
        }
        Ok(())
    })();
    RemovePropW(h, wide(OFFER).as_ptr());
    if result.is_err() {
        let _ = fs::remove_file(session::restart_path(&a.dir, pid, pid));
    }
    result
}

pub fn primary(dir: &Path) -> Option<fs::File> {
    fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .share_mode(0)
        .open(dir.join("session.lock"))
        .ok()
}
pub fn startup(prefs: Prefs, private: bool, dir: PathBuf) -> App {
    if private {
        return App::new(prefs, true, dir);
    }
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .filter_map(|s| s.into_string().ok())
        .collect();
    let recovery_copy = args.iter().any(|s| s == "--previous-session");
    // An explicit restore opens a disposable copy even if the original
    // closes before this process obtains its window.
    let leader = if recovery_copy { None } else { primary(&dir) };
    let group = args
        .iter()
        .find_map(|s| s.strip_prefix("--after-update=")?.parse::<u32>().ok())
        .filter(|v| *v > 0);
    let window = args.iter().find_map(|s| {
        let (g, p) = s.strip_prefix("--restore-window=")?.split_once(':')?;
        Some((g.parse::<u32>().ok()?, p.parse::<u32>().ok()?))
    });
    let resume = group.map(|g| (g, g)).or(window);
    let restored = if recovery_copy {
        None
    } else {
        resume.and_then(|(g, p)| App::resume(prefs.clone(), dir.clone(), g, p).ok())
    };
    let mut a = restored.unwrap_or_else(|| {
        let mut startup = prefs.clone();
        let mut warning = None;
        if recovery_copy {
            if let Some(t) = recovery::previous(&dir) {
                let recent = std::mem::take(&mut startup.recent);
                startup.take_tabs(t);
                startup.recent = recent;
            } else {
                startup.take_tabs(Prefs::default());
                startup.v[1] = 0;
                warning = Some("Сохранённой сессии больше нет");
            }
        } else if leader.is_none() || args.iter().any(|s| s == "--new-window") {
            startup.take_tabs(Prefs::default());
            startup.v[1] = 0;
        }
        let mut baseline = prefs;
        if leader.is_some() && !args.iter().any(|s| s == "--new-window") {
            if recovery::ordinary_start(&dir, &mut startup).is_err() {
                warning = Some("Не удалось обновить резервную копию вкладок");
            }
            // Keep the disk's authoritative settings on both current App
            // state and its merge base; only tabs may be overlaid on startup.
            baseline.v = startup.v;
        }
        let mut a = App::new(startup, false, dir.clone());
        a.prefs = baseline.clone();
        a.baseline = baseline;
        if let Some(msg) = warning {
            a.note(msg);
        }
        a
    });
    a.recovery_copy = recovery_copy;
    a.secondary = leader.is_none();
    a.primary = leader;
    if let Some(group) = group {
        if let Ok(exe) = std::env::current_exe() {
            for pid in session::siblings(&dir, group) {
                if guide_native::child_command(&exe)
                    .arg(format!("--restore-window={group}:{pid}"))
                    .spawn()
                    .is_err()
                {
                    a.note("Не удалось открыть одно из окон");
                }
            }
        }
        a.status = format!("Установлена версия {}", update::VERSION);
        if args.iter().any(|s| s == "--update-failed") {
            a.status = "Обновление не установлено".into();
        }
        a.note(&a.status.clone());
        let _ = fs::write(dir.join("last-update.txt"), &a.status);
    }
    session::prune(&dir);
    a
}
