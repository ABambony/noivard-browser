//! The source tab does not navigate. No text goes into arguments, history,
//! the provider URL, or a script. Only the user's later paste sends anything.
use super::*;
use crate::translate::Provider;

pub(super) const COMMAND: i32 = -2; // Reserved browser-owned context menu command.
const COPY_OPEN: i32 = 100;
const OPEN_ONLY: i32 = 101;
const CANCEL: i32 = 2;

#[repr(C, packed)]
struct Button {
    id: i32,
    text: W,
}
#[repr(C, packed)]
struct Dialog {
    size: u32,
    owner: H,
    instance: H,
    flags: u32,
    common: u32,
    title: W,
    icon: W,
    instruction: W,
    content: W,
    button_count: u32,
    buttons: *const Button,
    default_button: i32,
    radio_count: u32,
    radio_buttons: *const Button,
    default_radio: i32,
    verify: W,
    expanded: W,
    expand_text: W,
    collapse_text: W,
    footer_icon: W,
    footer: W,
    callback: H,
    data: H,
    width: u32,
}
#[cfg(target_pointer_width = "64")]
const _: [(); 160] = [(); size_of::<Dialog>()];
#[cfg(target_pointer_width = "64")]
const _: [(); 12] = [(); size_of::<Button>()];

#[link(name = "kernel32")]
extern "system" {
    fn GetProcAddress(module: H, name: *const u8) -> H;
}
type TaskDialogCall = unsafe extern "system" fn(*const Dialog, *mut i32, *mut i32, *mut i32) -> i32;

unsafe fn consent(h: H, service: Provider, text: &str) -> i32 {
    let null = std::ptr::null_mut();
    let title = wide("Перевод выделенного текста");
    let heading = wide(&format!("Перевод через {}", service.name()));
    let warning = "NOIVARD не отправляет выделенный текст. Сервис получит его, только если вы вставите его сами. Не копируйте секреты: другие приложения могут читать системный буфер обмена.";
    let content = wide(&format!(
        "«{text}»\n\n{warning}\n\nСайт откроется в отдельном приватном окне. Выберите язык на сайте."
    ));
    let copy = wide("Скопировать и открыть");
    let open = wide("Открыть без копирования");
    let buttons = [
        Button {
            id: COPY_OPEN,
            text: copy.as_ptr(),
        },
        Button {
            id: OPEN_ONLY,
            text: open.as_ptr(),
        },
    ];
    let config = Dialog {
        size: size_of::<Dialog>() as u32,
        owner: h,
        instance: 0,
        flags: 0x1008, // Relative to owner, Escape/close cancel. No hyperlinks.
        common: 0x8,   // TDCBF_CANCEL_BUTTON
        title: title.as_ptr(),
        instruction: heading.as_ptr(),
        content: content.as_ptr(),
        button_count: buttons.len() as u32,
        buttons: buttons.as_ptr(),
        default_button: CANCEL,
        width: 310,
        ..std::mem::zeroed()
    };
    let mut clicked = CANCEL;
    // The x64 product manifest activates common controls v6. Resolve the
    // procedure only if present, so local/MSVC hosts without v6 still start.
    let controls = GetModuleHandleW(wide("comctl32.dll").as_ptr());
    if controls != 0 {
        let entry = GetProcAddress(controls, b"TaskDialogIndirect\0".as_ptr());
        if entry != 0 {
            let call: TaskDialogCall = std::mem::transmute(entry);
            if call(&config, &mut clicked, null, null) >= 0 {
                return clicked;
            }
        }
    }
    // A downlevel dialog implementation may fail; an owned standard message
    // is still explicit and defaults to No. No copy or open on dialog failure.
    let message = wide(&format!(
        "{}\n\n«{text}»\n\n{warning}\n\nСкопировать и открыть сайт в отдельном приватном окне?",
        service.name()
    ));
    if MessageBoxW(h, message.as_ptr(), title.as_ptr(), 0x124) == 6 {
        COPY_OPEN
    } else {
        CANCEL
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
    pending: Option<Pending>,
    owned: Option<OwnedPending>,
}
struct Pending {
    sequence: usize,
    deadline: Instant,
    ticket: page_find::Ticket,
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
        self.pending = None;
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
            a.note("Перевод недоступен для этой страницы или версии WebView2");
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
            }
            a.note("Перевод недоступен для встроенного содержимого");
        } else if phase == 3 && pending.sent_read {
            match result.ok_or(translate::EMPTY).and_then(translate_owned::reply) {
                Ok(text) => self.translate_selected(a, text, &pending.ticket),
                Err(message) => a.note(message),
            }
        } else {
            return false;
        }
        true
    }

    pub(super) unsafe fn request_translation(&mut self, a: &mut App, ticket: page_find::Ticket) {
        let Some(sequence) = self.translation.sequence.checked_add(1) else {
            return;
        };
        self.translation.cancel();
        self.translation.sequence = sequence;
        self.translation.pending = Some(Pending {
            sequence,
            deadline: Instant::now() + Duration::from_secs(2),
            ticket,
        });
        let pending = self.translation.pending.as_ref().unwrap();
        if !self
            .web
            .probe_translation_selection(&pending.ticket, sequence, a)
        {
            self.translation.cancel();
            a.note(translate::EMPTY);
        }
    }
    pub(super) unsafe fn finish_translation(
        &mut self,
        a: &mut App,
        sequence: usize,
        result: Option<String>,
    ) -> bool {
        if !self
            .translation
            .pending
            .as_ref()
            .is_some_and(|p| p.sequence == sequence)
        {
            return false;
        }
        let pending = self.translation.pending.take().unwrap();
        if Instant::now() >= pending.deadline
            || GetForegroundWindow() != self.h
            || a.page.is_some()
            || a.pane(pending.ticket.tab).is_none()
            || !self.web.find_valid(&pending.ticket, a)
        {
            return false;
        }
        match result
            .as_deref()
            .ok_or(translate::EMPTY)
            .and_then(translate::decode_probe)
        {
            Ok(text) => self.translate_selected(a, text, &pending.ticket),
            Err(message) => a.note(message),
        }
        true
    }
    pub(super) unsafe fn tick_translate(&mut self, a: &mut App) -> bool {
        if !self
            .translation
            .pending
            .as_ref()
            .is_some_and(|p| Instant::now() >= p.deadline)
            && !self.translation.owned.as_ref().is_some_and(|p| Instant::now() >= p.deadline)
        {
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
