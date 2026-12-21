// The repository and executable names are compile-time constants. A release
// manifest can supply only a numeric version, byte count and SHA-256 digest.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX: usize = 32 * 1024 * 1024;
type Error = &'static str;
type Result<T> = std::result::Result<T, Error>;
const INVALID: Error = "Некорректный релиз";
const IO: Error = "Нет доступа к папке браузера";
const NETWORK: Error = "GitHub недоступен";
const FORMAT: Error = "Не удалось прочитать релиз";
const WRONG_REPO: Error = "Проверьте репозиторий";
const REPO: &str = "/ABambony/noivard-browser";
const REPO_ID: u64 = 1503862716;
pub const LATEST: &str = "https://github.com/ABambony/noivard-browser/releases/latest";
pub const CURRENT: &str = "Установлена последняя версия";
pub const INTERVAL: std::time::Duration = std::time::Duration::from_secs(60 * 60);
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
pub struct Release {
    pub tag: String,
    size: usize,
    hash: String,
}
impl Release {
    pub fn size_mb(&self) -> f64 {
        self.size as f64 / 1048576.0
    }
}
const SETUP: &str = "NOIVARD-Setup.exe";
fn parse(data: &[u8], current: &str) -> Result<Option<Release>> {
    let r: serde_json::Value = serde_json::from_slice(data).map_err(|_| INVALID)?;
    if r["draft"] != false || r["prerelease"] != false {
        return Err(INVALID);
    }
    let tag = r["tag_name"]
        .as_str()
        .and_then(|s| s.strip_prefix('v'))
        .ok_or(INVALID)?;
    if version(tag).ok_or(INVALID)? <= version(current).ok_or(INVALID)? {
        return Ok(None);
    }
    let asset = r["assets"]
        .as_array()
        .and_then(|items| items.iter().find(|a| a["name"] == SETUP))
        .ok_or(INVALID)?;
    let size = asset["size"].as_u64().ok_or(INVALID)? as usize;
    release(tag, size, asset["digest"].as_str().ok_or(INVALID)?).map(Some)
}
fn release(tag: &str, size: usize, digest: &str) -> Result<Release> {
    let hash = digest.strip_prefix("sha256:").ok_or(INVALID)?;
    if !(65536..=MAX).contains(&size)
        || hash.len() != 64
        || !hash.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(INVALID);
    }
    Ok(Release {
        tag: tag.into(),
        size,
        hash: hash.to_ascii_lowercase(),
    })
}
fn installer(data: &[u8]) -> bool {
    if data.len() < 64 || !data.starts_with(b"MZ") {
        return false;
    }
    let i = u32::from_le_bytes(data[60..64].try_into().unwrap()) as usize;
    // The NSIS bootstrap program is x86 and installs an x64 browser.
    data.get(i..i + 6) == Some(&b"PE\0\0\x4c\x01"[..])
}
fn identity(data: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Value>(data).is_ok_and(|r| r["id"] == REPO_ID)
}

// Only the final URL of GitHub's stable-release redirect supplies a version.
// Never accept a URL from the page, release notes or a clipboard button.
fn stable_tag<'a>(url: &'a str, page: &[u8], current: &str) -> Result<Option<&'a str>> {
    let tag = url
        .strip_prefix(&format!("https://github.com{REPO}/releases/tag/v"))
        .ok_or(INVALID)?;
    let number = version(tag).ok_or(INVALID)?;
    let page = std::str::from_utf8(page).map_err(|_| FORMAT)?;
    let head = page.split_once("</head>").ok_or(FORMAT)?.0;
    let id = head
        .split_once(r#"<meta name="octolytics-dimension-repository_id" content=""#)
        .and_then(|(_, v)| v.split_once('"'))
        .ok_or(FORMAT)?
        .0;
    if id != REPO_ID.to_string() {
        return Err(WRONG_REPO);
    }
    Ok((number > version(current).ok_or(INVALID)?).then_some(tag))
}

fn installer_path(tag: &str) -> String {
    format!("{REPO}/releases/download/v{tag}/{SETUP}")
}

fn asset_digest<'a>(assets: &'a [u8], tag: &str) -> Result<&'a str> {
    let html = std::str::from_utf8(assets).map_err(|_| FORMAT)?;
    let href = format!(r#"href="{}""#, installer_path(tag));
    let mut matches = html.split("</li>").filter(|row| row.contains(&href));
    let row = matches.next().ok_or(FORMAT)?;
    if matches.next().is_some() {
        return Err(INVALID);
    }
    let mut values = row.split("<clipboard-copy ").skip(1).filter_map(|e| {
        let attrs = e.split_once('>')?.0;
        let value = attrs.split_once(r#" value=""#)?.1.split_once('"')?.0;
        value.starts_with("sha256:").then_some(value)
    });
    let digest = values.next().ok_or(FORMAT)?;
    if values.next().is_some() {
        return Err(INVALID);
    }
    Ok(digest)
}
fn asset_origin(url: &str) -> bool {
    url.starts_with(&format!(
        "https://release-assets.githubusercontent.com/github-production-release-asset/{REPO_ID}/"
    ))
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
        fn WinHttpQueryOption(h: H, option: u32, buf: *mut u16, len: *mut u32) -> i32;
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
    // Keep the parent handles alive until the request is closed.
    struct Response {
        query: Handle,
        _connection: Handle,
        _session: Handle,
    }
    impl Response {
        fn url(&self) -> Result<String> {
            let mut buf = vec![0u16; 8192];
            let mut len = (buf.len() * 2) as u32;
            if unsafe { WinHttpQueryOption(self.query.0, 34, buf.as_mut_ptr(), &mut len) } == 0 {
                return Err(NETWORK);
            }
            let end = buf.iter().position(|v| *v == 0).ok_or(INVALID)?;
            String::from_utf16(&buf[..end]).map_err(|_| INVALID)
        }
        fn length(&self) -> Result<usize> {
            let mut size = 0;
            if unsafe {
                WinHttpQueryHeaders(self.query.0, 0x20000005, null(), &mut size, &mut 4, 0)
            } == 0
            {
                return Err(FORMAT);
            }
            Ok(size as usize)
        }
    }
    fn request(host: &str, path: &str, method: &str) -> Result<Response> {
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
                wide(method).as_ptr(),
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
                403 => return Err("GitHub отклонил запрос"),
                429 => return Err("Лимит запросов GitHub"),
                _ => return Err(NETWORK),
            }
            Ok(Response {
                query: q,
                _connection: c,
                _session: s,
            })
        }
    }
    fn read_response(response: Response, limit: usize) -> Result<Vec<u8>> {
        unsafe {
            let q = &response.query;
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
    fn get(host: &str, path: &str, limit: usize) -> Result<Vec<u8>> {
        read_response(request(host, path, "GET")?, limit)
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
        path: PathBuf,
        digest: String,
    }
    impl Drop for Pending {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.path);
        }
    }
    impl Pending {
        pub fn launch(self) -> Result<()> {
            let (_guard, bytes) = locked(&self.path)?;
            if hash(&bytes)? != self.digest {
                return Err(INVALID);
            }
            Command::new(&self.path)
                .current_dir(self.path.parent().ok_or(IO)?)
                .arg("/S")
                .arg(format!("/NOIVARDUPDATE={}", std::process::id()))
                .spawn()
                .map_err(|_| IO)?;
            // The child is an independent NSIS process. The OS keeps its
            // executable mapped until exit, cleanup() removes old packages.
            Ok(())
        }
    }
    pub type Check = thread::JoinHandle<Result<Option<Release>>>;
    pub type Download = thread::JoinHandle<Result<Pending>>;
    fn public_release(current: &str) -> Result<Option<Release>> {
        let page = request("github.com", &format!("{REPO}/releases/latest"), "GET")?;
        let url = page.url()?;
        let Some(tag) = stable_tag(&url, &read_response(page, 1024 * 1024)?, current)? else {
            return Ok(None);
        };
        let assets = get(
            "github.com",
            &format!("{REPO}/releases/expanded_assets/v{tag}"),
            256 * 1024,
        )?;
        let digest = asset_digest(&assets, tag)?;
        let file = request("github.com", &installer_path(tag), "HEAD")?;
        if !asset_origin(&file.url()?) {
            return Err(WRONG_REPO);
        }
        release(tag, file.length()?, digest).map(Some)
    }
    fn api_release() -> Result<Option<Release>> {
        let repo = get("api.github.com", &format!("/repos{REPO}"), 65536)?;
        if !identity(&repo) {
            return Err(WRONG_REPO);
        }
        let info = get(
            "api.github.com",
            &format!("/repos{REPO}/releases/latest"),
            512 * 1024,
        )?;
        parse(&info, VERSION)
    }
    pub fn check() -> Check {
        thread::spawn(|| {
            let result = match public_release(VERSION) {
                // Only transport or markup changes can trigger the API.
                // An unexpected ID, tag or digest always fails closed.
                Err(FORMAT | NETWORK) => api_release(),
                other => other,
            };
            if let Ok(dir) = cache() {
                let marker = dir.join("checked-version");
                if matches!(result, Ok(None)) {
                    let _ = fs::write(marker, VERSION);
                } else {
                    let _ = fs::remove_file(marker);
                }
            }
            result
        })
    }
    // Share only a recent "up to date" result. Never trust an on-disk
    // version, hash or URL to select an installer. Manual checks skip this.
    pub fn remaining() -> Option<std::time::Duration> {
        let marker = cache().ok()?.join("checked-version");
        let meta = fs::metadata(&marker).ok()?;
        if meta.len() != VERSION.len() as u64 || fs::read_to_string(&marker).ok()? != VERSION {
            return None;
        }
        INTERVAL
            .checked_sub(meta.modified().ok()?.elapsed().ok()?)
            .filter(|d| !d.is_zero())
    }
    #[test]
    #[ignore = "live check of the official public Windows installer, without executing it"]
    fn verify_live_release() {
        let current = public_release("0.0.0").unwrap().expect("stable release");
        println!(
            "public release {} {} bytes {}",
            current.tag, current.size, current.hash
        );
        assert_eq!(public_release(&current.tag).unwrap(), None);
        let data = get("github.com", &installer_path(&current.tag), current.size).unwrap();
        assert_eq!(data.len(), current.size);
        assert!(installer(&data));
        assert_eq!(hash(&data).unwrap(), current.hash);
    }
    fn cache() -> Result<PathBuf> {
        let dir = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or(IO)?)
            .join("NOIVARD Studio")
            .join("Updates");
        fs::create_dir_all(&dir).map_err(|_| IO)?;
        Ok(dir)
    }
    pub fn cleanup() {
        if let Ok(files) = cache().and_then(|d| fs::read_dir(d).map_err(|_| IO)) {
            for f in files.flatten() {
                if f.file_name()
                    .to_string_lossy()
                    .strip_prefix("NOIVARD-Setup-")
                    .and_then(|s| s.strip_suffix(".exe"))
                    .is_some_and(|s| s.parse::<u32>().is_ok())
                    && f.metadata()
                        .ok()
                        .and_then(|m| m.modified().ok())
                        .and_then(|m| m.elapsed().ok())
                        .is_some_and(|t| t.as_secs() > 86400)
                {
                    let _ = fs::remove_file(f.path());
                }
            }
        }
    }
    pub fn download(release: Release) -> Download {
        thread::spawn(move || {
            let url = installer_path(&release.tag);
            let bytes = get("github.com", &url, release.size)?;
            if bytes.len() != release.size || !installer(&bytes) || hash(&bytes)? != release.hash {
                return Err("Ошибка проверки установщика");
            }
            let path = cache()?.join(format!("NOIVARD-Setup-{}.exe", std::process::id()));
            let _ = fs::remove_file(&path);
            write_new(&path, &bytes)?;
            Ok(Pending {
                path,
                digest: release.hash,
            })
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(tag: &str) -> serde_json::Value {
        serde_json::json!({"draft":false,"prerelease":false,"tag_name":tag,"assets":[{"name":SETUP,"size":500000,"digest":format!("sha256:{}","f".repeat(64))}]})
    }
    fn read(v: serde_json::Value) -> Result<Option<Release>> {
        parse(v.to_string().as_bytes(), "0.5.0")
    }
    #[test]
    fn versions() {
        assert!(read(fixture("v0.10.0")).unwrap().is_some());
        for tag in ["v0.4.1", "v0.5.0"] {
            assert!(read(fixture(tag)).unwrap().is_none())
        }
        for tag in ["v01.0.0", "v1.0.0/", "v0.6.0-beta", "v0.6", "1.2.3"] {
            assert!(read(fixture(tag)).is_err())
        }
    }
    #[test]
    fn validate() {
        for k in ["draft", "prerelease"] {
            let mut v = fixture("v1.0.0");
            v[k] = true.into();
            assert!(read(v).is_err())
        }
        for (key, val) in [
            ("name", "NOIVARD.exe".into()),
            ("size", 0.into()),
            ("size", (MAX + 1).into()),
            ("digest", "sha256:invalid".into()),
        ] {
            let mut v = fixture("v1.0.0");
            v["assets"][0][key] = val;
            assert!(read(v).is_err())
        }
        assert!(!installer(b"MZ"));
        let mut b = [0; 128];
        b[..2].copy_from_slice(b"MZ");
        b[60] = 64;
        b[64..70].copy_from_slice(b"PE\0\0\x4c\x01");
        assert!(installer(&b));
        b[69] = 0;
        assert!(!installer(&b))
    }
    #[test]
    fn public_channel_pins_identity_and_stable_tag() {
        let url = "https://github.com/ABambony/noivard-browser/releases/tag/v0.8.5";
        let head = r#"<head><meta name="octolytics-dimension-repository_id" content="1503862716" /></head>"#;
        assert_eq!(stable_tag(url, head.as_bytes(), "0.8.4"), Ok(Some("0.8.5")));
        assert_eq!(stable_tag(url, head.as_bytes(), "0.8.5"), Ok(None));
        assert_eq!(
            stable_tag(url, head.replace("1503862716", "123").as_bytes(), "0.8.4"),
            Err(WRONG_REPO)
        );
        for bad in [
            url.replace("github.com", "other.example"),
            format!("{url}-rc1"),
            format!("{url}/extra"),
        ] {
            assert!(stable_tag(&bad, head.as_bytes(), "0.8.4").is_err());
        }
        assert!(!asset_origin("https://release-assets.githubusercontent.com/github-production-release-asset/15038627160/name"));
    }
    #[test]
    fn digest_is_bound_to_the_installer_row() {
        let digest = format!("sha256:{}", "8".repeat(64));
        let row = format!(
            r#"<li><a href="{}"></a><clipboard-copy id="copy" value="{digest}"></clipboard-copy></li>"#,
            installer_path("0.8.5")
        );
        assert_eq!(asset_digest(row.as_bytes(), "0.8.5"), Ok(digest.as_str()));
        assert!(asset_digest(row.as_bytes(), "0.8.6").is_err());
        assert!(asset_digest(row.repeat(2).as_bytes(), "0.8.5").is_err());
        assert!(asset_digest(
            row.replace("<clipboard-copy", "</li><li><clipboard-copy")
                .as_bytes(),
            "0.8.5"
        )
        .is_err());
        assert!(release("0.8.5", 100_000, "sha256:bad").is_err());
    }
    #[test]
    fn repo() {
        assert!(identity(br#"{"owner":{},"id":1503862716}"#));
        assert!(!identity(br#"{"id":123,"other":1503862716}"#))
    }
}
