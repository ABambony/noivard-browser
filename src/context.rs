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
    // Only the browser's real native context-menu target, not DOM injection.
    // The untouched menu can be opened repeatedly with no plaintext read.
    pub unsafe fn translation_origin(&self) -> Option<String> {
        let target = obj(self.args, 4);
        if target == 0 {
            return None;
        }
        let origin = if translation_allowed(target) {
            let url = strval(target, 6); // ICoreWebView2ContextMenuTarget::PageUri
            web(&url).then_some(url)
        } else {
            None
        };
        dropref(target);
        origin
    }

}
// Check each HRESULT; a failed IsEditable getter must not look like false.
unsafe fn translation_allowed(target: H) -> bool {
    let (mut kind, mut editable, mut main, mut selected) = (-1i32, 1i32, 0i32, 0i32);
    call!(target,3,*mut i32=>&mut kind) >= 0
        && call!(target,4,*mut i32=>&mut editable) >= 0
        && call!(target,5,*mut i32=>&mut main) >= 0
        && call!(target,14,*mut i32=>&mut selected) >= 0
        && crate::translate::allow_context(kind, editable != 0, main != 0, selected != 0)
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
pub(super) unsafe fn request(id: usize, sender: H, args: H) {
    let document = find_document(id);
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
    };
    if call!(args,8,i32=>1) >= 0 {
        signal(Event::PageMenu(id, request));
    }
}
