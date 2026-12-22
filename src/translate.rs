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

// This is a standard native Win32 dialog, not a TaskDialog/DirectUI page.
// Its three consent actions have actual HWNDs and an explicit Cancel default.
#[cfg(any(windows, test))]
pub(crate) mod dialog {
    pub const CANCEL: i32 = 2;
    pub const COPY_OPEN: i32 = 100;
    pub const OPEN_ONLY: i32 = 101;
    pub const EXCERPT: i32 = 104;
    pub const HEADING: i32 = 105;
    pub const WARNING: i32 = 106;
    pub const TITLE: &str = "Перевод выделенного текста";
    pub const HELP: &str = "NOIVARD не отправляет выделенный текст. Сервис получит его, только если вы вставите его сами. Не копируйте секреты: другие приложения могут читать системный буфер обмена.\r\n\r\nСайт откроется в отдельном приватном окне. Выберите язык на сайте.";
    pub const BUTTONS: [(i32, &str); 3] = [
        (CANCEL, "Отмена"),
        (COPY_OPEN, "Скопировать и открыть"),
        (OPEN_ONLY, "Открыть без копирования"),
    ];
    const POPUP_DIALOG: u32 = 0x80c808c0; // POPUP | CAPTION | SYSMENU | CENTER | MODALFRAME | SETFONT
    const PUSH: u32 = 0x50010000; // WS_CHILD | WS_VISIBLE | WS_TABSTOP
    const STATIC: u32 = 0x50002080; // WS_CHILD | WS_VISIBLE | SS_EDITCONTROL | SS_NOPREFIX

    fn text(words: &mut Vec<u16>, value: &str) {
        words.extend(value.encode_utf16());
        words.push(0);
    }
    fn control(words: &mut Vec<u16>, style: u32, bounds: [u16; 4], id: i32, class: u16) {
        if words.len() % 2 != 0 { words.push(0); }
        words.extend([style as u16, (style >> 16) as u16, 0, 0]);
        words.extend(bounds);
        // Native class ordinal, empty initial caption, aligned zero extra data.
        words.extend([id as u16, 0xffff, class, 0, 0]);
    }
    pub fn template() -> Vec<u32> {
        let mut words = vec![POPUP_DIALOG as u16, (POPUP_DIALOG >> 16) as u16, 0, 0, 6, 0, 0, 350, 238, 0, 0];
        text(&mut words, TITLE);
        words.push(9); // Standard DS_SETFONT: point size and face only.
        text(&mut words, "Segoe UI");
        control(&mut words, PUSH | 1, [12, 213, 56, 15], CANCEL, 0x80); // First tab stop, BS_DEFPUSHBUTTON.
        control(&mut words, PUSH, [132, 213, 96, 15], COPY_OPEN, 0x80);
        control(&mut words, PUSH, [233, 213, 105, 15], OPEN_ONLY, 0x80);
        control(&mut words, STATIC, [12, 10, 326, 15], HEADING, 0x82);
        control(&mut words, STATIC | 0x00800000, [12, 32, 326, 112], EXCERPT, 0x82);
        control(&mut words, STATIC, [12, 152, 326, 53], WARNING, 0x82);
        if words.len() % 2 != 0 { words.push(0); }
        // The buffer itself, not just its internal offsets, is DWORD-aligned.
        words.chunks_exact(2).map(|w| u32::from(w[0]) | (u32::from(w[1]) << 16)).collect()
    }

    #[cfg(test)]
    #[test]
    fn standard_dialog_layout_has_one_safe_default_and_three_noninteractive_text_fields() {
        let words: Vec<u16> = template().into_iter().flat_map(|d| [d as u16, (d >> 16) as u16]).collect();
        assert_eq!(words[..11], [0x08c0, 0x80c8, 0, 0, 6, 0, 0, 350, 238, 0, 0]);
        let mut at=11;
        let mut string = |words: &[u16]| {
            let end=at+words[at..].iter().position(|w| *w == 0).unwrap();
            let text=String::from_utf16(&words[at..end]).unwrap();
            at=end+1;
            text
        };
        assert_eq!(string(&words),TITLE);
        // Font follows title NUL and precedes the first DWORD-aligned item.
        let mut at=11+TITLE.encode_utf16().count()+1;
        assert_eq!(words[at],9);
        at+=1;
        let face_end=at+words[at..].iter().position(|w| *w == 0).unwrap();
        assert_eq!(String::from_utf16(&words[at..face_end]).unwrap(),"Segoe UI");
        at=face_end+1;
        for (index,(id,class)) in [(CANCEL,0x80),(COPY_OPEN,0x80),(OPEN_ONLY,0x80),
                                   (HEADING,0x82),(EXCERPT,0x82),(WARNING,0x82)].into_iter().enumerate() {
            at=(at+1)&!1;
            let item=&words[at..at+13];
            assert_eq!(&item[8..], &[id as u16,0xffff,class,0,0]);
            assert_eq!(item[0]&1,u16::from(index==0));
            assert_eq!(item[1]&1,u16::from(index<3)); // WS_TABSTOP
            assert!(u32::from(item[4])+u32::from(item[6])<=350);
            assert!(u32::from(item[5])+u32::from(item[7])<=238);
            at+=13;
        }
        assert_eq!((at+1)&!1,words.len());
        assert_eq!(BUTTONS.map(|b|b.0),[CANCEL,COPY_OPEN,OPEN_ONLY]);
        assert!(HELP.contains("NOIVARD не отправляет выделенный текст"));
    }
}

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
