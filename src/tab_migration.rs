//! Inert, user-selected lists of URLs. No profile lookup, browser state, or
//! navigation. The caller shows this plan first and commits only on consent.
use super::{bookmark_import, bookmark_tree::Entry, clean, host, Link};
use std::{collections::HashSet, fs::File, io::Read, path::Path};

pub const MAX_TABS: usize = 100;
const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_LINES: usize = 10_000;
const NAME: &str = "Импортированные вкладки";
const BAD_FORMAT: &str = "Выберите TXT со списком адресов или HTML-экспорт ссылок";

#[derive(Debug)]
pub struct Plan {
    pub suggested_name: String,
    pub links: Vec<Link>,
    pub duplicates: usize,
    pub invalid: usize,
    pub sensitive: usize,
    pub over_limit: usize,
}
impl Default for Plan {
    fn default() -> Self {
        Self {
            suggested_name: NAME.into(),
            links: Vec::new(),
            duplicates: 0,
            invalid: 0,
            sensitive: 0,
            over_limit: 0,
        }
    }
}
impl Plan {
    pub fn summary(&self) -> String {
        format!(
            "Вкладки: {}. Повторы: {}. Неподдерживаемые адреса: {}. С данными входа: {}. Сверх лимита: {}.",
            self.links.len(), self.duplicates, self.invalid, self.sensitive, self.over_limit
        )
    }
    fn collect(&mut self, seen: &mut HashSet<String>, title: &str, url: &str) {
        let url = url.trim_matches(' ');
        let id = match classify(url) {
            Ok(id) => id,
            Err(Rejected::Invalid) => {
                self.invalid += 1;
                return;
            }
            Err(Rejected::Sensitive) => {
                self.sensitive += 1;
                return;
            }
        };
        if !seen.insert(id) {
            self.duplicates += 1;
        } else if self.links.len() >= MAX_TABS {
            self.over_limit += 1;
        } else {
            let label: String = clean(title).chars().take(120).collect();
            let label = label.trim();
            self.links.push(Link::new(
                if label.is_empty() {
                    host(url).unwrap_or(url)
                } else {
                    label
                },
                url,
            ));
        }
    }
}

enum Rejected {
    Invalid,
    Sensitive,
}
fn classify(url: &str) -> Result<String, Rejected> {
    if url.len() > 8192 {
        return Err(Rejected::Invalid);
    }
    if has_login_url(url) {
        return Err(Rejected::Sensitive);
    }
    bookmark_import::key(url).ok_or(Rejected::Invalid)
}

// Canonical comparison identity; returned rather than used for navigation so
// explicit query parameters and fragments on normal URLs are not rewritten.
pub(crate) fn checked_url(url: &str) -> Option<String> {
    classify(url).ok()
}

fn has_login_url(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once("://") else {
        return false;
    };
    if !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")) {
        return false;
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, suffix) = rest.split_at(end);
    if authority.contains('@') {
        return true;
    }
    let path_end = suffix.find(['?', '#']).unwrap_or(suffix.len());
    let (path, params) = suffix.split_at(path_end);
    if path.contains([';', '%'])
        && path.split('/').any(|segment| {
            let decoded = percent_ascii(segment);
            decoded.split(';').skip(1).any(|p| {
                p.split_once('=')
                    .is_some_and(|(key, value)| !value.is_empty() && sensitive_key(key))
            })
        })
    {
        return true;
    }

    let (mut code, mut state) = (false, false);
    for (key, value) in params
        .split(['?', '#', '&', ';'])
        .filter_map(|part| part.split_once('='))
    {
        if value.is_empty() {
            continue;
        }
        let key = percent_ascii(key);
        if sensitive_key(&key) {
            return true;
        }
        code |= key == "code";
        state |= key == "state";
    }
    // A code on its own is often a normal application query. Only reject
    // it with paired state or an unambiguous authentication path segment.
    code && (state
        || percent_ascii(path).split(['/', ';']).any(|segment| {
            matches!(
                segment,
                "auth"
                    | "oauth"
                    | "oauth2"
                    | "oidc"
                    | "openid"
                    | "authorize"
                    | "login"
                    | "signin"
                    | "sign-in"
            )
        }))
}
pub(crate) fn percent_ascii(raw: &str) -> String {
    let mut i = 0;
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let hex = |b: u8| (b as char).to_digit(16).map(|x| x as u8);
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Some((a, b)) = hex(bytes[i + 1]).zip(hex(bytes[i + 2])) {
                out.push((a * 16 + b).to_ascii_lowercase());
                i += 3;
                continue;
            }
        }
        out.push(bytes[i].to_ascii_lowercase());
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
fn sensitive_key(key: &str) -> bool {
    matches!(
        key,
        "token"
            | "access_token"
            | "id_token"
            | "refresh_token"
            | "auth_token"
            | "api_key"
            | "apikey"
            | "secret"
            | "client_secret"
            | "password"
            | "passwd"
            | "session"
            | "session_id"
            | "sessionid"
            | "jsessionid"
            | "phpsessid"
            | "auth"
            | "authorization"
            | "oauth_token"
            | "oauth_verifier"
            | "session_token"
            | "accesstoken"
            | "refreshtoken"
            | "csrftoken"
            | "_csrf"
            | "signature"
            | "sig"
            | "awsaccesskeyid"
            | "samlresponse"
            | "ticket"
    ) || key.starts_with("x-amz-")
        || key.starts_with("x-goog-")
}

pub fn read_selected(path: &Path) -> Result<Plan, &'static str> {
    let extension = path
        .extension()
        .and_then(|s| s.to_str())
        .ok_or(BAD_FORMAT)?;
    let html = matches!(extension.to_ascii_lowercase().as_str(), "html" | "htm");
    if !html && !extension.eq_ignore_ascii_case("txt") {
        return Err(BAD_FORMAT);
    }
    let meta = path
        .metadata()
        .map_err(|_| "Не удалось открыть список вкладок")?;
    if !meta.is_file() {
        return Err(BAD_FORMAT);
    }
    if meta.len() > MAX_BYTES as u64 {
        return Err("Список вкладок больше 2 МиБ");
    }
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(|_| "Не удалось открыть список вкладок")?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Не удалось прочитать список вкладок")?;
    let mut plan = parse(&bytes, html)?;
    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
        let name: String = clean(stem).chars().take(80).collect();
        if !name.trim().is_empty() {
            plan.suggested_name = name.trim().into();
        }
    }
    Ok(plan)
}
fn parse(bytes: &[u8], html: bool) -> Result<Plan, &'static str> {
    if bytes.len() > MAX_BYTES {
        return Err("Список вкладок больше 2 МиБ");
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|_| "Сохраните список вкладок в UTF-8")?
        .trim_start_matches('\u{feff}');
    let mut plan = Plan::default();
    let mut seen = HashSet::new();
    if html {
        let text = text.trim_start();
        const HEADER: &[u8] = b"<!DOCTYPE NETSCAPE-Bookmark-file-1>";
        if !text
            .as_bytes()
            .get(..HEADER.len())
            .is_some_and(|h| h.eq_ignore_ascii_case(HEADER))
        {
            return Err(BAD_FORMAT);
        }
        // Reuse the bounded, inert parser rather than rendering the HTML.
        let parsed = bookmark_import::plan(text.as_bytes(), &[], &[])?;
        plan.duplicates = parsed.duplicates;
        plan.invalid = parsed.invalid;
        plan.over_limit = parsed.over_limit;
        fn flatten(rows: Vec<Entry>, plan: &mut Plan, seen: &mut HashSet<String>) {
            for e in rows {
                match e {
                    Entry::Folder { children, .. } => flatten(children, plan, seen),
                    Entry::Bookmark(link) => plan.collect(seen, &link.label, &link.url),
                }
            }
        }
        flatten(parsed.entries, &mut plan, &mut seen);
    } else {
        let first = text.trim_start().lines().next().unwrap_or_default();
        if first.starts_with(['<', '{', '['])
            || first.eq_ignore_ascii_case("# Netscape HTTP Cookie File")
        {
            return Err(BAD_FORMAT);
        }
        for (i, line) in text.lines().enumerate() {
            if i >= MAX_LINES {
                return Err("Слишком много строк в списке вкладок");
            }
            let line = line.trim_matches(' ');
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (title, url) = line.split_once('\t').unwrap_or(("", line));
            plan.collect(&mut seen, title, url);
        }
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_count_and_order_exclude_credentials_and_nonweb() {
        let p = parse(
            include_bytes!("../tests/fixtures/tab-import/Вкладки.txt"),
            false,
        )
        .unwrap();
        assert_eq!(
            p.links.iter().map(|l| l.url.as_str()).collect::<Vec<_>>(),
            [
                "HTTPS://one.test:443",
                "https://two.test/watch?v=movie#part",
                "http://[::1]:8080/page"
            ]
        );
        assert_eq!(p.links[0].label, "Исходная вкладка");
        assert_eq!(p.links[2].label, "[::1]");
        assert_eq!(
            (p.duplicates, p.invalid, p.sensitive, p.over_limit),
            (1, 3, 5, 0)
        );
        assert!(!p.summary().contains("synthetic"));
    }

    #[test]
    fn html_flatten_is_inert_respects_document_order_and_dedups_across_folders() {
        let p = parse(
            include_bytes!("../tests/fixtures/tab-import/Вкладки.html"),
            true,
        )
        .unwrap();
        assert_eq!(
            p.links.iter().map(|l| l.url.as_str()).collect::<Vec<_>>(),
            [
                "https://one.test/",
                "https://two.test/?q=one&lang=ru",
                "https://three.test/"
            ]
        );
        assert_eq!(p.links[1].label, "Название & раздел");
        assert_eq!(
            (p.duplicates, p.invalid, p.sensitive, p.over_limit),
            (1, 1, 1, 0)
        );
    }

    #[test]
    fn accepts_no_binary_cookie_json_or_arbitrary_html_and_caps_input() {
        assert!(parse(b"SNSS\xff", false).is_err());
        assert!(parse(b"{\"type\":\"browser-session\"}", false).is_err());
        assert!(parse(b"# Netscape HTTP Cookie File\n", false).is_err());
        assert!(parse(
            b"<a href='https://site.test'>not the supported document</a>",
            true
        )
        .is_err());
        assert!(parse(&vec![b' '; MAX_BYTES + 1], false).is_err());
        assert!(parse("\n".repeat(MAX_LINES + 1).as_bytes(), false).is_err());
        assert!(parse(b"\n # comment\n\n", false).unwrap().links.is_empty());
    }

    #[test]
    fn cap_is_stable_and_duplicates_after_cap_count_separately() {
        let mut text = String::new();
        for i in 0..MAX_TABS + 3 {
            text.push_str(&format!("https://limit.test/{i}\n"));
        }
        text.push_str(&format!("https://limit.test/{}\n", MAX_TABS + 2));
        let p = parse(text.as_bytes(), false).unwrap();
        assert_eq!(
            (p.links.len(), p.over_limit, p.duplicates),
            (MAX_TABS, 3, 1)
        );
        assert_eq!(
            p.links.last().unwrap().url,
            format!("https://limit.test/{}", MAX_TABS - 1)
        );
    }

    #[test]
    fn explicit_path_determines_format_and_proposes_file_stem() {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tab-import");
        assert_eq!(
            read_selected(&base.join("Вкладки.html"))
                .unwrap()
                .suggested_name,
            "Вкладки"
        );
        assert_eq!(
            read_selected(&base.join("Вкладки.txt"))
                .unwrap()
                .suggested_name,
            "Вкладки"
        );
        assert!(read_selected(&base.join("session.json")).is_err());
        assert!(read_selected(&base).is_err());
    }

    #[test]
    fn common_signed_and_frag_login_parameters_are_not_retained() {
        for url in [
            "https://site.test/?X-Amz-Credential=synthetic&x-amz-signature=synthetic",
            "https://site.test/#/login?Acce%73s_TOKEN=synthetic",
            "http://site.test/hello%3bJSESSIONID=x",
            "https://u:p@site.test/",
            "https://site.test/oauth/callback?code=synthetic&state=synthetic",
            "https://site.test/oauth/callback?code=synthetic",
            "https://site.test/%6Fidc/callback?code=synthetic",
            "https://site.test/callback?code=synthetic&state=synthetic",
        ] {
            assert!(checked_url(url).is_none());
        }
        assert!(checked_url("https://site.test/?q=session#ordinary-section").is_some());
        assert!(checked_url("https://site.test/?code=example").is_some());
        assert!(checked_url("https://site.test/callback?code=example").is_some());
    }
}
