//! Modeless native find window. The browser frame stays in charge of all
//! navigation. Searches and returned text only live for this open window.
use super::*;
use crate::page_find::{self, Hit, Ticket};

const TITLE: &str = "Поиск по открытым страницам";
const STALE: &str = "Страница изменилась. Выполните поиск снова.";
const QUERY: H = 701;
const LIST: H = 702;
const START: H = 703;
const JUMP: H = 704;
const STATUS: H = 705;
const CLOSE: H = 706;
const CONCURRENT: usize = 6;
const MAX_RESULTS: usize = 60;
const MAX_PAGES: usize = 128;
const INSPECT: usize = 32;
const DEADLINE: Duration = Duration::from_secs(12);
const JUMP_DEADLINE: Duration = Duration::from_secs(5);

thread_local! {
    static HANDLES:Cell<[H;3]>=const{Cell::new([0;3])};
}
#[link(name = "user32")]
extern "system" {
    fn IsChild(parent: H, child: H) -> i32;
    fn IsDialogMessageW(window: H, msg: *mut Msg) -> i32;
    fn SetActiveWindow(h: H) -> H;
    fn EnableWindow(h: H, enabled: i32) -> i32;
    fn SetForegroundWindow(h: H) -> i32;
}
#[link(name = "imm32")]
extern "system" {
    fn ImmGetContext(w: H) -> H;
    fn ImmGetCompositionStringW(ctx: H, index: u32, target: H, len: u32) -> i32;
    fn ImmReleaseContext(w: H, ctx: H) -> i32;
}
pub(crate) enum Command {
    Open,
    OpenCurrent(usize, String),
    Edit(H),
    Start(H),
    Jump(H),
    Close(H),
    Selection(H),
}

unsafe fn composing(h: H) -> bool {
    let ctx = ImmGetContext(h);
    if ctx == 0 {
        return false;
    }
    let has = ImmGetCompositionStringW(ctx, 8, 0, 0) > 0; // GCS_COMPSTR
    ImmReleaseContext(h, ctx);
    has
}
pub(super) unsafe fn keys(m: &mut Msg) -> bool {
    let [window, edit, list] = HANDLES.with(Cell::get);
    if window == 0 || (m.hw != window && IsChild(window, m.hw) == 0) {
        return false;
    }
    if m.m == 0x100 && matches!(m.w, 13 | 27) {
        if m.hw == edit && composing(edit) {
            return false;
        }
        if m.w == 27 {
            signal(Event::FindWindow(Command::Close(window)));
            return true;
        }
        if m.hw == edit {
            signal(Event::FindWindow(Command::Start(window)));
            return true;
        }
        if m.hw == list {
            signal(Event::FindWindow(Command::Jump(window)));
            return true;
        }
    }
    IsDialogMessageW(window, m) != 0
}
unsafe extern "system" fn wnd(h: H, m: u32, w: H, l: H) -> H {
    if m == 0x10 {
        signal(Event::FindWindow(Command::Close(h)));
        return 0;
    }
    if m == 0x111 {
        let code = ((w as usize >> 16) & 0xffff) as u16;
        let cmd = match (w as u16 as H, code) {
            (START, 0) => Command::Start(h),
            (JUMP, 0) | (LIST, 2) => Command::Jump(h),
            (CLOSE, 0) => Command::Close(h),
            (LIST, 1) => Command::Selection(h),
            (QUERY, 0x300) => Command::Edit(h),
            _ => return DefWindowProcW(h, m, w, l),
        };
        signal(Event::FindWindow(cmd));
        return 0;
    }
    DefWindowProcW(h, m, w, l)
}
struct Panel {
    hwnd: H,
    edit: H,
    list: H,
    jump: H,
    status: H,
}
impl Drop for Panel {
    fn drop(&mut self) {
        HANDLES.with(|x| {
            if x.get()[0] == self.hwnd {
                x.set([0; 3])
            }
        });
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}
impl Panel {
    unsafe fn open(owner: H, current: bool) -> Option<Self> {
        let name = wide("NOIVARDPageFind");
        let inst = GetModuleHandleW(std::ptr::null());
        RegisterClassW(&Wc {
            style: 0,
            proc: wnd,
            cls: 0,
            win: 0,
            inst,
            icon: 0,
            cursor: LoadCursorW(0, 32512 as W),
            bg: 16,
            menu: std::ptr::null(),
            name: name.as_ptr(),
        });
        let work = monitor(owner).work;
        let w = px(710).min(work.r - work.l - px(18));
        let h = px(440).min(work.b - work.t - px(18));
        if w < px(360) || h < px(260) {
            return None;
        }
        let mut parent = Rect::default();
        if GetWindowRect(owner, &mut parent) == 0 {
            parent = work
        }
        let x = (parent.r - w - px(18)).clamp(work.l, work.r - w);
        let y = (parent.t + px(88)).clamp(work.t, work.b - h);
        let hwnd = CreateWindowExW(
            0x10081,
            name.as_ptr(),
            wide(if current { "Поиск на странице" } else { TITLE }).as_ptr(),
            0x80c8_0000,
            x,
            y,
            w,
            h,
            owner,
            0,
            inst,
            0,
        );
        if hwnd == 0 {
            return None;
        }
        let mut rc = Rect::default();
        GetClientRect(hwnd, &mut rc);
        let margin = px(14);
        let c = |class: &str, title: &str, kind: u32, [x, y, w, h]: R, id: H| {
            let node = CreateWindowExW(
                if matches!(class, "EDIT" | "LISTBOX") {
                    0x200
                } else {
                    0
                },
                wide(class).as_ptr(),
                wide(title).as_ptr(),
                0x5000_0000 | kind,
                x,
                y,
                w,
                h,
                hwnd,
                id,
                inst,
                0,
            );
            if node != 0 {
                SendMessageW(node, 0x30, font(14, 400), 0);
            }
            node
        };
        let about = c(
            "STATIC",
            if current { "Поиск только в текущей загруженной странице." } else { "Текст страниц этого окна. Спящие и ещё не открытые вкладки пропускаются." },
            0,
            [margin, px(11), rc.r - 2 * margin, px(36)],
            707,
        );
        let edit = c(
            "EDIT",
            "",
            0x10080,
            [margin, px(51), rc.r - 2 * margin - px(104), px(30)],
            QUERY,
        );
        let start = c(
            "BUTTON",
            "Найти",
            0x10000,
            [rc.r - margin - px(94), px(51), px(94), px(30)],
            START,
        );
        let list = c(
            "LISTBOX",
            "",
            0x0031_0181,
            [margin, px(92), rc.r - 2 * margin, rc.b - px(155)],
            LIST,
        );
        let jump = c(
            "BUTTON",
            "Перейти",
            0x10000,
            [rc.r - margin - px(193), rc.b - px(45), px(91), px(30)],
            JUMP,
        );
        let close = c(
            "BUTTON",
            "Закрыть",
            0x10000,
            [rc.r - margin - px(92), rc.b - px(45), px(92), px(30)],
            CLOSE,
        );
        let status = c(
            "STATIC",
            "Введите слово или фразу.",
            0,
            [margin, rc.b - px(52), rc.r - 2 * margin - px(203), px(48)],
            STATUS,
        );
        if [about, edit, start, list, jump, close, status].contains(&0) {
            DestroyWindow(hwnd);
            return None;
        }
        SendMessageW(edit, 0x00c5, page_find::MAX_QUERY as H, 0); // EM_SETLIMITTEXT
        SendMessageW(edit, 0x1501, 1, wide("Слово или фраза").as_ptr() as H); // EM_SETCUEBANNER
        SendMessageW(list, 0x0194, px(1510) as H, 0); // LB_SETHORIZONTALEXTENT
        EnableWindow(jump, 0);
        HANDLES.with(|x| x.set([hwnd, edit, list]));
        let panel = Self {
            hwnd,
            edit,
            list,
            jump,
            status,
        };
        panel.activate();
        Some(panel)
    }
    unsafe fn activate(&self) {
        ShowWindow(self.hwnd, 5);
        SetForegroundWindow(self.hwnd);
        SetFocus(self.edit);
    }
    unsafe fn clear(&self) {
        SendMessageW(self.list, 0x0184, 0, 0); // LB_RESETCONTENT
        EnableWindow(self.jump, 0);
    }
    unsafe fn status(&self, s: &str) {
        SetWindowTextW(self.status, wide(s).as_ptr());
    }
    unsafe fn selected(&self) -> Option<usize> {
        usize::try_from(SendMessageW(self.list, 0x0188, 0, 0)).ok()
    }
    unsafe fn push(&self, title: &str, snippet: &str, index: usize) -> bool {
        let label = format!("{title}  ·  {snippet}");
        SendMessageW(self.list, 0x0180, 0, wide(&label).as_ptr() as H) == index as H
    }
}
struct Row {
    ticket: Ticket,
    doc: f64,
    hit: Hit,
}
struct Scan {
    generation: u64,
    query: String,
    pending_tabs: VecDeque<usize>,
    total: usize,
    checked: usize,
    skipped: usize,
    cut: bool,
    finish: bool,
    until: Instant,
    rows: Vec<Row>,
}
struct Pending {
    generation: u64,
    ticket: Ticket,
    reveal: bool,
    until: Instant,
}
#[derive(Default)]
pub(super) struct State {
    panel: Option<Panel>,
    scope: Option<(usize, String)>,
    scan: Option<Scan>,
    pending: HashMap<u64, Pending>,
    sequence: u64,
}
impl State {
    fn abort(&mut self) {
        self.scan = None;
        self.panel = None;
        self.scope = None;
    }
}
impl Frame {
    pub(super) unsafe fn find_window(&mut self, a: &mut App, cmd: Command) {
        if a.private {
            self.page_find.abort();
            if matches!(cmd, Command::Open | Command::OpenCurrent(..)) {
                a.note("Поиск по страницам доступен только в обычном окне");
            }
            return;
        }
        let scope = match &cmd {
            Command::Open => Some(None),
            Command::OpenCurrent(id, url) => Some(Some((*id, url.clone()))),
            _ => None,
        };
        if let Some(scope) = scope {
            if self.page_find.scope == scope {
                if let Some(panel) = &self.page_find.panel {
                    panel.activate();
                    return;
                }
            }
            self.page_find.abort();
            self.page_find.panel = Panel::open(self.h, scope.is_some());
            self.page_find.scope = scope;
            if self.page_find.panel.is_none() { a.note("Не удалось открыть поиск по страницам"); }
            return;
        }
        let f = &mut self.page_find;
        let Some(panel) = f.panel.as_ref() else {
            return;
        };
        let hwnd = match cmd {
            Command::Edit(h)
            | Command::Start(h)
            | Command::Jump(h)
            | Command::Close(h)
            | Command::Selection(h) => h,
            Command::Open | Command::OpenCurrent(..) => return,
        };
        if hwnd != panel.hwnd {
            return;
        }
        match cmd {
            Command::Close(_) => {
                f.abort();
                SetActiveWindow(self.h);
            }
            Command::Edit(_) => {
                if f.scan
                    .as_ref()
                    .is_some_and(|s| s.query != text(panel.edit).trim())
                {
                    f.scan = None;
                    panel.clear();
                    panel.status("Нажмите «Найти» или Enter.");
                }
            }
            Command::Selection(_) => {
                EnableWindow(panel.jump, i32::from(panel.selected().is_some()));
            }
            Command::Start(_) => {
                panel.clear();
                f.scan = None;
                let typed = text(panel.edit);
                let Some(query) = page_find::valid_query(&typed) else {
                    panel.status("Введите от 1 до 160 знаков.");
                    return;
                };
                let active = a.tab().id;
                let scope = f.scope.as_ref();
                let tabs = a.tabs.iter().filter(|t| web(&t.link.url) &&
                    scope.is_none_or(|(id, url)| t.id == *id && t.link.url == *url));
                if scope.is_some() && tabs.clone().count() == 0 {
                    panel.status(STALE);
                    return;
                }
                let total = tabs.clone().count();
                let live = tabs.filter(|t| t.live && !t.crashed && !t.busy);
                let loaded = live.clone().count();
                let mut pending_tabs = VecDeque::new();
                if let Some(t) = live.clone().find(|t| t.id == active) {
                    pending_tabs.push_back(t.id);
                }
                pending_tabs.extend(
                    live.filter(|t| t.id != active)
                        .take(MAX_PAGES - pending_tabs.len())
                        .map(|t| t.id),
                );
                f.sequence += 1;
                f.scan = Some(Scan {
                    generation: f.sequence,
                    query: query.into(),
                    pending_tabs,
                    total,
                    checked: 0,
                    skipped: total - loaded,
                    cut: loaded > MAX_PAGES,
                    finish: false,
                    until: Instant::now() + DEADLINE,
                    rows: Vec::new(),
                });
                panel.status(if f.scope.is_some() { "Ищем на этой странице…" } else { "Смотрим открытые страницы…" });
                self.find_tick(a);
            }
            Command::Jump(_) => {
                let Some(scan) = f.scan.as_mut() else { return };
                let Some(row) = panel.selected().and_then(|i| scan.rows.get(i)) else {
                    return;
                };
                if scan.query != text(panel.edit).trim() || !self.web.find_valid(&row.ticket, a) {
                    panel.status(STALE);
                    return;
                }
                if f.pending.values().any(|p| p.reveal) {
                    return;
                }
                let ticket = row.ticket.clone();
                let args = page_find::reveal_args(row.doc, &row.hit);
                f.sequence += 1;
                if self.web.find_script(&ticket, f.sequence, &args, a) {
                    f.pending.insert(
                        f.sequence,
                        Pending {
                            generation: scan.generation,
                            ticket,
                            reveal: true,
                            until: Instant::now() + JUMP_DEADLINE,
                        },
                    );
                    panel.status("Переходим к совпадению…");
                } else {
                    panel.status(STALE);
                }
            }
            Command::Open | Command::OpenCurrent(..) => (),
        }
    }

    pub(super) unsafe fn find_tick(&mut self, a: &App) {
        let f = &mut self.page_find;
        if a.private {
            f.abort();
            return;
        }
        f.pending
            .retain(|_, request| self.web.owns_find_controller(&request.ticket));
        let (Some(panel), Some(scan)) = (f.panel.as_ref(), f.scan.as_mut()) else {
            return;
        };
        let now = Instant::now();
        let jumping = f
            .pending
            .values()
            .find(|p| p.reveal && p.generation == scan.generation)
            .map(|p| p.until);
        if let Some(jump_until) = jumping {
            if now >= jump_until {
                panel.status(STALE);
            }
        }
        if scan.finish {
            return;
        }
        let mut active = f.pending.values().filter(|p| !p.reveal).count();
        if now < scan.until && scan.rows.len() < MAX_RESULTS {
            for _ in 0..INSPECT {
                if active >= CONCURRENT {
                    break;
                }
                let Some(id) = scan.pending_tabs.pop_front() else {
                    break;
                };
                let Some(ticket) = a
                    .tabs
                    .iter()
                    .find(|t| t.id == id)
                    .and_then(|t| self.web.find_ticket(t))
                else {
                    scan.skipped += 1;
                    continue;
                };
                f.sequence += 1;
                if self
                    .web
                    .find_script(&ticket, f.sequence, &page_find::scan_args(), a)
                {
                    f.pending.insert(
                        f.sequence,
                        Pending {
                            generation: scan.generation,
                            ticket,
                            reveal: false,
                            until: scan.until,
                        },
                    );
                    active += 1;
                } else {
                    scan.skipped += 1;
                }
            }
        }
        let current = f
            .pending
            .values()
            .filter(|p| !p.reveal && p.generation == scan.generation)
            .count();
        scan.finish = (scan.pending_tabs.is_empty() && current == 0)
            || now >= scan.until
            || scan.rows.len() >= MAX_RESULTS;
        if scan.finish {
            scan.cut |= !scan.pending_tabs.is_empty() || current > 0;
            if jumping.is_none() {
                let tail = if scan.cut {
                    " Проверена только часть текста."
                } else {
                    ""
                };
                let skips = if scan.skipped > 0 {
                    format!(" Пропущено страниц: {}.", scan.skipped)
                } else {
                    String::new()
                };
                panel.status(&format!(
                    "Найдено: {}. Проверено страниц: {}.{skips}{tail}",
                    scan.rows.len(),
                    scan.checked
                ));
            }
        } else if jumping.is_none() {
            panel.status(&format!(
                "Проверяем страницы: {} из {}. Найдено: {}.",
                scan.checked + scan.skipped,
                scan.total,
                scan.rows.len()
            ));
        }
    }

    pub(super) unsafe fn find_reply(&mut self, a: &mut App, tag: u64, value: Option<String>) {
        let Some(request) = self.page_find.pending.remove(&tag) else {
            return;
        };
        if a.private {
            self.page_find.abort();
            return;
        }
        let (Some(panel), Some(scan)) =
            (self.page_find.panel.as_ref(), self.page_find.scan.as_mut())
        else {
            return;
        };
        if scan.generation == request.generation {
            let now = Instant::now();
            let current = self.web.find_valid(&request.ticket, a)
                && scan.query == text(panel.edit).trim()
                && now < request.until;
            if request.reveal {
                if current && value.as_deref().is_some_and(page_find::revealed) {
                    if let Some(i) = a.tabs.iter().position(|t| t.id == request.ticket.tab) {
                        self.page_find.abort();
                        a.select(i);
                        SetForegroundWindow(self.h);
                        self.show(a, true);
                        return;
                    }
                }
                panel.status(STALE);
                return;
            } else if !scan.finish {
                if let Some(matches) = value
                    .as_deref()
                    .filter(|_| current)
                    .and_then(|value| page_find::match_snapshot(value, &scan.query))
                {
                    scan.checked += 1;
                    scan.cut |= matches.cut;
                    for hit in matches.hits {
                        if scan.rows.len() >= MAX_RESULTS {
                            scan.cut = true;
                            break;
                        }
                        let title = a
                            .tabs
                            .iter()
                            .enumerate()
                            .find(|(_, t)| t.id == request.ticket.tab)
                            .map_or_else(
                                || "Сайт".to_owned(),
                                |(i, t)| format!("{} · {}", i + 1, t.link.label),
                            );
                        if !panel.push(&title, &hit.snippet, scan.rows.len()) {
                            scan.cut = true;
                            break;
                        }
                        scan.rows.push(Row {
                            ticket: request.ticket.clone(),
                            doc: matches.document,
                            hit,
                        });
                    }
                } else {
                    scan.skipped += 1;
                }
            }
        }
        self.find_tick(a);
    }
}
