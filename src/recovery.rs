//! Two small, independent ordinary-window checkpoints. The live copy follows
//! tab changes. The previous copy is frozen on cold launch, not on every
//! navigation (opening Settings must not displace yesterday's tabs).
use super::*;
use std::{
    io::{self, Read},
    path::Path,
};

const LIVE: &str = "session-live.v1";
pub(super) const PREVIOUS: &str = "session-previous.v1";
const CLEAR: &[u8] = b"NOIVARD-TABS-1\nempty\n";
// A cold normal launch has accepted revocation. Only a newer checkpoint
// may now establish history; this marker contains no browsing data.
const ARMED: &[u8] = b"NOIVARD-TABS-1\narmed\n";
const MAX: u64 = 16 * 1024 * 1024;
const MAX_TABS: usize = 16384;

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn read(path: &Path) -> io::Result<Vec<u8>> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.len() > MAX {
        return Err(invalid());
    }
    let mut buf = Vec::with_capacity(meta.len() as usize);
    fs::File::open(path)?.take(MAX + 1).read_to_end(&mut buf)?;
    if buf.len() as u64 > MAX {
        return Err(invalid());
    }
    Ok(buf)
}

// Accidental truncation/bit-rot check; this is not a signature.
fn sum(data: &[u8]) -> u32 {
    data.iter()
        .fold(2166136261u32, |n, b| (n ^ *b as u32).wrapping_mul(16777619))
}

fn body(p: &Prefs) -> String {
    let mut tabs = Prefs::default();
    tabs.session.clone_from(&p.session);
    tabs.tab_flags.clone_from(&p.tab_flags);
    tabs.tab_zoom.clone_from(&p.tab_zoom);
    tabs.tab_groups.clone_from(&p.tab_groups);
    tabs.layout = p.layout;
    let mut s = format!("A\t{}\n", p.selected);
    tabs.encode_tabs(&mut s); // Never include history, bookmarks, closed tabs, or settings.
    s
}
fn encode(p: &Prefs) -> io::Result<Vec<u8>> {
    if p.session.is_empty() || p.session.len() > MAX_TABS || p.selected >= p.session.len() {
        return Err(invalid());
    }
    let b = body(p);
    if b.len() as u64 + 40 > MAX {
        return Err(invalid());
    }
    Ok(format!("NOIVARD-TABS-1\n{:08x}\n{b}", sum(b.as_bytes())).into_bytes())
}
#[derive(PartialEq)]
enum Slot {
    Empty,
    Armed,
    Tabs(Prefs),
}
fn decode(data: &[u8]) -> io::Result<Slot> {
    if data == CLEAR {
        return Ok(Slot::Empty);
    }
    if data == ARMED {
        return Ok(Slot::Armed);
    }
    let (tag, b) = std::str::from_utf8(data)
        .ok()
        .and_then(|s| s.strip_prefix("NOIVARD-TABS-1\n"))
        .and_then(|s| s.split_once('\n'))
        .ok_or_else(invalid)?;
    if tag.len() != 8
        || u32::from_str_radix(tag, 16).ok() != Some(sum(b.as_bytes()))
        || !b.starts_with("A\t")
        || !b.ends_with('\n')
        || b.lines().count() > MAX_TABS * 4 + tab_groups::MAX_GROUPS + 2
    {
        return Err(invalid());
    }
    let p = Prefs::decode(&format!("NOIVARD4\nS\t1\n{b}"));
    if p.session.is_empty()
        || p.session.len() > MAX_TABS
        || p.selected >= p.session.len()
        || body(&p) != b
    {
        return Err(invalid());
    }
    Ok(Slot::Tabs(p))
}
// Shared strict tab-only codec; never serialize recent closed tabs or settings.
const MAX_WINDOW_BYTES: u64 = 4 * 1024 * 1024;
pub(super) fn read_window(path: &Path) -> io::Result<Prefs> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.len() > MAX_WINDOW_BYTES { return Err(invalid()); }
    let mut buf = Vec::with_capacity(meta.len() as usize);
    fs::File::open(path)?.take(MAX_WINDOW_BYTES + 1).read_to_end(&mut buf)?;
    if buf.len() as u64 > MAX_WINDOW_BYTES { return Err(invalid()); }
    match decode(&buf)? { Slot::Tabs(tabs) => Ok(tabs), _ => Err(invalid()) }
}
pub(super) fn save_window(path: &Path, p: &Prefs) -> io::Result<()> {
    let data = encode(p)?;
    if data.len() as u64 > MAX_WINDOW_BYTES { return Err(invalid()); }
    let unchanged = fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && m.len() == data.len() as u64)
        && read(path).is_ok_and(|old| old == data);
    if unchanged { Ok(()) } else { session::atomic(path, &data) }
}
fn get(dir: &Path, key: &str) -> io::Result<Slot> {
    decode(&read(&dir.join(key))?)
}
fn replace(dir: &Path, key: &str, content: &[u8]) -> io::Result<()> {
    let path = dir.join(key);
    if read(&path).is_ok_and(|data| data == content) {
        return Ok(());
    }
    session::atomic(&path, content)
}
// "Empty" is a decision, not a damaged file. Never fall through it.
fn best(dir: &Path, history: bool) -> Option<Slot> {
    match get(dir, LIVE) {
        Ok(s @ (Slot::Empty | Slot::Tabs(_))) => Some(s),
        _ if history => match get(dir, PREVIOUS) {
            Ok(Slot::Tabs(t)) => Some(Slot::Tabs(t)),
            _ => None,
        },
        _ => None,
    }
}
pub(super) fn previous(dir: &Path) -> Option<Prefs> {
    #[cfg(windows)]
    let _guard = profile::lock(dir).ok()?;
    if Prefs::load_flat(dir, || None).ok()?.v[14] == 0 || matches!(get(dir, LIVE), Ok(Slot::Empty))
    {
        return None;
    }
    match get(dir, PREVIOUS).ok()? {
        Slot::Empty | Slot::Armed => None,
        Slot::Tabs(p) => Some(p),
    }
}
fn lone_default_start(p: &Prefs, default_zoom: i32) -> bool {
    p.session.len() == 1 && p.session[0].url.is_empty()
        && !p.tab_flags.first().is_some_and(|&(pin, mute)| pin || mute)
        && !p.tab_zoom.first().is_some_and(|z| *z != default_zoom)
}
pub(super) fn meaningful(p: &Prefs, default_zoom: i32) -> bool {
    p.session.len() > 1
        || !p.tab_groups.tabs.is_empty()
        || p.session.first().is_some_and(|t| {
            !t.url.is_empty()
                || p.tab_flags.first().is_some_and(|&(pin, mute)| pin || mute)
                || p.tab_zoom.first().is_some_and(|z| *z != default_zoom)
        })
}
fn overlay(target: &mut Prefs, tabs: Prefs) {
    let recent = std::mem::take(&mut target.recent);
    target.take_tabs(tabs);
    target.recent = recent;
}
pub(super) fn ordinary_start(dir: &Path, p: &mut Prefs) -> io::Result<()> {
    #[cfg(windows)]
    let _guard = profile::lock(dir)?;
    // Startup's initial read can race a settings write in a second window.
    // Refresh the relevant preferences under the same lock as rotation.
    if dir.join("profile.txt").try_exists()? || dir.join("preferences.json").try_exists()? {
        p.v[14] = Prefs::load_flat(dir, || None)?.v[14];
    }
    let remember = p.v[14] != 0;
    if !remember {
        p.recent.clear();
    }
    let history_marker = get(dir, PREVIOUS);
    let revoked = matches!(history_marker, Ok(Slot::Empty | Slot::Armed));
    match best(dir, remember) {
        Some(Slot::Empty) => {
            overlay(p, Prefs::default());
            // Finish revocation if a previous process stopped between the
            // tombstone and removal of the other generation.
            forget_previous_locked(dir)?;
        }
        Some(Slot::Tabs(t)) => {
            overlay(p, t);
            if remember {
                if !revoked {
                    replace(dir, PREVIOUS, &encode(p)?)?;
                } else {
                    replace(dir, PREVIOUS, ARMED)?;
                }
            }
        }
        None if meaningful(p, ZOOMS[p.v[19]]) => {
            let bytes = encode(p)?;
            replace(dir, LIVE, &bytes)?;
            if remember {
                if !revoked {
                    replace(dir, PREVIOUS, &bytes)?;
                } else {
                    replace(dir, PREVIOUS, ARMED)?;
                }
            }
        }
        Some(Slot::Armed) | None => {}
    }
    if !remember {
        forget_previous_locked(dir)?;
    }
    Ok(())
}
#[cfg(test)]
pub(super) fn checkpoint(dir: &Path, p: &Prefs, closed: bool) -> io::Result<()> {
    #[cfg(windows)]
    let _guard = profile::lock(dir)?;
    checkpoint_locked(dir, p, closed, p.v[14] != 0, false)
}
pub(super) fn checkpoint_locked(
    dir: &Path,
    p: &Prefs,
    closed: bool,
    remember: bool,
    intentionally_ungrouped: bool,
) -> io::Result<()> {
    if closed {
        replace(dir, LIVE, CLEAR)?;
        return forget_previous_locked(dir);
    }
    if !remember {
        forget_previous_locked(dir)?;
    }
    let zoom = ZOOMS[p.v[19]];
    if !meaningful(p, zoom) {
        // A deliberate removal from the sole pristine Start tab must replace
        // that older grouped Start in LIVE. Never clear an unrelated saved site
        // session just because the current process presents a blank Start.
        let replace_old_grouped_start = intentionally_ungrouped && lone_default_start(p, zoom)
            && matches!(get(dir, LIVE), Ok(Slot::Tabs(old))
                if lone_default_start(&old, zoom) && old.tab_groups.tabs.contains_key(&0));
        if !replace_old_grouped_start {
            return Ok(());
        }
    }
    let data = encode(p)?;
    let live = read(&dir.join(LIVE));
    let changed = !live.as_ref().is_ok_and(|old| *old == data);
    if changed {
        // After an opt-out, don't copy the pre-opt-out LIVE into history on
        // re-enabling. Wait for an actual newer checkpoint of open tabs.
        if remember
            && (live.as_ref().is_ok_and(|b| *b == CLEAR)
                || matches!(get(dir, PREVIOUS), Ok(Slot::Armed))
                || !dir.join(PREVIOUS).try_exists()?)
        {
            replace(dir, PREVIOUS, &data)?;
        }
        session::atomic(&dir.join(LIVE), &data)?;
    }
    Ok(())
}
pub(super) fn forget_previous_locked(dir: &Path) -> io::Result<()> {
    replace(dir, PREVIOUS, CLEAR)
}
pub(super) fn forget(dir: &Path) -> io::Result<()> {
    #[cfg(windows)]
    let _guard = profile::lock(dir)?;
    // An explicit clear is a new privacy decision even if this slot was
    // already empty. Replacing it revokes open history-import reviews.
    session::atomic(&dir.join(PREVIOUS), CLEAR)
}

// Repair is offered only after an invalid *main* profile, never for permission
// errors or a malformed sidecar. The caller obtains explicit confirmation. The
// old bytes remain at a separate, unique path before anything is replaced.
pub(super) fn repairable(dir: &Path) -> bool {
    ordinary_header_invalid(dir) && matches!(best(dir, true), Some(Slot::Tabs(_)))
}
fn ordinary_header_invalid(dir: &Path) -> bool {
    read(&dir.join("profile.txt")).is_ok_and(|b| {
        std::str::from_utf8(&b).map_or(true, |s| {
            !s.starts_with("NOIVARD4\n") && !s.starts_with("VALE3\n")
        })
    })
}
pub(super) fn repair(dir: &Path) -> io::Result<Prefs> {
    #[cfg(windows)]
    let _guard = profile::lock(dir)?;
    if !ordinary_header_invalid(dir) {
        return Err(invalid());
    }
    let Some(Slot::Tabs(tabs)) = best(dir, true) else {
        return Err(invalid());
    };
    let path = dir.join("profile.txt");
    let mut p = Prefs::default();
    overlay(&mut p, tabs);
    for n in 0..100 {
        let copy = dir.join(format!("profile.damaged-{}-{n}.txt", std::process::id()));
        match fs::hard_link(&path, &copy) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
            Ok(()) => {}
        }
        session::atomic(&path, p.encode().as_bytes())?;
        return Prefs::load(dir);
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        process::{Command, Stdio},
        sync::atomic::{AtomicUsize, Ordering},
    };
    struct Sandbox(PathBuf);
    impl Sandbox {
        fn new() -> Self {
            static N: AtomicUsize = AtomicUsize::new(0);
            let p = std::env::temp_dir().join(format!(
                "noivard-recovery-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn site(id: u8) -> String {
        format!("https://fixture.invalid/{id}")
    }
    fn tabs(id: u8) -> Prefs {
        let mut p = Prefs::default();
        p.session = vec![
            Link::new("One", &site(id)),
            Link::new("Two", &site(2)),
            Link::new("Новая вкладка", ""),
        ];
        p.tab_zoom = vec![110, 90, 100];
        p.tab_flags = vec![(true, false), (false, true), (false, false)];
        p.selected = 1;
        p.layout = Some(([0, 1], 62));
        p
    }
    #[test]
    fn damaged_or_truncated_current_falls_back_with_layout() {
        let s = Sandbox::new();
        let p = tabs(1);
        checkpoint(&s.0, &p, false).unwrap();
        ordinary_start(&s.0, &mut tabs(3)).unwrap();
        checkpoint(&s.0, &tabs(4), false).unwrap();
        let live = read(&s.0.join(LIVE)).unwrap();
        for broken in [
            live[..live.len() - 1].to_vec(),
            live.iter()
                .map(|b| if *b == b'4' { b'5' } else { *b })
                .collect(),
        ] {
            fs::write(s.0.join(LIVE), broken).unwrap();
            let mut q = Prefs::default();
            ordinary_start(&s.0, &mut q).unwrap();
            assert!(
                q.session == p.session
                    && q.tab_flags == p.tab_flags
                    && q.tab_zoom == p.tab_zoom
                    && q.layout == p.layout
                    && q.selected == 1
            );
        }
    }
    #[test]
    fn new_start_and_settings_dont_erase_frozen_previous_session() {
        let s = Sandbox::new();
        let p = tabs(1);
        let mut q = Prefs::default();
        checkpoint(&s.0, &p, false).unwrap();
        ordinary_start(&s.0, &mut q).unwrap();
        checkpoint(&s.0, &Prefs::default(), false).unwrap();
        for i in [4, 5, 6] {
            checkpoint(&s.0, &tabs(i), false).unwrap();
        }
        let restored = previous(&s.0).unwrap();
        assert!(restored.session == p.session);
        assert!(matches!(get(&s.0,LIVE),Ok(Slot::Tabs(t)) if t.session==tabs(6).session));
    }
    #[test]
    fn explicit_clear_overrules_nonempty_profile_and_old_backup() {
        let s = Sandbox::new();
        let mut q = tabs(1);
        checkpoint(&s.0, &q, false).unwrap();
        checkpoint(&s.0, &q, true).unwrap();
        fs::write(s.0.join(PREVIOUS), encode(&q).unwrap()).unwrap(); // interrupted second slot reset
        assert!(previous(&s.0).is_none());
        ordinary_start(&s.0, &mut q).unwrap();
        assert!(q.session.is_empty());
        checkpoint(&s.0, &tabs(7), false).unwrap();
        assert!(previous(&s.0).unwrap().session == tabs(7).session);
    }
    #[test]
    fn bulk_close_to_one_pristine_start_and_failed_save_retry_respect_intent() {
        let s = Sandbox::new();
        let mut a = App::new(tabs(3), false, s.0.clone());
        a.checkpoint().unwrap();
        // Synthetic outcome of choosing "close other tabs" on the Start tab.
        a.tabs.drain(0..2);
        a.select(0);
        a.mark_explicit_tab_close();
        a.checkpoint().unwrap();
        assert!(previous(&s.0).is_none());
        // If the first clear failed and a new site was opened before retry,
        // the pending clear must not invalidate this newer meaningful session.
        a.mark_explicit_tab_close();
        a.add(Link::new("Other", &site(7)), true);
        a.checkpoint().unwrap();
        assert!(matches!(get(&s.0,LIVE),Ok(Slot::Tabs(t)) if t.session[1].url == site(7)));
    }
    #[test]
    fn private_window_and_recent_and_history_never_enter_checkpoint() {
        let s = Sandbox::new();
        let mut a = App::new(tabs(1), true, s.0.clone());
        a.tabs[0].link = Link::new("Private", "https://private.invalid/");
        a.checkpoint_on_exit(false).unwrap();
        assert!(fs::read_dir(&s.0).unwrap().next().is_none());
        let mut p = tabs(1);
        p.recent.push((
            0,
            library::SavedTab {
                link: Link::new("Closed", "https://closed.invalid/"),
                zoom: 100,
                pinned: false,
                muted: false,
                group: None,
            },
        ));
        p.history
            .push(Link::new("Visited", "https://visited.invalid/"));
        checkpoint(&s.0, &p, false).unwrap();
        for name in [LIVE, PREVIOUS] {
            let raw = fs::read_to_string(s.0.join(name)).unwrap();
            for leak in [
                "closed.invalid",
                "visited.invalid",
                "private.invalid",
                "\nC\t",
                "\nB\t",
                "\nO\t",
            ] {
                assert!(!raw.contains(leak));
            }
        }
        p.v[14] = 0;
        checkpoint(&s.0, &p, false).unwrap();
        assert!(previous(&s.0).is_none());
        assert!(matches!(get(&s.0, LIVE), Ok(Slot::Tabs(_))));
    }
    #[test]
    fn persisted_history_off_denies_explicit_restore_with_absent_bad_or_valid_prior() {
        let s = Sandbox::new();
        let mut baseline = tabs(1);
        checkpoint(&s.0, &baseline, false).unwrap();
        let historical = read(&s.0.join(PREVIOUS)).unwrap();
        baseline.v[14] = 0;
        fs::write(s.0.join("profile.txt"), baseline.encode()).unwrap();
        fs::remove_file(s.0.join(PREVIOUS)).unwrap();
        assert!(previous(&s.0).is_none());
        for bytes in [&b"truncated"[..], &historical] {
            fs::write(s.0.join(PREVIOUS), bytes).unwrap();
            assert!(previous(&s.0).is_none());
        }
        let mut stale = Prefs::default(); // old in-memory history=on
        ordinary_start(&s.0, &mut stale).unwrap();
        assert_eq!(stale.v[14], 0);
        assert!(stale.session == baseline.session);
        assert_eq!(read(&s.0.join(PREVIOUS)).unwrap(), CLEAR);
    }
    #[test]
    fn reenable_does_not_rotate_pre_opt_out_live_into_history() {
        let s = Sandbox::new();
        let mut app = App::new(tabs(1), false, s.0.clone());
        app.checkpoint().unwrap();
        assert!(previous(&s.0).is_some());
        app.prefs.v[14] = 0;
        app.persist().unwrap();
        assert!(previous(&s.0).is_none());
        app.prefs.v[14] = 1;
        app.checkpoint().unwrap();
        let mut p = app.prefs.clone();
        ordinary_start(&s.0, &mut p).unwrap();
        assert!(p.session == tabs(1).session);
        assert!(previous(&s.0).is_none());
        app.tabs[0].link = Link::new("New", &site(8));
        app.checkpoint().unwrap();
        assert!(previous(&s.0).unwrap().session[0].url == site(8));
    }
    #[test]
    fn clear_history_survives_active_window_autosave_without_dropping_current_tabs() {
        let s = Sandbox::new();
        checkpoint(&s.0, &tabs(1), false).unwrap();
        forget(&s.0).unwrap();
        // A navigation may have been queued when Clear History was chosen.
        checkpoint(&s.0, &tabs(8), false).unwrap();
        assert!(previous(&s.0).is_none());
        let mut prefs = Prefs::default();
        ordinary_start(&s.0, &mut prefs).unwrap();
        assert!(prefs.session == tabs(8).session);
        assert!(previous(&s.0).is_none());
        checkpoint(&s.0, &tabs(9), false).unwrap();
        assert!(previous(&s.0).unwrap().session == tabs(9).session);
    }
    #[test]
    fn on_profile_never_uses_live_for_explicit_restore_if_prior_missing() {
        let s = Sandbox::new();
        checkpoint(&s.0, &tabs(1), false).unwrap();
        fs::remove_file(s.0.join(PREVIOUS)).unwrap();
        assert!(previous(&s.0).is_none());
        fs::write(s.0.join(PREVIOUS), b"bad prior").unwrap();
        assert!(previous(&s.0).is_none());
    }
    #[test]
    fn recovery_copy_exit_is_never_a_primary_checkpoint() {
        let s = Sandbox::new();
        let mut original = App::new(tabs(1), false, s.0.clone());
        original.checkpoint().unwrap();
        let live = read(&s.0.join(LIVE)).unwrap();
        drop(original);
        let mut copy = App::new(tabs(8), false, s.0.clone());
        copy.recovery_copy = true;
        copy.checkpoint_on_exit(false).unwrap();
        assert_eq!(read(&s.0.join(LIVE)).unwrap(), live);
        assert!(Prefs::load(&s.0).unwrap().session == tabs(1).session);
    }
    #[test]
    fn strict_snapshot_rejects_injected_rows_bad_selection_and_unsafe_schemes() {
        for bad in [
            "A\t9\nN\nZ\t0\t100\n",
            "A\t0\nN\nO\t14\t0\nZ\t0\t100\n",
            "A\t0\nT\tx\tfile:///C:/example\nZ\t0\t100\n",
            "A\t0\nN\nZ\t0\t99999\n",
        ] {
            let data = format!("NOIVARD-TABS-1\n{:08x}\n{}", sum(bad.as_bytes()), bad);
            assert!(decode(data.as_bytes()).is_err());
        }
    }
    #[test]
    fn damaged_main_profile_preserved_byte_for_byte_and_not_repaired_on_normal_or_without_tabs() {
        let s = Sandbox::new();
        let bad = b"invalid-utf8 \xff\xfe";
        fs::write(s.0.join("profile.txt"), bad).unwrap();
        assert!(!repairable(&s.0));
        checkpoint(&s.0, &tabs(3), false).unwrap();
        assert!(repairable(&s.0));
        assert!(repair(&s.0).unwrap().session == tabs(3).session);
        assert!(!repairable(&s.0));
        let backup = fs::read_dir(&s.0)
            .unwrap()
            .flatten()
            .find(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("profile.damaged-")
            })
            .unwrap();
        assert_eq!(fs::read(backup.path()).unwrap(), bad);
        assert!(repair(&s.0).is_err());
    }
    // Spawn the actual test executable, reach the ordinary App checkpoint, then
    // terminate without running any cleanup/exit hooks. Entirely synthetic.
    #[test]
    fn killed_browser_worker() {
        let Some(dir) = std::env::var_os("NOIVARD_TEST_CRASH_WORKER") else {
            return;
        };
        let mut a = App::new(tabs(9), false, dir.into());
        a.checkpoint().unwrap();
        fs::write(a.dir.join("checkpoint.ready"), b"ready").unwrap();
        std::thread::sleep(Duration::from_secs(45));
    }
    #[test]
    fn killed_process_checkpoint_reopens_all_tabs_without_exit_handler() {
        let s = Sandbox::new();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "recovery::tests::killed_browser_worker",
                "--nocapture",
            ])
            .env("NOIVARD_TEST_CRASH_WORKER", &s.0)
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let until = Instant::now() + Duration::from_secs(12);
        while !s.0.join("checkpoint.ready").is_file()
            && Instant::now() < until
            && child.try_wait().unwrap().is_none()
        {
            std::thread::sleep(Duration::from_millis(15));
        }
        let ready = s.0.join("checkpoint.ready").is_file();
        let _ = child.kill();
        let _ = child.wait();
        assert!(ready);
        let mut p = Prefs::default();
        ordinary_start(&s.0, &mut p).unwrap();
        let app = App::new(p, false, s.0.clone());
        assert_eq!(app.tabs.len(), 3);
        assert_eq!(app.tabs[0].link.url, site(9));
        assert!(app.tabs[0].pinned);
        assert!(app.tabs[1].muted);
        assert_eq!(app.at, 1);
        assert_eq!(app.ratio, 62);
        assert!(app.split.is_some());
    }
}
