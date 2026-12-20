// The repository and executable names are compile-time constants. A release
// manifest can supply only a numeric version, byte count and SHA-256 digest.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX: usize = 32 * 1024 * 1024;
type Error = &'static str;
type Result<T> = std::result::Result<T, Error>;
const INVALID: Error = "Некорректный релиз";
const IO: Error = "Нет доступа к папке браузера";
const NETWORK: Error = "GitHub недоступен";
fn version(s: &str) -> Option<[u32; 3]> {
    let mut parts = s.split('.');
    let mut v = [0; 3];
    for n in &mut v {
        let p = parts.next()?;
        *n = p.parse().ok()?;
        if p != n.to_string() {
            return None;
        }
    }
    parts.next().is_none().then_some(v)
}
#[derive(Debug, PartialEq)]
struct Release {
    tag: String,
    size: usize,
    hash: String,
}
fn parse(data: &[u8], current: &str) -> Result<Option<Release>> {
    let s = std::str::from_utf8(data).map_err(|_| INVALID)?;
    let mut p = s.split_ascii_whitespace();
    let tag = p.next().ok_or(INVALID)?;
    let n = version(tag).ok_or(INVALID)?;
    let size: usize = p.next().ok_or(INVALID)?.parse().map_err(|_| INVALID)?;
    let hash = p.next().ok_or(INVALID)?;
    if p.next().is_some()
        || !(65536..=MAX).contains(&size)
        || hash.len() != 64
        || !hash.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(INVALID);
    }
    Ok((n > version(current).ok_or(INVALID)?).then(|| Release {
        tag: tag.into(),
        size,
        hash: hash.to_ascii_lowercase(),
    }))
}
fn pe64(data: &[u8]) -> bool {
    if data.len() < 64 || !data.starts_with(b"MZ") {
        return false;
    }
    let i = u32::from_le_bytes(data[60..64].try_into().unwrap()) as usize;
    data.get(i..i + 6) == Some(&b"PE\0\0\x64\x86"[..])
}
fn identity(data: &[u8]) -> bool {
    let Ok(s) = std::str::from_utf8(data) else {
        return false;
    };
    // GitHub returns the repository id as the first field of the API response.
    s.split(',')
        .next()
        .is_some_and(|f| f.split_ascii_whitespace().collect::<String>() == "{\"id\":1503862716")
}
#[cfg(windows)]
pub use native::*;
#[cfg(windows)]
mod native {
    use super::*;
    use crate::win::wide;
    use std::{
        env, fs,
        io::{Read, Write},
        os::windows::fs::OpenOptionsExt,
        path::{Path, PathBuf},
        process::Command,
        ptr::null,
        thread,
        time::Duration,
    };
    type H = isize;
    type W = *const u16;
    const WINHTTP_FLAG_SECURE: u32 = 0x00800000;
    const WINHTTP_FLAG_REFRESH: u32 = 0x00000100;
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
            types: *const W,
            flags: u32,
        ) -> H;
        fn WinHttpSendRequest(
            h: H,
            headers: W,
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
    #[link(name = "crypt32")]
    extern "system" {
        fn CryptHashCertificate2(
            alg: W,
            flags: u32,
            res: H,
            bytes: *const u8,
            n: u32,
            out: *mut u8,
            size: *mut u32,
        ) -> i32;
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
    fn get(host: &str, path: &str, limit: usize) -> Result<Vec<u8>> {
        unsafe {
            let s = Handle::new(WinHttpOpen(
                wide("NOIVARD-Browser").as_ptr(),
                4,
                null(),
                null(),
                0,
            ))?;
            if WinHttpSetTimeouts(s.0, 5000, 6000, 8000, 15000) == 0 {
                return Err(NETWORK);
            }
            let c = Handle::new(WinHttpConnect(s.0, wide(host).as_ptr(), 443, 0))?;
            // SECURE | REFRESH. WinHTTP default policy forbids HTTPS -> HTTP.
            let q = Handle::new(WinHttpOpenRequest(
                c.0,
                null(),
                wide(path).as_ptr(),
                null(),
                null(),
                null(),
                WINHTTP_FLAG_SECURE | WINHTTP_FLAG_REFRESH,
            ))?;
            if WinHttpSendRequest(q.0, null(), 0, 0, 0, 0, 0) == 0
                || WinHttpReceiveResponse(q.0, 0) == 0
            {
                return Err(NETWORK);
            }
            let mut status = 0;
            if WinHttpQueryHeaders(q.0, 0x20000013, null(), &mut status, &mut 4, 0) == 0 {
                return Err(NETWORK);
            }
            match status {
                200 => {}
                404 => return Err("Релиз пока недоступен"),
                403 | 429 => return Err("Лимит GitHub, повторите позже"),
                _ => return Err(NETWORK),
            }
            let mut buf = [0u8; 16384];
            let mut out = vec![];
            loop {
                let mut n = 0;
                if WinHttpReadData(q.0, buf.as_mut_ptr(), buf.len() as u32, &mut n) == 0 {
                    return Err(NETWORK);
                }
                if n == 0 {
                    break;
                }
                if out.len() + n as usize > limit {
                    return Err(INVALID);
                }
                out.extend_from_slice(&buf[..n as usize]);
            }
            Ok(out)
        }
    }
    fn hash(data: &[u8]) -> Result<String> {
        let mut out = [0u8; 32];
        let mut n = 32;
        if data.len() > MAX
            || unsafe {
                CryptHashCertificate2(
                    wide("SHA256").as_ptr(),
                    0,
                    0,
                    data.as_ptr(),
                    data.len() as u32,
                    out.as_mut_ptr(),
                    &mut n,
                )
            } == 0
            || n != 32
        {
            return Err(INVALID);
        }
        Ok(out.iter().map(|b| format!("{b:02x}")).collect())
    }
    const EXE: &str = "NOIVARD.exe";
    fn write_new(path: &Path, data: &[u8]) -> Result<()> {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|_| IO)?;
        f.write_all(data).and_then(|_| f.sync_all()).map_err(|_| IO)
    }
    fn locked(path: &Path) -> Result<(fs::File, Vec<u8>)> {
        let file = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(path)
            .map_err(|_| IO)?;
        let mut bytes = vec![];
        (&file)
            .take(MAX as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| IO)?;
        if bytes.len() > MAX {
            return Err(INVALID);
        }
        Ok((file, bytes))
    }
    pub struct Pending {
        pub tag: String,
        path: PathBuf,
        digest: String,
        old: String,
    }
    impl Drop for Pending {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.path);
        }
    }
    impl Pending {
        pub fn apply(mut self) -> Result<()> {
            let (_lock, bytes) = locked(&self.path)?;
            if hash(&bytes)? != self.digest {
                return Err(INVALID);
            }
            Command::new(&self.path)
                .args(["--finish-update", &self.old])
                .spawn()
                .map_err(|_| IO)?;
            self.path.clear();
            Ok(())
        }
    }
    pub type Check = thread::JoinHandle<Result<Option<Pending>>>;
    pub fn check() -> Check {
        thread::spawn(|| {
            let meta = get("api.github.com", "/repos/ABambony/noivard-browser", 65536)?;
            if !identity(&meta) {
                return Err("Проверьте репозиторий");
            }
            let info = get(
                "github.com",
                "/ABambony/noivard-browser/releases/latest/download/update.txt",
                512,
            )?;
            let Some(release) = parse(&info, VERSION)? else {
                return Ok(None);
            };
            let exe = env::current_exe().map_err(|_| IO)?;
            if !exe
                .file_name()
                .unwrap_or_default()
                .eq_ignore_ascii_case(EXE)
            {
                return Err("Верните имя NOIVARD.exe");
            }
            let path = exe.with_file_name(format!("NOIVARD.next-{}.exe", std::process::id()));
            let url = format!(
                "/ABambony/noivard-browser/releases/download/v{}/NOIVARD.exe",
                release.tag
            );
            let buf = get("github.com", &url, release.size)?;
            if buf.len() != release.size || !pe64(&buf) || hash(&buf)? != release.hash {
                return Err("Ошибка проверки файла");
            }
            let old = hash(&locked(&exe)?.1)?;
            write_new(&path, &buf)?;
            Ok(Some(Pending {
                tag: release.tag,
                path,
                digest: release.hash,
                old,
            }))
        })
    }
    // The verified new program installs its own bytes only. No command from the
    // server, no elevation, and no replacement if another instance already won.
    fn install(source: &Path, old: &str) -> Result<()> {
        let target = source.with_file_name(EXE);
        let backup = source.with_file_name("NOIVARD.previous.exe");
        let tmp = source.with_extension("tmp");
        let bytes = locked(source)?.1;
        let original = locked(&target)?.1;
        if hash(&original)? != old {
            return Err(INVALID);
        }
        write_new(&tmp, &bytes)?;
        let _ = fs::remove_file(&backup);
        write_new(&backup, &original)?;
        for _ in 0..100 {
            if hash(&locked(&target)?.1)? != old {
                break;
            }
            if fs::rename(&tmp, &target).is_ok() {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(150));
        }
        let _ = fs::remove_file(tmp);
        Err(IO)
    }
    pub fn helper() -> bool {
        let mut args = env::args_os().skip(1);
        if args.next().as_deref() != Some(std::ffi::OsStr::new("--finish-update")) {
            return false;
        }
        if let (Ok(src), Some(old)) = (env::current_exe(), args.next()) {
            if src
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .starts_with("NOIVARD.next-")
            {
                let failed = src.with_file_name("NOIVARD.update-error");
                if install(&src, &old.to_string_lossy()).is_err() {
                    let _ = write_new(&failed, b"Update failed. Close all windows and retry.");
                } else {
                    let _ = fs::remove_file(failed);
                }
            }
        }
        true
    }
    pub fn cleanup() -> bool {
        let Ok(exe) = env::current_exe() else {
            return false;
        };
        let Some(dir) = exe.parent() else {
            return false;
        };
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                if name
                    .to_string_lossy()
                    .strip_prefix("NOIVARD.next-")
                    .and_then(|s| s.strip_suffix(".exe"))
                    .is_some_and(|s| s.parse::<u32>().is_ok())
                    && entry
                        .metadata()
                        .ok()
                        .and_then(|m| m.modified().ok())
                        .and_then(|t| t.elapsed().ok())
                        .is_some_and(|d| d.as_secs() > 86400)
                {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
        fs::remove_file(dir.join("NOIVARD.update-error")).is_ok()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions() {
        let m = |v: &str| parse(format!("{v} 500000 {}", "a".repeat(64)).as_bytes(), "0.4.0");
        assert!(m("0.4.0").unwrap().is_none());
        assert!(m("0.3.9").unwrap().is_none());
        assert!(m("0.10.0").unwrap().is_some());
        for v in [
            "v1",
            "1.0",
            "01.2.3",
            "1.0.1-beta",
            "9.1.1/a",
            "5.0.0 0",
            "1.2.+3",
        ] {
            assert!(m(v).is_err())
        }
    }
    #[test]
    fn validate() {
        for s in ["0.4.1 0", "1.0.0 900000000", "2.1.0 120000 invalid"] {
            assert!(parse(format!("{s} {}", "e".repeat(64)).as_bytes(), VERSION).is_err())
        }
        assert!(!pe64(b"MZ"));
        let mut b = [0u8; 200];
        b[..2].copy_from_slice(b"MZ");
        b[60] = 70;
        b[70..76].copy_from_slice(b"PE\0\0\x64\x86");
        assert!(pe64(&b));
        b[75] = 0;
        assert!(!pe64(&b));
    }
    #[test]
    fn repo() {
        assert!(identity(
            br#"{ "id": 1503862716, "name":"noivard-browser"}"#
        ));
        assert!(!identity(br#"{"id":123,"other":1503862716}"#));
    }
}
