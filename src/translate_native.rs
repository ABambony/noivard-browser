//! The source tab does not navigate. No text goes into arguments, history,
//! the provider URL, or a script. Only the user's later paste sends anything.
use super::*;
use crate::translate::{dialog::{self, BUTTONS, CANCEL, COPY_OPEN, EXCERPT, HEADING, OPEN_ONLY, WARNING}, Provider};

type DialogProc = unsafe extern "system" fn(H, u32, H, H) -> H;
#[link(name = "user32")]
extern "system" {
    fn DialogBoxIndirectParamW(instance: H, template: *const u32, owner: H, proc: DialogProc, data: H) -> H;
    fn EndDialog(dialog: H, result: H) -> i32;
    fn GetDlgItem(dialog: H, id: i32) -> H;
    fn GetWindowLongPtrW(window: H, index: i32) -> H;
    fn SetWindowLongPtrW(window: H, index: i32, value: H) -> H;
    fn IsWindowEnabled(window: H) -> i32;
    fn IsWindowVisible(window: H) -> i32;
    fn GetDC(window: H) -> H;
    fn ReleaseDC(window: H, dc: H) -> i32;
}
const UNAVAILABLE: i32 = 0;
const DWLP_USER: i32 = (2 * size_of::<H>()) as i32;
struct ConsentView {
    owner: H,
    heading: Vec<u16>,
    excerpt: Vec<u16>,
    warning: Vec<u16>,
}
impl ConsentView {
    fn texts(&self) -> [(i32, &[u16]); 3] {
        [(HEADING, &self.heading), (EXCERPT, &self.excerpt), (WARNING, &self.warning)]
    }
}
unsafe fn text_fits(control: H, expected: &[u16]) -> bool {
    let mut actual = [0u16; 1024];
    let n = GetWindowTextW(control, actual.as_mut_ptr(), actual.len() as i32);
    if n <= 0 || n as usize + 1 != expected.len() || &actual[..expected.len()] != expected {
        return false;
    }
    let mut bounds = Rect::default();
    if GetClientRect(control, &mut bounds) == 0 || bounds.r <= 4 || bounds.b <= 2 {
        return false;
    }
    let font = SendMessageW(control, 0x31, 0, 0); // WM_GETFONT
    if font == 0 { return false; }
    let dc = GetDC(control);
    if dc == 0 { return false; }
    let old = SelectObject(dc, font);
    let mut required = Rect { r: bounds.r - 4, ..Default::default() };
    let ok = old != 0 && old != -1 &&
        // DT_CALCRECT | DT_EDITCONTROL | DT_NOPREFIX | DT_WORDBREAK.
        DrawTextW(dc, expected.as_ptr(), n, &mut required, 0x2c10) > 0 &&
        required.r <= bounds.r - 4 && required.b <= bounds.b - 2;
    if old != 0 && old != -1 { SelectObject(dc, old); }
    ReleaseDC(control, dc);
    ok
}
unsafe fn view_fits(h: H, view: &ConsentView) -> bool {
    let mut bounds = Rect::default();
    let work = monitor(view.owner).work;
    GetWindowRect(h, &mut bounds) != 0 &&
        bounds.r - bounds.l <= work.r - work.l && bounds.b - bounds.t <= work.b - work.t &&
        view.texts().iter().all(|&(id, text)| {
            let control = GetDlgItem(h, id);
            control != 0 && text_fits(control, text)
        })
}
unsafe extern "system" fn consent_proc(h: H, msg: u32, w: H, l: H) -> H {
    match msg {
        0x110 => { // WM_INITDIALOG: template has real controls and no initial text.
            let Some(view) = (l as *const ConsentView).as_ref() else {
                EndDialog(h, UNAVAILABLE as H);
                return 0;
            };
            SetWindowLongPtrW(h, DWLP_USER, l);
            let written = view.texts().iter().all(|&(id, text)| {
                let control = GetDlgItem(h, id);
                control != 0 && SetWindowTextW(control, text.as_ptr()) != 0
            }) && BUTTONS.iter().all(|&(id, label)| {
                let control = GetDlgItem(h, id);
                control != 0 && SetWindowTextW(control, wide(label).as_ptr()) != 0
            });
            let cancel = GetDlgItem(h, CANCEL);
            if !written || GetWindowLongPtrW(h, DWLP_USER) != l || cancel == 0 || !view_fits(h, view) {
                EndDialog(h, UNAVAILABLE as H);
                return 0;
            }
            SendMessageW(h, 0x401, CANCEL as H, 0); // DM_SETDEFID
            SetFocus(cancel);
            if GetFocus() != cancel || SendMessageW(h, 0x400, 0, 0) != (0x534b0000 | CANCEL) as H {
                EndDialog(h, UNAVAILABLE as H);
            }
            0 // Focus explicitly set; the dialog manager must not move it.
        }
        0x10 => { // WM_CLOSE (title-bar close)
            EndDialog(h, CANCEL as H);
            1
        }
        0x111 => {
            let id = (w & 0xffff) as i32;
            if matches!(id, CANCEL | 1) { // Escape, Cancel or unbound IDOK all decline.
                EndDialog(h, CANCEL as H);
                return 1;
            }
            if matches!(id, COPY_OPEN | OPEN_ONLY) {
                // Never accept a bare command ID. Real pointer/keyboard Button
                // activation carries BN_CLICKED and the exact child HWND.
                if (w >> 16) == 0 && l != 0 && GetDlgItem(h, id) == l &&
                    IsWindowEnabled(l) != 0 && IsWindowVisible(l) != 0 &&
                    GetForegroundWindow() == h {
                    if (GetWindowLongPtrW(h, DWLP_USER) as *const ConsentView)
                        .as_ref().is_some_and(|view| view_fits(h, view)) {
                        EndDialog(h, id as H);
                    } else {
                        EndDialog(h, UNAVAILABLE as H);
                    }
                }
                return 1;
            }
            0
        }
        _ => 0,
    }
}
unsafe fn consent(h: H, service: Provider, text: &str) -> i32 {
    let view = ConsentView {
        owner: h,
        heading: wide(&format!("Перевод через {}", service.name())),
        excerpt: wide(&format!("«{text}»")),
        warning: wide(dialog::HELP),
    };
    let template=dialog::template();
    // A blocking native modal owns the borrowed template/view until it exits.
    // Errors and unexpected results never fall back to an affirmative action.
    match DialogBoxIndirectParamW(
        GetModuleHandleW(std::ptr::null()), template.as_ptr(), h, consent_proc,
        (&view as *const ConsentView) as H,
    ) {
        result if result == CANCEL as H => CANCEL,
        result if result == COPY_OPEN as H => COPY_OPEN,
        result if result == OPEN_ONLY as H => OPEN_ONLY,
        _ => UNAVAILABLE,
    }
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClipboardFormatW(name: W) -> u32;
    fn OpenClipboard(owner: H) -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(format: u32, memory: H) -> H;
    fn CloseClipboard() -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn GlobalAlloc(flags: u32, bytes: usize) -> H;
    fn GlobalLock(memory: H) -> *mut u16;
    fn GlobalUnlock(memory: H) -> i32;
    fn GlobalFree(memory: H) -> H;
}
struct ClipboardBlock(H);
impl ClipboardBlock {
    unsafe fn new(src: *const u8, bytes: usize) -> Option<Self> {
        let block = Self(GlobalAlloc(0x42, bytes)); // GMEM_MOVEABLE | GMEM_ZEROINIT
        if block.0 == 0 {
            return None;
        }
        let dst = GlobalLock(block.0);
        if dst.is_null() {
            return None;
        }
        std::ptr::copy_nonoverlapping(src, dst.cast::<u8>(), bytes);
        GlobalUnlock(block.0);
        Some(block)
    }
    unsafe fn set(&mut self, format: u32) -> bool {
        if SetClipboardData(format, self.0) == 0 {
            return false;
        }
        self.0 = 0; // ownership transfers only after success
        true
    }
}
impl Drop for ClipboardBlock {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                GlobalFree(self.0);
            }
        }
    }
}
unsafe fn copy_local(h: H, text: &str) -> bool {
    let marker =
        RegisterClipboardFormatW(wide("ExcludeClipboardContentFromMonitorProcessing").as_ptr());
    if h == 0 || marker == 0 || text.is_empty() || text.contains('\0') {
        return false;
    }
    let flag = 0u32;
    let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let Some(mut exclusion) = ClipboardBlock::new((&flag as *const u32).cast(), size_of::<u32>())
    else {
        return false;
    };
    let Some(mut body) =
        ClipboardBlock::new(text.as_ptr().cast(), std::mem::size_of_val(text.as_slice()))
    else {
        return false;
    };
    if OpenClipboard(h) == 0 {
        return false;
    }
    // Publish the monitor exclusion first, both under one clipboard lock.
    // If the marker cannot be set, do not expose the plaintext in any format.
    let copied = EmptyClipboard() != 0 && exclusion.set(marker) && body.set(13); // CF_UNICODETEXT
    let closed = CloseClipboard() != 0;
    copied && closed
}

#[derive(Default)]
pub(super) struct State {
    sequence: usize,
    owned: Option<OwnedPending>,
}
struct OwnedPending {
    sequence: u64,
    deadline: Instant,
    ticket: page_find::Ticket,
    pressed: u64,
    sent_read: bool,
}
impl State {
    pub(super) fn cancel(&mut self) {
        self.owned = None;
    }
}
impl Frame {
    unsafe fn visible_translation_source(&self, a: &App, ticket: &page_find::Ticket) -> bool {
        !a.private && a.page.is_none() && a.tab().id == ticket.tab && a.pane(ticket.tab).is_some()
            && GetForegroundWindow() == self.h && self.web.find_valid(ticket, a)
    }

    pub(super) unsafe fn begin_owned_translation(
        &mut self, a: &mut App, id: usize, controller: u64, generation: u64, pressed: u64
    ) {
        if a.private || a.page.is_some() || a.tab().id != id || composing(self.ed[0]) {
            return;
        }
        let Some(ticket) = self.web.find_ticket(a.tab()) else { return; };
        if ticket.controller != controller || ticket.generation != generation ||
            !self.visible_translation_source(a, &ticket) { return; }
        let Some(sequence) = self.translation.sequence.checked_add(1) else { return; };
        self.translation.cancel();
        self.translation.sequence = sequence;
        if self.web.translation_root(&ticket, sequence as u64, a) {
            self.translation.owned = Some(OwnedPending { sequence: sequence as u64,
                deadline: Instant::now() + Duration::from_secs(2), ticket, pressed, sent_read: false });
        } else {
            a.note("Перевод не готов. Попробуйте обновить страницу");
        }
    }

    pub(super) unsafe fn finish_owned_translation(
        &mut self, a: &mut App, id: usize, sequence: u64, phase: H, result: Option<&str>
    ) -> bool {
        if !self.translation.owned.as_ref().is_some_and(|p| p.sequence == sequence && p.ticket.tab == id) {
            return false;
        }
        let mut pending = self.translation.owned.take().unwrap();
        if Instant::now() >= pending.deadline || !self.visible_translation_source(a, &pending.ticket) {
            return false;
        }
        if phase == 2 && !pending.sent_read {
            if let Some(frame) = result.and_then(|r| translate_owned::root(r, &pending.ticket.url)) {
                if self.web.translation_read(&pending.ticket, sequence, &frame, pending.pressed, a) {
                    pending.sent_read = true;
                    self.translation.owned = Some(pending);
                    return false;
                }
                a.note("Перевод не готов. Попробуйте обновить страницу");
            } else {
                a.note("Перевод недоступен для встроенного содержимого");
            }
        } else if phase == 3 && pending.sent_read {
            match result.ok_or(translate::EMPTY).and_then(translate_owned::reply) {
                Ok((receipt, text)) if self.web.accept_translation_receipt(&pending.ticket, receipt, a) =>
                    self.translate_selected(a, text, &pending.ticket),
                Ok(_) => return false,
                Err(message) => a.note(message),
            }
        } else {
            return false;
        }
        true
    }

    pub(super) unsafe fn tick_translate(&mut self, a: &mut App) -> bool {
        if !self.translation.owned.as_ref().is_some_and(|p| Instant::now() >= p.deadline) {
            return false;
        }
        self.translation.cancel();
        if GetForegroundWindow() == self.h {
            a.note(translate::EMPTY);
            return true;
        }
        false
    }

    pub(super) unsafe fn translate_selected(
        &mut self,
        a: &mut App,
        text: String,
        ticket: &page_find::Ticket,
    ) {
        if !self.visible_translation_source(a, ticket) {
            a.note("Страница изменилась. Выделите текст ещё раз.");
            return;
        }
        let service = Provider::at(a.prefs.v[translate::PREF]);
        let choice = consent(self.h, service, &text);
        if choice == UNAVAILABLE {
            a.note("Не удалось показать весь фрагмент. Попробуйте выделить меньше текста.");
        }
        if !matches!(choice, COPY_OPEN | OPEN_ONLY) {
            return;
        }
        let changed = QUEUE.with(|q| q.borrow().iter().any(|e| match e {
            Event::Key(Act::Tab(_) | Act::ViewTab(_) | Act::GroupView(_) | Act::Close(_) |
                Act::New | Act::Panel(_) | Act::FinderOpen(_) | Act::Exit | Act::ExitAll) => true,
            Event::Open(_, select, _) => *select,
            Event::PaneFocus(id) => *id != ticket.tab,
            Event::Busy(id, true) => *id == ticket.tab,
            Event::Crashed(id, all) => *all || *id == ticket.tab,
            Event::Update(id, link, _, _) => *id == ticket.tab && link.url != ticket.url,
            _ => false,
        }));
        if changed || !self.visible_translation_source(a, ticket) {
            a.note("Страница изменилась. Выделите текст ещё раз.");
            return;
        }
        let Ok(exe) = std::env::current_exe() else {
            a.note("Не удалось открыть окно переводчика");
            return;
        };
        let copied = choice == COPY_OPEN;
        if copied && !copy_local(self.h, &text) {
            a.note("Не удалось скопировать текст. Переводчик не открыт.");
            return;
        }
        // A regular provider tab could reflect the text of the user's later
        // paste back into its URI. Keep this handoff in an isolated InPrivate
        // controller, not the regular window, history, or session journal.
        let opened = std::process::Command::new(exe)
            .args(["--private", "--new-window", service.landing()])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .is_ok();
        a.note(if opened && copied {
            "Текст скопирован. Вставьте его в переводчике."
        } else if opened {
            "Открываем переводчик без копирования."
        } else if copied {
            "Текст скопирован, но окно переводчика не открылось."
        } else {
            "Не удалось открыть окно переводчика."
        });
    }
}
