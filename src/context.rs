//! Copy WebView2's command tree on its STA and complete the deferral after
//! the callback returns. The browser engine still executes its own commands.
use super::*;
use crate::win::popup::Entry;

pub(crate) struct Request {
    args: H,
    deferral: H,
    pub entries: Vec<Entry>,
    pub location: [i32; 2],
    pub(crate) document: Option<u64>,
    pub(crate) sender: H,
    translation: Result<String, &'static str>,
}
impl Drop for Request {
    fn drop(&mut self) {
        unsafe {
            call!(self.deferral, 3);
            dropref(self.deferral);
            dropref(self.args);
            dropref(self.sender);
        }
    }
}
impl Request {
    pub unsafe fn choose(&self, id: i32) {
        if id >= 0 {
            call!(self.args,6,i32=>id);
        }
    }
    // The native callback snapshot is the sole eligibility proof. A late
    // read is only a fixed diagnostic and can never authorize a denied target.
    pub unsafe fn translation_origin(&self, compare_deferred: bool) -> Result<&str, &'static str> {
        match self.translation.as_deref() {
            Ok(url) => Ok(url),
            Err(&reason) if matches!(reason, "not-main" | "not-main-no-selection") => {
                let selected = reason == "not-main";
                Err(if compare_deferred {
                    compare_frame_flags(selected, capture_translation(self.args).as_deref())
                } else if selected {
                    "callback-not-main-selected"
                } else {
                    "callback-not-main-no-selection"
                })
            }
            Err(&reason) => Err(reason),
        }
    }
}
fn compare_frame_flags(selected: bool, deferred: Result<&str, &&'static str>) -> &'static str {
    match deferred {
        Ok(_) => "callback-not-main-post-qualified-main",
        Err(&"not-main") if selected => "callback-selected-post-selected-not-main",
        Err(&"not-main") => "callback-empty-post-selected-not-main",
        Err(&"not-main-no-selection") if selected => "callback-selected-post-empty-not-main",
        Err(&"not-main-no-selection") => "callback-empty-post-empty-not-main",
        Err(&"no-native-selection") => "callback-not-main-post-main-no-selection",
        Err(_) => "callback-not-main-post-unavailable",
    }
}
// Read only native privacy metadata; get_SelectionText is never called.
unsafe fn capture_translation(args: H) -> Result<String, &'static str> {
    let mut target = 0;
    if call!(args,4,*mut H=>&mut target) < 0 {
        dropref(target);
        return Err("target-query");
    }
    if target == 0 {
        return Err("target-missing");
    }
    let origin = (|| {
        translation_allowed(target)?;
        let mut value = 0;
        let hr = call!(target,6,*mut H=>&mut value); // PageUri
        let url = if hr >= 0 { readw(value as _) } else { String::new() };
        if value != 0 {
            CoTaskMemFree(value);
        }
        if hr < 0 { return Err("uri-query"); }
        web(&url).then_some(url).ok_or("uri-invalid")
    })();
    dropref(target);
    origin
}
// A failed getter must never look like a safe false/true value.
unsafe fn translation_allowed(target: H) -> Result<(), &'static str> {
    let (mut kind, mut editable, mut main, mut selected) = (-1i32, 1i32, 0i32, 0i32);
    if call!(target,3,*mut i32=>&mut kind) < 0 { return Err("kind-query"); }
    if call!(target,4,*mut i32=>&mut editable) < 0 { return Err("editable-query"); }
    if call!(target,5,*mut i32=>&mut main) < 0 { return Err("main-query"); }
    if call!(target,14,*mut i32=>&mut selected) < 0 { return Err("selection-query"); }
    if crate::translate::allow_context(kind, editable != 0, main != 0, selected != 0) {
        return Ok(());
    }
    Err(match kind {
        0 => "kind-page",
        1 => "kind-image",
        3 => "kind-audio",
        4 => "kind-video",
        2 if editable != 0 => "editable",
        2 if main == 0 && selected != 0 => "not-main",
        2 if main == 0 => "not-main-no-selection",
        2 => "no-native-selection",
        _ => "kind-unknown",
    })
}
// Keep the shell language consistent on an English Windows installation.
// Dynamic labels and commands we don't recognise retain the engine's text.
fn label(text: &str) -> &str {
    match text.trim_end_matches(['.', '…']) {
        "Back" => "Назад",
        "Forward" => "Вперёд",
        "Refresh" | "Reload" => "Обновить",
        "Save as" | "Save page as" => "Сохранить как…",
        "Print" => "Печать…",
        "More tools" => "Другие инструменты",
        "Inspect" => "Проверить элемент",
        "View page source" => "Исходный код страницы",
        "Open link in new tab" => "Открыть ссылку в новой вкладке",
        "Open link in new window" => "Открыть ссылку в новом окне",
        "Save link as" => "Сохранить ссылку как…",
        "Copy link" | "Copy link address" => "Копировать ссылку",
        "Open image in new tab" => "Открыть изображение в новой вкладке",
        "Save image as" => "Сохранить изображение как…",
        "Copy image link" | "Copy image address" => "Копировать адрес изображения",
        "Copy image" => "Копировать изображение",
        "Undo" => "Отменить",
        "Redo" => "Повторить",
        "Cut" => "Вырезать",
        "Copy" => "Копировать",
        "Paste" => "Вставить",
        "Paste as plain text" => "Вставить без форматирования",
        "Delete" => "Удалить",
        "Select all" => "Выделить всё",
        _ => text,
    }
}
unsafe fn items(collection: H, depth: usize, budget: &mut usize) -> Vec<Entry> {
    let mut out = Vec::new();
    if collection == 0 {
        return out;
    }
    if depth < 6 {
        for n in 0..get(collection, 3).max(0).min(256) {
            if *budget == 0 {
                break;
            }
            *budget -= 1;
            let mut item = 0;
            if call!(collection,4,u32=>n as u32,*mut H=>&mut item) < 0 || item == 0 {
                continue;
            }
            let kind = get(item, 8);
            if kind == 3 {
                if out.last().is_some_and(|v: &Entry| !v.label.is_empty()) {
                    out.push(Entry::new("", -1));
                }
            } else {
                let text = clean(&strval(item, 4))
                    .replace("&&", "\u{0}")
                    .replace('&', "")
                    .replace('\0', "&");
                let mut entry = Entry::new(label(&text), get(item, 5));
                entry.key = clean(&strval(item, 6))
                    .replace("Left arrow", "←")
                    .replace("Right arrow", "→");
                entry.name = strval(item, 3);
                entry.enabled = get(item, 10) != 0;
                entry.checked = matches!(kind, 1 | 2) && get(item, 12) != 0;
                if kind == 4 {
                    entry.children = items(obj(item, 13), depth + 1, budget);
                    entry.enabled &= !entry.children.is_empty();
                }
                if !entry.label.is_empty() {
                    out.push(entry);
                }
            }
            dropref(item);
        }
    }
    dropref(collection);
    if out.last().is_some_and(|v| v.label.is_empty()) {
        out.pop();
    }
    out
}
pub(super) unsafe fn request(id: usize, sender: H, args: H, allow_translation: bool) {
    let document = find_document(id);
    // Snapshot inside ContextMenuRequested, before GetDeferral or putting
    // Handled=TRUE, while the engine still owns the original context target.
    let translation = if allow_translation {
        capture_translation(args)
    } else {
        Err("private")
    };
    let entries = items(obj(args, 3), 0, &mut 512);
    if !entries.iter().any(|e| e.enabled) {
        return;
    }
    let mut location = [0i32; 2];
    if call!(args,5,*mut i32=>location.as_mut_ptr()) < 0 {
        return;
    }
    let deferral = obj(args, 10);
    if deferral == 0 {
        return;
    }
    addref(args);
    addref(sender);
    let request = Request {
        args,
        deferral,
        entries,
        location,
        document,
        sender,
        translation,
    };
    if call!(args,8,i32=>1) >= 0 {
        signal(Event::PageMenu(id, request));
    }
}
