//! The browser only hands an explicitly selected excerpt to the local
//! clipboard. Provider URLs are fixed, never constructed from a selection.
pub(crate) const PREF: usize = 50;
pub(crate) const PROVIDERS: [&str; 3] = ["Google Translate", "DeepL", "Яндекс Переводчик"];
const LANDING: [&str; 3] = [
    "https://translate.google.com/",
    "https://www.deepl.com/translator",
    "https://translate.yandex.ru/",
];
pub(crate) const MAX_UTF16: usize = 600;
pub(crate) const EMPTY: &str = "Выделите один видимый фрагмент обычного текста, не поле ввода";
pub(crate) const MAX_BRIDGE_RESULT: usize = MAX_UTF16 * 6 + 80;
pub(crate) const TOO_LONG: &str = "Выделите не больше 600 символов за раз";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Provider(usize);
impl Provider {
    pub(crate) fn at(index: usize) -> Self {
        Self(if index < PROVIDERS.len() { index } else { 0 })
    }
    pub(crate) fn name(self) -> &'static str {
        PROVIDERS[self.0]
    }
    pub(crate) fn landing(self) -> &'static str {
        LANDING[self.0]
    }
}

pub(crate) fn selection(units: &[u16]) -> Result<String, &'static str> {
    if units.len() > MAX_UTF16 {
        return Err(TOO_LONG);
    }
    let raw = String::from_utf16(units).map_err(|_| EMPTY)?;
    // Render exactly the same plain text that will be copied. Whitespace is
    // folded to keep a long run of line breaks from hiding the dialog actions.
    let text: String = crate::clean(&raw.split_whitespace().collect::<Vec<_>>().join(" "))
        .chars()
        .filter(|c| {
            !matches!(
                c,
                '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{2060}' | '\u{feff}'
            )
        })
        .collect();
    let text = text.trim();
    if text.is_empty() {
        Err(EMPTY)
    } else {
        Ok(text.into())
    }
}

pub(crate) fn decode_probe(s: &str) -> Result<String, &'static str> {
    if s.len() > MAX_BRIDGE_RESULT * 3 {
        return Err(EMPTY);
    }
    let result: serde_json::Value = serde_json::from_str(s).map_err(|_| EMPTY)?;
    match result.get("status").and_then(serde_json::Value::as_str) {
        Some("long") => Err(TOO_LONG),
        Some("ok") => {
            let selected = result
                .get("text")
                .and_then(serde_json::Value::as_str)
                .ok_or(EMPTY)?;
            let bounded: Vec<_> = selected.encode_utf16().take(MAX_UTF16 + 1).collect();
            selection(&bounded)
        }
        _ => Err(EMPTY),
    }
}

pub(crate) fn allow_context(kind: i32, editable: bool, main: bool, selected: bool) -> bool {
    kind == 2 && !editable && main && selected
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_provider_urls_contain_no_fragment_or_user_parameters() {
        for index in 0..PROVIDERS.len() {
            let p = Provider::at(index);
            assert_eq!(p.name(), PROVIDERS[index]);
            assert!(p.landing().starts_with("https://"));
            assert!(!p.landing().contains(['?', '#', '@']));
        }
        assert_eq!(Provider::at(usize::MAX).name(), PROVIDERS[0]);
        assert_eq!(Provider::at(usize::MAX).landing(), LANDING[0]);
    }

    #[test]
    fn explicit_noneditable_main_document_selection_only() {
        assert!(allow_context(2, false, true, true));
        assert!(!allow_context(2, true, true, true));
        assert!(!allow_context(2, false, false, true));
        assert!(!allow_context(2, false, true, false));
        for kind in [-1, 0, 1, 3, 4] {
            assert!(!allow_context(kind, false, true, true));
        }
    }

    #[test]
    fn preview_and_copy_use_the_same_bounded_text() {
        assert_eq!(
            selection(
                &"  Пример\n\t українська 😀 \u{202e} \u{200b}"
                    .encode_utf16()
                    .collect::<Vec<_>>()
            )
            .as_deref(),
            Ok("Пример українська 😀")
        );
        assert!(selection(&[]).is_err());
        assert!(selection(&[0xd800]).is_err());
        assert!(selection(&" \u{2060}\n ".encode_utf16().collect::<Vec<_>>()).is_err());
        assert_eq!(selection(&vec![65; MAX_UTF16]).unwrap().len(), MAX_UTF16);
        assert_eq!(selection(&vec![65; MAX_UTF16 + 1]), Err(TOO_LONG));
    }

    #[test]
    fn script_result_is_bounded_and_typed() {
        assert_eq!(
            decode_probe(r#"{"status":"ok","text":"  Пример   😀  "}"#).as_deref(),
            Ok("Пример 😀")
        );
        assert_eq!(decode_probe(r#"{"status":"long"}"#), Err(TOO_LONG));
        assert_eq!(decode_probe(r#"{"status":"ok","text":[]}"#), Err(EMPTY));
        assert_eq!(decode_probe("null"), Err(EMPTY));
        let oversized = serde_json::json!({"status":"ok","text":"a".repeat(MAX_UTF16+1)});
        assert_eq!(decode_probe(&oversized.to_string()), Err(TOO_LONG));
    }

    #[test]
    fn provider_selector_survives_profile_restart_without_text() {
        let mut prefs = crate::Prefs::default();
        assert_eq!(prefs.v[PREF], 0);
        prefs.v[PREF] = 1;
        let disk = prefs.encode();
        assert!(disk.contains("O\t50\t1\n"));
        assert_eq!(crate::Prefs::decode(&disk).v[PREF], 1);
        assert_eq!(
            crate::Prefs::decode("NOIVARD4\nS\t1\nO\t50\t99\n").v[PREF],
            0
        );
    }
}
