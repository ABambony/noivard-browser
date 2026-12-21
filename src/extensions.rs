//! Local WebView2 extensions. The profile, not an app-side file, owns installed state.
use serde_json::Value;
use std::{collections::BTreeSet, fs, io::Read, path::Path};
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Id([u8; 32]);
impl Id {
    pub fn parse(s: &str) -> Option<Self> {
        let b: [u8; 32] = s.as_bytes().try_into().ok()?;
        b.iter()
            .all(|b| (b'a'..=b'p').contains(b))
            .then_some(Self(b))
    }
}
#[derive(Clone, Debug)]
pub(crate) struct Entry {
    pub id: Id,
    pub name: String,
    pub enabled: bool,
}
#[derive(Default, Debug)]
pub(crate) struct State {
    pub loaded: bool,
    pub available: bool,
    pub message: String,
    pub rows: Vec<Entry>,
    pub focus: Option<Cmd>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Cmd {
    Refresh,
    Add,
    Set(Id, bool),
    Remove(Id),
}
impl Cmd {
    // A toggle keeps keyboard focus when its displayed action changes.
    pub(crate) fn same_control(self, other: Self) -> bool {
        match (self, other) {
            (Self::Set(a, _), Self::Set(b, _)) => a == b,
            _ => self == other,
        }
    }
}
pub(crate) fn step_key(
    keys: &[(Cmd, Option<(usize, usize)>)],
    selected: Option<Cmd>,
    forward: bool,
    scroll: usize,
    view: usize,
) -> Option<(Cmd, usize)> {
    if keys.is_empty() {
        return None;
    }
    let index = match selected.and_then(|s| keys.iter().position(|k| s.same_control(k.0))) {
        Some(i) if forward => (i + 1) % keys.len(),
        Some(i) => (i + keys.len() - 1) % keys.len(),
        None if forward => 0,
        None => keys.len() - 1,
    };
    let (cmd, rect) = keys[index];
    let offset = match rect {
        Some((top, _)) if top < scroll => top,
        Some((_, bottom)) if bottom > scroll.saturating_add(view) => bottom.saturating_sub(view),
        _ => scroll,
    };
    Some((cmd, offset))
}
pub(crate) fn label(s: &str) -> String {
    s.chars().filter(|c|!c.is_control()&&!matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'|'\u{200e}'|'\u{200f}')).take(120).collect::<String>().trim().to_string()
}
pub(crate) struct Disclosure {
    name: String,
    version: String,
    access: BTreeSet<String>,
    optional: BTreeSet<String>,
    bytes: Vec<u8>,
}
fn manifest(path: &Path) -> Result<Vec<u8>, &'static str> {
    if !path.is_absolute() || !path.is_dir() {
        return Err("Выберите локальную папку распакованного расширения.");
    }
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        if !matches!(path.components().next(),Some(Component::Prefix(p)) if matches!(p.kind(),Prefix::Disk(_)|Prefix::VerbatimDisk(_)))
        {
            return Err("Сетевые папки не поддерживаются.");
        }
    }
    let f = fs::File::open(path.join("manifest.json"))
        .map_err(|_| "В выбранной папке нет доступного manifest.json.")?;
    let mut b = Vec::new();
    f.take(1024 * 1024 + 1)
        .read_to_end(&mut b)
        .map_err(|_| "Не удалось прочитать manifest.json.")?;
    if b.len() > 1024 * 1024 {
        return Err("Файл manifest.json слишком большой.");
    }
    Ok(b)
}
pub(crate) fn inspect(path: &Path) -> Result<Disclosure, &'static str> {
    let b = manifest(path)?;
    let v: Value = serde_json::from_slice(b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&b))
        .map_err(|_| "Некорректный JSON в manifest.json.")?;
    if !matches!(v["manifest_version"].as_u64(), Some(2 | 3)) {
        return Err("Ожидался манифест версии 2 или 3.");
    }
    let name = v["name"]
        .as_str()
        .map(label)
        .filter(|s| !s.is_empty())
        .ok_or("В manifest.json нет названия.")?;
    let version = v["version"]
        .as_str()
        .map(label)
        .filter(|s| !s.is_empty())
        .ok_or("В manifest.json нет версии.")?;
    fn names(v: &Value, k: &str, out: &mut BTreeSet<String>) -> Result<(), &'static str> {
        if let Some(l) = v.get(k) {
            for e in l.as_array().ok_or("Некорректный список разрешений.")?
            {
                let s = e.as_str().ok_or("Некорректное разрешение.")?;
                if s.len() > 240
                    || s.chars().any(|c| {
                        c.is_control()
                            || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                    })
                {
                    return Err("Некорректное разрешение.");
                }
                out.insert(s.to_string());
            }
        }
        Ok(())
    }
    let mut access = BTreeSet::new();
    let mut optional = BTreeSet::new();
    for k in ["permissions", "host_permissions"] {
        names(&v, k, &mut access)?;
    }
    for k in ["optional_permissions", "optional_host_permissions"] {
        names(&v, k, &mut optional)?;
    }
    if let Some(s) = v.get("content_scripts") {
        for e in s.as_array().ok_or("Некорректный список скриптов.")? {
            names(e, "matches", &mut access)?;
        }
    }
    Ok(Disclosure {
        name,
        version,
        access,
        optional,
        bytes: b,
    })
}
impl Disclosure {
    pub fn still_matches(&self, path: &Path) -> bool {
        manifest(path).is_ok_and(|b| b == self.bytes)
    }
    pub fn prompt(&self, path: &Path) -> String {
        fn list(v: &BTreeSet<String>) -> String {
            if v.is_empty() {
                return "не указаны".into();
            }
            let mut s = v.iter().take(10).cloned().collect::<Vec<_>>().join(", ");
            if v.len() > 10 {
                s += &format!(" (ещё {})", v.len() - 10)
            }
            s
        }
        format!("Добавить «{}» ({}) из папки\n{}?\n\nДоступ и сайты: {}.\nДополнительные разрешения: {}.\n\nКод начнёт работать сразу. Добавляйте только расширения, которым доверяете. Повторная установка может заменить уже добавленное расширение. Не перемещайте и не меняйте папку после установки.",self.name,self.version,path.display(),list(&self.access),list(&self.optional))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identities_and_labels() {
        assert!(Id::parse("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").is_some());
        assert!(Id::parse("pppppppppppppppppppppppppppppppx").is_none());
        assert_eq!(label("Ад\nрес\u{202e}"), "Адрес");
    }
    #[test]
    fn keyboard_navigation_keeps_toggled_row_identified_and_reveals_offscreen_buttons() {
        let id = Id::parse("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap();
        let keys = [
            (Cmd::Add, None),
            (Cmd::Refresh, None),
            (Cmd::Set(id, false), Some((61, 93))),
            (Cmd::Remove(id), Some((61, 93))),
        ];
        assert_eq!(step_key(&keys, None, true, 0, 40), Some((Cmd::Add, 0)));
        assert_eq!(
            step_key(&keys, Some(Cmd::Set(id, true)), true, 0, 40),
            Some((Cmd::Remove(id), 53))
        );
        assert_eq!(
            step_key(&keys, Some(Cmd::Add), false, 90, 40),
            Some((Cmd::Remove(id), 61))
        );
        assert_eq!(step_key(&[], None, false, 0, 0), None);
    }
    #[test]
    fn consent_covers_scripts_and_optional_hosts() {
        let p = std::env::temp_dir().join(format!("nv-ext-consent-{}", std::process::id()));
        fs::create_dir_all(&p).unwrap();
        fs::write(p.join("manifest.json"),r#"{"manifest_version":3,"name":"Fixture","version":"1","permissions":["storage"],"optional_host_permissions":["https://opt.test/*"],"content_scripts":[{"matches":["https://fixture.test/*"]}]}"#).unwrap();
        let d = inspect(&p).unwrap();
        assert!(d.access.contains("storage"));
        assert!(d.access.contains("https://fixture.test/*"));
        assert!(d.optional.contains("https://opt.test/*"));
        assert!(d.still_matches(&p));
        assert!(d.prompt(&p).contains("может заменить"));
        let same_access_different_file = [d.bytes.clone(), vec![b' ']].concat();
        fs::write(p.join("manifest.json"), same_access_different_file).unwrap();
        assert!(!d.still_matches(&p));
        fs::write(p.join("manifest.json"), "{}").unwrap();
        assert!(inspect(&p).is_err());
        let _ = fs::remove_file(p.join("manifest.json"));
        let _ = fs::remove_dir(p);
    }
}
