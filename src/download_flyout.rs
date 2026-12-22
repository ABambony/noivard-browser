// A real owned window stays above WebView2 without changing the site's bounds.
// All text and buttons are native controls, so filenames and actions are exposed
// to assistive technology. No nested message loop: downloads keep updating.
use super::*;
use crate::studio_theme::{self, Palette};
use downloads::{
    fly_layout::{self as layout, Layout},
    FlyAction, RecentRow, RECENT_LIMIT,
};
const FULL_ID: H = 30;
const HIDE_ID: H = 31;
const FOLDER_ID: H = 32;
const MORE_ID: i32 = 200;
const HANDOFF_TIMER: usize = 1;
type Design = (Layout, Vec<RecentRow>, Palette, usize, usize, Option<usize>);
thread_local! {
    static WHEEL: Cell<i32> = const {Cell::new(0)};
    static SUBMENU:Cell<bool>=const {Cell::new(false)};
    static LIVE: Cell<H> = const { Cell::new(0) };
    static HANDOFF: Cell<Option<(H, H, Instant)>> = const { Cell::new(None) };
    static DESIGN: RefCell<Option<Design>> = const {RefCell::new(None)};
    static ACTIONS: RefCell<Vec<(H, FlyAction)>> = const { RefCell::new(Vec::new()) };
}
#[link(name = "user32")]
extern "system" {
    fn IsChild(parent: H, child: H) -> i32;
    fn IsWindowVisible(h: H) -> i32;
    fn IsWindow(h: H) -> i32;
    fn GetDlgCtrlID(h: H) -> i32;
    fn SetWindowRgn(h: H, region: H, redraw: i32) -> i32;
    fn ScreenToClient(h: H, p: *mut Point) -> i32;
    fn SetActiveWindow(h: H) -> H;
    fn GetWindow(h: H, command: u32) -> H;
    fn WindowFromPoint(point: Point) -> H;
    fn GetAsyncKeyState(key: i32) -> i16;
}
#[link(name = "gdi32")]
extern "system" {
    fn CreateRoundRectRgn(x: i32, y: i32, r: i32, b: i32, rx: i32, ry: i32) -> H;
}
#[repr(C)]
struct Draw {
    kind: u32,
    id: u32,
    item: u32,
    action: u32,
    state: u32,
    window: H,
    dc: H,
    rect: Rect,
    data: usize,
}
// The owner uses HTBORDER only on the painted trigger while this popup is live.
// The OS passes *that exact hit* to WM_MOUSEACTIVATE, not a later cursor sample.
pub(super) const TRIGGER_HIT: H = 18; // HTBORDER (a non-resizable border)
pub(super) unsafe fn owner_trigger_at(owner: H, screen_x: i32, screen_y: i32) -> bool {
    if LIVE.with(Cell::get) == 0 {
        return false;
    }
    let mut p = Point {
        x: screen_x,
        y: screen_y,
    };
    if ScreenToClient(owner, &mut p) == 0 {
        return false;
    }
    SCENE.with(|v| {
        v.borrow().as_ref().is_some_and(|s| {
            s.hits
                .get(s.hit(dp(p.x), dp(p.y)) as usize)
                .is_some_and(|hit| hit.1 == Act::Do(6))
        })
    })
}
pub(super) fn owner_trigger_close() -> bool {
    let h = LIVE.with(Cell::get);
    if h == 0 {
        return false;
    }
    signal(Event::DownloadChoice(h, FlyAction::Close));
    true
}
pub(super) fn owner_mouse_activate(l: H) -> bool {
    let hit = (l & 0xffff) as i32;
    let button = ((l as usize >> 16) & 0xffff) as u32;
    layout::eats_activation(LIVE.with(Cell::get) != 0, hit, button) && owner_trigger_close()
}
fn palette() -> Palette {
    DESIGN
        .with(|v| v.borrow().as_ref().map(|t| t.2))
        .unwrap_or_else(|| studio_theme::for_mode(false, 2, false))
}
fn scene_ids(id: i32) -> (bool, bool) {
    let row = (100..100 + 4 * RECENT_LIMIT as i32).contains(&id);
    (row, id == 5 || row && (id - 100) % 4 == 1)
}
fn row_id(id: i32) -> Option<usize> {
    if (100..100 + 4 * RECENT_LIMIT as i32).contains(&id) {
        Some(((id - 100) / 4) as usize)
    } else if (MORE_ID..MORE_ID + RECENT_LIMIT as i32).contains(&id) {
        Some((id - MORE_ID) as usize)
    } else {
        None
    }
}
fn active_row_color(p: Palette, id: i32) -> C {
    DESIGN.with(|v| {
        if row_id(id).is_some() && v.borrow().as_ref().is_some_and(|d| d.5 == row_id(id)) {
            p.hover
        } else {
            p.panel
        }
    })
}
fn send_button(parent: H, button: H) {
    if let Some((_, action)) =
        ACTIONS.with(|v| v.borrow().iter().find(|(h, _)| *h == button).copied())
    {
        signal(Event::DownloadChoice(parent, action));
    }
}
unsafe fn paint_backdrop(dc: H) {
    DESIGN.with(|v| {
        if let Some((layout, rows, palette, first, total, hot)) = v.borrow().as_ref() {
            draw_items(
                dc,
                &layout::backdrop(*layout, rows, *hot, *first, *total, *palette),
            );
        }
    });
}
unsafe fn cancel_handoff(flyout: H) {
    HANDOFF.with(|pending| {
        if pending.get().is_some_and(|(h, _, _)| h == flyout) {
            pending.set(None);
            KillTimer(flyout, HANDOFF_TIMER);
        }
    });
}
unsafe fn in_owner(owner: H, target: H) -> bool {
    owner != 0 && target != 0 && (owner == target || IsChild(owner, target) != 0)
}
unsafe fn mouse_button_down() -> bool {
    [1, 2, 4].into_iter().any(|key| GetAsyncKeyState(key) < 0)
}
unsafe fn deactivate(flyout: H, next: H) {
    // WA_INACTIVE's lParam is the incoming HWND. Only an actual hit on
    // this owner can fill in a missing target during a physical click.
    let owner = GetWindow(flyout, 4); // GW_OWNER
    let local = if IsWindow(next) != 0 {
        in_owner(owner, next)
    } else {
        mouse_button_down() && {
            let mut point = Point::default();
            GetCursorPos(&mut point) != 0 && in_owner(owner, WindowFromPoint(point))
        }
    };
    if local && SetTimer(flyout, HANDOFF_TIMER, 15, 0) != 0 {
        HANDOFF.with(|pending| pending.set(Some((flyout, owner, Instant::now()))));
    } else {
        cancel_handoff(flyout);
        signal(Event::HideDownloads(flyout));
    }
}
unsafe fn poll_handoff(flyout: H) {
    let Some((h, owner, started)) = HANDOFF.with(Cell::get) else {
        return;
    };
    if h != flyout {
        return;
    }
    let foreground = GetForegroundWindow();
    // During activation the foreground handle can still name a destroyed window.
    // A stale handle is a transition, not evidence that another app took focus.
    let foreground_live = IsWindow(foreground) != 0;
    let owner_active = foreground_live && in_owner(owner, foreground);
    let outside_active = foreground_live && foreground != flyout && !owner_active;
    if !layout::wait_for_owner_handoff(
        started.elapsed().as_millis(),
        owner_active,
        outside_active,
        mouse_button_down(),
    ) {
        cancel_handoff(flyout);
        // Passively close: the click itself, never us, chooses where focus goes.
        signal(Event::HideDownloads(flyout));
    }
}
unsafe extern "system" fn proc(h: H, m: u32, w: H, l: H) -> H {
    let p = palette();
    match m {
        0x0006 if LIVE.with(Cell::get) == h => {
            if w & 0xffff == 0 && !SUBMENU.with(Cell::get) {
                deactivate(h, l);
                0
            } else {
                if w & 0xffff != 0 {
                    cancel_handoff(h);
                }
                DefWindowProcW(h, m, w, l)
            }
        }
        0x113 if w as usize == HANDOFF_TIMER => {
            poll_handoff(h);
            0
        }
        0x10 => {
            signal(Event::DownloadChoice(h, FlyAction::Close));
            0
        }
        0x111 if (w >> 16) == 0 && l != 0 => {
            send_button(h, l);
            0
        }
        // WS_CLIPCHILDREN keeps native controls from flashing while transfers update.
        0x14 => 1,
        // Keep WM_PRINT on DefWindowProc so it also prints the native child controls.
        // Windows calls WM_PRINTCLIENT for our custom surface during PrintWindow.
        0x318 if w != 0 => {
            paint_backdrop(w);
            0
        }
        0x0f => {
            let mut ps: Paint = std::mem::zeroed();
            let dc = BeginPaint(h, &mut ps);
            paint_backdrop(dc);
            EndPaint(h, &ps);
            0
        }
        0x7b if l != -1 => {
            let mut point = Point {
                x: l as i16 as i32,
                y: (l >> 16) as i16 as i32,
            };
            ScreenToClient(h, &mut point);
            let at = DESIGN.with(|v| {
                let v = v.borrow();
                let d = v.as_ref()?;
                d.1.get(d.0.row_at(dp(point.y))?).map(|r| r.id)
            });
            if let Some(id) = at {
                signal(Event::DownloadChoice(h, FlyAction::More(id)));
            }
            0
        }
        0x201 | 0x200 if m == 0x201 || GetCapture() == h => {
            let x = dp(l as i16 as i32);
            let y = dp((l >> 16) as i16 as i32);
            let seek = DESIGN.with(|v| {
                let v = v.borrow();
                let d = v.as_ref()?;
                if GetCapture() != h && !(x >= d.0.w - 12 && d.0.row_at(y).is_some()) {
                    return None;
                }
                layout::seek(d.0, y, d.4)
            });
            if let Some(first) = seek {
                if m == 0x201 {
                    SetCapture(h);
                }
                signal(Event::DownloadChoice(h, FlyAction::Seek(first)));
            }
            0
        }
        0x202 if GetCapture() == h => {
            ReleaseCapture();
            0
        }
        0x138 => {
            let id = GetDlgCtrlID(l);
            let (_, secondary) = scene_ids(id);
            let bg = active_row_color(p, id);
            SetTextColor(
                w,
                rgb(if secondary {
                    layout::metadata(p)
                } else {
                    p.text
                }),
            );
            SetBkColor(w, rgb(bg));
            SetDCBrushColor(w, rgb(bg));
            GetStockObject(18)
        }
        0x2b if l != 0 => {
            let d = &*(l as *const Draw);
            let saved = SaveDC(d.dc);
            let id = GetDlgCtrlID(d.window);
            let w = dp(d.rect.r - d.rect.l);
            let h = dp(d.rect.b - d.rect.t);
            let bg = active_row_color(p, id);
            SetDCBrushColor(d.dc, rgb(bg));
            FillRect(d.dc, &d.rect, GetStockObject(18));
            let held = d.state & 1 != 0;
            let focused = d.state & 0x10 != 0 && d.state & 0x200 == 0;
            let hover = d.state & 0x40 != 0;
            let radius = (h / 2).min(6);
            let mut items = Vec::new();
            if focused {
                items.push(Item::Box([0, 0, w, h], radius, p.accent));
            }
            let pad = if focused { 2 } else { 0 };
            items.push(Item::Box(
                [pad, pad, w - 2 * pad, h - 2 * pad],
                radius - pad,
                if held {
                    p.active
                } else if hover {
                    p.hover
                } else {
                    bg
                },
            ));
            let more = id >= MORE_ID;
            draw_items(d.dc, &items);
            if more {
                let cy = h / 2;
                for dx in [-5, 0, 5] {
                    draw_items(
                        d.dc,
                        &[Item::Box([w / 2 + dx - 1, cy - 1, 2, 2], 1, p.text)],
                    );
                }
            } else {
                let mut r = d.rect;
                if id == FOLDER_ID as i32 {
                    r.l += px(3);
                }
                let f = SendMessageW(d.window, 0x31, 0, 0); // WM_GETFONT matches the child
                let ink = if id == FULL_ID as i32 {
                    p.text
                } else {
                    layout::action_ink(p)
                };
                download_type::label(d.dc, r, &text(d.window), f, ink, false);
            }
            RestoreDC(d.dc, saved);
            1
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
pub(super) unsafe fn key(m: &Msg) -> bool {
    let h = LIVE.with(Cell::get);
    if h == 0 || !(m.hw == h || IsChild(h, m.hw) != 0) {
        return false;
    }
    if m.m == 0x20a {
        let turns = WHEEL.with(|wheel| {
            let n = wheel.get() + ((m.w as usize >> 16) as u16 as i16) as i32;
            wheel.set(n % 120);
            (n / 120).clamp(-4, 4)
        });
        if turns != 0 {
            signal(Event::DownloadChoice(h, FlyAction::Scroll(-turns * 3)));
        }
        return true;
    }
    if m.m == 0x200 && GetCapture() != h {
        let mut p = m.p;
        let y = if ScreenToClient(h, &mut p) != 0 {
            dp(p.y)
        } else {
            -1
        };
        let hit = DESIGN.with(|v| {
            v.borrow()
                .as_ref()
                .and_then(|d| d.0.row_at(y).filter(|i| Some(*i) != d.5))
        });
        if let Some(i) = hit {
            signal(Event::DownloadChoice(h, FlyAction::Highlight(i)));
        }
        return false;
    }
    if m.m != 0x100 {
        return false;
    }
    if matches!(m.w, 33 | 34 | 35 | 36) {
        signal(Event::DownloadChoice(
            h,
            FlyAction::Scroll(match m.w {
                33 => -(RECENT_LIMIT as i32),
                34 => RECENT_LIMIT as i32,
                35 => i32::MAX,
                _ => i32::MIN,
            }),
        ));
        return true;
    }
    if matches!(m.w, 38 | 40) {
        let delta = if m.w == 38 { -1 } else { 1 };
        let current = DESIGN.with(|v| {
            let v = v.borrow();
            let d = v.as_ref()?;
            Some((d.5.unwrap_or(0), d.1.len()))
        });
        if let Some((i, n)) = current {
            let next = i as i32 + delta;
            if next >= 0 && (next as usize) < n {
                signal(Event::DownloadChoice(
                    h,
                    FlyAction::Highlight(next as usize),
                ));
            } else {
                signal(Event::DownloadChoice(h, FlyAction::Scroll(delta)));
            }
        }
        return true;
    }
    if m.w == 27 || (m.w == 74 && GetKeyState(17) < 0) {
        signal(Event::DownloadChoice(h, FlyAction::Close));
        return true;
    }
    let buttons: Vec<_> = ACTIONS.with(|v| {
        v.borrow()
            .iter()
            .map(|(b, _)| *b)
            .filter(|b| IsWindowVisible(*b) != 0)
            .collect()
    });
    if m.w == 13 {
        send_button(h, GetFocus());
        return true;
    }
    if matches!(m.w, 9 | 38 | 40) && !buttons.is_empty() {
        let backwards = m.w == 38 || m.w == 9 && GetKeyState(16) < 0;
        let at = buttons.iter().position(|&b| b == GetFocus());
        let n = buttons.len();
        let next = at.map_or(if backwards { n - 1 } else { 0 }, |i| {
            if backwards {
                (i + n - 1) % n
            } else {
                (i + 1) % n
            }
        });
        SetFocus(buttons[next]);
        return true;
    }
    false
}
struct Control {
    h: H,
    label: String,
    visible: bool,
    position: Option<[i32; 4]>,
    face: H,
}
impl Control {
    unsafe fn new(parent: H, button: bool, id: H, title: &str) -> Self {
        let h = CreateWindowExW(
            0,
            wide(if button { "BUTTON" } else { "STATIC" }).as_ptr(),
            wide(title).as_ptr(),
            0x40000000
                | if button {
                    0x10000 | 0x0b
                } else {
                    0x4000 | 0x80 | 0x200
                },
            0,
            0,
            1,
            1,
            parent,
            id,
            GetModuleHandleW(std::ptr::null()),
            0,
        );
        Self {
            h,
            label: title.into(),
            visible: false,
            position: None,
            face: 0,
        }
    }
    unsafe fn put(&mut self, r: R, title: &str, size: i32, weight: i32) {
        if self.label != title {
            SetWindowTextW(self.h, wide(title).as_ptr());
            self.label = title.into();
        }
        let f = download_type::font(size, weight);
        if f != self.face {
            SendMessageW(self.h, 0x30, f, 1);
            self.face = f;
        }
        let bounds = [
            px(r[0]),
            px(r[1]),
            px(r[0] + r[2]) - px(r[0]),
            px(r[1] + r[3]) - px(r[1]),
        ];
        if !self.visible || self.position != Some(bounds) {
            let [x, y, w, h] = bounds;
            SetWindowPos(self.h, 0, x, y, w, h, 0x54);
            self.position = Some(bounds);
        }
        self.visible = true;
    }
    unsafe fn hide(&mut self) {
        if self.visible {
            ShowWindow(self.h, 0);
            self.visible = false
        }
    }
}
pub(super) struct Flyout {
    pub h: H,
    edge: download_edge::Edge,
    owner: H,
    previous: H,
    geometry: Option<[i32; 6]>,
    first: usize,
    hot: usize,
    hide_saved: bool,
    total: usize,
    shown: usize,
    heading: Control,
    folder: Control,
    hide_saved_control: Control,
    more: Vec<Control>,
    empty: Control,
    full: Control,
    rows: Vec<[Control; 4]>,
}
impl Drop for Flyout {
    fn drop(&mut self) {
        LIVE.with(|v| v.set(0));
        WHEEL.with(|v| v.set(0));
        DESIGN.with(|v| v.replace(None));
        ACTIONS.with(|v| v.borrow_mut().clear());
        unsafe {
            cancel_handoff(self.h);
            DestroyWindow(self.h);
        }
    }
}
impl Flyout {
    pub unsafe fn open(owner: H, a: &App) -> Option<Self> {
        let inst = GetModuleHandleW(std::ptr::null());
        let cls = wide("NOIVARDDownloadFlyout");
        let wc = Wc {
            style: 0, // the alpha edge owns the shadow; no binary class shadow
            proc,
            cls: 0,
            win: 0,
            inst,
            icon: 0,
            cursor: LoadCursorW(0, 32512usize as W),
            bg: 0,
            menu: std::ptr::null(),
            name: cls.as_ptr(),
        };
        RegisterClassW(&wc);
        // The chooser owns its outline; WS_BORDER adds a square non-client frame.
        let h = CreateWindowExW(
            0x80,
            cls.as_ptr(),
            wide("Загрузки").as_ptr(),
            0x82000000,
            0,
            0,
            1,
            1,
            owner,
            0,
            inst,
            0,
        );
        if h == 0 {
            return None;
        }
        let mut panel = Self {
            h,
            owner,
            previous: GetFocus(),
            edge: download_edge::Edge::new(owner),
            geometry: None,
            first: 0,
            hot: 0,
            hide_saved: false,
            total: 0,
            shown: 0,
            heading: Control::new(h, false, 1, "Загрузки"),
            folder: Control::new(h, true, FOLDER_ID, "Открыть папку"),
            hide_saved_control: Control::new(h, true, HIDE_ID, "Скрыть загруженные"),
            more: (0..RECENT_LIMIT)
                .map(|i| Control::new(h, true, MORE_ID as H + i as H, "Действия с файлом"))
                .collect(),
            empty: Control::new(h, false, 5, "Пока нет загрузок"),
            rows: (0..RECENT_LIMIT)
                .map(|i| {
                    std::array::from_fn(|j| Control::new(h, j >= 2, (100 + 4 * i + j) as H, ""))
                })
                .collect(),
            full: Control::new(h, true, FULL_ID, "Все загрузки"),
        };
        if [
            panel.heading.h,
            panel.folder.h,
            panel.hide_saved_control.h,
            panel.empty.h,
            panel.full.h,
        ]
        .contains(&0)
            || panel
                .rows
                .iter()
                .flatten()
                .chain(&panel.more)
                .any(|c| c.h == 0)
        {
            return None;
        }
        LIVE.with(|v| v.set(h));
        panel.sync(a);
        ShowWindow(h, 5);
        SetActiveWindow(h);
        // Start on the first useful action or the footer, never on «Закрыть».
        let first = ACTIONS.with(|v| {
            v.borrow()
                .iter()
                .find(|(_, act)| *act != FlyAction::Close)
                .map(|x| x.0)
        });
        SetFocus(first.unwrap_or(panel.full.h));
        Some(panel)
    }
    pub fn restore_edit(&self, edits: [H; 3]) -> Option<H> {
        edits.contains(&self.previous).then_some(self.previous)
    }
    pub fn toggle_saved(&mut self) {
        self.first = 0;
        self.hot = 0;
        self.hide_saved = !self.hide_saved;
    }
    pub fn highlight(&mut self, i: usize) {
        self.hot = i;
    }
    pub fn seek(&mut self, first: usize) {
        self.first = first.min(self.total.saturating_sub(self.shown));
    }
    pub fn scroll(&mut self, delta: i32) {
        self.first = ((self.first as i64 + i64::from(delta)).max(0) as usize)
            .min(self.total.saturating_sub(self.shown));
    }
    pub unsafe fn menu(&self, id: u64) -> Option<downloads::Command> {
        use downloads::{Command, FlyAction, State};
        let (i, row) = DESIGN.with(|v| {
            let v = v.borrow();
            let d = v.as_ref()?;
            d.1.iter()
                .enumerate()
                .find(|(_, r)| r.id == id)
                .map(|(i, r)| (i, r.clone()))
        })?;
        let mut choices = Vec::new();
        for a in [row.primary, row.secondary].into_iter().flatten() {
            if let (FlyAction::Transfer(_, cmd), label) = a {
                choices.push((cmd, label));
            }
        }
        if !matches!(row.state, State::Running | State::Paused)
            && !matches!(
                row.primary,
                Some((FlyAction::Transfer(_, Command::Resume), _))
            )
        {
            choices.push((Command::Forget, "Убрать из списка"));
        }
        if choices.is_empty() {
            return None;
        }
        let mut r = Rect::default();
        GetWindowRect(self.more[i].h, &mut r);
        SUBMENU.with(|v| v.set(true));
        let chosen = popup::file_actions(self.h, &choices, r);
        SUBMENU.with(|v| v.set(false));
        if GetForegroundWindow() != self.h {
            signal(Event::HideDownloads(self.h));
        }
        choices.get(chosen as usize).map(|x| x.0)
    }
    pub unsafe fn sync(&mut self, a: &App) {
        // Don't recycle an HWND for a different file while its button is held.
        // The eventual command is still checked against the original stable ID.
        if ACTIONS.with(|v| {
            v.borrow()
                .iter()
                .any(|(h, _)| *h == GetCapture() || (*h == GetFocus() && GetKeyState(32) < 0))
        }) {
            return;
        }
        let p = studio_theme::for_app(a);
        let mut rc = Rect::default();
        GetClientRect(self.owner, &mut rc);
        let bar = SCENE
            .with(|s| {
                s.borrow().as_ref().and_then(|s| {
                    s.hits
                        .iter()
                        .find(|(_, act)| *act == Act::Do(6))
                        .map(|v| v.0)
                })
            })
            .unwrap_or([dp(rc.r) - 42, a.top() - 38, 32, 34]);
        let rail = a.utility_rail(dp(rc.r));
        let on_rail = bar[0] + bar[2] <= rail;
        let mut edge = Point {
            x: px(bar[0] + bar[2] / 2),
            y: px(bar[1] + bar[3] + 2),
        };
        ClientToScreen(self.owner, &mut edge);
        let work = monitor(self.owner).work;
        let width = layout::MAX_W
            .min(dp(rc.r).saturating_sub(12))
            .min(dp(work.r - work.l) - 4)
            .max(layout::MIN_W);
        let arrow_top = edge.y - px(bar[3] + 4);
        let below = dp(work.b - edge.y);
        let above = dp(arrow_top - work.t);
        let budget = below.max(above).min(dp(rc.b));
        let slot_count = layout::slots(budget);
        let (total, rows) = downloads::page(&a.downloads, slot_count, self.first, self.hide_saved);
        self.total = total;
        self.shown = rows.len();
        self.first = self.first.min(total.saturating_sub(rows.len()));
        self.hot = self.hot.min(rows.len().saturating_sub(1));
        let hot = (!rows.is_empty()).then_some(self.hot);
        let ww = px(width);
        let align = if on_rail {
            edge.x + px(rail + 5) - px(bar[0] + bar[2] / 2)
        } else {
            edge.x - px(width - 136)
        };
        let x = align.clamp(work.l, (work.r - ww).max(work.l));
        let top =
            below >= layout::Layout::new(width, rows.len(), Some((30, true))).h || below >= above;
        let tip_x = dp(edge.x - x);
        let l = Layout::new(
            width,
            rows.len(),
            (!on_rail && (20..=width - 20).contains(&tip_x)).then_some((tip_x, top)),
        );
        let hh = px(l.h);
        let y =
            (if top { edge.y } else { arrow_top - hh }).clamp(work.t, (work.b - hh).max(work.t));
        let shape = downloads::edge_mask::Outline {
            w: ww,
            h: hh,
            radius: px(layout::RADIUS),
            tip: l.tip.map_or(-1, |t| px(t.0)),
            top,
            rise: px(layout::TIP_H),
        };
        let edged = self.edge.sync(self.h, x, y, shape, p, a.prefs.v[5] == 1);
        let inset = if edged { 2 } else { 0 };
        let dims = [
            ww,
            hh,
            shape.radius,
            px(l.top()),
            if l.tip.is_some() && !top {
                shape.rise
            } else {
                0
            },
        ];
        // A deliberately *inset* binary input/core region never reaches the visual
        // silhouette. Unlike a full-size region, it cannot cut off its alpha pixels.
        // If layered presentation is unavailable the opaque core is still usable.
        let region_key = [dims[0], dims[1], dims[2], dims[3], dims[4], inset];
        if self.geometry != Some(region_key) {
            let r = (shape.radius - inset).max(1) * 2;
            let region = CreateRoundRectRgn(
                inset,
                dims[3] + inset,
                ww - inset + 1,
                hh - dims[4] - inset + 1,
                r,
                r,
            );
            if region != 0 {
                if SetWindowRgn(self.h, region, 0) == 0 {
                    DeleteObject(region);
                } else {
                    self.geometry = Some(region_key);
                }
            }
        }
        let changed = DESIGN.with(|v| {
            let mut state = v.borrow_mut();
            let next = (l, rows.clone(), p, self.first, total, hot);
            let changed = state.as_ref() != Some(&next);
            if changed {
                *state = Some(next);
            }
            changed
        });
        SetWindowPos(self.h, 0, x, y, ww, hh, 0x14);
        self.heading.put(l.title(), "Загрузки", 22, 600);
        self.folder.put(l.folder(), "Открыть папку", 14, 500);
        let mut choices = Vec::new();
        for (i, (controls, more)) in self.rows.iter_mut().zip(&mut self.more).enumerate() {
            let Some(row) = rows.get(i) else {
                for c in controls {
                    c.hide()
                }
                more.hide();
                continue;
            };
            controls[0].put(l.filename(i), &row.name, 15, 600);
            controls[1].put(
                l.status(i),
                if row.state == downloads::State::Done {
                    &row.compact_size
                } else {
                    &row.status
                },
                14,
                400,
            );
            for (j, action) in [row.primary, row.secondary].into_iter().enumerate() {
                let c = &mut controls[j + 2];
                if let Some((action, label)) = action {
                    let label = if width < 335
                        && matches!(action, FlyAction::Transfer(_, downloads::Command::Reveal))
                    {
                        "В папке"
                    } else {
                        label
                    };
                    c.put(l.action(i, j == 1), label, 14, 500);
                    choices.push((c.h, action));
                } else {
                    c.hide();
                }
            }
            more.put(l.more(i), "Действия с файлом", 18, 400);
            choices.push((more.h, FlyAction::More(row.id)));
        }
        if rows.is_empty() {
            self.empty.put(
                l.empty(),
                if self.hide_saved {
                    "Нет незавершённых загрузок"
                } else if total > 0 {
                    "Откройте полный список"
                } else {
                    "Пока нет загрузок"
                },
                14,
                400,
            );
        } else {
            self.empty.hide();
        }
        self.full.put(l.footer(false), "Все загрузки", 14, 600);
        self.hide_saved_control.put(
            l.footer(true),
            if self.hide_saved {
                "Показать загруженные"
            } else {
                "Скрыть загруженные"
            },
            if width < 310 { 13 } else { 14 },
            500,
        );
        if changed {
            for c in self.rows.iter().flatten().chain(&self.more).chain([
                &self.heading,
                &self.folder,
                &self.empty,
                &self.full,
                &self.hide_saved_control,
            ]) {
                if c.visible {
                    InvalidateRect(c.h, std::ptr::null(), 0);
                }
            }
            InvalidateRect(self.h, std::ptr::null(), 0);
        }
        choices.push((self.full.h, FlyAction::Full));
        choices.push((self.hide_saved_control.h, FlyAction::HideSaved));
        choices.push((self.folder.h, FlyAction::Folder));
        let focused = GetFocus();
        let previous = ACTIONS.with(|v| v.replace(choices));
        if previous
            .iter()
            .any(|(h, old)| *h == focused && !ACTIONS.with(|v| v.borrow().contains(&(*h, *old))))
        {
            SetFocus(self.full.h);
        }
    }
}
