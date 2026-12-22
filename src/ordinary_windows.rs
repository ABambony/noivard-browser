//! Preview-only ordinary session registry. Records are tab-only. Windows handles, not
//! PIDs or wall-clock timestamps, decide whether a slot or handoff is still live.
use super::*;
use std::{io, path::Path};

const COUNT: usize = 32;
const ROOT: &str = "ordinary-windows.v1";
const WAVE: &str = "restore.wave";
const EMPTY: &str = "deliberately-empty";
const EMPTY_RECORD: &[u8] = b"empty\n";

fn invalid() -> io::Error { io::ErrorKind::InvalidData.into() }
fn busy() -> io::Error { io::ErrorKind::WouldBlock.into() }
fn full() -> io::Error { io::Error::other("ordinary session window limit") }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Id(usize);
impl Id {
    fn new(n: usize) -> Option<Self> { (n < COUNT).then_some(Self(n)) }
    fn bit(self) -> u32 { 1 << self.0 }
    fn lease(self) -> String { format!("window-{:02}.lock", self.0) }
    fn record(self) -> String { format!("window-{:02}.tabs", self.0) }
    fn all() -> impl Iterator<Item = Self> { (0..COUNT).map(Self) }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Ticket { nonce: u128, id: Id }
impl Ticket {
    pub(super) fn parse(arg: &str) -> Option<Self> {
        let (key, id) = arg.strip_prefix("--resume-ordinary=")?.split_once(':')?;
        if key.len() != 32 || id.len() != 2 { return None; }
        Some(Self { nonce: u128::from_str_radix(key, 16).ok()?, id: Id::new(id.parse().ok()?)? })
    }
    pub(super) fn has_prefix(s: &str) -> bool { s == "--resume-ordinary" || s.starts_with("--resume-ordinary=") }
    pub(super) fn arg(self) -> String { format!("--resume-ordinary={:032x}:{:02}", self.nonce, self.id.0) }
}
#[derive(Debug, Eq, PartialEq)]
struct Wave { nonce: u128, waiting: u32 }
impl Wave {
    fn decode(b: &[u8]) -> Option<Self> {
        let bytes: [u8; 20] = b.try_into().ok()?;
        Some(Self {
            nonce: u128::from_le_bytes(bytes[..16].try_into().ok()?),
            waiting: u32::from_le_bytes(bytes[16..].try_into().ok()?),
        })
    }
    fn bytes(&self) -> [u8; 20] {
        let mut bytes = [0; 20];
        bytes[..16].copy_from_slice(&self.nonce.to_le_bytes());
        bytes[16..].copy_from_slice(&self.waiting.to_le_bytes());
        bytes
    }
    fn contains(&self, ticket: Ticket) -> bool {
        self.nonce == ticket.nonce && self.waiting & ticket.id.bit() != 0
    }
}

#[derive(Clone, Copy)]
pub(super) enum Launch { Ordinary { cold: bool, nonce: u128 }, Fresh, Resume(Ticket) }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Mode { Ordinary, Fresh, Resume(Ticket) }

/// Ordinary enrollment is default only in the separate, opt-in Preview app.
pub(super) fn mode(preview: bool, private: bool, set: bool, args: &[String]) -> Result<Option<Mode>, ()> {
    let update = args.iter().any(|s| s.starts_with("--after-update") || s.starts_with("--restore-window"));
    if preview && (update || args.iter().any(|s| s == "--noivard-set-window")) { return Err(()); }
    let excluded = !preview || private || set || args.iter().any(|s| s == "--previous-session");
    if let Some(token) = args.iter().find(|s| Ticket::has_prefix(s)) {
        if excluded || args.len() != 1 { return Err(()); }
        return Ticket::parse(token).map(|t| Some(Mode::Resume(t))).ok_or(());
    }
    if excluded { Ok(None) }
    else if args.iter().any(|s| s == "--new-window") { Ok(Some(Mode::Fresh)) }
    else { Ok(Some(Mode::Ordinary)) }
}
#[derive(Clone, Copy, Debug)]
pub(super) enum Close { One, LastTab }

/// Serialized by the profile writer lock. 'None' means held by another
/// window. Other I/O errors are not mistaken for an unlocked lease.
trait Leases {
    type Guard;
    fn take(&self, key: &str) -> io::Result<Option<Self::Guard>>;
}
struct Store<L> { root: PathBuf, leases: L }
struct Lease<G> { id: Id, _slot: G, _wave: Option<G> }
struct Start<G> {
    lease: Lease<G>,
    snapshot: Option<Prefs>,
    spawn: Vec<Ticket>,
    cold: bool,
    empty: bool,
    damaged: bool,
    provisional: bool,
}

impl<L: Leases> Store<L> {
    fn read(&self, id: Id) -> io::Result<Prefs> {
        recovery::read_window(&self.root.join(id.record()))
    }
    fn known(path: &Path) -> io::Result<bool> {
        match fs::symlink_metadata(path) {
            Ok(info) if info.is_file() => Ok(true),
            Ok(_) => Err(invalid()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        }
    }
    fn known_ids(&self) -> io::Result<Vec<Id>> {
        Id::all().filter_map(|id| match Self::known(&self.root.join(id.record())) {
            Ok(false) => None,
            Ok(true) => Some(Ok(id)),
            Err(e) => Some(Err(e)),
        }).collect()
    }
    fn active(&self, skip: Option<Id>) -> io::Result<usize> {
        let mut n = 0;
        for id in Id::all().filter(|&id| Some(id) != skip) {
            let key = id.lease();
            if Self::known(&self.root.join(&key))? && self.leases.take(&key)?.is_none() { n += 1; }
        }
        Ok(n)
    }
    fn vacant(&self, known: &[Id]) -> io::Result<Lease<L::Guard>> {
        for id in Id::all().filter(|id| !known.contains(id)) {
            if let Some(slot) = self.leases.take(&id.lease())? {
                return Ok(Lease { id, _slot: slot, _wave: None });
            }
        }
        Err(full())
    }
    fn wave(&self) -> io::Result<Wave> {
        use std::io::Read;
        let mut b = Vec::new();
        let path = self.root.join(WAVE);
        if !Self::known(&path)? { return Err(invalid()); }
        fs::File::open(path)?.take(21).read_to_end(&mut b)?;
        Wave::decode(&b).ok_or_else(invalid)
    }
    fn launch(&self, launch: Launch) -> io::Result<Start<L::Guard>> {
        // The quit barrier is checked under the same lock used to establish
        // it. A late launch cannot join an already-committing all-window quit.
        if self.leases.take("quit.lock")?.is_none() { return Err(busy()); }
        if let Launch::Resume(ticket) = launch {
            if self.leases.take("wave.lock")?.is_some() { return Err(invalid()); }
            let mut wave = self.wave()?;
            if !wave.contains(ticket) { return Err(invalid()); }
            let slot = self.leases.take(&ticket.id.lease())?.ok_or_else(busy)?;
            let snapshot = self.read(ticket.id)?;
            // Consume only after checking the source and holding its lease;
            // the snapshot itself is never removed by a launch.
            wave.waiting &= !ticket.id.bit();
            session::atomic(&self.root.join(WAVE), &wave.bytes())?;
            return Ok(Start {
                lease: Lease { id: ticket.id, _slot: slot, _wave: None },
                snapshot: Some(snapshot), spawn: vec![], cold: false, empty: false, damaged: false, provisional: false,
            });
        }
        let known = self.known_ids()?;
        let mut damaged = false;
        let mut cold_start = false;
        if let Launch::Ordinary { cold, nonce } = launch {
            cold_start = cold && self.active(None)? == 0;
            if cold_start && !known.is_empty() {
                let mut valid = vec![];
                let mut first = None;
                for id in known.iter().copied() {
                    match self.read(id) {
                        Ok(p) => {
                            if first.is_none() { first = Some((id, p)); }
                            valid.push(id);
                        }
                        Err(_) => damaged = true,
                    }
                }
                if let Some((id, snapshot)) = first {
                    let slot = self.leases.take(&id.lease())?.ok_or_else(busy)?;
                    let peers = valid.into_iter().filter(|&other| other != id);
                    let spawn: Vec<_> = peers.map(|id| Ticket { nonce, id }).collect();
                    let waiting = spawn.iter().fold(0, |mask, t| mask | t.id.bit());
                    let mut wave = None;
                    if waiting != 0 {
                        let gate = self.leases.take("wave.lock")?.ok_or_else(busy)?;
                        session::atomic(&self.root.join(WAVE), &Wave { nonce, waiting }.bytes())?;
                        wave = Some(gate);
                    }
                    return Ok(Start {
                        lease: Lease { id, _slot: slot, _wave: wave }, snapshot: Some(snapshot),
                        spawn, cold: true, empty: false, damaged, provisional: false,
                    });
                }
            }
        }
        let marker = self.root.join(EMPTY);
        let empty = cold_start && known.is_empty() && fs::symlink_metadata(&marker)
            .is_ok_and(|m| m.is_file() && m.len() == EMPTY_RECORD.len() as u64)
            && {
                use std::io::Read;
                let mut data = Vec::with_capacity(EMPTY_RECORD.len() + 1);
                fs::File::open(&marker).and_then(|f| f.take(EMPTY_RECORD.len() as u64 + 1)
                    .read_to_end(&mut data)).is_ok() && data == EMPTY_RECORD
            };
        // A manually requested blank window before the first real modern
        // session must not eclipse a meaningful v12 legacy journal.
        let provisional = !cold_start && known.is_empty();
        Ok(Start {
            lease: self.vacant(&known)?, snapshot: None, spawn: vec![],
            cold: cold_start, empty, damaged, provisional,
        })
    }
    fn save(&self, id: Id, p: &Prefs) -> io::Result<()> {
        recovery::save_window(&self.root.join(id.record()), p)
    }
    // This is called while the closing window still owns its slot. Remove
    // exactly that record, never a peer or a failed child-start snapshot.
    fn close(&self, id: Id, p: &Prefs, how: Close) -> io::Result<()> {
        let other_live = self.active(Some(id))? != 0;
        if matches!(how, Close::One) && !other_live { return self.save(id, p); }
        if self.known_ids()?.iter().all(|&other| other == id) {
            // Publish the deliberate empty state first. If removal fails,
            // the still-present real record wins on next startup.
            session::atomic(&self.root.join(EMPTY), EMPTY_RECORD)?;
        }
        match fs::remove_file(self.root.join(id.record())) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}

#[cfg(windows)]
mod native {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;
    struct Files(PathBuf);
    impl Leases for Files {
        type Guard = fs::File;
        fn take(&self, key: &str) -> io::Result<Option<Self::Guard>> {
            match fs::OpenOptions::new().create(true).truncate(false).write(true)
                .share_mode(0).open(self.0.join(key)) {
                Err(e) if e.raw_os_error() == Some(32) => Ok(None),
                other => other.map(Some),
            }
        }
    }
    fn store(dir: &Path) -> io::Result<Store<Files>> {
        let root = dir.join(ROOT);
        match fs::create_dir(&root) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists
                && fs::symlink_metadata(&root)?.file_type().is_dir() => {}
            Err(e) => return Err(e),
        }
        Ok(Store { leases: Files(root.clone()), root })
    }
    pub(in crate) struct Window {
        lease: Lease<fs::File>,
        provisional: bool,
    }
    pub(in crate) struct Startup {
        pub window: Window,
        pub snapshot: Option<Prefs>,
        pub spawn: Vec<Ticket>,
        pub cold: bool,
        pub empty: bool,
        pub damaged: bool,
    }
    pub(in crate) fn start(
        dir: &Path, mode: Mode, nonce: u128, mut primary: impl FnMut() -> Option<fs::File>,
    ) -> io::Result<(Startup, Option<fs::File>)> {
        // Legacy election and modern registration must be serialized together:
        // otherwise a second launch can get a modern lease before the leader
        // and accidentally suppress this whole cold restore.
        let _gate = profile::lock(dir)?;
        let leader = if matches!(mode, Mode::Resume(_)) { None } else { primary() };
        let launch = match mode {
            Mode::Resume(ticket) => Launch::Resume(ticket),
            Mode::Fresh => Launch::Fresh,
            Mode::Ordinary => Launch::Ordinary { cold: leader.is_some(), nonce },
        };
        let Start { lease, snapshot, spawn, cold, empty, damaged, provisional } = store(dir)?.launch(launch)?;
        Ok((Startup { window: Window { lease, provisional }, snapshot, spawn, cold, empty, damaged }, leader))
    }
    impl Window {
        pub(in crate) fn provisional(&self) -> bool { self.provisional }
        pub(in crate) fn save(&mut self, dir: &Path, p: &Prefs) -> io::Result<()> {
            let _gate = profile::lock(dir)?;
            store(dir)?.save(self.lease.id, p)?;
            self.provisional = false;
            Ok(())
        }
        pub(in crate) fn close(window: &mut Option<Self>, primary: &mut Option<fs::File>, dir: &Path, p: &Prefs, how: Close) -> io::Result<()> {
            let Some(this) = window.as_ref() else { return Ok(()); };
            let _gate = profile::lock(dir)?;
            if !this.provisional || recovery::meaningful(p, ZOOMS[p.v[19]]) {
                store(dir)?.close(this.lease.id, p, how)?;
            }
            // Serialize dropping both OS leases with the next launch/close.
            drop(primary.take());
            drop(window.take());
            Ok(())
        }
    }
    pub(in crate) fn begin_quit(dir: &Path) -> io::Result<fs::File> {
        let _gate = profile::lock(dir)?;
        store(dir)?.leases.take("quit.lock")?.ok_or_else(busy)
    }
    pub(in crate) fn active_windows(dir: &Path) -> io::Result<usize> {
        let _gate = profile::lock(dir)?;
        store(dir)?.active(None)
    }
}
#[cfg(windows)]
pub(super) use native::*;

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, collections::BTreeSet, rc::Rc, sync::atomic::{AtomicUsize, Ordering}};
    // Actual records/atomic replacements, deterministic OS lease stand-in.
    // Every store call represents a serialized profile lock transaction.
    struct Mock { root: PathBuf, held: Rc<RefCell<BTreeSet<String>>> }
    struct Guard { owner: Rc<RefCell<BTreeSet<String>>>, key: String }
    impl Drop for Guard { fn drop(&mut self) { self.owner.borrow_mut().remove(&self.key); } }
    impl Leases for Mock {
        type Guard = Guard;
        fn take(&self, key: &str) -> io::Result<Option<Guard>> {
            if !self.held.borrow_mut().insert(key.into()) { return Ok(None); }
            fs::OpenOptions::new().create(true).truncate(false).write(true).open(self.root.join(key))?;
            Ok(Some(Guard { owner: self.held.clone(), key: key.into() }))
        }
    }
    struct Temp(Store<Mock>);
    impl Temp {
        fn new() -> Self {
            static N: AtomicUsize = AtomicUsize::new(0);
            let root = std::env::temp_dir().join(format!("noivard-win-registry-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
            fs::create_dir(&root).unwrap();
            Self(Store { leases: Mock { root: root.clone(), held: Default::default() }, root })
        }
        fn window(&self, host: &str) -> Start<Guard> {
            let s = self.0.launch(Launch::Fresh).unwrap();
            self.0.save(s.lease.id, &tabs(host)).unwrap();
            s
        }
        fn cold(&self, nonce: u128) -> Start<Guard> {
            self.0.launch(Launch::Ordinary { cold: true, nonce }).unwrap()
        }
    }
    impl Drop for Temp { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0.root); } }

    fn tabs(host: &str) -> Prefs {
        let mut seed = Prefs::default();
        seed.v[14] = 0;
        seed.session = ["first", "next"].map(|path|
            Link::new(path, &format!("https://{host}/{path}"))).to_vec();
        seed.selected = 1;
        seed.tab_flags = vec![(true, true), (false, false)];
        seed.tab_zoom = vec![90, 125];
        // Use the real capture path for stable tab identities and group metadata.
        let mut a = App::new(seed, false, PathBuf::new());
        let id = a.tabs[1].id;
        let group = a.create_group(id, "Work").unwrap();
        a.move_to_group(a.tabs[0].id, Some(group)).unwrap();
        a.split = Some([a.tabs[0].id, a.tabs[1].id]);
        a.ratio = 60;
        let mut p = Prefs::default();
        a.capture_tabs(&mut p, false);
        p.history.push(Link::new("ignored", "https://exclude.invalid/"));
        p
    }
    fn urls(p: &Prefs) -> Vec<&str> { p.session.iter().map(|l| l.url.as_str()).collect() }

    #[test]
    fn takeover_restores_each_record_once_after_stop_and_keeps_tab_state() {
        let t = Temp::new();
        let a = t.window("work.invalid");
        let b = t.window("other.invalid");
        drop((a, b)); // Simulated crash or successfully committed all-window quit.
        let owner = t.cold(55);
        let p = owner.snapshot.as_ref().unwrap();
        assert_eq!(urls(p), ["https://work.invalid/first", "https://work.invalid/next"]);
        assert_eq!(p.selected, 1);
        assert_eq!(p.tab_flags, [(true, true), (false, false)]);
        assert_eq!(p.tab_zoom, [90, 125]);
        assert_eq!(p.layout, Some(([0, 1], 60)));
        assert_eq!(p.tab_groups.tabs.len(), 2);
        assert_eq!(p.tab_groups.tabs[&0], p.tab_groups.tabs[&1]);
        assert!(p.history.is_empty());
        assert!(!fs::read_to_string(t.0.root.join(owner.lease.id.record())).unwrap().contains("exclude.invalid"));
        assert_eq!(owner.spawn.len(), 1);
        let helper = owner.spawn[0];
        assert_eq!(Ticket::parse(&helper.arg()), Some(helper));
        let second = t.cold(56);
        assert!(!second.cold && second.snapshot.is_none() && second.spawn.is_empty());
        let child = t.0.launch(Launch::Resume(helper)).unwrap();
        assert_eq!(urls(child.snapshot.as_ref().unwrap())[0], "https://other.invalid/first");
        assert!(t.0.launch(Launch::Resume(helper)).is_err());
        drop(child);
        assert!(t.0.launch(Launch::Resume(helper)).is_err());
        assert!(t.0.read(helper.id).is_ok());
    }

    #[test]
    fn stale_ticket_and_failed_spawn_do_not_destroy_unclaimed_record() {
        let t = Temp::new();
        drop((t.window("a.invalid"), t.window("b.invalid")));
        let a = t.cold(10);
        let stale = a.spawn[0];
        assert!(t.0.launch(Launch::Resume(Ticket { nonce: 11, id: stale.id })).is_err());
        drop(a); // Child not spawned, not yet started, or owner crashed.
        assert!(t.0.launch(Launch::Resume(stale)).is_err());
        let again = t.cold(12);
        assert_eq!(again.spawn[0].id, stale.id);
        assert!(t.0.launch(Launch::Resume(stale)).is_err());
        assert!(t.0.launch(Launch::Resume(again.spawn[0])).is_ok());
    }

    #[test]
    fn closes_in_either_order_save_only_last_and_explicit_last_tab_can_revoke_it() {
        for reverse in [false, true] {
            let t = Temp::new();
            let a = t.window("a.invalid");
            let b = t.window("b.invalid");
            let (first, last, host) = if reverse { (b, a, "a.invalid") } else { (a, b, "b.invalid") };
            t.0.close(first.lease.id, &tabs("ignore.invalid"), Close::One).unwrap();
            drop(first); // In native code this happens before the writer lock is released.
            t.0.close(last.lease.id, &tabs(host), Close::One).unwrap();
            drop(last);
            let cold = t.cold(13);
            let id = cold.lease.id;
            assert_eq!(cold.spawn.len(), 0);
            assert_eq!(urls(cold.snapshot.as_ref().unwrap())[0], format!("https://{host}/first"));
            t.0.close(id, &tabs(host), Close::LastTab).unwrap();
            drop(cold);
            let cold = t.cold(14);
            assert!(cold.empty && cold.snapshot.is_none());
        }
    }

    #[test]
    fn explicit_tab_close_and_interrupted_quit_do_not_delete_peer_or_dormant_record() {
        let t = Temp::new();
        let a = t.window("a.invalid");
        let b = t.window("b.invalid");
        let c = t.window("c.invalid");
        let c_id = c.lease.id;
        drop(c);
        let gate = t.0.leases.take("quit.lock").unwrap().unwrap();
        assert_eq!(t.0.launch(Launch::Fresh).err().unwrap().kind(), io::ErrorKind::WouldBlock);
        assert!(t.0.save(a.lease.id, &tabs("a.invalid")).is_ok()); // Peer may prepare.
        drop(gate); // No commit; no one loses their existing snapshot.
        t.0.close(a.lease.id, &tabs("a.invalid"), Close::LastTab).unwrap();
        assert!(t.0.read(a.lease.id).is_err());
        assert!(t.0.read(b.lease.id).is_ok());
        assert!(t.0.read(c_id).is_ok());
    }

    #[test]
    fn one_bad_record_is_skipped_and_does_not_erase_the_valid_one() {
        let t = Temp::new();
        let a = t.window("a.invalid");
        let bad = t.0.root.join(a.lease.id.record());
        drop((a, t.window("b.invalid")));
        fs::write(&bad, b"bad").unwrap();
        let cold = t.cold(10);
        assert!(cold.damaged && cold.spawn.is_empty());
        assert_eq!(urls(cold.snapshot.as_ref().unwrap())[0], "https://b.invalid/first");
        assert_eq!(fs::read(bad).unwrap(), b"bad");
    }

    #[test]
    fn fallback_and_role_boundaries_leave_old_journal_available() {
        let t = Temp::new();
        // First launch explicitly opened an empty window, not a cold resume.
        let fresh = t.0.launch(Launch::Fresh).unwrap();
        assert!(fresh.provisional && fresh.snapshot.is_none());
        let other = t.0.launch(Launch::Fresh).unwrap();
        assert!(other.provisional && other.snapshot.is_none());
        drop((other, fresh));
        let migrate = t.cold(44);
        assert!(migrate.cold && !migrate.empty && migrate.snapshot.is_none());
        drop(migrate);
        fs::write(t.0.root.join(EMPTY), b"12345\n").unwrap();
        assert!(!t.cold(45).empty);
        assert_eq!(mode(false, false, false, &[]), Ok(None));
        assert_eq!(mode(true, true, false, &[]), Ok(None));
        assert_eq!(mode(true, false, true, &[]), Ok(None));
        assert_eq!(mode(true, false, false, &["--previous-session".into()]), Ok(None));
        for option in ["--after-update=1", "--restore-window=broken", "--resume-ordinary", "--resume-ordinary=bad"] {
            assert_eq!(mode(true, false, false, &[option.into()]), Err(()));
        }
        assert_eq!(mode(true, false, false, &["--new-window".into()]), Ok(Some(Mode::Fresh)));
        assert_eq!(mode(true, false, false, &[]), Ok(Some(Mode::Ordinary)));
        let helper = Ticket { nonce: 12, id: Id(1) };
        assert_eq!(mode(true, false, false, &[helper.arg()]), Ok(Some(Mode::Resume(helper))));
        assert_eq!(mode(true, false, false, &[helper.arg(), "--private".into()]), Err(()));
    }
}
