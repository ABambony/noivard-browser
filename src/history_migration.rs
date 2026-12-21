//! A user-selected History/places.sqlite can move recent HTTP(S) link history.
//! SQLite only sees a private read-only in-memory image, never the source path.
use crate::{bookmark_import::key, host, App, Link, Prefs};
use std::{
    collections::HashSet,
    ffi::{c_char, c_int, c_uint, c_void, CStr, OsStr},
    fs,
    io::Read,
    path::Path,
    ptr,
    time::{Duration, Instant, SystemTime},
};
type Result<T> = std::result::Result<T, &'static str>;
pub(crate) const DISABLED: &str =
    "Импорт истории доступен в обычном окне, когда запись истории включена";
pub(crate) const STALE: &str = "История изменилась в другом окне. Откройте предпросмотр снова";
const ACCESS: &str =
    "Не удалось прочитать файл. Полностью закройте исходный браузер и попробуйте снова";
const INVALID: &str =
    "Не удалось прочитать историю: неподдерживаемый, повреждённый или слишком сложный файл";
const BUSY: &str = "Полностью закройте исходный браузер: файл истории ещё меняется";
const SYSTEM: &str = "Системная библиотека SQLite недоступна";
const SAVE: &str = "Не удалось сохранить историю NOIVARD";
const HEADER: &[u8] = b"SQLite format 3\0";
const MAX_BYTES: u64 = 128 * 1024 * 1024;
const MAX_SCAN: usize = 5000;
const LIMIT: usize = 500;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Counts {
    pub added: usize,
    pub duplicates: usize,
    pub invalid: usize,
    pub over_limit: usize,
    pub scan_limited: bool,
}
pub(crate) struct ImportPlan {
    source: Vec<Link>,
    additions: Vec<Link>,
    review: Option<Review>,
    pub counts: Counts,
}
impl ImportPlan {
    pub fn refresh(&mut self, local: &[Link]) {
        let mut seen: HashSet<String> = local.iter().filter_map(|l| key(&l.url)).collect();
        self.review = None;
        self.counts.duplicates = 0;
        self.counts.over_limit = 0;
        self.additions.clear();
        let cap = LIMIT.saturating_sub(local.len());
        for l in &self.source {
            if !seen.insert(key(&l.url).expect("source URLs prechecked")) {
                self.counts.duplicates += 1;
            } else if self.additions.len() < cap {
                self.additions.push(l.clone());
            } else {
                self.counts.over_limit += 1;
            }
        }
        self.counts.added = self.additions.len();
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Chromium,
    Firefox,
}
impl Kind {
    fn from(path: &Path) -> Result<Self> {
        let name = path.file_name().and_then(OsStr::to_str).unwrap_or("");
        if name.eq_ignore_ascii_case("History") {
            Ok(Self::Chromium)
        } else if name.eq_ignore_ascii_case("places.sqlite") {
            Ok(Self::Firefox)
        } else {
            Err("Выберите файл History (Chromium) или places.sqlite (Firefox)")
        }
    }
    fn query(self) -> &'static [u8] {
        match self{
            Self::Chromium=>b"SELECT url,title,last_visit_time FROM main.urls WHERE last_visit_time>0 AND hidden=0 ORDER BY last_visit_time DESC,id DESC LIMIT 5001\0",
            Self::Firefox=>b"SELECT url,title,last_visit_date FROM main.moz_places WHERE last_visit_date>0 AND hidden=0 ORDER BY last_visit_date DESC,id DESC LIMIT 5001\0",
        }
    }
}
#[cfg(windows)]
fn local_disk(path: &Path) -> bool {
    use std::{
        os::windows::ffi::OsStrExt,
        path::{Component, Prefix},
    };
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDriveTypeW(root: *const u16) -> u32;
    }
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return false;
    };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
        return false;
    };
    // Exclude UNC, mapped network drives, pipes and device paths.
    let root = format!("{}:\\", char::from(letter));
    let wide: Vec<_> = OsStr::new(&root).encode_wide().chain([0]).collect();
    matches!(unsafe { GetDriveTypeW(wide.as_ptr()) }, 2 | 3 | 5 | 6)
}
#[cfg(not(windows))]
fn local_disk(_: &Path) -> bool {
    true
}
fn check_sidecars(path: &Path) -> Result<()> {
    for (suffix, allow) in [("-wal", 32), ("-journal", 0)] {
        let mut name = path.as_os_str().to_owned();
        name.push(suffix);
        match fs::symlink_metadata(Path::new(&name)) {
            Ok(m) if !m.is_file() || m.len() > allow => return Err(BUSY),
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err(ACCESS),
        }
    }
    Ok(())
}
fn snapshot(path: &Path) -> Result<Vec<u8>> {
    if !local_disk(path) {
        return Err("Выберите файл на локальном диске");
    }
    // Resolve junctions/symlinks, then enforce local storage again.
    #[cfg(windows)]
    {
        use std::{os::windows::fs::MetadataExt, path::Component};
        let mut prefix = std::path::PathBuf::new();
        for cur in path.components() {
            match cur {
                Component::Prefix(_) | Component::RootDir => prefix.push(cur.as_os_str()),
                Component::Normal(n) => {
                    prefix.push(n);
                    let m = fs::symlink_metadata(&prefix).map_err(|_| ACCESS)?;
                    // A symlink, junction, or cloud placeholder may resolve
                    // to a remote file. This parser accepts local regular files.
                    if m.file_attributes() & 0x400 != 0 {
                        return Err("Выберите обычный файл на локальном диске");
                    }
                }
                _ => return Err(ACCESS),
            }
        }
    }
    let path = fs::canonicalize(path).map_err(|_| ACCESS)?;
    if !local_disk(&path) {
        return Err("Выберите файл на локальном диске");
    }
    let mut opt = fs::OpenOptions::new();
    opt.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // While the copy is made, disallow concurrent write/delete handles.
        opt.share_mode(1);
    }
    let file = opt.open(&path).map_err(|_| ACCESS)?;
    let meta = file.metadata().map_err(|_| ACCESS)?;
    if !meta.is_file() || meta.len() < 100 {
        return Err(INVALID);
    }
    if meta.len() > MAX_BYTES {
        return Err("Файл истории больше 128 МиБ");
    }
    check_sidecars(&path)?;
    let modified = meta.modified().map_err(|_| ACCESS)?;
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(meta.len() as usize + 20)
        .map_err(|_| INVALID)?;
    (&file)
        .take(meta.len() + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ACCESS)?;
    let after = file.metadata().map_err(|_| ACCESS)?;
    if after.len() != meta.len()
        || after.modified().map_err(|_| ACCESS)? != modified
        || bytes.len() != meta.len() as usize
    {
        return Err(BUSY);
    }
    check_sidecars(&path)?;
    if !bytes.starts_with(HEADER) || !matches!([bytes[18], bytes[19]], [1, 1] | [2, 2]) {
        return Err(INVALID);
    }
    // SQLite's deserializer cannot open a WAL-mode image. With no committed
    // frames alongside the closed file, change these two bytes in RAM only.
    bytes[18] = 1;
    bytes[19] = 1;
    bytes.resize(bytes.len() + 20, 0);
    Ok(bytes)
}
#[cfg(windows)]
mod dll {
    use super::*;
    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryExW(name: *const u16, file: isize, flags: u32) -> isize;
        fn GetProcAddress(module: isize, name: *const u8) -> isize;
        fn FreeLibrary(module: isize) -> i32;
    }
    pub struct Module(isize);
    impl Module {
        pub fn open() -> Result<Self> {
            let name: Vec<_> = "winsqlite3.dll".encode_utf16().chain([0]).collect();
            let m = unsafe { LoadLibraryExW(name.as_ptr(), 0, 0x800) };
            if m == 0 {
                Err(SYSTEM)
            } else {
                Ok(Self(m))
            }
        }
        pub fn symbol(&self, n: &CStr) -> Result<*mut c_void> {
            let addr = unsafe { GetProcAddress(self.0, n.as_ptr().cast()) } as *mut c_void;
            if addr.is_null() {
                Err(SYSTEM)
            } else {
                Ok(addr)
            }
        }
    }
    impl Drop for Module {
        fn drop(&mut self) {
            unsafe {
                FreeLibrary(self.0);
            }
        }
    }
}
#[cfg(target_os = "linux")]
mod dll {
    use super::*;
    #[link(name = "dl")]
    extern "C" {
        fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
        fn dlclose(handle: *mut c_void) -> c_int;
    }
    pub struct Module(*mut c_void);
    impl Module {
        pub fn open() -> Result<Self> {
            let m = unsafe { dlopen(c"libsqlite3.so.0".as_ptr(), 2) };
            if m.is_null() {
                Err(SYSTEM)
            } else {
                Ok(Self(m))
            }
        }
        pub fn symbol(&self, n: &CStr) -> Result<*mut c_void> {
            let addr = unsafe { dlsym(self.0, n.as_ptr()) };
            if addr.is_null() {
                Err(SYSTEM)
            } else {
                Ok(addr)
            }
        }
    }
    impl Drop for Module {
        fn drop(&mut self) {
            unsafe {
                dlclose(self.0);
            }
        }
    }
}
#[cfg(not(any(windows, target_os = "linux")))]
mod dll {
    use super::*;
    pub struct Module;
    impl Module {
        pub fn open() -> Result<Self> {
            Err(SYSTEM)
        }
        pub fn symbol(&self, _: &CStr) -> Result<*mut c_void> {
            Err(SYSTEM)
        }
    }
}
type DbPtr = *mut c_void;
type StmtPtr = *mut c_void;
type Auth = unsafe extern "C" fn(
    *mut c_void,
    c_int,
    *const c_char,
    *const c_char,
    *const c_char,
    *const c_char,
) -> c_int;
type Progress = unsafe extern "C" fn(*mut c_void) -> c_int;
type ExecCb = unsafe extern "C" fn(*mut c_void, c_int, *mut *mut c_char, *mut *mut c_char) -> c_int;
macro_rules! api{
    ($($n:ident($($args:ty),*) $(->$r:ty)?;)*)=>{
        struct Api{
            _module:dll::Module,
            $($n:unsafe extern "C" fn($($args),*)$(->$r)?,)*
        }
        impl Api{
            fn load()->Result<Self>{
                let module=dll::Module::open()?;
                $(let $n=unsafe{std::mem::transmute::<*mut c_void,unsafe extern "C" fn($($args),*)$(->$r)?>(module.symbol(CStr::from_bytes_with_nul(concat!("sqlite3_", stringify!($n), "\0").as_bytes()).unwrap())?)};)*
                Ok(Self{_module:module,$($n,)*})
            }
        }
    }
}
api! {
    open_v2(*const c_char,*mut DbPtr,c_int,*const c_char)->c_int;
    close(DbPtr)->c_int;
    deserialize(DbPtr,*const c_char,*mut u8,i64,i64,c_uint)->c_int;
    exec(DbPtr,*const c_char,Option<ExecCb>,*mut c_void,*mut *mut c_char)->c_int;
    set_authorizer(DbPtr,Option<Auth>,*mut c_void)->c_int;
    progress_handler(DbPtr,c_int,Option<Progress>,*mut c_void);
    limit(DbPtr,c_int,c_int)->c_int;
    prepare_v3(DbPtr,*const c_char,c_int,c_uint,*mut StmtPtr,*mut *const c_char)->c_int;
    step(StmtPtr)->c_int;
    finalize(StmtPtr)->c_int;
    column_type(StmtPtr,c_int)->c_int;
    column_int64(StmtPtr,c_int)->i64;
    column_text(StmtPtr,c_int)->*const u8;
    column_bytes(StmtPtr,c_int)->c_int;
}
struct Db<'a> {
    api: &'a Api,
    p: DbPtr,
}
impl Api {
    fn open(&self, name: &CStr) -> Result<Db<'_>> {
        let mut p = ptr::null_mut();
        let r =
            unsafe { (self.open_v2)(name.as_ptr(), &mut p, 0x02 | 0x04 | 0x40000, ptr::null()) };
        let db = Db { api: self, p };
        if r == 0 && !p.is_null() {
            Ok(db)
        } else {
            Err(INVALID)
        }
    }
}
impl Drop for Db<'_> {
    fn drop(&mut self) {
        if !self.p.is_null() {
            unsafe {
                (self.api.close)(self.p);
            }
        }
    }
}
impl Db<'_> {
    fn exec(&self, sql: &CStr) -> Result<()> {
        let r = unsafe {
            (self.api.exec)(self.p, sql.as_ptr(), None, ptr::null_mut(), ptr::null_mut())
        };
        if r == 0 {
            Ok(())
        } else {
            Err(INVALID)
        }
    }
}
struct Statement<'a> {
    api: &'a Api,
    p: StmtPtr,
}
impl Drop for Statement<'_> {
    fn drop(&mut self) {
        if !self.p.is_null() {
            unsafe {
                (self.api.finalize)(self.p);
            }
        }
    }
}
impl Statement<'_> {
    fn text(&self, column: c_int, cap: usize) -> Option<&str> {
        if unsafe { (self.api.column_type)(self.p, column) } != 3 {
            return None;
        }
        let p = unsafe { (self.api.column_text)(self.p, column) };
        let n = usize::try_from(unsafe { (self.api.column_bytes)(self.p, column) }).ok()?;
        if p.is_null() || n > cap {
            return None;
        }
        std::str::from_utf8(unsafe { std::slice::from_raw_parts(p, n) }).ok()
    }
}
struct Budget {
    end: Instant,
    ticks: u32,
}
unsafe extern "C" fn budget(ctx: *mut c_void) -> c_int {
    let b = unsafe { &mut *ctx.cast::<Budget>() };
    b.ticks += 1;
    ((b.ticks > 8000) || Instant::now() >= b.end) as c_int
}
unsafe extern "C" fn authorize(
    ctx: *mut c_void,
    op: c_int,
    a: *const c_char,
    b: *const c_char,
    db: *const c_char,
    trig: *const c_char,
) -> c_int {
    if op == 21 && trig.is_null() {
        return 0;
    } // SQLITE_SELECT
    if op != 20 || a.is_null() || b.is_null() || db.is_null() || !trig.is_null() {
        return 1;
    } // SQLITE_READ / SQLITE_DENY
    let (table, stamp): (&[u8], &[u8]) = match unsafe { *ctx.cast::<Kind>() } {
        Kind::Chromium => (b"urls", b"last_visit_time"),
        Kind::Firefox => (b"moz_places", b"last_visit_date"),
    };
    let col = unsafe { CStr::from_ptr(b) }.to_bytes();
    if unsafe { CStr::from_ptr(a) }.to_bytes() == table
        && unsafe { CStr::from_ptr(db) }.to_bytes() == b"main"
        && (matches!(col, b"url" | b"title" | b"hidden" | b"id") || col == stamp)
    {
        0
    } else {
        1
    }
}

pub(crate) fn plan(path: &Path, local: &[Link]) -> Result<ImportPlan> {
    let mut kind = Kind::from(path)?;
    let mut bytes = snapshot(path)?;
    let mut budget_state = Budget {
        end: Instant::now() + Duration::from_secs(3),
        ticks: 0,
    };
    let api = Api::load()?;
    let db = api.open(c":memory:")?;
    let authentic_len = (bytes.len() - 20) as i64;
    if unsafe {
        (api.deserialize)(
            db.p,
            c"main".as_ptr(),
            bytes.as_mut_ptr(),
            authentic_len,
            bytes.len() as i64,
            4,
        )
    } != 0
    {
        return Err(INVALID);
    }
    // No arbitrary SQL, extensions or temp files. Limit work for untrusted input.
    db.exec(c"PRAGMA temp_store=MEMORY; PRAGMA trusted_schema=OFF; PRAGMA query_only=ON")?;
    unsafe {
        (api.limit)(db.p, 0, 2 * 1024 * 1024); // SQLITE_LIMIT_LENGTH
        (api.limit)(db.p, 2, 128); // SQLITE_LIMIT_COLUMN
        (api.limit)(db.p, 4, 1); // SQLITE_LIMIT_COMPOUND_SELECT
        (api.limit)(db.p, 5, 40_000); // SQLITE_LIMIT_VDBE_OP
        (api.limit)(db.p, 7, 0); // SQLITE_LIMIT_ATTACHED
        (api.limit)(db.p, 11, 0); // SQLITE_LIMIT_WORKER_THREADS
        (api.progress_handler)(
            db.p,
            1000,
            Some(budget),
            (&mut budget_state as *mut Budget).cast(),
        );
        if (api.set_authorizer)(db.p, Some(authorize), (&mut kind as *mut Kind).cast()) != 0 {
            return Err(INVALID);
        }
    }
    let sql = kind.query();
    let mut stmt = Statement {
        api: &api,
        p: ptr::null_mut(),
    };
    let r = unsafe {
        (api.prepare_v3)(
            db.p,
            sql.as_ptr().cast(),
            -1,
            4,
            &mut stmt.p,
            ptr::null_mut(),
        )
    }; // SQLITE_PREPARE_NO_VTAB
    if r != 0 || stmt.p.is_null() {
        return Err(INVALID);
    }
    let mut counts = Counts::default();
    let mut source = Vec::new();
    let mut scanned = 0;
    loop {
        match unsafe { (api.step)(stmt.p) } {
            101 => break, // SQLITE_DONE
            100 => {}     // SQLITE_ROW
            _ => return Err(INVALID),
        }
        if scanned >= MAX_SCAN {
            counts.scan_limited = true;
            break;
        }
        scanned += 1;
        let ts_integer =
            unsafe { (api.column_type)(stmt.p, 2) == 1 && (api.column_int64)(stmt.p, 2) > 0 };
        let Some(url) = stmt
            .text(0, 8192)
            .filter(|u| ts_integer && crate::tab_migration::checked_url(u).is_some())
        else {
            counts.invalid += 1;
            continue;
        };
        let label = stmt.text(1, 16 * 1024).unwrap_or("").trim();
        source.push(Link::new(
            if label.is_empty() {
                host(url).unwrap_or("Сайт")
            } else {
                label
            },
            url,
        ));
    }
    let mut plan = ImportPlan {
        source,
        additions: vec![],
        review: None,
        counts,
    };
    plan.refresh(local);
    Ok(plan)
}

// A replacement with the same history (e.g. disable then re-enable, or
// clear then restore the same URLs) must still revoke a previously shown plan.
// Compare actual file identity as well as metadata and the exact history.
#[derive(Debug, PartialEq, Eq)]
struct Stamp {
    identity: (u64, u128),
    written: SystemTime,
    size: u64,
}
#[derive(Debug, PartialEq, Eq)]
struct Revision {
    profile: Option<Stamp>,
    history_clear: Option<Stamp>,
}
struct Review {
    revision: Revision,
    history: Vec<Link>,
}
impl Revision {
    // Called with profile.lock held. Both files share the same writer lock.
    fn read(dir: &Path) -> Result<Self> {
        Ok(Self {
            profile: stamp(&dir.join("profile.txt"))?,
            history_clear: stamp(&dir.join(crate::recovery::PREVIOUS))?,
        })
    }
}
fn stamp(path: &Path) -> Result<Option<Stamp>> {
    let file = match fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(SAVE),
    };
    let metadata = file.metadata().map_err(|_| SAVE)?;
    if !metadata.is_file() {
        return Err(SAVE);
    }
    #[cfg(windows)]
    let identity = native_identity(&file)?;
    #[cfg(unix)]
    let identity = {
        use std::os::unix::fs::MetadataExt;
        (metadata.dev(), u128::from(metadata.ino()))
    };
    #[cfg(not(any(windows, unix)))]
    let identity = return Err(SAVE);
    Ok(Some(Stamp {
        identity,
        written: metadata.modified().map_err(|_| SAVE)?,
        size: metadata.len(),
    }))
}
#[cfg(windows)]
fn native_identity(file: &fs::File) -> Result<(u64, u128)> {
    use std::os::windows::io::AsRawHandle;
    #[repr(C)]
    struct FileIdInfo {
        volume: u64,
        id: [u8; 16],
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetFileInformationByHandleEx(
            file: isize,
            class: u32,
            info: *mut c_void,
            len: u32,
        ) -> i32;
    }
    let mut info = FileIdInfo {
        volume: 0,
        id: [0; 16],
    };
    if unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle() as isize,
            18,
            (&mut info as *mut FileIdInfo).cast(),
            std::mem::size_of::<FileIdInfo>() as u32,
        )
    } == 0
    {
        return Err(SAVE);
    }
    Ok((info.volume, u128::from_ne_bytes(info.id)))
}

impl App {
    fn history_import_disk(&self) -> Result<Prefs> {
        if self.private || self.dir.as_os_str().is_empty() || self.prefs.v[14] == 0 {
            return Err(DISABLED);
        }
        let disk = self.disk_prefs().map_err(|_| SAVE)?;
        if disk.v[14] == 0 {
            return Err(DISABLED);
        }
        Ok(disk)
    }
    pub(crate) fn refresh_history_import(&self, p: &mut ImportPlan) -> Result<()> {
        p.review = None;
        if self.private || self.dir.as_os_str().is_empty() || self.prefs.v[14] == 0 {
            return Err(DISABLED);
        }
        #[cfg(windows)]
        let _guard = crate::profile::lock(&self.dir).map_err(|_| SAVE)?;
        let disk = self.history_import_disk()?;
        let revision = Revision::read(&self.dir)?;
        p.refresh(&disk.history);
        p.review = Some(Review {
            revision,
            history: disk.history,
        });
        Ok(())
    }
    pub(crate) fn save_history_import(&mut self, p: ImportPlan) -> Result<usize> {
        if self.private || self.dir.as_os_str().is_empty() || self.prefs.v[14] == 0 {
            return Err(DISABLED);
        }
        #[cfg(windows)]
        let _guard = crate::profile::lock(&self.dir).map_err(|_| SAVE)?;
        let mut disk = self.history_import_disk()?;
        let review = p.review.ok_or(STALE)?;
        if disk.history != review.history || Revision::read(&self.dir)? != review.revision {
            return Err(STALE);
        }
        if p.additions.is_empty() {
            return Ok(0);
        }
        let n = p.additions.len();
        disk.history.extend(p.additions);
        crate::session::atomic(&self.dir.join("profile.txt"), disk.encode().as_bytes())
            .map_err(|_| SAVE)?;
        self.prefs.history = disk.history.clone();
        self.baseline.history = disk.history;
        Ok(n)
    }
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod tests {
    use super::*;
    use std::ffi::CString;
    fn temp(label: &str) -> std::path::PathBuf {
        crate::tests::test_dir(label)
    }
    const CHROM:&str="CREATE TABLE urls (id INTEGER PRIMARY KEY,url TEXT,title TEXT,visit_count INTEGER,typed_count INTEGER,last_visit_time INTEGER,hidden INTEGER);";
    const FOX:&str="CREATE TABLE moz_places (id INTEGER PRIMARY KEY,url TEXT,title TEXT,rev_host TEXT,visit_count INTEGER,hidden INTEGER,typed INTEGER,frecency INTEGER,last_visit_date INTEGER);";
    fn fixture(path: &Path, sql: &str) {
        let api = Api::load().unwrap();
        let name = CString::new(path.to_str().unwrap()).unwrap();
        let db = api.open(&name).unwrap();
        let sql = CString::new(sql).unwrap();
        db.exec(&sql).unwrap();
    }
    #[test]
    fn chromium_real_sqlite_reads_recent_safe_rows_and_keeps_local_precedence() {
        let d = temp("history-chromium");
        let f = d.join("History");
        fixture(
            &f,
            &format!(
                "{CHROM}
        INSERT INTO urls VALUES (1,'https://last.test/','Last',3,2,100,0),
          (2,'https://first.test/','First',1,1,200,0),
          (3,'HTTPS://FIRST.test:443','Duplicate',2,0,130,0),
          (4,'https://name:pw@secret.test/','Protected',1,0,250,0),
          (5,'file:///private/local','Private',1,1,700,0),
          (6,'https://internal.test/','Hidden',1,1,750,1),
          (7,'https://no-visit.test/','Unvisited',0,1,0,0),
          (8,'https://untitled.test/',NULL,1,0,90,0),
          (9,'https://oauth.test/callback?code=short&state=fixture','Do not save',1,0,450,0),
          (10,'https://storage.test/download?x-amz-signature=fixture','Do not save',1,0,460,0),
          (11,'https://site.test/#access_token=fixture','Do not save',1,0,470,0);
        CREATE TABLE unrelated (data TEXT); INSERT INTO unrelated VALUES ('sentinel-not-history');
        "
            ),
        );
        let original = fs::read(&f).unwrap();
        let existing = Link::new("Kept local", "https://last.test");
        let p = plan(&f, &[existing]).unwrap();
        assert_eq!(
            p.counts,
            Counts {
                added: 2,
                duplicates: 2,
                invalid: 5,
                over_limit: 0,
                scan_limited: false
            }
        );
        assert_eq!(
            p.additions,
            [
                Link::new("First", "https://first.test/"),
                Link::new("untitled.test", "https://untitled.test/")
            ]
        );
        assert_eq!(fs::read(&f).unwrap(), original);
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn firefox_reads_visited_places_not_bookmarks_and_never_evicts_existing_history() {
        let d = temp("history-firefox");
        let f = d.join("places.sqlite");
        fixture(&f,&format!("{FOX}
        INSERT INTO moz_places VALUES (1,'https://one.test/','One','x',1,0,0,30,120),
        (2,'https://two.test/','Two','x',9,0,0,99,119),(3,'https://bookmark-only.test/','Saved','x',0,0,0,20,NULL);
        CREATE TABLE moz_bookmarks (id INTEGER, title TEXT); INSERT INTO moz_bookmarks VALUES (1,'must not read');
        "));
        let local = (0..499)
            .map(|i| Link::new("Existing", &format!("https://existing.test/{i}")))
            .collect::<Vec<_>>();
        let p = plan(&f, &local).unwrap();
        assert_eq!(
            p.counts,
            Counts {
                added: 1,
                over_limit: 1,
                ..Default::default()
            }
        );
        assert_eq!(p.additions, [Link::new("One", "https://one.test/")]);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn refuses_active_wal_and_can_read_clean_snapshot_from_wal_mode() {
        let d = temp("history-wal");
        let f = d.join("History");
        fixture(&f,&format!("PRAGMA journal_mode=WAL; {CHROM} INSERT INTO urls VALUES (1,'https://test.test/','Test',1,0,100,0);"));
        assert_eq!(&fs::read(&f).unwrap()[18..20], &[2, 2]);
        assert_eq!(plan(&f, &[]).unwrap().counts.added, 1);
        let wal = d.join("History-wal");
        fs::write(&wal, [0; 64]).unwrap();
        assert!(matches!(plan(&f, &[]), Err(BUSY)));
        assert_eq!(fs::read(&wal).unwrap(), [0; 64]);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn rejects_views_wrong_schema_corrupt_giant_and_wrong_files() {
        let d = temp("history-invalid");
        let f = d.join("History");
        fixture(&f,"CREATE TABLE secrets(id INTEGER,url TEXT,title TEXT,last_visit_time INTEGER,hidden INTEGER); CREATE VIEW urls AS SELECT * FROM secrets;");
        assert!(matches!(plan(&f, &[]), Err(INVALID)));
        fs::write(&f, [0; 100]).unwrap();
        assert!(matches!(plan(&f, &[]), Err(INVALID)));
        let file = fs::OpenOptions::new().write(true).open(&f).unwrap();
        file.set_len(MAX_BYTES + 1).unwrap();
        drop(file);
        assert!(plan(&f, &[]).is_err());
        assert!(plan(&d.join("Cookies"), &[]).is_err());
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn scan_is_bounded_and_the_first_500_ready_links_remain_sorted() {
        let d = temp("history-cap");
        let f = d.join("History");
        fixture(
            &f,
            &format!(
                "{CHROM}
          WITH RECURSIVE series(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM series WHERE i<5010)
          INSERT INTO urls SELECT i,'https://test.test/'||i,'Title',1,0,i,0 FROM series;"
            ),
        );
        let p = plan(&f, &[]).unwrap();
        assert_eq!(
            p.counts,
            Counts {
                added: 500,
                over_limit: 4500,
                scan_limited: true,
                ..Default::default()
            }
        );
        assert_eq!(p.additions[0].url, "https://test.test/5010");
        assert_eq!(p.additions[499].url, "https://test.test/4511");
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn confirm_rechecks_history_off_and_concurrent_duplicates_preserving_other_settings() {
        let d = temp("history-profile");
        let f = d.join("History");
        fixture(
            &f,
            &format!("{CHROM} INSERT INTO urls VALUES (1,'https://new.test/','New',1,0,100,0);"),
        );
        let mut a = App::new(Prefs::default(), false, d.clone());
        a.prefs.v[6] = 2;
        a.prefs
            .visit(Link::new("Existing", "https://existing.test/"));
        a.persist().unwrap();
        let mut p = plan(&f, &a.prefs.history).unwrap();
        a.refresh_history_import(&mut p).unwrap();
        let mut b = App::new(Prefs::load(&d).unwrap(), false, d.clone());
        b.prefs.v[14] = 0;
        b.prefs.history.clear();
        b.persist().unwrap();
        assert!(matches!(a.save_history_import(p), Err(DISABLED)));
        assert!(Prefs::load(&d).unwrap().history.is_empty());
        b.prefs.v[14] = 1;
        b.persist().unwrap();
        let mut p = plan(&f, &[]).unwrap();
        a.refresh_history_import(&mut p).unwrap();
        b.prefs
            .visit(Link::new("Visited elsewhere", "https://new.test/"));
        b.prefs.v[6] = 1;
        b.persist().unwrap();
        assert!(matches!(a.save_history_import(p), Err(STALE)));
        let saved = Prefs::load(&d).unwrap();
        assert_eq!(
            saved.history,
            [Link::new("Visited elsewhere", "https://new.test/")]
        );
        assert_eq!(saved.v[6], 1);
        let mut p = plan(&f, &[]).unwrap();
        a.private = true;
        assert!(matches!(a.refresh_history_import(&mut p), Err(DISABLED)));
        assert!(matches!(a.save_history_import(p), Err(DISABLED)));
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn a_clear_in_another_window_invalidates_an_old_review() {
        let d = temp("history-clear");
        let f = d.join("History");
        fixture(
            &f,
            &format!("{CHROM} INSERT INTO urls VALUES (1,'https://new.test/','New',1,0,100,0);"),
        );
        let mut a = App::new(Prefs::default(), false, d.clone());
        a.prefs
            .visit(Link::new("Existing", "https://existing.test/"));
        a.persist().unwrap();
        let mut p = plan(&f, &a.prefs.history).unwrap();
        a.refresh_history_import(&mut p).unwrap();
        let mut b = App::new(Prefs::load(&d).unwrap(), false, d.clone());
        b.prefs.history.clear();
        b.persist().unwrap();
        let later = Link::new("New unrelated visit", "https://unrelated.test/");
        b.prefs.visit(later.clone());
        b.persist().unwrap();
        assert!(matches!(a.save_history_import(p), Err(STALE)));
        assert_eq!(Prefs::load(&d).unwrap().history, [later]);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn identical_disk_after_off_on_and_explicit_empty_clear_both_revoke_old_review() {
        let d = temp("history-approval-revision");
        let f = d.join("History");
        fixture(
            &f,
            &format!("{CHROM} INSERT INTO urls VALUES (1,'https://new.test/','New',1,0,100,0);"),
        );
        let mut a = App::new(Prefs::default(), false, d.clone());
        a.persist().unwrap();
        let initial = fs::read(d.join("profile.txt")).unwrap();
        let mut p = plan(&f, &[]).unwrap();
        // A raw plan has not yet been reviewed against this profile.
        assert!(matches!(
            a.save_history_import(plan(&f, &[]).unwrap()),
            Err(STALE)
        ));
        a.refresh_history_import(&mut p).unwrap();
        let mut b = App::new(Prefs::load(&d).unwrap(), false, d.clone());
        b.prefs.v[14] = 0;
        b.persist().unwrap();
        b.prefs.v[14] = 1;
        b.persist().unwrap();
        assert_eq!(fs::read(d.join("profile.txt")).unwrap(), initial);
        assert!(matches!(a.save_history_import(p), Err(STALE)));
        // PREVIOUS is already clear from the first opt-out. A later explicit
        // empty clear must nevertheless invalidate a newly opened review.
        let mut p = plan(&f, &[]).unwrap();
        a.refresh_history_import(&mut p).unwrap();
        let prev = d.join(crate::recovery::PREVIOUS);
        let journal = fs::read(&prev).unwrap();
        crate::recovery::forget(&d).unwrap();
        assert_eq!(fs::read(&prev).unwrap(), journal);
        assert_eq!(fs::read(d.join("profile.txt")).unwrap(), initial);
        assert!(matches!(a.save_history_import(p), Err(STALE)));
        assert!(Prefs::load(&d).unwrap().history.is_empty());
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn confirmation_appends_after_current_visits_and_does_not_overwrite_other_prefs() {
        let d = temp("history-add");
        let f = d.join("History");
        fixture(&f,&format!("{CHROM} INSERT INTO urls VALUES (1,'https://imported.test/','Fresh imported',1,0,100,0);"));
        let a_label = Link::new("First local", "https://existing.test/");
        let mut a = App::new(Prefs::default(), false, d.clone());
        a.prefs.visit(a_label.clone());
        a.persist().unwrap();
        let mut p = plan(&f, &a.prefs.history).unwrap();
        a.refresh_history_import(&mut p).unwrap();
        let b_label = Link::new("New in other window", "https://other.test/");
        let mut b = App::new(Prefs::load(&d).unwrap(), false, d.clone());
        b.prefs.v[6] = 3;
        b.prefs.visit(b_label.clone());
        b.persist().unwrap();
        assert!(matches!(a.save_history_import(p), Err(STALE)));
        let mut p = plan(&f, &a.prefs.history).unwrap();
        a.refresh_history_import(&mut p).unwrap();
        assert_eq!(a.save_history_import(p), Ok(1));
        a.persist().unwrap(); // later App checkpoint must respect unrelated settings edited elsewhere
        let saved = Prefs::load(&d).unwrap();
        assert_eq!(saved.v[6], 3);
        assert_eq!(
            saved.history,
            [
                b_label,
                a_label,
                Link::new("Fresh imported", "https://imported.test/")
            ]
        );
        fs::remove_dir_all(d).unwrap();
    }
}
