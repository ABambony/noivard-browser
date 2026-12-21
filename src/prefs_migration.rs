//! Explicit, local Chromium Preferences import. Parsing does not touch the
//! active profile. Only the allowlist below is projected into the preview.
use super::Prefs;
use serde_json::Value;
use std::{fs::File, io::Read, path::Path};

const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_MARKS: usize = 250_000;
const MAX_DEPTH: usize = 64;
const BAD_FORMAT: &str = "Выберите файл Preferences из профиля Chromium";
const TOO_BIG: &str = "Файл Preferences больше 8 МиБ";
const TOO_COMPLEX: &str = "В файле Preferences слишком много записей";

#[derive(Clone, Copy, Debug)]
enum Setting {
    Color,
    BookmarkBar,
    AskDownload,
    HomeButton,
}
impl Setting {
    fn slot(self) -> usize {
        match self {
            Self::Color => 5,
            Self::BookmarkBar => 10,
            Self::AskDownload => 26,
            Self::HomeButton => 38,
        }
    }
    fn caption(self, value: usize) -> &'static str {
        let on = value != 0;
        match self {
            Self::Color if on => "Цвет интерфейса: светлый",
            Self::Color => "Цвет интерфейса: тёмный",
            Self::BookmarkBar if on => "Панель закладок: показывать",
            Self::BookmarkBar => "Панель закладок: скрыть",
            Self::AskDownload if on => "Загрузки: спрашивать, куда сохранить файл",
            Self::AskDownload => "Загрузки: сохранять в текущую папку без запроса",
            Self::HomeButton if on => "Кнопка «Домой»: показывать",
            Self::HomeButton => "Кнопка «Домой»: скрыть",
        }
    }
}

#[derive(Debug)]
enum Destination {
    NewTab,
    Site(String),
}

#[derive(Debug)]
enum Change {
    Setting(Setting, usize, usize),
    Home {
        mode_before: usize,
        url_before: Option<String>,
        destination: Destination,
    },
}

#[derive(Debug, Default)]
pub(crate) struct ImportPlan {
    changes: Vec<Change>,
}
impl ImportPlan {
    pub(crate) fn count(&self) -> usize {
        self.changes.len()
    }
    pub(crate) fn summary(&self) -> String {
        if self.changes.is_empty() {
            return "В файле нет поддерживаемых настроек, которые отличаются от текущих.".into();
        }
        let mut lines = vec!["Изменятся настройки:".to_string()];
        for change in &self.changes {
            let description = match change {
                Change::Setting(setting, _, after) => setting.caption(*after).into(),
                Change::Home {
                    destination: Destination::NewTab,
                    ..
                } => "Кнопка «Домой» будет открывать новую вкладку".into(),
                Change::Home {
                    destination: Destination::Site(url),
                    ..
                } => format!("Кнопка «Домой» будет открывать {url}"),
            };
            lines.push(format!("• {description}"));
        }
        lines.join("\n")
    }
    // The caller confirms the shown preview first, then applies to its latest
    // snapshot and persists through the ordinary local profile transaction.
    // A concurrent change to a previewed value rejects the entire settings plan.
    pub(crate) fn apply(&self, current: &mut Prefs) -> Result<usize, &'static str> {
        let stale = self.changes.iter().any(|change| match change {
            Change::Setting(setting, before, _) => current.v[setting.slot()] != *before,
            Change::Home {
                mode_before,
                url_before,
                ..
            } => {
                current.v[4] != *mode_before
                    || url_before.as_ref().is_some_and(|old| &current.home != old)
            }
        });
        if stale {
            return Err("Настройки изменились после предпросмотра. Откройте импорт заново.");
        }
        for change in &self.changes {
            match change {
                Change::Setting(setting, _, after) => current.v[setting.slot()] = *after,
                Change::Home {
                    destination: Destination::NewTab,
                    ..
                } => current.v[4] = 0,
                Change::Home {
                    destination: Destination::Site(url),
                    ..
                } => {
                    current.v[4] = 1;
                    current.home.clone_from(url);
                }
            }
        }
        Ok(self.count())
    }
}

pub(crate) fn read_selected(path: &Path, current: &Prefs) -> Result<ImportPlan, &'static str> {
    if !path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("Preferences"))
    {
        return Err(BAD_FORMAT);
    }
    // Reject directories and special files before opening. Recheck the open
    // handle and keep a streaming bound even if the file grows after opening.
    let info = path
        .metadata()
        .map_err(|_| "Не удалось открыть файл Preferences")?;
    if !info.is_file() {
        return Err("Выберите обычный файл Preferences");
    }
    if info.len() > MAX_BYTES as u64 {
        return Err(TOO_BIG);
    }
    let file = File::open(path).map_err(|_| "Не удалось открыть файл Preferences")?;
    let info = file
        .metadata()
        .map_err(|_| "Не удалось проверить файл Preferences")?;
    if !info.is_file() {
        return Err("Выберите обычный файл Preferences");
    }
    if info.len() > MAX_BYTES as u64 {
        return Err(TOO_BIG);
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Не удалось прочитать файл Preferences")?;
    plan(&bytes, current)
}

pub(crate) fn plan(bytes: &[u8], current: &Prefs) -> Result<ImportPlan, &'static str> {
    if bytes.len() > MAX_BYTES {
        return Err(TOO_BIG);
    }
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    structural_limit(bytes)?;
    let root: Value = serde_json::from_slice(bytes).map_err(|_| BAD_FORMAT)?;
    if !root.is_object() {
        return Err(BAD_FORMAT);
    }
    let mut result = ImportPlan::default();
    for (setting, pointer) in [
        (Setting::BookmarkBar, "/bookmark_bar/show_on_all_tabs"),
        (Setting::AskDownload, "/download/prompt_for_download"),
        (Setting::HomeButton, "/browser/show_home_button"),
        (Setting::Color, "/browser/theme/color_scheme2"),
    ] {
        let Some(value) = root.pointer(pointer) else {
            continue;
        };
        let after = match setting {
            // Chromium: 0 = system, 1 = light, 2 = dark. NOIVARD does not
            // match the system automatically; preserve its setting for 0.
            Setting::Color => match value.as_u64() {
                Some(1) => Some(1),
                Some(2) => Some(0),
                _ => None,
            },
            _ => value.as_bool().map(usize::from),
        };
        let before = current.v[setting.slot()];
        if let Some(after) = after.filter(|v| *v != before) {
            result.changes.push(Change::Setting(setting, before, after));
        }
    }
    // Home is the button destination only, never startup or new-tab URLs.
    // An explicit custom flag with an unsupported address changes nothing.
    let current_mode = current.v[4];
    match root.get("homepage_is_newtabpage").and_then(Value::as_bool) {
        Some(true) if current_mode != 0 => result.changes.push(Change::Home {
            mode_before: current_mode,
            url_before: None,
            destination: Destination::NewTab,
        }),
        Some(false) => {
            if let Some(url) = root
                .get("homepage")
                .and_then(Value::as_str)
                .and_then(safe_home)
            {
                if current_mode != 1 || url != current.home {
                    result.changes.push(Change::Home {
                        mode_before: current_mode,
                        url_before: Some(current.home.clone()),
                        destination: Destination::Site(url),
                    })
                }
            }
        }
        _ => (),
    }
    Ok(result)
}

fn structural_limit(bytes: &[u8]) -> Result<(), &'static str> {
    // Bound Value's allocation overhead before materializing JSON. Neither
    // quotes nor structural characters inside strings count toward the limit.
    let (mut quoted, mut escaped, mut depth, mut marks) = (false, false, 0usize, 0usize);
    for &b in bytes {
        if quoted {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                quoted = false;
            }
        } else if b == b'"' {
            quoted = true;
        } else {
            match b {
                b'[' | b'{' => {
                    depth += 1;
                    if depth > MAX_DEPTH {
                        return Err(TOO_COMPLEX);
                    }
                    marks += 1;
                }
                b']' | b'}' => depth = depth.saturating_sub(1),
                b',' | b':' => marks += 1,
                _ => (),
            }
            if marks > MAX_MARKS {
                return Err(TOO_COMPLEX);
            }
        }
    }
    Ok(())
}

fn safe_home(value: &str) -> Option<String> {
    // Deliberately no path/query/fragment, host credentials, IPs, port or
    // special/local scheme. Paths are omitted from import rather than clipped:
    // a configured address may contain a private token or local resource.
    let authority = value.strip_prefix("https://")?;
    let domain = authority.strip_suffix('/').unwrap_or(authority);
    let (_, tld) = domain.rsplit_once('.')?;
    if domain.len() > 253
        || !(2..=63).contains(&tld.len())
        || !tld.bytes().all(|b| b.is_ascii_alphabetic())
        || matches!(
            tld.to_ascii_lowercase().as_str(),
            "localhost"
                | "local"
                | "internal"
                | "test"
                | "example"
                | "invalid"
                | "onion"
                | "lan"
                | "home"
                | "corp"
                | "arpa"
                | "localdomain"
                | "intranet"
        )
        || !domain.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
    {
        return None;
    }
    Some(format!("https://{}/", domain.to_ascii_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;
    const FIXTURE: &[u8] = include_bytes!("../tests/fixtures/prefs-migration/Preferences");
    const UNSUPPORTED: &[u8] =
        include_bytes!("../tests/fixtures/prefs-migration/Preferences-incompatible.json");

    #[test]
    fn preview_only_lists_allowed_changes_and_persists_on_explicit_apply() {
        let mut prefs = Prefs::default();
        prefs.folder = r"C:\Current\Downloads".into();
        prefs
            .session
            .push(crate::Link::new("Kept", "https://keep.example/"));
        prefs.tab_flags.push((false, false));
        prefs.tab_zoom.push(100);
        prefs.exceptions.insert("keep.example".into());
        let initial = prefs.clone();
        let p = plan(FIXTURE, &prefs).unwrap();
        assert_eq!(p.count(), 5);
        assert!(prefs == initial);
        let summary = p.summary();
        for item in [
            "Панель закладок",
            "Кнопка «Домой»",
            "Цвет интерфейса",
            "https://www.example.com/",
            "текущую папку",
        ] {
            assert!(summary.contains(item), "{summary}");
        }
        for denied in ["ignore-", "C:\\", "startup.invalid", "location.invalid"] {
            assert!(!summary.contains(denied));
        }
        let mut want = initial;
        want.v[4] = 1;
        want.v[5] = 1;
        want.v[10] = 1;
        want.v[26] = 0;
        want.v[38] = 0;
        want.home = "https://www.example.com/".into();
        assert_eq!(p.apply(&mut prefs), Ok(5));
        assert!(prefs == want);
        let saved = Prefs::decode(&prefs.encode());
        assert!(saved == want);
        assert_eq!(plan(FIXTURE, &prefs).unwrap().count(), 0);
    }

    #[test]
    fn wrong_types_and_unknown_or_sensitive_options_never_take_effect() {
        let mut prefs = Prefs::default();
        prefs.v[4] = 1;
        prefs.v[5] = 1;
        let before = prefs.clone();
        let p = plan(UNSUPPORTED, &prefs).unwrap();
        assert_eq!(p.count(), 0);
        assert!(!p.summary().contains("private-token"));
        assert_eq!(p.apply(&mut prefs), Ok(0));
        assert!(prefs == before);
        for value in ["-1", "0", "1.0", "3", "\"2\"", "true", "null", "[]"] {
            let doc = format!(r#"{{"browser":{{"theme":{{"color_scheme2":{value}}}}}}}"#);
            assert_eq!(plan(doc.as_bytes(), &prefs).unwrap().count(), 0, "{value}");
        }
        let dark = br#"{"browser":{"theme":{"color_scheme2":2}}}"#;
        assert_eq!(plan(dark, &prefs).unwrap().apply(&mut prefs), Ok(1));
        assert_eq!(prefs.v[5], 0);
        let default_untouched = plan(br#"{"homepage":"https://example.com/"}"#, &prefs).unwrap();
        assert_eq!(default_untouched.count(), 0);
    }

    #[test]
    fn refuses_token_bearing_and_nonportable_home_without_echoing_it() {
        let urls = [
            "https://alice:secret@example.com/",
            "https://example.com/?token=secret",
            "https://example.com/#secret",
            "https://example.com/callback/secret",
            "https://example.com%2fsecret",
            "https://example.com:8443/",
            "https://127.0.0.1/",
            "https://[::1]/",
            "https://printer.local/",
            "https://machine.localdomain/",
            "https://foo.home.arpa/",
            "https://localhost/",
            "https://EXAMPLE..COM/",
            "https://-bad.example.com/",
            "http://example.com/",
            "file:///C:/secret",
            "chrome://newtab/",
            "data:text/html,secret",
            "javascript:alert(1)",
            "https://example.com/\n",
            "https://example.com/\u{202e}",
        ];
        let mut prefs = Prefs::default();
        prefs.v[4] = 1;
        let before = prefs.clone();
        for url in urls {
            let doc = serde_json::json!({"homepage_is_newtabpage": false, "homepage": url});
            let p = plan(doc.to_string().as_bytes(), &prefs).unwrap();
            assert_eq!(p.apply(&mut prefs), Ok(0), "{url}");
            assert!(prefs == before);
            assert!(!p.summary().contains(url));
        }
        let p = plan(
            br#"{"homepage_is_newtabpage":true,"homepage":"file:///secret"}"#,
            &prefs,
        )
        .unwrap();
        assert_eq!(p.apply(&mut prefs), Ok(1));
        assert_eq!(prefs.v[4], 0);
        assert_eq!(prefs.home, before.home);
    }

    #[test]
    fn target_changes_reject_entire_plan_but_unrelated_changes_survive() {
        let mut prefs = Prefs::default();
        let p = plan(FIXTURE, &prefs).unwrap();
        prefs.v[26] = 0;
        prefs.v[15] = 0;
        let stale = prefs.clone();
        assert!(p.apply(&mut prefs).is_err());
        assert!(prefs == stale);

        let p = plan(FIXTURE, &prefs).unwrap();
        prefs.home = "https://owner-changed.example.com/".into();
        let stale = prefs.clone();
        assert!(p.apply(&mut prefs).is_err());
        assert!(prefs == stale);

        prefs = Prefs::default();
        let p = plan(FIXTURE, &prefs).unwrap();
        prefs.folder = "KeepLocalFolder".into();
        prefs.v[30] = 3;
        assert_eq!(p.apply(&mut prefs), Ok(5));
        assert_eq!(prefs.folder, "KeepLocalFolder");
        assert_eq!(prefs.v[30], 3);
    }

    #[test]
    fn validates_size_structure_encoding_and_selected_file_type() {
        let prefs = Prefs::default();
        assert_eq!(
            plan(&vec![b' '; MAX_BYTES + 1], &prefs).unwrap_err(),
            TOO_BIG
        );
        let depth = format!(
            "{{\"ignored\":{}0{}}}",
            "[".repeat(MAX_DEPTH),
            "]".repeat(MAX_DEPTH)
        );
        assert_eq!(plan(depth.as_bytes(), &prefs).unwrap_err(), TOO_COMPLEX);
        let wide = format!("{{\"ignored\":[{}0]}}", "0,".repeat(MAX_MARKS));
        assert_eq!(plan(wide.as_bytes(), &prefs).unwrap_err(), TOO_COMPLEX);
        let quoted = serde_json::json!({"ignored":"[[{},:\"\\]".repeat(MAX_MARKS/4)});
        assert_eq!(
            plan(quoted.to_string().as_bytes(), &prefs).unwrap().count(),
            0
        );
        for malformed in [&b"[]"[..], b"{\xff}", b"{broken]", b"{} {}", b"{"] {
            assert_eq!(plan(malformed, &prefs).unwrap_err(), BAD_FORMAT);
        }
        assert_eq!(
            plan(&[b"\xef\xbb\xbf", FIXTURE].concat(), &prefs)
                .unwrap()
                .count(),
            5
        );
        let dir = crate::tests::test_dir("preferences-transfer");
        assert!(read_selected(&dir, &prefs).is_err());
        let selected = dir.join("Preferences");
        std::fs::write(&selected, FIXTURE).unwrap();
        assert_eq!(read_selected(&selected, &prefs).unwrap().count(), 5);
        assert_eq!(std::fs::read(&selected).unwrap(), FIXTURE);
        File::create(&selected)
            .unwrap()
            .set_len(MAX_BYTES as u64 + 1)
            .unwrap();
        assert_eq!(read_selected(&selected, &prefs).unwrap_err(), TOO_BIG);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
