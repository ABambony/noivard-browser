//! The only remote inputs are two manually-requested, official text lists.
//! Never download serialized engines, follow a list directive, contact a page,
//! or retain a URL from a tab. The worker validates + compiles a complete pair
//! before caching it, and only then atomically publishes the prepared rules.
use crate::shield_runtime;
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::Path,
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex, OnceLock,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const LIMIT: usize = 8 * 1024 * 1024;
const MAX_LINES: usize = 240_000;
const MAX_LINE: usize = 16_384;
const MAGIC: &[u8; 8] = b"NVLIST1\n";
const INVALID: &str = "Неверный формат списков";
const STALE: &str = "Сервер вернул старую версию";
const IO: &str = "Не удалось сохранить списки";
const NETWORK: &str = "Не удалось связаться с EasyList";
const CACHE: &str = "Не удалось прочитать сохранённые списки";
const WRITER_BUSY: &str = "Списки уже обновляются в другом окне";
const FILES: [&str; 2] = ["a.pair", "b.pair"];
type Result<T> = std::result::Result<T, &'static str>;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Source {
    Ads,
    Privacy,
}
impl Source {
    fn title(self) -> &'static str {
        match self {
            Self::Ads => "EasyList",
            Self::Privacy => "EasyPrivacy",
        }
    }
    fn path(self) -> &'static str {
        match self {
            Self::Ads => "/easylist/easylist.txt",
            Self::Privacy => "/easylist/easyprivacy.txt",
        }
    }
    fn min_rules(self) -> usize {
        match self {
            Self::Ads => 45_000,
            Self::Privacy => 32_000,
        }
    }
}

// Only the two numbers, not the original megabytes, are included at runtime.
const fn bundled_version(src: &[u8]) -> u64 {
    let mut i = 0;
    while i < 200 && src[i] != b'\n' {
        i += 1;
    }
    i += 12; // "\n! Version: " (the digits start here).
    let mut stamp = 0;
    let mut n = 0;
    while n < 12 {
        assert!(
            src[i] >= b'0' && src[i] <= b'9',
            "unexpected bundled version"
        );
        stamp = stamp * 10 + (src[i] - b'0') as u64;
        i += 1;
        n += 1;
    }
    stamp
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Versions(u64, u64);
const BUNDLED: Versions = Versions(
    bundled_version(include_bytes!("../assets/filters/easylist.txt")),
    bundled_version(include_bytes!("../assets/filters/easyprivacy.txt")),
);
impl Versions {
    fn covers(self, other: Self) -> bool {
        self.0 >= other.0 && self.1 >= other.1
    }
    fn label(self) -> String {
        fn display(v: u64) -> String {
            let s = format!("{v:012}");
            format!(
                "{}.{}.{} {}:{}",
                &s[6..8],
                &s[4..6],
                &s[..4],
                &s[8..10],
                &s[10..]
            )
        }
        if self.0 == self.1 {
            format!("EasyList / EasyPrivacy · {} UTC", display(self.0))
        } else {
            format!(
                "EasyList {} · EasyPrivacy {} UTC",
                display(self.0),
                display(self.1)
            )
        }
    }
}
fn stamp(s: &str) -> Option<u64> {
    if s.len() != 12 || !s.bytes().all(|x| x.is_ascii_digit()) {
        return None;
    }
    let v = s.parse::<u64>().ok()?;
    let (y, m, d, h, min) = (
        v / 100_000_000,
        (v / 1_000_000) % 100,
        (v / 10_000) % 100,
        (v / 100) % 100,
        v % 100,
    );
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let end = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    ((2000..=2199).contains(&y) && (1..=end).contains(&d) && h < 24 && min < 60).then_some(v)
}
// Input has already passed stamp() (including month and leap-year checks).
fn unix_seconds(v: u64) -> u64 {
    let year = v / 100_000_000;
    let month = (v / 1_000_000) % 100;
    let leaps_through = |y: u64| y / 4 - y / 100 + y / 400;
    let mut days = (year - 1970) * 365 + leaps_through(year - 1) - leaps_through(1969);
    let leap = (year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)) as u64;
    let months = [31, 28 + leap, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    days += months[..(month - 1) as usize].iter().sum::<u64>() + (v / 10_000) % 100 - 1;
    days * 86_400 + ((v / 100) % 100) * 3600 + (v % 100) * 60
}
fn plausible(v: Versions, now: u64) -> bool {
    // A bad system clock before this build's snapshot does not disable it;
    // a typo in a remote timestamp may not lock out years of normal updates.
    let ceiling = now
        .max(unix_seconds(BUNDLED.0.max(BUNDLED.1)))
        .saturating_add(7 * 86_400);
    unix_seconds(v.0) <= ceiling && unix_seconds(v.1) <= ceiling
}
fn inspect(src: Source, text: &str, threshold: usize) -> Result<u64> {
    if text.len() > LIMIT
        || !text.ends_with('\n')
        || text
            .bytes()
            .any(|b| b < 32 && !matches!(b, b'\r' | b'\n' | b'\t') || b == 127)
    {
        return Err(INVALID);
    }
    let mut lines = text.lines();
    if !matches!(
        lines.next(),
        Some("[Adblock Plus 2.0]" | "[Adblock Plus 1.1]" | "[Adblock Plus 1.0]")
    ) {
        return Err(INVALID);
    }
    let (mut version, mut title, mut licence) = (None, None, false);
    let mut unique = HashSet::with_capacity(threshold.min(45_000));
    for (n, row) in lines.enumerate() {
        if n >= MAX_LINES || row.len() > MAX_LINE || row.contains('\r') {
            return Err(INVALID);
        }
        if n < 32 {
            if let Some(value) = row.strip_prefix("! Version: ") {
                if version.is_some() {
                    return Err(INVALID);
                }
                version = Some(stamp(value).ok_or(INVALID)?);
            }
            if let Some(value) = row.strip_prefix("! Title: ") {
                if title.replace(value).is_some() {
                    return Err(INVALID);
                }
            }
            if row == "! Licence: https://easylist.to/pages/licence.html"
                || row == "! License: https://easylist.to/pages/licence.html"
            {
                licence = true;
            }
        }
        if unique.len() < threshold && !row.starts_with(['!', '[']) && !row.trim().is_empty() {
            unique.insert(row);
        }
    }
    if title != Some(src.title()) || !licence || unique.len() < threshold {
        return Err(INVALID);
    }
    version.ok_or(INVALID)
}
// A local corruption check, not a signature. Origin trust comes from pinned
// HTTPS requests; cached text is still parsed as untrusted data.
fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for chunk in data.chunks(2048) {
        for &x in chunk {
            a += x as u32;
            b += a;
        }
        a %= 65_521;
        b %= 65_521;
    }
    b << 16 | a
}
struct Pair {
    ads: String,
    privacy: String,
    versions: Versions,
}
impl Pair {
    fn new(ads: String, privacy: String, minimum: fn(Source) -> usize) -> Result<Self> {
        let versions = Versions(
            inspect(Source::Ads, &ads, minimum(Source::Ads))?,
            inspect(Source::Privacy, &privacy, minimum(Source::Privacy))?,
        );
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        if !plausible(versions, now) {
            return Err("Сервер указал дату из будущего");
        }
        if !versions.covers(BUNDLED) {
            return Err(STALE);
        }
        Ok(Self {
            ads,
            privacy,
            versions,
        })
    }
    fn write(&self, out: &mut impl Write) -> io::Result<()> {
        out.write_all(MAGIC)?;
        out.write_all(&(self.ads.len() as u32).to_le_bytes())?;
        out.write_all(&(self.privacy.len() as u32).to_le_bytes())?;
        out.write_all(self.ads.as_bytes())?;
        out.write_all(self.privacy.as_bytes())?;
        out.write_all(&adler32(self.ads.as_bytes()).to_le_bytes())?;
        out.write_all(&adler32(self.privacy.as_bytes()).to_le_bytes())
    }
    fn read(mut f: impl Read, minimum: fn(Source) -> usize) -> Result<Self> {
        let mut head = [0u8; 16];
        f.read_exact(&mut head).map_err(|_| CACHE)?;
        if &head[..8] != MAGIC {
            return Err(CACHE);
        }
        let mut field = |at: usize| -> Result<String> {
            let n = u32::from_le_bytes(head[at..at + 4].try_into().unwrap()) as usize;
            if !(1..=LIMIT).contains(&n) {
                return Err(CACHE);
            }
            let mut v = vec![0; n];
            f.read_exact(&mut v).map_err(|_| CACHE)?;
            String::from_utf8(v).map_err(|_| CACHE)
        };
        let ads = field(8)?;
        let privacy = field(12)?;
        let mut tail = [0u8; 8];
        f.read_exact(&mut tail).map_err(|_| CACHE)?;
        if tail[..4] != adler32(ads.as_bytes()).to_le_bytes()
            || tail[4..] != adler32(privacy.as_bytes()).to_le_bytes()
        {
            return Err(CACHE);
        }
        if f.read(&mut [0u8; 1]).map_err(|_| CACHE)? != 0 {
            return Err(CACHE);
        }
        Self::new(ads, privacy, minimum)
    }
}
struct Slots {
    valid: Vec<(usize, Pair)>,
    damaged: bool,
}
fn slots(dir: &Path, minimum: fn(Source) -> usize) -> Slots {
    let (mut valid, mut damaged) = (Vec::new(), false);
    for (slot, name) in FILES.iter().enumerate() {
        let file_path = dir.join(name);
        match fs::symlink_metadata(&file_path) {
            Ok(m) if !m.file_type().is_file() || m.len() > 24 + (2 * LIMIT) as u64 => {
                damaged = true;
                continue;
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => {
                damaged = true;
                continue;
            }
            _ => (),
        }
        match File::open(file_path) {
            Ok(f) => match Pair::read(f, minimum) {
                Ok(p) => valid.push((slot, p)),
                Err(_) => damaged = true,
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(_) => damaged = true,
        }
    }
    valid.sort_by_key(|(_, p)| std::cmp::Reverse(p.versions));
    Slots { valid, damaged }
}
fn write_pair(dir: &Path, slot: usize, pair: &Pair) -> Result<()> {
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let dest = dir.join(FILES[slot]);
    let tmp = dir.join(format!(
        ".{}-{}.partial",
        std::process::id(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    ));
    let mut f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)
        .map_err(|_| IO)?;
    let write = pair.write(&mut f).and_then(|()| f.sync_all());
    drop(f);
    let result = write.and_then(|()| fs::rename(&tmp, dest));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result.map_err(|_| IO)
}
#[cfg(windows)]
fn lock_writer(dir: &Path) -> Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(dir.join("writer.lock"))
        .map_err(|e| {
            if e.raw_os_error() == Some(32) {
                WRITER_BUSY
            } else {
                IO
            }
        })
}
#[cfg(not(windows))]
mod writer_fixture {
    // Only used for unsupported Linux refresh and offline tests. Model the
    // Windows exclusive file handle without making independent fixtures wait.
    use super::*;
    use std::path::PathBuf;
    static ACTIVE: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    pub(super) struct Guard(PathBuf);
    impl Drop for Guard {
        fn drop(&mut self) {
            ACTIVE.get().unwrap().lock().unwrap().remove(&self.0);
        }
    }
    pub(super) fn lock_writer(dir: &Path) -> Result<Guard> {
        let p = dir.to_path_buf();
        if !ACTIVE
            .get_or_init(Default::default)
            .lock()
            .unwrap()
            .insert(p.clone())
        {
            return Err(WRITER_BUSY);
        }
        Ok(Guard(p))
    }
}
#[cfg(not(windows))]
use writer_fixture::lock_writer;

enum Outcome {
    Bundled,
    Cached(Versions, bool),
    Current,
    Installed(Versions),
}
fn load_impl<P>(
    dir: &Path,
    minimum: fn(Source) -> usize,
    prepare: impl Fn(&str, &str) -> Result<P>,
    install: impl Fn(P),
) -> Result<Outcome> {
    let slots = slots(dir, minimum);
    let mut bad = slots.damaged;
    for (_, pair) in slots.valid {
        if let Ok(p) = prepare(&pair.ads, &pair.privacy) {
            install(p);
            return Ok(Outcome::Cached(pair.versions, bad));
        } else {
            bad = true;
        }
    }
    if bad {
        Err(CACHE)
    } else {
        Ok(Outcome::Bundled)
    }
}
fn update_impl<P>(
    dir: &Path,
    active: Versions,
    minimum: fn(Source) -> usize,
    mut fetch: impl FnMut(Source) -> Result<String>,
    prepare: impl Fn(&str, &str) -> Result<P>,
    install: impl Fn(P),
) -> Result<Outcome> {
    fs::create_dir_all(dir).map_err(|_| IO)?;
    // The per-process busy flag serializes UI events; take the cross-process
    // lock before any GET to reject a duplicate refresh from another window.
    let _guard = lock_writer(dir)?;
    let pair = Pair::new(fetch(Source::Ads)?, fetch(Source::Privacy)?, minimum)?;
    if !pair.versions.covers(active) {
        return Err(STALE);
    }
    let ready = prepare(&pair.ads, &pair.privacy)?;
    let mut keep = None;
    let mut already_saved = false;
    for (slot, old) in slots(dir, minimum).valid {
        let exact =
            pair.versions == old.versions && pair.ads == old.ads && pair.privacy == old.privacy;
        // A historically valid file can fail compilation under a newer
        // browser/compiler. Use the most recent working slot, not merely one
        // whose header parsed. Otherwise a repair overwrites its own fallback.
        if !exact && old.versions != active && prepare(&old.ads, &old.privacy).is_err() {
            continue;
        }
        if !pair.versions.covers(old.versions) {
            return Err(STALE);
        }
        if (pair.versions.0 == old.versions.0 && pair.ads != old.ads)
            || (pair.versions.1 == old.versions.1 && pair.privacy != old.privacy)
        {
            return Err(INVALID);
        }
        keep = Some(slot);
        already_saved = exact;
        break;
    }
    if pair.versions == active {
        return Ok(Outcome::Current);
    }
    if !already_saved {
        write_pair(dir, keep.map_or(0, |i| 1 - i), &pair)?;
    }
    install(ready);
    Ok(Outcome::Installed(pair.versions))
}

#[derive(Clone)]
pub(crate) struct Status {
    pub(crate) busy: bool,
    pub(crate) summary: String,
    pub(crate) versions: String,
    pub(crate) revision: u64,
}
struct State {
    status: Status,
    active: Versions,
    initialized: bool,
}
fn state() -> std::sync::MutexGuard<'static, State> {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    STATE
        .get_or_init(|| {
            Mutex::new(State {
                status: Status {
                    busy: false,
                    summary: "Встроенные списки".into(),
                    versions: BUNDLED.label(),
                    revision: 0,
                },
                active: BUNDLED,
                initialized: false,
            })
        })
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}
pub(crate) fn status() -> Status {
    state().status.clone()
}
fn finish(result: Result<Outcome>) {
    let mut s = state();
    let (versions, msg) = match result {
        Ok(Outcome::Installed(v)) => (Some(v), "Списки обновлены".to_owned()),
        Ok(Outcome::Current) => (None, "Проверено: установлена свежая версия".into()),
        Ok(Outcome::Cached(v, false)) => (Some(v), "Сохранённые списки".into()),
        Ok(Outcome::Cached(v, true)) => (Some(v), "Используется сохранённая рабочая копия".into()),
        Ok(Outcome::Bundled) => (None, "Встроенные списки".into()),
        Err(e) => (None, format!("{e}. Списки не изменены.")),
    };
    if let Some(v) = versions {
        s.active = v;
        s.status.versions = v.label();
    }
    s.status.busy = false;
    s.status.summary = msg;
    s.status.revision = s.status.revision.wrapping_add(1);
}
fn begin(profile: &Path, manual: bool) -> bool {
    let active = {
        let mut s = state();
        if s.status.busy || (!manual && s.initialized) {
            return false;
        }
        s.initialized = true;
        s.status.busy = true;
        s.status.summary = if manual {
            "Проверяем списки…"
        } else {
            "Загружаем сохранённые списки…"
        }
        .into();
        s.status.revision = s.status.revision.wrapping_add(1);
        s.active
    };
    let dir = profile.join("shield-lists-v1");
    if std::thread::Builder::new()
        .name("shield-lists".into())
        .spawn(move || {
            let r = if manual {
                let until = Instant::now() + Duration::from_secs(55);
                update_impl(
                    &dir,
                    active,
                    Source::min_rules,
                    |src| transport::fetch(src, until),
                    shield_runtime::prepare,
                    shield_runtime::install,
                )
            } else {
                load_impl(
                    &dir,
                    Source::min_rules,
                    shield_runtime::prepare,
                    shield_runtime::install,
                )
            };
            finish(r)
        })
        .is_err()
    {
        finish(Err("Не удалось запустить обновление"));
        return false;
    }
    true
}
// Startup is strictly read-only, local and asynchronous.
pub(crate) fn load_cached(profile: &Path) {
    begin(profile, false);
}
pub(crate) fn request(profile: &Path) -> bool {
    begin(profile, true)
}

fn stream(
    mut reader: impl Read,
    declared: Option<usize>,
    deadline: Instant,
    max: usize,
) -> Result<String> {
    if declared.is_some_and(|n| n == 0 || n > max) {
        return Err(INVALID);
    }
    let mut bytes = Vec::with_capacity(declared.unwrap_or(0).min(64 * 1024));
    let mut buf = [0; 16 * 1024];
    loop {
        if Instant::now() >= deadline {
            return Err(NETWORK);
        }
        let n = reader.read(&mut buf).map_err(|_| NETWORK)?;
        if Instant::now() >= deadline {
            return Err(NETWORK);
        }
        if n == 0 {
            break;
        }
        if n > max.saturating_sub(bytes.len()) {
            return Err(INVALID);
        }
        bytes.extend_from_slice(&buf[..n]);
    }
    if declared.is_some_and(|n| n != bytes.len()) {
        return Err(INVALID);
    }
    String::from_utf8(bytes).map_err(|_| INVALID)
}
fn response_type(value: &str) -> bool {
    value
        .split(';')
        .next()
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("text/plain"))
}
#[cfg(not(windows))]
mod transport {
    use super::*;
    pub(super) fn fetch(_: Source, _: Instant) -> Result<String> {
        Err("Обновление доступно в Windows")
    }
}

#[cfg(windows)]
mod transport {
    use super::*;
    use std::{ffi::c_void, ptr::null};

    // Keep the shared WinHTTP ABI identical to the release updater in update.rs.
    type H = isize;
    type W = *const u16;
    #[link(name = "winhttp")]
    extern "system" {
        fn WinHttpOpen(agent: W, mode: u32, proxy: W, bypass: W, flags: u32) -> H;
        fn WinHttpSetTimeouts(h: H, resolve: i32, connect: i32, send: i32, recv: i32) -> i32;
        fn WinHttpConnect(h: H, host: W, port: u16, res: u32) -> H;
        fn WinHttpOpenRequest(
            h: H,
            verb: W,
            uri: W,
            version: W,
            referer: W,
            accept: *const W,
            flags: u32,
        ) -> H;
        fn WinHttpSetOption(h: H, opt: u32, buf: *const c_void, size: u32) -> i32;
        fn WinHttpSendRequest(
            h: H,
            hdr: W,
            len: u32,
            body: H,
            size: u32,
            total: u32,
            ctx: usize,
        ) -> i32;
        fn WinHttpReceiveResponse(h: H, res: H) -> i32;
        fn WinHttpQueryHeaders(
            h: H,
            level: u32,
            name: W,
            out: *mut u32,
            len: *mut u32,
            idx: H,
        ) -> i32;
        fn WinHttpReadData(h: H, buf: *mut u8, size: u32, read: *mut u32) -> i32;
        fn WinHttpCloseHandle(h: H) -> i32;
    }
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }
    struct Handle(H);
    impl Handle {
        fn new(h: H) -> Result<Self> {
            if h == 0 {
                Err(NETWORK)
            } else {
                Ok(Self(h))
            }
        }
    }
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
    struct Body(H);
    impl Read for Body {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let mut n = 0;
            if unsafe { WinHttpReadData(self.0, buf.as_mut_ptr(), buf.len() as u32, &mut n) } == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(n as usize)
        }
    }
    fn header(q: H, which: u32) -> Result<Option<String>> {
        // Only short, single-purpose response headers are permitted.
        #[repr(align(4))]
        struct Aligned([u16; 192]);
        let mut aligned = Aligned([0u16; 192]);
        let buf = &mut aligned.0;
        let mut size = (buf.len() * 2) as u32;
        if unsafe { WinHttpQueryHeaders(q, which, null(), buf.as_mut_ptr().cast(), &mut size, 0) }
            == 0
        {
            if io::Error::last_os_error().raw_os_error() == Some(12150) {
                return Ok(None);
            }
            return Err(INVALID);
        }
        if size % 2 != 0 || size as usize > buf.len() * 2 {
            return Err(INVALID);
        }
        String::from_utf16(&buf[..size as usize / 2])
            .map(|s| Some(s.trim_end_matches('\0').to_owned()))
            .map_err(|_| INVALID)
    }
    pub(super) fn fetch(src: Source, deadline: Instant) -> Result<String> {
        if Instant::now() >= deadline {
            return Err(NETWORK);
        }
        // Independent OS HTTPS session, never WebView cookies/credentials,
        // referrer or tab URL. OS certificate verification remains enabled.
        unsafe {
            let session = Handle::new(WinHttpOpen(
                wide("NOIVARD Filter Updater").as_ptr(),
                4,
                null(),
                null(),
                0,
            ))?;
            if WinHttpSetTimeouts(session.0, 4000, 6000, 6000, 6000) == 0 {
                return Err(NETWORK);
            }
            let conn = Handle::new(WinHttpConnect(
                session.0,
                wide("easylist.to").as_ptr(),
                443,
                0,
            ))?;
            let request = Handle::new(WinHttpOpenRequest(
                conn.0,
                wide("GET").as_ptr(),
                wide(src.path()).as_ptr(),
                null(),
                null(),
                null(),
                0x0080_0100,
            ))?;
            // WINHTTP_OPTION_DISABLE_FEATURE on this request, before any GET:
            // WINHTTP_DISABLE_COOKIES | REDIRECTS | AUTHENTICATION (winhttp.h).
            let disabled = 0x1u32 | 0x2 | 0x4;
            if WinHttpSetOption(request.0, 63, (&disabled as *const u32).cast(), 4) == 0 {
                return Err(NETWORK);
            }
            let headers = wide("Accept: text/plain\r\nAccept-Encoding: identity\r\n");
            if WinHttpSendRequest(
                request.0,
                headers.as_ptr(),
                (headers.len() - 1) as u32,
                0,
                0,
                0,
                0,
            ) == 0
                || WinHttpReceiveResponse(request.0, 0) == 0
            {
                return Err(NETWORK);
            }
            if header(request.0, 19)?.as_deref() != Some("200") {
                return Err("Сервер не вернул списки");
            }
            if !header(request.0, 1)?.as_deref().is_some_and(response_type) {
                return Err(INVALID);
            }
            let declared = header(request.0, 5)?
                .map(|v| v.parse::<usize>().map_err(|_| INVALID))
                .transpose()?;
            stream(Body(request.0), declared, deadline, LIMIT)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    struct Temp(std::path::PathBuf);
    impl Temp {
        fn new() -> Self {
            static N: AtomicU64 = AtomicU64::new(0);
            let p = std::env::temp_dir().join(format!(
                "nv-shield-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn fixture(src: Source, v: u64) -> String {
        format!("[Adblock Plus 2.0]\n! Version: {v}\n! Title: {}\n! Licence: https://easylist.to/pages/licence.html\n||ordinary.test^$script\n||popup.fixture.test^$popup\nfixture.test##.sponsor\n",src.title())
    }
    const FIRST: u64 = 202612211500;
    const NEXT: u64 = 202612221230;
    fn three(_: Source) -> usize {
        3
    }
    fn sample(dir: &Path, v: u64, active: Versions) -> Result<Outcome> {
        update_impl(
            dir,
            active,
            three,
            |s| Ok(fixture(s, v)),
            |_, _| Ok(()),
            |_| {},
        )
    }
    #[test]
    fn pinned_endpoint_metadata_limits_and_bundled_floor() {
        assert_eq!(Source::Ads.path(), "/easylist/easylist.txt");
        assert_eq!(Source::Privacy.path(), "/easylist/easyprivacy.txt");
        let a = include_str!("../assets/filters/easylist.txt");
        let p = include_str!("../assets/filters/easyprivacy.txt");
        assert_eq!(
            BUNDLED,
            Versions(
                inspect(Source::Ads, a, Source::Ads.min_rules()).unwrap(),
                inspect(Source::Privacy, p, Source::Privacy.min_rules()).unwrap()
            )
        );
        let base = fixture(Source::Ads, FIRST);
        assert!(inspect(Source::Ads, &base, 4).is_err());
        let dup = base.replace("||ordinary.test^$script", "||popup.fixture.test^$popup");
        assert!(inspect(Source::Ads, &dup, 3).is_err());
        assert!(inspect(Source::Privacy, &base, 3).is_err());
        assert!(inspect(
            Source::Ads,
            &base.replace("! Version:", "! Version: 202703011001\n! Version:"),
            3
        )
        .is_err());
        assert!(inspect(
            Source::Ads,
            &base.replace("licence.html", "not-upstream"),
            3
        )
        .is_err());
        assert!(inspect(Source::Ads, &base.replace("sponsor", "spon\0sor"), 3).is_err());
        assert!(inspect(Source::Ads, base.trim_end(), 3).is_err());
        assert!(inspect(
            Source::Ads,
            &format!("{base}{}\n", "x".repeat(MAX_LINE + 1)),
            3
        )
        .is_err());
        for v in [
            "202702291100",
            "202713011100",
            "202701001100",
            "202701012400",
            "202701011260",
            "20271201123X",
        ] {
            assert_eq!(stamp(v), None);
        }
        assert_eq!(stamp("202802291100"), Some(202802291100));
        assert_eq!(unix_seconds(202601010000), 1_767_225_600);
        assert_eq!(
            unix_seconds(202803010000) - unix_seconds(202802280000),
            2 * 86_400
        );
        assert!(plausible(BUNDLED, 0));
        let now = unix_seconds(202701010000);
        assert!(plausible(Versions(202701080000, 202701010000), now));
        assert!(!plausible(Versions(202701080001, 202701010000), now));
        assert!(!plausible(Versions(209912312359, 202701010000), now));
    }
    #[test]
    fn never_applies_half_pair_or_failed_compile_or_save() {
        let t = Temp::new();
        let calls = RefCell::new(Vec::new());
        let compiled = Cell::new(false);
        let applied = Cell::new(false);
        let failed = update_impl(
            &t.0,
            BUNDLED,
            three,
            |s| {
                calls.borrow_mut().push(s);
                if s == Source::Privacy {
                    return Err(NETWORK);
                }
                Ok(fixture(s, FIRST))
            },
            |_, _| {
                compiled.set(true);
                Ok(())
            },
            |_| applied.set(true),
        );
        assert_eq!(failed.err(), Some(NETWORK));
        assert_eq!(calls.borrow().as_slice(), [Source::Ads, Source::Privacy]);
        assert!(!compiled.get() && !applied.get());
        assert!(FILES.into_iter().all(|f| !t.0.join(f).exists()));
        assert!(matches!(
            sample(&t.0, FIRST, BUNDLED),
            Ok(Outcome::Installed(_))
        ));
        let before = fs::read(t.0.join(FILES[0])).unwrap();
        let corrupt = update_impl(
            &t.0,
            Versions(FIRST, FIRST),
            three,
            |s| Ok(fixture(s, NEXT)),
            |_, _| Err("fixture compiler error"),
            |_: ()| applied.set(true),
        );
        assert_eq!(corrupt.err(), Some("fixture compiler error"));
        assert!(!applied.get());
        // Force the alternative destination to be a directory: rename fails.
        fs::create_dir(t.0.join(FILES[1])).unwrap();
        let io_fail = update_impl(
            &t.0,
            Versions(FIRST, FIRST),
            three,
            |s| Ok(fixture(s, NEXT)),
            |_, _| Ok(()),
            |_| applied.set(true),
        );
        assert_eq!(io_fail.err(), Some(IO));
        assert!(!applied.get());
        assert_eq!(fs::read(t.0.join(FILES[0])).unwrap(), before);
        assert!(!fs::read_dir(&t.0)
            .unwrap()
            .flatten()
            .any(|p| p.path().extension().is_some_and(|s| s == "partial")));
    }
    #[test]
    fn uses_previous_slot_offline_and_keeps_active_on_rollback() {
        let t = Temp::new();
        assert!(matches!(
            load_impl(&t.0, three, |_, _| Ok(()), |_| {}),
            Ok(Outcome::Bundled)
        ));
        assert!(sample(&t.0, FIRST, BUNDLED).is_ok());
        assert!(sample(&t.0, NEXT, Versions(FIRST, FIRST)).is_ok());
        assert!(matches!(
            sample(&t.0, NEXT, Versions(NEXT, NEXT)),
            Ok(Outcome::Current)
        ));
        // An outdated running window may not replace the newer on-disk rules.
        assert_eq!(sample(&t.0, FIRST, BUNDLED).err(), Some(STALE));
        // Equal version with different payload is not an update.
        let changed = update_impl(
            &t.0,
            Versions(NEXT, NEXT),
            three,
            |s| Ok(fixture(s, NEXT).replace("ordinary.test", "changed.test")),
            |_, _| Ok(()),
            |_| panic!("unexpected activation"),
        );
        assert_eq!(changed.err(), Some(INVALID));
        let recovered = load_impl(
            &t.0,
            three,
            |a, _| {
                if a.contains(&NEXT.to_string()) {
                    Err(INVALID)
                } else {
                    Ok(())
                }
            },
            |_| {},
        );
        assert!(matches!(
            recovered,
            Ok(Outcome::Cached(Versions(FIRST, FIRST), true))
        ));
        fs::write(t.0.join(FILES[1]), b"truncated").unwrap();
        assert!(matches!(
            load_impl(&t.0, three, |_, _| Ok(()), |_| {}),
            Ok(Outcome::Cached(Versions(FIRST, FIRST), true))
        ));
        fs::write(t.0.join(FILES[0]), b"corrupt").unwrap();
        assert_eq!(
            load_impl(&t.0, three, |_, _| Ok(()), |_| panic!()).err(),
            Some(CACHE)
        );
    }
    #[test]
    fn another_window_refuses_before_fetch_or_compile() {
        let t = Temp::new();
        let _pending = lock_writer(&t.0).unwrap();
        let res = update_impl(
            &t.0,
            BUNDLED,
            three,
            |_| panic!("duplicate GET"),
            |_, _| panic!("duplicate compile"),
            |_: ()| panic!("duplicate install"),
        );
        assert_eq!(res.err(), Some(WRITER_BUSY));
    }
    #[test]
    fn repair_replaces_unusable_slot_and_preserves_previous_working_pair() {
        let t = Temp::new();
        assert!(sample(&t.0, FIRST, BUNDLED).is_ok());
        assert!(sample(&t.0, NEXT, Versions(FIRST, FIRST)).is_ok());
        let earlier = fs::read(t.0.join(FILES[0])).unwrap();
        let repair = 202612211550;
        let r = update_impl(
            &t.0,
            Versions(FIRST, FIRST),
            three,
            |s| Ok(fixture(s, repair)),
            |a, _| {
                if a.contains(&NEXT.to_string()) {
                    Err(INVALID)
                } else {
                    Ok(())
                }
            },
            |_| {},
        );
        assert!(matches!(r,Ok(Outcome::Installed(Versions(v,_))) if v == repair));
        assert_eq!(fs::read(t.0.join(FILES[0])).unwrap(), earlier);
        fs::write(t.0.join(FILES[1]), b"interrupted repair").unwrap();
        assert!(matches!(
            load_impl(&t.0, three, |_, _| Ok(()), |_| {}),
            Ok(Outcome::Cached(Versions(FIRST, FIRST), true))
        ));
    }
    #[test]
    fn reader_enforces_size_mime_framing_and_time() {
        let now = || Instant::now() + Duration::from_secs(1);
        assert_eq!(stream(&b"ok"[..], None, now(), 2).as_deref(), Ok("ok"));
        assert!(stream(&b"abc"[..], None, now(), 2).is_err());
        assert!(stream(&b"ok"[..], Some(4), now(), 8).is_err());
        assert!(stream(&b"ok"[..], Some(300), now(), 8).is_err());
        assert!(stream(&b"\xff"[..], None, now(), 2).is_err());
        assert!(stream(&b"ok"[..], Some(2), Instant::now(), 8).is_err());
        assert!(response_type("Text/Plain; charset=utf-8"));
        assert!(!response_type("text/html"));
        let pair = Pair::new(
            fixture(Source::Ads, FIRST),
            fixture(Source::Privacy, FIRST),
            three,
        )
        .unwrap();
        let mut v = vec![];
        pair.write(&mut v).unwrap();
        assert_eq!(adler32(b"Wikipedia"), 0x11E60398);
        let mut bitflip = v.clone();
        let idx = bitflip.windows(8).position(|w| w == b"ordinary").unwrap();
        bitflip[idx] = b'e';
        assert!(Pair::read(&bitflip[..], three).is_err());
        assert!(Pair::read(&v[..v.len() - 1], three).is_err());
        v.push(0);
        assert!(Pair::read(&v[..], three).is_err());
        v[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Pair::read(&v[..], three).is_err());
    }
}
