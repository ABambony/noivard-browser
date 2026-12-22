// Minimal Win32 bindings for 64-bit Windows. Native controls are confined to this UI thread.
#![allow(non_snake_case)]
use super::*;
#[path = "migration_native.rs"]
mod migration_native;
#[path = "page_find_native.rs"]
mod page_find_native;
#[path = "duplicate_native.rs"]
mod duplicate_native;
#[path = "commands.rs"]
mod commands;
#[path = "download_edge.rs"]
mod download_edge;
#[path = "download_flyout.rs"]
mod download_flyout;
#[path = "download_type.rs"]
mod download_type;
#[path = "ext_commands.rs"]
mod ext_commands;
#[path = "graphics.rs"]
pub(super) mod graphics;
#[path = "native_type.rs"]
mod native_type;
#[path = "popup.rs"]
pub(crate) mod popup;
#[path = "restart.rs"]
pub(super) mod restart;
#[path = "service_host.rs"]
pub(crate) mod service_host;
#[path = "surface.rs"]
mod surface;
#[path = "tips.rs"]
mod tips;
#[path = "translate_native.rs"]
mod translate_native;
use crate::{suggestions::Field as SuggestField, web::Engine};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, VecDeque},
    mem::size_of,
};
pub type H = isize;
type W = *const u16;
#[repr(C)]
#[derive(Default, Copy, Clone)]
pub struct Rect {
    l: i32,
    t: i32,
    r: i32,
    b: i32,
}
#[repr(C)]
#[derive(Default, Copy, Clone)]
struct Point {
    x: i32,
    y: i32,
}
#[repr(C)]
#[derive(Default)]
struct Msg {
    hw: H,
    m: u32,
    w: H,
    l: H,
    time: u32,
    p: Point,
    private: u32,
}
#[repr(C)]
struct Wc {
    style: u32,
    proc: unsafe extern "system" fn(H, u32, H, H) -> H,
    cls: i32,
    win: i32,
    inst: H,
    icon: H,
    cursor: H,
    bg: H,
    menu: W,
    name: W,
}
#[repr(C)]
struct Track {
    size: u32,
    flags: u32,
    window: H,
    time: u32,
}
#[repr(C)]
struct Paint {
    dc: H,
    erase: i32,
    r: Rect,
    restore: i32,
    more: i32,
    pad: [u8; 32],
}
#[repr(C)]
struct Monitor {
    size: u32,
    screen: Rect,
    work: Rect,
    flags: u32,
}
#[repr(C)]
struct FileName {
    size: u32,
    h: H,
    inst: H,
    filter: W,
    custom: W,
    max: u32,
    index: u32,
    file: *mut u16,
    cap: u32,
    title: W,
    n: u32,
    dir: W,
    caption: W,
    flags: u32,
    offset: u16,
    ext: u16,
    def: W,
    data: H,
    hook: H,
    temp: W,
    reserved: H,
    dw: u32,
    extra: u32,
}
#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(o: *mut FileName) -> i32;
    fn GetSaveFileNameW(o: *mut FileName) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(p: W) -> H;
    fn GetLocalTime(p: *mut [u16; 8]);
}
#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(w: *const Wc) -> u16;
    fn CreateWindowExW(
        e: u32,
        n: W,
        t: W,
        s: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: H,
        menu: H,
        inst: H,
        p: H,
    ) -> H;
    fn ShowWindow(h: H, s: i32) -> i32;
    fn GetMessageW(m: *mut Msg, h: H, min: u32, max: u32) -> i32;
    fn DispatchMessageW(m: *const Msg) -> H;
    fn TranslateMessage(m: *const Msg) -> i32;
    fn PostMessageW(h: H, m: u32, w: H, l: H) -> i32;
    fn DefWindowProcW(h: H, m: u32, w: H, l: H) -> H;
    fn PostQuitMessage(code: i32);
    fn DestroyWindow(h: H) -> i32;
    fn GetWindowRect(h: H, r: *mut Rect) -> i32;
    fn GetClientRect(h: H, r: *mut Rect) -> i32;
    fn SetWindowPos(h: H, after: H, x: i32, y: i32, w: i32, b: i32, flags: u32) -> i32;
    fn IsZoomed(h: H) -> i32;
    fn IsIconic(h: H) -> i32;
    fn SetProcessDpiAwarenessContext(c: H) -> i32;
    fn GetDpiForWindow(h: H) -> u32;
    fn SystemParametersInfoW(action: u32, param: u32, value: *mut i32, flags: u32) -> i32;
    fn TrackMouseEvent(event: *mut Track) -> i32;
    fn GetDpiForSystem() -> u32;
    fn MonitorFromWindow(h: H, f: u32) -> H;
    fn GetMonitorInfoW(h: H, p: *mut Monitor) -> i32;
    fn LoadIconW(i: H, id: W) -> H;
    fn LoadCursorW(i: H, id: W) -> H;
    fn KillTimer(h: H, id: usize) -> i32;
    fn SetTimer(h: H, id: usize, time: u32, f: H) -> usize;
    fn SetWindowTextW(h: H, t: W) -> i32;
    fn GetWindowTextLengthW(h: H) -> i32;
    fn FillRect(dc: H, r: *const Rect, brush: H) -> i32;
    fn GetWindowTextW(h: H, s: *mut u16, n: i32) -> i32;
    fn SendMessageW(h: H, m: u32, w: H, l: H) -> H;
    fn GetForegroundWindow() -> H;
    fn GetFocus() -> H;
    fn SetFocus(h: H) -> H;
    fn GetCapture() -> H;
    fn SetCursor(cursor: H) -> H;
    fn GetAsyncKeyState(k: i32) -> i16;
    fn SetCapture(h: H) -> H;
    fn ReleaseCapture() -> i32;
    fn GetKeyState(v: i32) -> i16;
    fn MessageBoxW(h: H, t: W, title: W, flags: u32) -> i32;
    fn BeginPaint(h: H, p: *mut Paint) -> H;
    fn EndPaint(h: H, p: *const Paint) -> i32;
    fn InvalidateRect(h: H, r: *const Rect, erase: i32) -> i32;
    fn UpdateWindow(h: H) -> i32;
    fn DrawTextW(dc: H, s: W, len: i32, r: *mut Rect, fmt: u32) -> i32;
    fn ClientToScreen(h: H, p: *mut Point) -> i32;
    fn ScreenToClient(h: H, p: *mut Point) -> i32;
    fn GetCursorPos(p: *mut Point) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn SaveDC(dc: H) -> i32;
    fn RestoreDC(dc: H, saved: i32) -> i32;
    fn IntersectClipRect(dc: H, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    fn CreateCompatibleDC(dc: H) -> H;
    fn CreateCompatibleBitmap(dc: H, w: i32, h: i32) -> H;
    fn DeleteDC(dc: H) -> i32;
    fn DeleteObject(o: H) -> i32;
    fn SelectObject(dc: H, o: H) -> H;
    fn GetStockObject(i: i32) -> H;
    fn BitBlt(d: H, x: i32, y: i32, w: i32, h: i32, from: H, sx: i32, sy: i32, op: u32) -> i32;
    fn CreateFontW(
        h: i32,
        w: i32,
        e: i32,
        o: i32,
        wt: i32,
        it: u32,
        u: u32,
        s: u32,
        c: u32,
        out: u32,
        clip: u32,
        q: u32,
        p: u32,
        n: W,
    ) -> H;
    fn SetBkMode(d: H, m: i32) -> i32;
    fn SetBkColor(d: H, c: u32) -> u32;
    fn SetTextColor(d: H, c: u32) -> u32;
    fn SetDCBrushColor(d: H, c: u32) -> u32;
    fn RoundRect(d: H, x: i32, y: i32, r: i32, b: i32, rx: i32, ry: i32) -> i32;
    fn Rectangle(d: H, x: i32, y: i32, r: i32, b: i32) -> i32;
}
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub unsafe fn readw(p: W) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut i = 0;
    while *p.add(i) != 0 {
        i += 1
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(p, i))
}
fn rgb(v: u32) -> u32 {
    v.swap_bytes() >> 8
}
pub enum Event {
    DownloadChoice(H, downloads::FlyAction),
    HideDownloads(H),
    PrepareRestart(H, u32),
    PrepareQuit(H, u32),
    Key(Act),
    Note(&'static str),
    Update(usize, Link, bool, bool),
    Busy(usize, bool),
    Crashed(usize, bool),
    CloseDuplicateReview(tab_duplicates::Selection),
    Sound(usize),
    RefreshGameMemory,
    PaneFocus(usize),
    Open(String, bool, usize), // URL, select, actual source tab ID
    SaveAs(usize, H, H, String, bool),
    Resize,
    Tick,
    Animate,
    UtilityPoll,
    NavState(usize, bool, bool),
    TabHistoryReply(u64, Option<String>),
    TabStripMenu,
    ShieldPeekAction(shield_peek::View, Act),
    SiteControlChoice(site_controls::Scope, (u64, u64), site_controls::Command),
    SiteControlDone(u64, bool),
    SitePermissionQuery(site_controls::Scope, (u64, u64)),
    SitePermissionReply(u64, Option<site_controls::PermissionStates>),
    PageToolsChoice(page_menu::Target, Option<(u64, u64)>, Act),
    OpenDomainRoot(omnibox_readout::DomainTarget, (u64, u64)),
    EditMenu(H),
    PageMenu(usize, web::context::Request),
    TranslateNavTimeout,
    TranslateChord(usize, u64, u64, u64),
    TranslateCdp(usize, u64, H, Option<String>),
    OpenTypedTab(H),
    Move,
    Click(i32, i32, u32),
    Wheel(i32),
    ScrollFrame,
    ScrollKey(i32),
    FinderStep(bool),
    FindWindow(page_find_native::Command),
    FindScript(u64, Option<String>),
    SettingStep(bool),
    OrganizerKey(u32, bool),
    ExtensionStep(bool),
    ExtensionActivate,
    Enter(H),
    Esc,
    Change,
    Address,
    AddressQuick,
    Favicon(usize, String, Vec<u8>),
    Arrow(H, i32),
    Blur(H),
    PickSuggestion(SuggestField, usize, suggestions::Suggestion, bool),
    SuggestionWheel(SuggestField, i32),
    ImeEdit(H),
    Loc,
    Zoom(i32),
    Tools,
    Mouse(i32, i32),
    Release(Option<(i32, i32)>),
}
thread_local! {
 static QUEUE:RefCell<VecDeque<Event>>=Default::default();static HOST:Cell<H>=const{Cell::new(0)};
 static SCALE:Cell<i32>=const{Cell::new(96)}; static DRAG:Cell<R>=const{Cell::new([0;4])};
 static SCENE:RefCell<Option<Scene>>=const{RefCell::new(None)};static ED:Cell<[H;3]>=const{Cell::new([0;3])};
 static FONTS:RefCell<HashMap<(crate::typography::Cut,i32,i32),H>>=RefCell::new(HashMap::new());
 static FULL:Cell<bool>=const{Cell::new(false)};static IGNORE:Cell<bool>=const{Cell::new(false)};
 static SUGGEST_EDIT:Cell<H>=const{Cell::new(0)};
 static IME_EDIT:Cell<H>=const{Cell::new(0)};
}
pub fn signal(e: Event) {
    let posted = QUEUE.with(|q| {
        let mut queue = q.borrow_mut();
        if matches!(e, Event::Animate) && queue.iter().any(|v| matches!(v, Event::Animate))
            || matches!(e, Event::RefreshGameMemory)
                && queue.iter().any(|v| matches!(v, Event::RefreshGameMemory))
        {
            return false;
        }
        queue.push_back(e);
        true
    });
    if !posted {
        return;
    }
    unsafe {
        PostMessageW(HOST.with(Cell::get), 0x8001, 0, 0);
    }
}
fn px(x: i32) -> i32 {
    SCALE.with(|s| (x * s.get() + 48 * x.signum()) / 96)
}
fn dp(x: i32) -> i32 {
    SCALE.with(|s| x * 96 / s.get())
}
unsafe fn font(size: i32, weight: i32) -> H {
    font_in(crate::typography::Cut::for_dip(size), size, weight)
}
unsafe fn font_in(cut: crate::typography::Cut, size: i32, weight: i32) -> H {
    let pixels = px(size);
    FONTS.with(|m| {
        *m.borrow_mut()
            .entry((cut, pixels, weight))
            .or_insert_with(|| native_type::at(cut, pixels, weight))
    })
}
unsafe fn draw_items(d: H, items: &[Item]) {
    draw_items_at(d, items, 0, 0)
}
unsafe fn draw_items_at(d: H, items: &[Item], origin_x: i32, origin_y: i32) {
    // Explicit physical origin works for both GDI and GDI+ drawing.
    let xp = |v| px(v) - origin_x;
    let yp = |v| px(v) - origin_y;
    let rect = |[x, y, w, h]: R| [xp(x), yp(y), px(w), px(h)];
    SelectObject(d, GetStockObject(8));
    SelectObject(d, GetStockObject(18));
    SetBkMode(d, 1);
    for item in items {
        match item {
            Item::Backdrop([x, y, w, h], theme, light, style, path, tint) => surface::backdrop(
                d,
                [xp(*x), yp(*y), px(*w), px(*h)],
                *theme,
                *light,
                *style,
                path,
                *tint,
            ),
            Item::Clip([x, y, w, h]) => {
                SaveDC(d);
                IntersectClipRect(d, xp(*x), yp(*y), xp(x + w), yp(y + h));
            }
            Item::EndClip => {
                RestoreDC(d, -1);
            }
            Item::Glyph(r, path, col) => graphics::glyph(d, rect(*r), path, *col),
            Item::Favicon(r, pic) => pic.draw(d, rect(*r)),
            Item::Image(r, name) => graphics::draw(d, name, rect(*r)),
            Item::Box([x, y, w, b], rad, col) => {
                SetDCBrushColor(d, rgb(*col));
                let rr = px(*rad * 2);
                if rr == 0 {
                    Rectangle(d, xp(*x), yp(*y), xp(x + w) + 1, yp(y + b) + 1);
                } else if !graphics::rounded(
                    d,
                    [xp(*x), yp(*y), xp(x + w) - xp(*x), yp(y + b) - yp(*y)],
                    px(*rad),
                    *col,
                ) {
                    RoundRect(d, xp(*x), yp(*y), xp(x + w), yp(y + b), rr, rr);
                }
            }
            Item::Text([x, y, w, b], v, z, wt, col, center)
            | Item::SettingsText([x, y, w, b], v, z, wt, col, center) => {
                let settings = matches!(item, Item::SettingsText(..));
                let face = if settings {
                    font_in(crate::typography::Cut::Settings, *z, *wt)
                } else {
                    font(*z, *wt)
                };
                SelectObject(d, face);
                // Keep the selected native face and hinted DIP-to-pixel metrics.
                // GdipCreateFontFromDC can remap named weights to GDI+ family styles.
                if !settings && graphics::label(d, [xp(*x), yp(*y), px(*w), px(*b)], v, *col, *center)
                {
                    continue;
                }
                SetTextColor(d, rgb(*col));
                let mut area = Rect {
                    l: xp(*x),
                    t: yp(*y),
                    r: xp(x + w),
                    b: yp(y + b),
                };
                DrawTextW(
                    d,
                    wide(v).as_ptr(),
                    -1,
                    &mut area,
                    0x8824 | u32::from(*center),
                );
            }
        }
    }
}
unsafe fn paint(h: H) {
    let mut ps: Paint = std::mem::zeroed();
    let screen = BeginPaint(h, &mut ps);
    SCENE.with(|c| {
        let c = c.borrow();
        let Some(s) = c.as_ref() else { return };
        if s.list.is_empty() {
            return;
        }
        let mut r = Rect::default();
        GetClientRect(h, &mut r);
        // A collapsed rail and the split divider extend to the bottom even
        // when the toolbar is the only other area painted by the host.
        r.b = r.b.min(px(s.paint_height) + 2);
        let top_only = ps.r.b <= px(s.header.1) && s.header.0 > 0 && !s.overlay;
        if top_only {
            r.b = px(s.header.1);
        }
        let d = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, r.r, r.b);
        let old = SelectObject(d, bitmap);
        surface::draw(d, s, top_only);
        BitBlt(screen, 0, 0, r.r, r.b, d, 0, 0, 0xcc0020);
        SelectObject(d, old);
        DeleteObject(bitmap);
        DeleteDC(d);
    });
    EndPaint(h, &ps);
}
unsafe fn monitor(h: H) -> Monitor {
    let mut m: Monitor = std::mem::zeroed();
    m.size = size_of::<Monitor>() as _;
    GetMonitorInfoW(MonitorFromWindow(h, 2), &mut m);
    m
}
unsafe extern "system" fn proc(h: H, m: u32, w: H, l: H) -> H {
    let x = l as i16 as i32;
    let y = (l >> 16) as i16 as i32;
    match m {
        0x21 if download_flyout::owner_mouse_activate(l) => return 4, // MA_NOACTIVATEANDEAT
        0x83 => {
            if w != 0 && IsZoomed(h) != 0 && !FULL.with(Cell::get) {
                *(l as *mut Rect) = monitor(h).work
            }
            return 0;
        }
        // The client owns the entire frame, including inactive caption pixels.
        0x85 | 0xae | 0xaf => return 0,
        0x86 => {
            InvalidateRect(h, std::ptr::null(), 0);
            return 1;
        }
        0x1c | 0x1f => {
            if (m == 0x1f || w == 0) && GetCapture() != 0 {
                ReleaseCapture();
            }
            return DefWindowProcW(h, m, w, l);
        }
        0xa1 | 0xa3
            if w == download_flyout::TRIGGER_HIT && download_flyout::owner_trigger_close() =>
        {
            return 0
        }
        0x84 => {
            if download_flyout::owner_trigger_at(h, x, y) {
                return download_flyout::TRIGGER_HIT;
            }
            if FULL.with(Cell::get) {
                return 1;
            }
            let mut r = Rect::default();
            GetWindowRect(h, &mut r);
            let x = dp(x - r.l);
            let y = dp(y - r.t);
            if IsZoomed(h) == 0 {
                let (right, bottom) = (x >= dp(r.r - r.l) - 5, y >= dp(r.b - r.t) - 5);
                let left = x < 5;
                if y < 5 {
                    return if left {
                        13
                    } else if right {
                        14
                    } else {
                        12
                    };
                }
                if bottom {
                    return if left {
                        16
                    } else if right {
                        17
                    } else {
                        15
                    };
                }
                if left {
                    return 10;
                }
                if right {
                    return 11;
                }
            }
            return if inside(DRAG.with(Cell::get), x, y) {
                2
            } else {
                1
            };
        }
        0x02e0 if l != 0 => {
            SCALE.with(|s| s.set((w as i32 & 0xffff).max(96)));
            let r = *(l as *const Rect);
            SetWindowPos(h, 0, r.l, r.t, r.r - r.l, r.b - r.t, 0x14);
            signal(Event::Resize);
        }
        0x24 if l != 0 => {
            let p = l as *mut Point;
            *p.add(3) = Point {
                x: px(660),
                y: px(510),
            };
        }
        0xf => paint(h),
        0x14 => return 1,
        0x133 => {
            let idx = if ED.with(Cell::get)[0] == l { 0 } else { 1 };
            return SCENE.with(|s| {
                if let Some(s) = s.borrow().as_ref() {
                    if let Some((_, bg, fg)) = if idx == 0 { s.input } else { s.field } {
                        SetTextColor(w, rgb(fg));
                        SetBkColor(w, rgb(bg));
                        SetDCBrushColor(w, rgb(bg));
                        return GetStockObject(18);
                    }
                }
                GetStockObject(0)
            });
        }
        0x317 | 0x318 => {
            SCENE.with(|s| {
                if let Some(s) = s.borrow().as_ref() {
                    surface::draw(w, s, false);
                }
            });
            return 0;
        }
        0x111 if (w >> 16) == 0x300 && !IGNORE.with(Cell::get) && ED.with(Cell::get)[0] == l => {
            signal(Event::Address)
        }
        0x111 if (w >> 16) == 0x100 && ED.with(Cell::get)[0] == l => signal(Event::Resize),
        0x111 if (w >> 16) == 0x200 && ED.with(Cell::get)[..2].contains(&l) => {
            signal(Event::Blur(l))
        }
        0x111 if (w >> 16) == 0x100 && ED.with(Cell::get)[1] == l => signal(Event::Resize),
        0x111 if (w >> 16) == 0x300 && !IGNORE.with(Cell::get) && ED.with(Cell::get)[1] == l => {
            signal(Event::Change)
        }
        restart::PREPARE => signal(Event::PrepareRestart(w, l as u32)),
        restart::QUIT_PREPARE => signal(Event::PrepareQuit(w, l as u32)),
        0x10 => signal(Event::Key(Act::Exit)),
        2 => PostQuitMessage(0),
        5 => signal(Event::Resize),
        3 => signal(Event::Move),
        0xa5 if w == 2 => signal(Event::TabStripMenu),
        0x113 if w == 3 => signal(Event::Animate),
        0x113 if w == 4 => signal(Event::UtilityPoll),
        0x113 if w == 5 => signal(Event::TranslateNavTimeout),
        0x113 if w == 2 => signal(Event::ScrollFrame),
        0x113 => signal(Event::Tick),
        0x201 | 0x204 | 0x207 => signal(Event::Click(dp(x), dp(y), m)),
        0x202 => signal(Event::Release(Some((dp(x), dp(y))))),
        0x215 => signal(Event::Release(None)),
        0x200 => {
            let mut track = Track {
                size: size_of::<Track>() as u32,
                flags: 2,
                window: h,
                time: 0,
            };
            TrackMouseEvent(&mut track);
            signal(Event::Mouse(dp(x), dp(y)));
        }
        0x2a3 => signal(Event::Mouse(-1, -1)),
        0x20a => signal(Event::Wheel(-((w >> 16) as i16 as i32))),
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}
pub unsafe fn translation_nav_timer(h: H) -> bool {
    SetTimer(h, 5, 45, 0) != 0
}
pub unsafe fn translate_modifiers() -> bool {
    GetKeyState(17) < 0 && GetKeyState(18) < 0 && GetKeyState(16) >= 0
        && GetKeyState(0xa5) >= 0 && GetKeyState(0x5b) >= 0 && GetKeyState(0x5c) >= 0
}
pub unsafe fn shortcut(k: i32) -> Option<Event> {
    if k == 27 && SCENE.with(|s| s.borrow().as_ref().is_some_and(|s| s.utility_window.is_some())) {
        return Some(Event::Esc);
    }
    let shift = GetKeyState(16) < 0;
    let act = if GetKeyState(17) < 0 {
        match k {
            65 if shift => Act::Panel(TABS),
            70 if shift => return Some(Event::FindWindow(page_find_native::Command::Open)),
            46 if shift => Act::Panel(PRIV),
            76 if shift => Act::SaveArticle,
            76 | 75 => return Some(Event::Loc),
            84 if shift => Act::Do(3),
            84 => Act::New,
            81 if shift && cfg!(feature = "preview") => Act::ExitAll,
            87 if shift => Act::Exit,
            87 => Act::Close(usize::MAX),
            78 => Act::Do(if shift { 2 } else { 1 }),
            33 if shift => Act::Move(-1),
            34 if shift => Act::Move(1),
            33 => Act::Tab(usize::MAX - 1),
            34 => Act::Tab(usize::MAX),
            9 => Act::Tab(if shift { usize::MAX - 1 } else { usize::MAX }),
            57 => Act::Tab(usize::MAX - 2),
            49..=56 => Act::ViewTab(k as usize - 49),
            68 if shift => Act::SaveSet,
            67 if shift => Act::CopyClean,
            68 => Act::Star,
            72 => Act::Panel(HIST),
            66 if shift => Act::Set(10),
            66 => Act::Panel(BOOK),
            74 => Act::Do(6),
            80 => Act::Do(4),
            82 => Act::Reload,
            83 if shift => Act::Do(7),
            187 | 107 => return Some(Event::Zoom(1)),
            189 | 109 => return Some(Event::Zoom(-1)),
            48 => return Some(Event::Zoom(0)),
            188 => Act::Panel(GENERAL),
            _ => return None,
        }
    } else if GetKeyState(18) < 0 {
        match k {
            68 => return Some(Event::Loc),
            70 => Act::Do(21),
            66 => Act::LibraryMenu,
            71 => Act::GroupsMenu,
            37 => Act::Back,
            39 => Act::Forward,
            36 => Act::Home,
            _ => return None,
        }
    } else {
        match k {
            117 => return Some(Event::Loc),
            119 => Act::Split(None),
            120 => Act::Set(VERTICAL),
            116 => Act::Reload,
            122 => Act::Do(5),
            123 => return Some(Event::Tools),
            27 => return Some(Event::Esc),
            _ => return None,
        }
    };
    Some(Event::Key(act))
}
fn composing(edit: H) -> bool { edit != 0 && IME_EDIT.with(Cell::get) == edit }

#[derive(Clone, Copy, PartialEq, Eq)]
enum SuggestWhere { Current, Foreground, Background }

#[cfg(test)]
pub(crate) unsafe fn pump_engine_fixture(web: &mut Engine, host: H) -> bool {
    if !pump(false) {
        return false;
    }
    // A headless fixture has no Frame::run. Service the same CDP setup
    // messages outside the COM callback, and check the same deadline each
    // time its existing bounded STA timer wakes the message pump.
    loop {
        let event = QUEUE.with(|q| {
            let mut q = q.borrow_mut();
            let at = q.iter().position(|event| {
                matches!(event, Event::TranslateCdp(_, _, 0 | 1 | 4, _))
            })?;
            q.remove(at)
        });
        let Some(Event::TranslateCdp(tab, controller, phase, result)) = event else {
            break;
        };
        web.translation_setup(tab, controller, phase, result.as_deref());
    }
    if !web.expire_translation_navigations() {
        KillTimer(host, 5);
    }
    true
}

pub unsafe fn pump(keys: bool) -> bool {
    let mut m = Msg::default();
    if GetMessageW(&mut m, 0, 0, 0) <= 0 {
        PostQuitMessage(0);
        return false;
    }
    // Environment/controller creation pumps this same thread while awaiting COM.
    if guide_native::owner_message(&m) {return true;}
    if keys && page_find_native::keys(&mut m) {return true;}
    // Enter/Esc/arrows can commit, cancel or navigate an IME candidate.
    // Do not turn these into a search or navigation while the editor owns it.
    if keys && composing(m.hw) && matches!(m.m, 0x100..=0x109) {
        TranslateMessage(&m);
        DispatchMessageW(&m);
        return true;
    }
    if keys && download_flyout::key(&m) {
        return true;
    }
    if keys && ED.with(Cell::get).contains(&m.hw) {
        if m.m == 0x204
            || m.m == 0x205
            || m.m == 0x7b
            || (m.m == 0x100 && (m.w == 93 || (m.w == 121 && GetKeyState(16) < 0)))
        {
            if m.m != 0x204 {
                signal(Event::EditMenu(m.hw));
            }
            return true;
        }
        if m.hw == ED.with(Cell::get)[0] {
            if m.m == 0x201 && GetFocus() != m.hw {
                focus(m.hw);
                return true;
            }
        }
        if matches!(m.m, 0x100 | 0x104) && m.w == 13 && GetKeyState(18) < 0
            && (m.hw == ED.with(Cell::get)[0]
                || (m.hw == ED.with(Cell::get)[1]
                    && SCENE.with(|s| s.borrow().as_ref().is_some_and(|s| s.start_search.is_some()))))
        {
            signal(Event::OpenTypedTab(m.hw));
            return true;
        }
    }
    if keys
        && matches!(m.m, 0x100 | 0x104)
        && (ED.with(Cell::get).contains(&m.hw) || HOST.with(Cell::get) == m.hw)
    {
        // These shortcuts are confined to the native tab finder, never a site's input.
        if m.m == 0x100 && (m.hw == ED.with(Cell::get)[1] || m.hw == HOST.with(Cell::get))
            && GetKeyState(18) >= 0 {
            let key = SCENE.with(|sc| {
                let sc = sc.borrow(); let sc = sc.as_ref()?;
                sc.finder_height?;
                match (m.w, GetKeyState(17) < 0, GetKeyState(16) < 0) {
                    (77,true,false) => Some(Event::Key(Act::FinderFilter)),
                    (38|40,false,false) => Some(Event::FinderStep(m.w == 40)),
                    (13,false,shift) => Some(Event::Key(if let Some(id) = sc.finder_target {
                        if shift { Act::FinderMute(id) } else { Act::FinderOpen(id) }
                    } else { return None })),
                    _ => None
                }
            });
            if let Some(key) = key { signal(key); return true }
        }
        if m.w == 77 && GetKeyState(18)<0 && GetKeyState(17)>=0
            && SCENE.with(|s|s.borrow().as_ref().is_some_and(|s|s.hits.iter().any(|(_,act)|*act==Act::Organize(bookmark_manager::Cmd::Open)))){
            signal(Event::Key(Act::Organize(bookmark_manager::Cmd::Open)));return true
        }
        if m.m==0x100 && m.hw==HOST.with(Cell::get) && GetKeyState(18)>=0
            && ((matches!(m.w,9|13|32) && GetKeyState(17)>=0) || (m.w==65 && GetKeyState(17)<0))
            && SCENE.with(|s|s.borrow().as_ref().is_some_and(|s|s.hits.iter().any(|(_,act)|matches!(act,Act::Organize(cmd) if *cmd!=bookmark_manager::Cmd::Open)))){
            signal(Event::OrganizerKey(m.w as u32,GetKeyState(16)>=0));return true
        }
        if m.m == 0x100
            && matches!(m.w, 9 | 13 | 32)
            && HOST.with(Cell::get) == m.hw
            && GetKeyState(17) >= 0
            && GetKeyState(18) >= 0
            && SCENE.with(|sc| {
                sc.borrow()
                    .as_ref()
                    .is_some_and(|s| !s.extension_keys.is_empty())
            })
        {
            signal(if m.w == 9 {
                Event::ExtensionStep(GetKeyState(16) >= 0)
            } else {
                Event::ExtensionActivate
            });
            return true;
        }
        if m.m == 0x100
            && matches!(m.w, 38 | 40)
            && ED.with(Cell::get)[1] == m.hw
            && GetKeyState(17) >= 0
            && GetKeyState(16) >= 0
            && GetKeyState(18) >= 0
            && SCENE.with(|sc| {
                sc.borrow()
                    .as_ref()
                    .is_some_and(|s| !s.setting_keys.is_empty())
            })
        {
            signal(Event::SettingStep(m.w == 40));
            return true;
        }
        if matches!(m.w, 33..=36 | 38 | 40)
            && GetKeyState(17) >= 0
            && GetKeyState(18) >= 0
            && (HOST.with(Cell::get) == m.hw
                || (matches!(m.w, 33 | 34 | 38 | 40) && ED.with(Cell::get)[1] == m.hw))
            && SCENE.with(|s| s.borrow().as_ref().is_some_and(|s| s.bar.is_some()))
        {
            signal(Event::ScrollKey(m.w as i32));
            return true;
        }
        if m.w == 9
            && GetKeyState(17) >= 0
            && ED.with(Cell::get)[1..].contains(&m.hw)
            && SCENE.with(|s| s.borrow().as_ref().is_some_and(|s| s.pin_name.is_some()))
        {
            let ed = ED.with(Cell::get);
            focus(ed[if m.hw == ed[1] { 2 } else { 1 }]);
            return true;
        }
        if m.m == 0x100
            && matches!(m.w, 38 | 40)
            && SUGGEST_EDIT.with(Cell::get) == m.hw
            && GetKeyState(17) >= 0
            && GetKeyState(16) >= 0
        {
            signal(Event::Arrow(m.hw, if m.w == 38 { -1 } else { 1 }));
            return true;
        }
        if m.w == 13 {
            signal(Event::Enter(m.hw));
            return true;
        }
        if m.w == 70
            && GetKeyState(17) < 0
            && SCENE.with(|s| {
                s.borrow()
                    .as_ref()
                    .is_some_and(|s| s.hits.iter().any(|(_, act)| *act == Act::FocusFilter))
            })
        {
            signal(Event::Key(Act::FocusFilter));
            return true;
        }
        if m.w == 65 && GetKeyState(17) < 0 && GetKeyState(16) >= 0 {
            SendMessageW(m.hw, 0xb1, 0, -1);
            return true;
        }
        // Start-page digits belong to the native Start surface, never to
        // shortcut(), which is also used by the WebView accelerator handler.
        if m.m == 0x104
            && SUGGEST_EDIT.with(Cell::get) == 0
            && (m.hw == HOST.with(Cell::get) || m.hw == ED.with(Cell::get)[1])
        {
            let act = SCENE.with(|s| {
                s.borrow().as_ref()?.start_pin_shortcut(
                    m.w as usize,
                    m.l & (1 << 29) != 0, // WM_SYSKEYDOWN Alt context
                    GetKeyState(17) < 0,
                    GetKeyState(16) < 0,
                )
            });
            if let Some(act) = act {
                signal(Event::Key(act));
                return true;
            }
        }
        if let Some(e) = shortcut(m.w as i32) {
            signal(e);
            return true;
        }
    }
    TranslateMessage(&m);
    DispatchMessageW(&m);
    true
}
unsafe fn set(h: H, t: &str) {
    IGNORE.with(|v| v.set(true));
    SetWindowTextW(h, wide(t).as_ptr());
    IGNORE.with(|v| v.set(false))
}
unsafe fn text(h: H) -> String {
    let mut buf = [0; 32768];
    let n = GetWindowTextW(h, buf.as_mut_ptr(), 32768);
    String::from_utf16_lossy(&buf[..n as usize])
}
unsafe fn focus(h: H) {
    SetFocus(h);
    SendMessageW(h, 0xb1, 0, -1);
}
unsafe fn dialog(h: H, save: bool, name: &str, ext: &str) -> Option<String> {
    choose_file(h, save, name, ext, false)
}
unsafe fn choose_file(h: H, save: bool, name: &str, ext: &str, bookmarks: bool) -> Option<String> {
    choose_file_with(h, save, name, ext, bookmarks, None)
}
unsafe fn choose_file_with(
    h: H, save: bool, name: &str, ext: &str, bookmarks: bool,
    custom: Option<(&str, &str)>,
) -> Option<String> {
    let mut buf = [0u16; 32768];
    let path = Path::new(name);
    let parent = path.parent().filter(|p| p.is_absolute() && p.is_dir());
    let initial = parent.map(|p| wide(&p.to_string_lossy()));
    let file = if initial.is_some() {
        path.file_name()?.to_str()?
    } else {
        name
    };
    let n = wide(file);
    if n.len() >= buf.len() {
        return None;
    }
    buf[..n.len()].copy_from_slice(&n);
    let mut f: FileName = std::mem::zeroed();
    f.size = size_of::<FileName>() as u32;
    f.h = h;
    if let Some(folder) = &initial {
        f.dir = folder.as_ptr()
    }
    f.file = buf.as_mut_ptr();
    f.cap = 32768;
    let suffix = wide(ext);
    f.def = if ext.is_empty() {
        std::ptr::null()
    } else {
        suffix.as_ptr()
    };
    let filter = wide(if let Some((f, _)) = custom {
        f
    } else if save {
        "Закладки (HTML)\0*.html;*.htm\0"
    } else {
        "Закладки (HTML или Bookmarks)\0*.html;*.htm;Bookmarks;*.json\0Все файлы\0*.*\0"
    });
    if bookmarks || custom.is_some() {
        f.filter = filter.as_ptr();
        f.index = 1;
    }
    let caption = wide(if let Some((_, title)) = custom {
        title
    } else if bookmarks && save {
        "Экспорт закладок в HTML"
    } else if bookmarks {
        "Импорт закладок — выберите HTML или Bookmarks"
    } else if save {
        "NOIVARD — Сохранить файл"
    } else {
        "NOIVARD — Открыть файл"
    });
    f.caption = caption.as_ptr();
    f.flags = 0x80808
        | if !save && (bookmarks || custom.is_some()) { 0x02100000 } else { 0 }
        | if save && !bookmarks {
            2
        } else if !save {
            0x1000
        } else {
            0
        };
    if (if save {
        GetSaveFileNameW(&mut f)
    } else {
        GetOpenFileNameW(&mut f)
    }) != 0
    {
        Some(readw(buf.as_ptr()))
    } else {
        None
    }
}
unsafe fn open_system(h: H, target: &str) -> bool {
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(h: H, op: W, file: W, args: W, dir: W, show: i32) -> H;
    }
    let null = std::ptr::null();
    ShellExecuteW(h, null, wide(target).as_ptr(), null, null, 1) > 32
}
unsafe fn confirm(h: H, s: &str) -> bool {
    MessageBoxW(h, wide(s).as_ptr(), wide("NOIVARD").as_ptr(), 0x124) == 6
}
unsafe fn menu(h: H, items: &[&str]) -> i32 {
    choose(h, items, None)
}
unsafe fn choose(h: H, items: &[&str], selection: Option<(usize, usize)>) -> i32 {
    let mut p = Point::default();
    GetCursorPos(&mut p);
    if let Some((index, _)) = selection {
        let rect = SCENE.with(|s| {
            s.borrow().as_ref().and_then(|s| {
                s.hits
                    .iter()
                    .find(|(_, act)| *act == Act::Set(index))
                    .map(|r| r.0)
            })
        });
        if let Some(rect) = rect {
            let [x, y] = ui::settings_choice_anchor(rect);
            p = Point { x: px(x), y: px(y) };
            ClientToScreen(h, &mut p);
        }
    }
    popup::show(h, items, selection.map(|v| v.1), p)
}
fn now(a: &mut App) {
    let mut t = [0; 8];
    unsafe { GetLocalTime(&mut t) };
    a.time = format!("{:02}:{:02}", t[4], t[5]);
    a.date = format!(
        "{}, {} {}",
        [
            "воскресенье",
            "понедельник",
            "вторник",
            "среда",
            "четверг",
            "пятница",
            "суббота"
        ][t[2] as usize],
        t[3],
        [
            "",
            "января",
            "февраля",
            "марта",
            "апреля",
            "мая",
            "июня",
            "июля",
            "августа",
            "сентября",
            "октября",
            "ноября",
            "декабря"
        ][t[1] as usize]
    );
}
pub(super) fn pane_bounds(a: &App, id: usize, mut r: Rect) -> Rect {
    let w = dp(r.r);
    r.l = px(a.rail(w));
    if let Some(pair) = a.pair() {
        r.t += px(workspace::BAR);
        if id == pair[0] {
            r.r = px(a.divider(w) - workspace::GAP / 2)
        } else {
            r.l = px(a.divider(w) + workspace::GAP / 2)
        }
    }
    r
}
struct PendingTabHistory {
    target: tab_history::Target,
    stamp: (u64, u64),
    tag: u64,
    validate: Option<(tab_history::Snapshot, i32)>,
}
struct SitePermissionRead {
    scope: site_controls::Scope,
    stamp: (u64, u64),
    tag: u64,
    since: Instant,
}
struct Frame {
    site_pending: Option<site_controls::Pending>,
    site_permission_read: Option<SitePermissionRead>,
    site_sequence: u64,
    tab_history: Option<PendingTabHistory>,
    history_seq: u64,
    translation: translate_native::State,
    service: service_host::Panel,
    utility_layer: service_host::UtilityLayer,
    utility_timer: bool,
    tips: tips::Tips,
    dividing: bool,
    scroll_grab: Option<i32>,
    scroll_target: Option<usize>,
    h: H,
    ed: [H; 3],
    transfers: HashMap<u64, web::Operation>,
    web: Engine,
    page_find: page_find_native::State,
    previous: Rect,
    wasmax: bool,
    field_mode: usize,
    cache: Option<cache::Worker>,
    shield_revision: u64,
    shield_generation: u64,
    cache_page: Option<usize>,
    pending_save: bool,
    migration_job: Option<migration_native::Job>,
    bookmark_job:
        Option<std::sync::mpsc::Receiver<Result<bookmark_import::ImportPlan, &'static str>>>,
    checking: Option<update::Check>,
    package: Option<update::Pending>,
    restarting: bool,
    download: Option<update::Download>,
    declined: String,
    manual: bool,
    next_check: Instant,
    dragging: Option<usize>,
    pin_press: Option<(usize, i32, i32)>,
    download_flyout: Option<download_flyout::Flyout>,
    dropdown: Option<popup::Dropdown>,
    animating: bool,
    system_motion: bool,
}
impl Frame {
    unsafe fn utility_clock(&mut self, a: &mut App, w: i32, h: i32) {
        let eligible = a.utility_hover_eligible(w, h) && self.utility_layer.available();
        if eligible && !self.utility_timer {
            self.utility_timer = SetTimer(self.h, 4, 42, 0) != 0;
        } else if !eligible {
            if self.utility_timer { KillTimer(self.h, 4); }
            self.utility_timer = false;
            a.dismiss_utility_peek();
            self.utility_layer.sync(None);
        }
    }
    unsafe fn poll_utility(&mut self, a: &mut App) {
        if !self.utility_timer { return; }
        let mut rc = Rect::default();
        GetClientRect(self.h, &mut rc);
        let (w, h) = (dp(rc.r), dp(rc.b));
        let mut p = Point::default();
        let pointer = if IsIconic(self.h) == 0 && GetForegroundWindow() == self.h
            && GetCursorPos(&mut p) != 0
        {
            let mut origin = Point::default();
            if ClientToScreen(self.h, &mut origin) != 0 {
                Some((dp(p.x - origin.x), dp(p.y - origin.y)))
            } else { None }
        } else { None };
        let dragging = [1, 2, 4].into_iter().any(|key| GetAsyncKeyState(key) < 0) || GetCapture() != 0;
        if a.update_utility_hover(w, h, pointer, dragging, Instant::now()) {
            // Only repaint the browser-owned child. Do not run WebView layout,
            // reset a page edit, or activate another HWND on mere pointer hover.
            self.animate(a);
        }
    }

    unsafe fn animation_clock(&mut self, a: &App) {
        let run = a.motion.running() && IsIconic(self.h) == 0;
        if run && !self.animating {
            self.animating = SetTimer(self.h, 3, 15, 0) != 0;
        } else if !run && self.animating {
            KillTimer(self.h, 3);
            self.animating = false;
        }
    }
    unsafe fn animate(&mut self, a: &mut App) {
        a.motion.clock();
        self.animation_clock(a);
        let mut rc = Rect::default();
        GetClientRect(self.h, &mut rc);
        if rc.r < 10 || rc.b < 10 || IsIconic(self.h) != 0 {
            return;
        }
        let scene = render(a, dp(rc.r), dp(rc.b));
        if !a.home() && a.page.is_none() && a.rail(dp(rc.r)) == 0 {
            rc.b = px(scene.header.1);
        }
        DRAG.with(|d| d.set(scene.drag));
        if !self.animating {
            self.tips.sync(a, &scene);
        }
        let utility_window = scene.utility_window;
        SCENE.with(|s| s.replace(Some(scene)));
        self.utility_layer.sync(utility_window);
        self.service.repaint();
        if rc.b > 0 {
            InvalidateRect(self.h, &rc, 0);
        }
    }
    fn cache_task(&self, task: cache::Task) {
        if let Some(c) = &self.cache {
            let _ = c.tx.send(task);
        }
    }
    unsafe fn poll_bookmarks(&mut self, a: &mut App) -> bool {
        use std::sync::mpsc::TryRecvError;
        let Some(rx) = self.bookmark_job.as_ref() else {
            return false;
        };
        // Never raise an import confirmation over another app.
        if IsIconic(self.h) != 0 || GetForegroundWindow() != self.h {
            return false;
        }
        let result = match rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err("Чтение файла прервано"),
        };
        self.bookmark_job = None;
        match result {
            Err(msg) => a.note(msg),
            Ok(mut p) => {
                if a.refresh_import_preview(&mut p).is_err() {
                    a.note("Не удалось проверить текущие закладки. Импорт остановлен.");
                    return true;
                }
                if p.counts.empty() {
                    MessageBoxW(self.h, wide(&format!("Нечего добавлять.\n\n{}", p.summary())).as_ptr(),
                        wide("Импорт закладок").as_ptr(), 0x40);
                } else if confirm(self.h, &format!("{}\n\nДобавить закладки с папками? Существующие закладки останутся на месте.", p.summary())) {
                    match a.save_confirmed_import(p) {
                        Ok(added) if added.empty() => a.note("Список уже обновился в другом окне"),
                        Ok(added) => a.note(&format!("Добавлено закладок: {} · папок: {}",added.bookmarks,added.folders)),
                        Err(_) => a.note("Не удалось сохранить импорт. Закладки не изменены."),
                    }
                } else {
                    a.note("Импорт отменён");
                }
            }
        }
        true
    }
    unsafe fn poll_cache(&mut self, a: &mut App) -> bool {
        let Some(c) = &self.cache else {
            return false;
        };
        let mut changed = false;
        while let Ok(item) = c.rx.try_recv() {
            match item {
                cache::ResultItem::Size(size) => a.cache_info = size,
                cache::ResultItem::Icons(icons) => {
                    if a.prefs.v[14] == 0 {
                        continue;
                    }
                    for (origin, png) in icons {
                        if a.favicons.len() >= 128 {
                            break;
                        }
                        if a.favicons.contains_key(&origin) {
                            continue;
                        }
                        if let Some(pic) = graphics::Picture::from_png(&png) {
                            a.favicons.insert(origin, std::rc::Rc::new(pic));
                        }
                    }
                }
            }
            changed = true;
        }
        changed
    }
    unsafe fn show(&mut self, a: &mut App, activate: bool) {
        if a.service_overlay() && !self.service.available() {
            // Resource exhaustion must never leave live site controls under
            // what looks like a settings dialog. Keep the saved preference.
            let page = a.page.unwrap();
            a.overlay_host = None;
            if service::service_link(page).is_some() {
                let mode = std::mem::replace(&mut a.prefs.v[service::OVERLAY_PREF], 0);
                a.present(page);
                a.prefs.v[service::OVERLAY_PREF] = mode;
                a.page = Some(page);
            }
            a.note("Не удалось показать окно поверх вкладки");
        }
        a.updating = self.package.is_some() || self.download.is_some();
        if a.page != self.cache_page {
            self.cache_page = a.page;
            if matches!(a.page, Some(SMART | PRIV)) {
                self.cache_task(cache::Task::Measure);
            }
        }
        popup::sync_theme(a);
        if IsIconic(self.h) != 0 {
            self.utility_clock(a, 0, 0);
            return;
        }
        let mut r = Rect::default();
        GetClientRect(self.h, &mut r);
        if r.r < 1 || r.b < 1 {
            return;
        }
        let (w, h) = (dp(r.r), dp(r.b));
        self.utility_clock(a, w, h);
        if a.vertical_rail(w) > 0 {
            a.rail_start = a.rail_offset(w, h);
            a.rail_anchor = a.tab().id
        }
        let source_id = a.page_source().map(|t| t.id);
        a.shield_paused = a.page_source().is_some_and(|t| {
            privacy::site(&t.link.url).is_some_and(|host| web::paused(t.id, &host))
        });
        if a.page.is_some_and(|p| p <= ABOUT) {
            let status = shield_updates::status();
            a.shield_summary = status.summary;
            a.shield_versions = status.versions;
            a.shield_busy = status.busy;
        }
        a.tab_blocked = source_id.map(web::blocked).unwrap_or(0);
        if a.vertical_rail(w) == 0 {
            a.fit_tabs(w, h);
        }
        if !a.home() {
            a.customize = false;
            a.pin_drag = None;
        }
        if a.page == Some(EXTENSIONS) {
            if !a.extensions.loaded && !a.private {
                self.extension_command(a, extensions::Cmd::Refresh);
            }
        } else {
            if a.extensions.loaded {
                self.web.ext_leave();
            }
            a.extensions.loaded = false;
            a.extensions.focus = None;
        }
        a.address_focus = GetFocus() == self.ed[0];
        let keep_address_draft = self.download_flyout.as_ref()
            .and_then(|f| f.restore_edit(self.ed)) == Some(self.ed[0]);
        a.address_title = if omnibox_readout::editable(
            a.address_focus, composing(self.ed[0]), keep_address_draft, a.page.is_some(),
        ) {
            None
        } else {
            let t = a.tab();
            self.web.address_title(t).map(|title| (t.id, Link::new(&title, &t.link.url)))
        };
        let enabled = a.prefs.v[39] != 0 && self.system_motion;
        popup::ANIMATE.with(|v| v.set(enabled));
        a.finder_focus = GetFocus() == self.ed[1] || (activate && a.home() && !a.customize);
        a.sync_motion(w, h, enabled);
        self.animation_clock(a);
        a.blocked = web::count();
        a.game_memory_status = self.web.refresh_background_memory(a);
        let scene = render(a, w, h);
        self.tips.sync(a, &scene);
        a.scroll = a.scroll.min(scene.maxscroll);
        DRAG.with(|d| d.set(scene.drag));
        let field = a.suggestions.field;
        let edit = self.suggestion_edit(field);
        let anchor =
            (!activate && !composing(edit) && GetFocus() == edit && field.available(a) && a.suggestions.from(field))
                .then(|| scene.suggestion_anchor(field))
                .flatten();
        if anchor.is_none() {
            a.suggestions = Default::default();
        }
        popup::Dropdown::sync(&mut self.dropdown, self.h, a, anchor);
        if self.dropdown.is_none() { a.suggestions.selected = None; }
        SUGGEST_EDIT.with(|h| h.set(if self.dropdown.is_some() { edit } else { 0 }));
        let service_window = scene.service_window;
        let utility_window = scene.utility_window;
        let mut regions = [scene.input, scene.field, scene.pin_name];
        if let Some([x, y, w, h]) = service_window {
            // Never float a native page field out of the trusted panel on a small viewport.
            for reg in &mut regions[1..] {
                *reg = reg.filter(|([u, v, ww, hh], _, _)| {
                    *ww > 0 && *hh > 0 && *u >= x && *v >= y && u + ww <= x + w && v + hh <= y + h
                });
            }
        }
        if a.page == Some(ADD) && self.field_mode != ADD {
            let pin = if a.from == Some(BOOK) {
                a.bookmark_edit.as_ref()
            } else {
                a.edit_pin.and_then(|i| a.prefs.pins.get(i))
            };
            set(
                self.ed[1],
                if a.from == Some(GENERAL) {
                    &a.prefs.home
                } else {
                    pin.map_or("", |l| l.url.as_str())
                },
            );
            set(self.ed[2], pin.map_or("", |l| l.label.as_str()));
            self.field_mode = ADD;
        }
        SCENE.with(|s| s.replace(Some(scene)));
        for (i, reg) in regions.into_iter().enumerate() {
            let e = self.ed[i];
            if let Some(([x, y, ww, hh], _, _)) = reg {
                let mode = if i == 0 { 100 } else if i==1 && a.page==Some(BOOK) && a.organizer.as_ref().is_some_and(|m|matches!(m.mode,bookmark_manager::Mode::New|bookmark_manager::Mode::Rename)) { 802 } else { a.page.unwrap_or(101) };
                let cue = if i == 0 {
                    "Поиск или адрес сайта".into()
                } else if mode <= ABOUT {
                    "Найти настройку".into()
                } else if i == 2 {
                    "Название (необязательно)".into()
                } else if mode == ADD {
                    "example.org".into()
                } else if mode == 802 {
                    "Название папки".into()
                } else if mode == SETS {
                    "Название набора".into()
                } else if mode == READING {
                    "Поиск по списку".into()
                } else if mode == RULES {
                    "Домен или URL".into()
                } else if mode == DOWNLOADS {
                    "Поиск по имени файла".into()
                } else if mode == 101 {
                    format!("Найти в {} или ввести адрес", ENGINES[a.prefs.v[0]])
                } else {
                    "Фильтр по названию или адресу".into()
                };
                if i == 1 && self.field_mode != mode {
                    let initial=if mode==802 {
                        a.organizer.as_ref().filter(|m|m.mode==bookmark_manager::Mode::Rename).and_then(|m|m.dir.last()).map_or("",|(n,_)|n.as_str())
                    }else{""};
                    set(e, initial);
                    self.field_mode = mode
                }
                if i == 0 && (activate || GetFocus() != e && !keep_address_draft) {
                    set(e, &a.tab().link.url);
                }
                CUES.with(|c| c.borrow_mut()[i] = cue);
                let edit_font = if i == 1 && mode <= ABOUT {
                    font_in(crate::typography::Cut::Settings, 15, 400)
                } else {
                    font(if mode == 101 { 16 } else { 14 }, 400)
                };
                SendMessageW(e, 0x30, edit_font, 0);
                SetWindowPos(e, 0, px(x), px(y), px(ww), px(hh), 0x54);
                InvalidateRect(e, std::ptr::null(), 1);
            } else {
                ShowWindow(e, 0);
                if i == 1 {
                    self.field_mode = 1000
                }
            }
        }
        r.t = px(a.top() + a.suggestions.height());
        self.web.layout(a, r, activate && !a.service_overlay());
        self.service.sync(service_window, &self.ed);
        self.utility_layer.sync(utility_window);

        if activate && (a.home() || a.page.is_some()) {
            if regions[1].is_some() {
                focus(self.ed[1])
            } else {
                SetFocus(self.h);
            }
        }
        let title = if a.page == Some(DOWNLOADS) {
            let running = a
                .downloads
                .iter()
                .filter(|e| e.state == downloads::State::Running)
                .count();
            let status = if running > 0 {
                format!(" · загружается: {running}")
            } else if a
                .downloads
                .iter()
                .any(|e| e.state == downloads::State::Paused)
            {
                " · на паузе".into()
            } else {
                String::new()
            };
            format!(
                "Загрузки{status} — NOIVARD{}",
                if a.private {
                    " • Приватно"
                } else {
                    ""
                }
            )
        } else if let Some(p) = a.page {
            format!(
                "{} — NOIVARD{}",
                a.page_title(p),
                if a.private {
                    " • Приватно"
                } else {
                    ""
                }
            )
        } else if a.pair().is_some() && !a.private {
            format!("{} · Две страницы — NOIVARD", a.tab().link.label)
        } else if a.private {
            "NOIVARD • Приватно".into()
        } else {
            format!("{} — NOIVARD", a.tab().link.label)
        };
        SetWindowTextW(self.h, wide(&title).as_ptr());
        if let Some(f) = self.download_flyout.as_mut() {
            f.sync(a);
        }
        InvalidateRect(self.h, std::ptr::null(), 0);
        UpdateWindow(self.h);
    }
    unsafe fn ensure(&mut self, a: &mut App) -> bool {
        let id = a.tab().id;
        if !self.web.create(id, a) {
            if confirm(self.h,"Не удалось запустить WebView2. Открыть страницу Microsoft для установки или восстановления WebView2 Runtime?"){
                open_system(self.h,"https://developer.microsoft.com/microsoft-edge/webview2/");
            }
            return false;
        }
        true
    }
    fn suggestion_edit(&self, field: SuggestField) -> H {
        self.ed[match field {
            SuggestField::Address => 0,
            SuggestField::Start => 1,
        }]
    }
    unsafe fn active_suggestions(&self, a: &App, field: SuggestField) -> bool {
        let edit = self.suggestion_edit(field);
        self.dropdown.is_some()
            && GetFocus() == edit
            && SUGGEST_EDIT.with(Cell::get) == edit
            && !composing(edit)
            && field.available(a)
            && a.suggestions.from(field)
            && text(edit) == a.suggestions.input
    }
    unsafe fn pictured_suggestion(
        &self, a: &App, field: SuggestField, index: usize,
    ) -> Option<suggestions::Suggestion> {
        if !self.active_suggestions(a, field) {
            return None;
        }
        let shown = self.dropdown.as_ref()?.visible_choice(index)?;
        (a.suggestions.list.get(index) == Some(shown)).then(|| shown.clone())
    }
    unsafe fn open_suggestion(
        &mut self, a: &mut App, choice: suggestions::Suggestion, place: SuggestWhere,
    ) -> (bool, bool) {
        use suggestions::Target;
        let url = choice.link.url;
        match choice.target {
            Target::Tab(id) if place == SuggestWhere::Current => {
                let Some(i) = a.tabs.iter().position(|t| t.id == id && t.link.url == url) else {
                    a.note("Вкладка уже закрыта или перешла на другой адрес");
                    return (false, false);
                };
                a.select(i);
                self.wake_layout(a);
                return (true, true);
            }
            Target::Tab(id) => {
                if !a.tabs.iter().any(|t| t.id == id && t.link.url == url) {
                    return (false, false);
                }
            }
            Target::Reading(id) => {
                if let Err(msg) = a.library.refresh() {
                    a.note(msg);
                    return (false, false);
                }
                if !a.library.reading.iter().any(|e| e.id == id && e.link.url == url) {
                    a.note("Страница уже удалена из списка чтения");
                    return (false, false);
                }
                if place == SuggestWhere::Current {
                    if let Some(i) = a.tabs.iter().position(|t| t.link.url == url) {
                        a.select(i);
                        self.wake_layout(a);
                        return (true, true);
                    }
                }
            }
            Target::Set(id) => {
                // A middle click must not open a whole set in the background.
                if place == SuggestWhere::Background {
                    return (false, false);
                }
                match library::restore(a, id) {
                    Ok(()) => {
                        self.wake_layout(a);
                        return (true, true);
                    }
                    Err(msg) => {
                        a.note(msg);
                        return (false, false);
                    }
                }
            }
            Target::Navigate | Target::Shortcut | Target::Search => {}
        }
        if !web(&url) { return (false, false); }
        if place == SuggestWhere::Current {
            self.go(a, url);
            (true, true)
        } else {
            // Exact selected row, actual source ID. Don't dispatch the URL
            // before the user picked a row or pressed the new-tab shortcut.
            signal(Event::Open(url, place == SuggestWhere::Foreground, a.tab().id));
            (false, false)
        }
    }
    unsafe fn go(&mut self, a: &mut App, url: String) {
        a.suggestions = Default::default();
        if !web(&url) || !self.ensure(a) {
            return;
        }
        if self.web.navigate(a.tab().id, &url) {
            a.overlay_host = None;
            a.page = None;
            a.tabs[a.at].start_web_load(&url);
            set(self.ed[1], "");
        } else {
            a.note("Сайт не открылся")
        }
    }
    unsafe fn wake(&mut self, a: &mut App) {
        if a.tab().may_auto_wake() {
            self.go(a, a.tab().link.url.clone());
            if !a.tab().live {
                a.add_active(Link::new("Новая вкладка", ""), true)
            }
        }
    }
    unsafe fn wake_layout(&mut self, a: &mut App) {
        self.wake(a);
        let Some(ids) = a.compatible_split().filter(|pair| pair.contains(&a.tab().id)) else {
            return;
        };
        let other = if ids[0] == a.tab().id { ids[1] } else { ids[0] };
        if let Some(i) = a
            .tabs
            .iter()
            .position(|t| t.id == other && t.may_auto_wake())
        {
            let url = a.tabs[i].link.url.clone();
            if self.web.create(other, a) && self.web.navigate(other, &url) {
                a.tabs[i].start_web_load(&url);
            } else {
                a.split = None;
                a.note("Вторую страницу можно открыть из вкладок");
            }
        }
    }
    unsafe fn fullscreen(&mut self, a: &mut App) {
        if !a.full {
            self.wasmax = IsZoomed(self.h) != 0;
            if self.wasmax {
                ShowWindow(self.h, 9);
            }
            GetWindowRect(self.h, &mut self.previous);
        }
        a.full = !a.full;
        FULL.with(|f| f.set(a.full));
        let q = if a.full {
            monitor(self.h).screen
        } else {
            self.previous
        };
        SetWindowPos(self.h, 0, q.l, q.t, q.r - q.l, q.b - q.t, 0x24);
        if !a.full && self.wasmax {
            ShowWindow(self.h, 3);
        }
    }
    fn unload(&mut self, a: &mut App, force: bool) {
        if a.game_mode_active() {
            if force {
                a.note("В игровом режиме вкладки не выгружаются. Сначала выключите режим");
            }
            return;
        }
        let mut n = 0;
        for (i, t) in a.tabs.iter_mut().enumerate() {
            if i != a.at
                && !a.split.is_some_and(|pair| pair.contains(&t.id))
                && t.live
                && !self.web.normal_target_pending(t.id)
                && !t.pinned
                && !t.busy
                && !(t.playing && a.prefs.v[13] > 0)
                && !a.downloads.iter().any(|e| e.tab == t.id && e.active())
                && (force || t.sleepy(&a.prefs))
            {
                self.web.remove(t.id);
                t.live = false;
                t.playing = false;
                n += 1
            }
        }
        if force || n > 0 {
            a.note(&format!("Выгружено вкладок: {n}"))
        }
    }

    fn check(&mut self, a: &mut App, manual: bool) {
        if cfg!(feature = "preview") {
            a.status = "Тестовая сборка без автообновлений".into();
            return;
        }
        if a.private {
            a.status = "Доступно в обычном окне".into();
            return;
        }
        if self.package.is_some() {
            a.note("Обновление готово. Ожидание перезапуска");
            return;
        }
        if self.checking.is_some() || self.download.is_some() {
            return;
        }
        if !manual {
            if let Some(delay) = update::remaining() {
                self.next_check = Instant::now() + delay;
                a.status = update::CURRENT.into();
                return;
            }
        }
        self.manual = manual;
        self.next_check = Instant::now() + update::INTERVAL;
        self.checking = Some(update::check());
        a.status = "Идёт проверка…".into()
    }
    unsafe fn poll(&mut self, a: &mut App) -> bool {
        if self.package.is_some() {
            if !self.transfers.is_empty() || restart::blocked(self.h) {
                let text = "Ждём завершения загрузок и закрытия приватных окон";
                if a.status != text {
                    a.status = text.into();
                    a.note(text);
                    return true;
                }
                return false;
            }
            if a.full || IsIconic(self.h) != 0 || GetForegroundWindow() != self.h {
                return false;
            }
            let pkg = self.package.take().unwrap();
            match restart::coordinate(self.h, a, || pkg.launch()) {
                Ok(()) => self.restarting = true,
                Err(s) => {
                    a.status = s.into();
                    a.note(s);
                }
            }
            return true;
        }
        if self.download.as_ref().is_some_and(|j| j.is_finished()) {
            a.status = match self.download.take().unwrap().join() {
                Ok(Ok(pkg)) => {
                    self.package = Some(pkg);
                    "Проверено. Готовим перезапуск…".into()
                }
                Ok(Err(e)) => e.into(),
                Err(_) => "Ошибка скачивания".into(),
            };
            a.note(&a.status.clone());
            let _ = fs::write(a.dir.join("last-update.txt"), &a.status);
            return true;
        }
        if self.checking.as_ref().is_some_and(|j| j.is_finished()) {
            if !self.manual && (a.full || IsIconic(self.h) != 0 || GetForegroundWindow() != self.h)
            {
                return false;
            }
            a.status = match self.checking.take().unwrap().join() {
                Ok(Ok(Some(release))) => {
                    let status = format!("Доступна версия {}", release.tag);
                    if self.manual || self.declined != release.tag {
                        self.declined = release.tag.clone();
                        let s=format!("Обновить NOIVARD до {} ({:.1} МБ)?\n\nБраузер сам сохранит вкладки во всех обычных окнах, установит обновление и перезапустится. Несохранённый текст на сайтах может пропасть.\n\nПри активных загрузках или приватных окнах перезапуск подождёт. Отменить можно в разделе «О браузере».",release.tag,release.size_mb());
                        if confirm(self.h, &s) {
                            self.download = Some(update::download(release));
                            "Загрузка установщика…".into()
                        } else {
                            status
                        }
                    } else {
                        status
                    }
                }
                Ok(Ok(None)) => update::CURRENT.into(),
                Ok(Err(e)) => e.into(),
                Err(_) => "Не удалось проверить".into(),
            };
            let _ = fs::write(a.dir.join("last-update.txt"), &a.status);
            return true;
        }
        if !a.private
            && !cfg!(feature = "preview")
            && a.prefs.v[29] > 0
            && self.download.is_none()
            && self.checking.is_none()
            && Instant::now() >= self.next_check
        {
            self.check(a, false);
            return true;
        }
        false
    }
    unsafe fn tab_menu(&mut self, a: &mut App, i: usize) -> bool {
        use popup::Entry;
        let tab = &a.tabs[i];
        let id = tab.id;
        let site = web(&tab.link.url);
        let mut rows = vec![];
        for (command, label, enabled) in [
            (0, "Новая вкладка справа", true),
            (1, "Дублировать", true),
            (2, "Обновить", site),
            (3, "Копировать адрес", site),
            (15, "Гайд поверх игры…", guide::selected(a, id).is_some()),
            (
                13,
                "На стартовую страницу",
                site && a.prefs.pins.len() < MAX_PINS
                    && !a.prefs.pins.iter().any(|l| l.url == tab.link.url),
            ),
            (-1, "", false),
            (
                4,
                if tab.pinned {
                    "Открепить вкладку"
                } else {
                    "Закрепить вкладку"
                },
                true,
            ),
            (
                5,
                if tab.muted {
                    "Включить звук"
                } else {
                    "Выключить звук"
                },
                site,
            ),
            (6, "Открыть рядом", site && a.tab().live),
            (
                7,
                "Переместить влево",
                a.visible_neighbor(i, -1).is_some_and(|j| a.tabs[j].pinned == tab.pinned),
            ),
            (
                8,
                "Переместить вправо",
                a.visible_neighbor(i, 1).is_some_and(|j| a.tabs[j].pinned == tab.pinned),
            ),
            (-1, "", false),
            (9, "Закрыть вкладку", true),
            (
                10,
                "Закрыть остальные",
                a.group_indices(tab.group).any(|j| j != i && !a.tabs[j].pinned),
            ),
            (
                11,
                "Закрыть вкладки справа",
                a.group_indices(tab.group).any(|j| j > i && !a.tabs[j].pinned),
            ),
            (12, "Вернуть вкладку\tCtrl+Shift+T", !a.closed.is_empty()),
            (14, "Закрыть дубликаты…", a.has_duplicates(id)),
        ] {
            let mut entry = Entry::new(label, command);
            entry.enabled = enabled;
            rows.push(entry);
        }
        let group_ids: Vec<_> = a.group_rows().into_iter()
            .filter(|(group, _, _)| Some(*group) != tab.group)
            .map(|(group, _, _)| group).collect();
        let mut groups = Entry::new("Группа вкладок", -1);
        groups.children.push(Entry::new("Создать группу…", 16));
        if tab.group.is_some() {
            groups.children.push(Entry::new("Убрать вкладку из группы", 17));
        }
        for (pos, group) in group_ids.iter().enumerate() {
            if let Some(n) = a.group_name(*group) {
                groups.children.push(Entry::new(&format!("Переместить: {n}"), 100 + pos as i32));
            }
        }
        rows.insert(1, groups);
        let mut pt = Point::default();
        GetCursorPos(&mut pt);
        match popup::tree(self.h, &rows, pt) {
            k @ 0..=1 => {
                let link = if k == 1 {
                    tab.link.clone()
                } else {
                    Link::new("Новая вкладка", "")
                };
                let zoom = tab.zoom;
                let muted = tab.muted;
                let group = tab.group;
                a.open_child(id, link, true);
                if k == 1 {
                    a.tabs[a.at].zoom = zoom;
                    a.tabs[a.at].muted = muted;
                    a.tabs[a.at].group = group;
                }
                let dest = (i + 1).max(a.tabs.iter().take_while(|t| t.pinned).count());
                a.move_tab(a.at, dest);
                self.wake(a);
                self.show(a, true);
            }
            2 => {
                if tab.live {
                    self.web.action(id, 31);
                } else {
                    a.tabs[i].crashed = false;
                    signal(Event::Key(Act::Tab(i)));
                }
            }
            13 => {
                let result = a.prefs.pin(tab.link.clone(), None);
                a.note(result.err().unwrap_or("Ярлык на стартовой странице"));
            }
            3 => {
                let ok = clean_link::copy(self.h, &tab.link.url);
                a.note(if ok {
                    "Адрес скопирован"
                } else {
                    "Буфер обмена недоступен"
                });
            }
            4 => {
                let current = a.tab().id;
                a.tabs[i].pinned = !a.tabs[i].pinned;
                a.tabs.sort_by_key(|t| !t.pinned);
                a.at = a.tabs.iter().position(|t| t.id == current).unwrap();
            }
            5 => signal(Event::Key(Act::Mute(i))),
            6 => signal(Event::Key(Act::Split(if i == a.at {
                None
            } else {
                Some(i)
            }))),
            k @ (7 | 8) => if let Some(j) = a.visible_neighbor(i, if k == 7 { -1 } else { 1 }) { a.move_tab(i, j); },
            9 => signal(Event::Key(Act::Close(i))),
            15 => {
                let ok = guide::selected(a,id).filter(|url| {
                    let pending=QUEUE.with(|q|q.borrow().iter().any(|e|match e {
                        Event::Busy(t,true) if *t==id=>true,
                        Event::Crashed(t,all) if *all || *t==id=>true,
                        Event::Update(t,link,_,_) if *t==id && link.url!=**url=>true,
                        _=>false,
                    }));
                    !pending && self.web.duplicate_source_matches(id,url)
                });
                let msg = match ok {
                    Some(url) if guide_native::launch(url) => "Открывается гайд: копия страницы без входа",
                    Some(_) => "Не удалось открыть окно гайда",
                    None => "Выберите загруженную обычную страницу",
                };
                a.note(msg);
                return false;
            }
            16 => return self.name_new_group(a, id),
            17 => return a.move_to_group(id, None).is_ok(),
            n if n >= 100 => {
                return group_ids.get((n - 100) as usize)
                    .is_some_and(|group| a.move_to_group(id, Some(*group)).is_ok());
            }
            14 => {
                self.review_duplicates(a,id);
                return false; // commit in the deferred event, not on Cancel or before validation
            }
            k @ (10..=11) => {
                let closing = a.bulk_close_targets(i, k == 11);
                let active = a.tab().id;
                if !closing.is_empty()
                    && confirm(
                        self.h,
                        if self.transfers.is_empty() {
                            "Закрыть выбранные вкладки? Закреплённые останутся открыты."
                        } else {
                            "Загрузки в закрытых вкладках могут прерваться. Продолжить?"
                        },
                    )
                {
                    for j in closing.into_iter().rev() {
                        let t = a.tabs.remove(j);
                        self.web.remove(t.id);
                        a.remember_closed(j, t);
                    }
                    a.split = a
                        .split
                        .filter(|pair| pair.iter().all(|id| a.tabs.iter().any(|t| t.id == *id)));
                    let index = a
                        .tabs
                        .iter()
                        .position(|t| t.id == active)
                        .or_else(|| a.tabs.iter().position(|t| t.id == id))
                        .unwrap_or(0);
                    a.select(index);
                    a.mark_explicit_tab_close();
                    self.wake_layout(a);
                }
            }
            12 => signal(Event::Key(Act::Do(3))),
            _ => return false
        }
        true
    }
    unsafe fn edit_menu(&self, a: &App, e: H) {
        let address = e == self.ed[0];
        if GetFocus() != e {
            focus(e);
        }
        let mut items = vec![
            "Отменить\tCtrl+Z",
            "",
            "Вырезать\tCtrl+X",
            "Копировать\tCtrl+C",
            "Вставить\tCtrl+V",
            "Выделить всё\tCtrl+A",
        ];
        if address {
            items.extend([
                "",
                "Вставить и перейти",
                "Открыть в новой вкладке\tAlt+Enter",
            ]);
            if web(&a.tab().link.url) {
                items.push("Копировать ссылку без меток\tCtrl+Shift+C");
            }
        }
        #[link(name = "user32")]
        extern "system" {
            fn IsClipboardFormatAvailable(format: u32) -> i32;
        }
        let mut start = 0u32;
        let mut end = 0u32;
        SendMessageW(e, 0xb0, &mut start as *mut _ as H, &mut end as *mut _ as H);
        let nonempty = !text(e).is_empty();
        let paste = IsClipboardFormatAvailable(13) != 0;
        let entries: Vec<_> = items
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let mut entry = popup::Entry::new(v, i as i32);
                entry.enabled &= match i {
                    0 => SendMessageW(e, 0xc6, 0, 0) != 0,
                    2 | 3 => start != end,
                    4 | 7 => paste,
                    5 | 8 => nonempty,
                    _ => true,
                };
                entry
            })
            .collect();
        let mut at = Point::default();
        GetCursorPos(&mut at);
        let result = popup::tree(self.h, &entries, at);
        match result {
            0 | 2..=4 => {
                SendMessageW(
                    e,
                    match result {
                        0 => 0x304,
                        2 => 0x300,
                        3 => 0x301,
                        _ => 0x302,
                    },
                    0,
                    0,
                );
            }
            5 => focus(e),
            7 => {
                if IsClipboardFormatAvailable(13) != 0 {
                    focus(e);
                    SendMessageW(e, 0x302, 0, 0);
                    signal(Event::Enter(e));
                }
            }
            8 => signal(Event::OpenTypedTab(e)),
            9 => signal(Event::Key(Act::CopyClean)),
            _ => {}
        }
    }
    fn name_new_group(&self, a: &mut App, tab: usize) -> bool {
        let initial = a.group_default_name();
        let Some(name) = (unsafe { group_native::prompt(self.h, "Создать группу", &initial) }) else { return false; };
        match a.create_group(tab, &name) {
            Ok(_) => true,
            Err(msg) => { a.note(msg); false }
        }
    }
    unsafe fn groups_menu(&mut self, a: &App) {
        popup::sync_theme(a);
        let anchor = self.chrome_anchor(Act::GroupsMenu).unwrap_or_else(|| {
            let mut at = Point { x: px(30), y: px(a.top().max(32)) };
            ClientToScreen(self.h, &mut at);
            Rect { l: at.x, t: at.y - px(28), r: at.x + px(34), b: at.y }
        });
        if let Some(act) = popup::shield_deck(self.h, &tab_groups::chooser(a), anchor) {
            signal(Event::Key(act));
        }
    }
    fn launch_workspace_window(&self, id: u64) -> Result<(), &'static str> {
        let exe = std::env::current_exe().map_err(|_| "Не удалось найти NOIVARD")?;
        guide_native::child_command(&exe).arg(workspace_window::argument(id)).spawn()
            .map(|_| ()).map_err(|_| "Не удалось запустить отдельное окно")
    }
    unsafe fn chrome_anchor(&self, needle: Act) -> Option<Rect> {
        let [x, y, w, h] = SCENE.with(|s| s.borrow().as_ref()?.hits.iter()
            .find_map(|(r, action)| (*action == needle).then_some(*r)))?;
        let mut top = Point { x: px(x), y: px(y) };
        let mut bottom = Point { x: px(x + w), y: px(y + h) };
        ClientToScreen(self.h, &mut top);
        ClientToScreen(self.h, &mut bottom);
        Some(Rect { l: top.x, t: top.y, r: bottom.x, b: bottom.y })
    }
    unsafe fn shield_peek(&self, a: &App) {
        popup::sync_theme(a);
        let Some(anchor) = self.chrome_anchor(Act::Do(26)) else { return; };
        let t = a.tab();
        let view = if a.page.is_none() && t.live && !t.busy && self.web.shield_source_matches(t.id, &t.link.url) {
            privacy::site(&t.link.url).and_then(|site| {
                shield_peek::view(a, web::paused(t.id, &site), web::blocked(t.id))
            })
        } else { None };
        let report = if view.is_some() { web::report(t.id) } else { vec![] };
        let controls = if view.is_some() {
            site_controls::Scope::current(a).and_then(|scope| {
                let stamp = web::page_document_stamp(&scope.page)?;
                let permits = self.web.site_capabilities(&scope, stamp)?;
                Some((scope, stamp, permits))
            })
        } else { None };
        let rows = shield_peek::rows(a, view.as_ref(), &report,
            controls.as_ref().map(|(scope, _, permits)| (scope, *permits)));

        match popup::site_deck(self.h, &rows, anchor) {
            Some(Act::SitePermissionStatus) => {
                if let Some((scope, stamp, true)) = controls { signal(Event::SitePermissionQuery(scope, stamp)); }
            }
            Some(Act::SiteControl(cmd)) => {
                if let Some((scope, stamp, _)) = controls { signal(Event::SiteControlChoice(scope, stamp, cmd)); }
            }
            Some(act @ (Act::PauseShield | Act::ToggleShield | Act::CopyClean | Act::CopyAddress)) => {
                if let Some(view) = view { signal(Event::ShieldPeekAction(view, act)); }
            }
            Some(act @ Act::Panel(PRIV | RULES)) => signal(Event::Key(act)),
            _ => {}
        }
    }
    unsafe fn site_saved_permissions(
        &mut self, a: &mut App, scope: site_controls::Scope, stamp: (u64, u64),
        states: Option<site_controls::PermissionStates>,
    ) {
        if GetForegroundWindow() != self.h || !scope.matches(a)
            || self.web.site_capabilities(&scope, stamp) != Some(true) { return; }
        let Some(at) = self.chrome_anchor(Act::Do(26)) else { return; };
        popup::sync_theme(a);
        let states = states.unwrap_or_else(site_controls::PermissionStates::unavailable);
        match popup::site_deck(self.h, &states.rows(a, &scope), at) {
            Some(Act::SiteControl(cmd)) => signal(Event::SiteControlChoice(scope, stamp, cmd)),
            Some(Act::ShieldBack) if scope.matches(a) && self.web.page_document_matches(&scope.page, stamp)
                && GetForegroundWindow() == self.h => self.shield_peek(a),
            _ => {}
        }
    }
    unsafe fn run_site_control(
        &mut self, a: &mut App, scope: site_controls::Scope, stamp: (u64, u64),
        cmd: site_controls::Command,
    ) {
        use site_controls::Command;
        if self.site_pending.is_some() {
            a.note("Дождитесь ответа WebView2 на текущее действие");
            return;
        }
        let supported = |support: Option<bool>| match cmd {
            Command::ClearStorage => support.is_some(),
            Command::Permission(..) => support == Some(true),
        };
        if GetForegroundWindow() != self.h || !scope.matches(a)
            || !supported(self.web.site_capabilities(&scope, stamp)) {
            a.note("Страница изменилась или действие недоступно в WebView2");
            return;
        }
        if !confirm(self.h, &scope.confirmation(cmd)) { return; }
        // The modal confirmation pumps messages. Native navigation may have
        // advanced, or a queued focus/selection event may be about to swap tabs.
        let queued = QUEUE.with(|q| q.borrow().iter().any(|e| match e {
            Event::Key(Act::Tab(_) | Act::ViewTab(_) | Act::GroupView(_) | Act::Close(_) | Act::New
                | Act::Panel(_) | Act::FinderOpen(_) | Act::Exit | Act::ExitAll) => true,
            Event::Open(_, select, _) => *select,
            Event::PaneFocus(id) => *id != scope.page.tab,
            Event::Busy(id, true) => *id == scope.page.tab,
            Event::Crashed(id, all) => *all || *id == scope.page.tab,
            Event::Update(id, link, _, _) => *id == scope.page.tab && link.url != scope.page.url,
            _ => false,
        }));
        if queued || GetForegroundWindow() != self.h || !scope.matches(a)
            || !self.web.page_document_matches(&scope.page, stamp) {
            a.note("Страница изменилась. Действие отменено");
            return;
        }
        self.site_sequence = self.site_sequence.saturating_add(1);
        let tag = self.site_sequence;
        if self.web.site_control(&scope, stamp, cmd, tag) {
            self.site_pending = Some(site_controls::Pending { scope, command: cmd, tag, since: Instant::now() });
            a.note("Ожидаем подтверждение WebView2");
        } else {
            a.note("WebView2 не принял действие для этого адреса");
        }
    }
    unsafe fn tab_history_menu(&mut self, a: &mut App, direction: tab_history::Direction) {
        let Some(target) = tab_history::Target::current(a, direction) else { return; };
        if GetForegroundWindow() != self.h || self.chrome_anchor(direction.act()).is_none() { return; }
        let Some(stamp) = self.web.tab_history_stamp(&target) else { return; };
        self.history_seq = self.history_seq.saturating_add(1);
        let tag = self.history_seq;
        if self.web.tab_history_call(&target, stamp, tag, None) {
            self.tab_history = Some(PendingTabHistory { target, stamp, tag, validate: None });
        } else {
            a.note("История вкладки недоступна в этой версии WebView2");
        }
    }
    unsafe fn tab_history_reply(&mut self, a: &mut App, tag: u64, raw: Option<String>) {
        if !self.tab_history.as_ref().is_some_and(|p| p.tag == tag) { return; }
        let Some(PendingTabHistory { target, stamp, validate, .. }) = self.tab_history.take() else { return; };
        if GetForegroundWindow() != self.h || !target.valid(a) || self.web.tab_history_stamp(&target) != Some(stamp) { return; }
        let Some(snapshot) = raw.as_deref().and_then(|json| tab_history::Snapshot::parse(json, &target)) else {
            a.note("История вкладки недоступна в этой версии WebView2");
            return;
        };
        if let Some((initial, id)) = validate {
            if initial.still_offers(&snapshot, id) {
                if !self.web.tab_history_call(&target, stamp, 0, Some(id)) {
                    a.note("Не удалось вернуться к странице из истории");
                }
            } else {
                a.note("История вкладки изменилась");
            }
            return;
        }
        if !snapshot.has_entries() { return; }
        let Some(at) = self.chrome_anchor(target.direction.act()) else { return; };
        popup::sync_theme(a);
        let Some(Act::HistoryEntry(id)) = popup::shield_deck(self.h, &snapshot.menu(target.direction), at)
            else { return; };
        if GetForegroundWindow() != self.h || !target.valid(a) || self.web.tab_history_stamp(&target) != Some(stamp) { return; }
        self.history_seq = self.history_seq.saturating_add(1);
        let tag = self.history_seq;
        if self.web.tab_history_call(&target, stamp, tag, None) {
            self.tab_history = Some(PendingTabHistory { target, stamp, tag, validate: Some((snapshot, id)) });
        }
    }
    unsafe fn page_tools(&self, a: &App) {
        popup::sync_theme(a);
        let Some(target) = page_menu::Target::current(a) else { return; };
        if !self.web.duplicate_source_matches(target.tab, &target.url) { return; }
        let Some(anchor) = self.chrome_anchor(Act::Do(46)) else { return; };
        let stamp = web::page_document_stamp(&target).filter(|&s| self.web.page_document_matches(&target, s));
        if let Some(act) = popup::browser_deck(self.h, &page_menu::rows(a, stamp.is_some()), anchor) {
            signal(Event::PageToolsChoice(target, stamp, act));
        }
    }
    unsafe fn library_menu(&mut self, a: &App) {
        popup::sync_theme(a);
        let choices = workspace_window::utilities(a.private);
        let entries: Vec<_> = choices.iter().enumerate()
            .map(|(i, (label, _))| popup::Entry::new(label, i as i32)).collect();
        let anchor = SCENE.with(|s| {
            s.borrow().as_ref()?.hits.iter().find_map(|(r, act)| (*act == Act::LibraryMenu).then_some(*r))
        });
        let mut rc = Rect::default();
        GetClientRect(self.h, &mut rc);
        let overlay = a.utility_overlay(dp(rc.r), dp(rc.b)).map_or(0, |r| r[2]);
        let rail = a.utility_rail(dp(rc.r)).max(overlay);
        let mut at = anchor.map_or(
            Point { x: rc.r - px(320), y: px(a.top()) },
            |[x, y, w, h]| if x + w <= rail {
                Point { x: px(rail + 6), y: px(y) }
            } else {
                Point { x: px(x + w - 290), y: px(y + h + 5) }
            },
        );
        ClientToScreen(self.h, &mut at);
        if let Some((_, act)) = choices.get(popup::tree(self.h, &entries, at) as usize) {
            signal(Event::Key(*act));
        }
    }
    unsafe fn browser_menu(&mut self, a: &mut App) {
        popup::sync_theme(a);
        let rows = crate::browser_menu::rows(a);
        let mut r = Rect::default();
        GetClientRect(self.h, &mut r);
        let hit = SCENE.with(|s| s.borrow().as_ref()
            .and_then(|s| s.hits.iter().find_map(|(r, op)| (*op == Act::Do(21)).then_some(*r))));
        let button = if let Some([x, y, w, h]) = hit {
            let mut at = Point { x: px(x), y: px(y) };
            ClientToScreen(self.h, &mut at);
            Rect { l: at.x, t: at.y, r: at.x + px(w), b: at.y + px(h) }
        } else {
            // Alt+F remains available without painted chrome, e.g. F11.
            let mut at = Point { x: r.r - px(14), y: px(6) };
            ClientToScreen(self.h, &mut at);
            Rect { l: at.x - px(28), t: at.y, r: at.x, b: at.y + px(28) }
        };
        if let Some(act) = popup::browser_deck(self.h, &rows, button) {
            signal(Event::Key(act));
        }
    }
    unsafe fn op(&mut self, a: &mut App, k: usize) {
        let h = self.h;
        let id = a.tab().id;
        match k {
            0 => signal(Event::Key(Act::New)),
            1 | 2 => {
                if let Ok(exe) = std::env::current_exe() {
                    let mut cmd = guide_native::child_command(&exe);
                    if k == 2 || a.private {
                        cmd.arg("--private");
                    } else {
                        cmd.arg("--new-window");
                    }
                    let _ = cmd.spawn();
                }
                a.reset_surface()
            }
            3 => {
                if a.reopen() {
                    self.wake(a)
                } else {
                    a.note("Нет закрытых вкладок")
                }
            }
            4 | 5 | 7 => {
                a.reset_surface();
                if !a.tab().live {
                    a.note("Сначала открой сайт");
                    return;
                }
                if k == 5 {
                    self.fullscreen(a);
                    return;
                }
                self.show(a, true);
                if k == 4 {
                    if !self.web.action(id, 114) {
                        a.note("Печать недоступна")
                    }
                } else if let Some(path) = dialog(h, true, "Page.png", "png") {
                    if !self.web.capture(id, &path) {
                        a.note("Не удалось сохранить снимок")
                    }
                }
            }
            6 => {
                if self.download_flyout.is_some() {
                    self.close_downloads(a, true);
                } else {
                    a.refresh_downloads();
                    self.download_flyout = download_flyout::Flyout::open(h, a);
                    a.quick_downloads_open = self.download_flyout.is_some();
                    if self.download_flyout.is_none() {
                        a.note("Не удалось открыть список загрузок");
                    }
                }
            }
            8 => {
                a.open_panel(ADD);
                a.from = Some(GENERAL)
            }
            9 | 10 | 11 => {
                if !confirm(h,match k{9=>"Удалить cookies и хранилища сайтов? Потребуется снова войти в аккаунты.",10=>"Очистить дисковый кэш сайтов?",_=>"Удалить историю посещений NOIVARD и историю движка?"}){return}
                if k == 11 {
                    a.removed = None;
                    if !a.private && recovery::forget(&a.dir).is_err() {
                        a.note("Не удалось очистить резервную копию вкладок");
                        return;
                    }
                    a.prefs.history.clear();
                    a.closed.clear();

                    a.filter.clear();
                    a.setting_pick = None;
                    set(self.ed[1], "");
                }
                if k == 10 || k == 11 {
                    a.favicons.clear();
                    self.cache_task(cache::Task::Clear);
                    self.cache_task(cache::Task::Measure);
                }
                if self.ensure(a)
                    && !self.web.clear(match k {
                        9 => 128,
                        10 => 256,
                        _ => 4096,
                    })
                {
                    a.note("Движок не поддерживает очистку")
                }
            }
            38 if !a.private && a.prefs.v[14] != 0 => {
                if recovery::previous(&a.dir).is_none() {
                    a.note("Нет сохранённой сессии для восстановления");
                } else if std::env::current_exe()
                    .and_then(|exe| {
                        guide_native::child_command(&exe)
                            .arg("--previous-session")
                            .spawn()
                    })
                    .is_err()
                {
                    a.note("Не удалось открыть новое окно");
                }
            }
            12 => self.unload(a, true),
            44 => self.find_window(a, page_find_native::Command::Open),
            45 => if let Some(t) = page_menu::Target::current(a) {
                self.find_window(a, page_find_native::Command::OpenCurrent(t.tab, t.url));
            },
            46 => self.page_tools(a),
            43 => {
                if !a.game_mode_available() {
                    a.note("Режим для игр доступен только в обычном окне");
                } else if a.toggle_game_mode() {
                    a.note("Режим для игр включён в этом окне");
                } else {
                    a.note("Режим для игр выключен");
                }
            }
            13 => {
                let p = SHBrowse::folder(h);
                if let Some(p) = p {
                    a.prefs.folder = p;
                    self.web.apply(a)
                }
            }
            31 => {
                a.prefs.folder.clear();
                self.web.apply(a);
                a.note("Выбрана системная папка загрузок")
            }
            14 | 18 => {
                let path = if k == 18 {
                    a.dir.clone()
                } else {
                    web::download_dir(&a.prefs)
                };
                if path.is_absolute() && path.is_dir() {
                    let _ = std::process::Command::new(
                        PathBuf::from(
                            std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into()),
                        )
                        .join("explorer.exe"),
                    )
                    .arg(path)
                    .spawn();
                } else {
                    a.note("Папка не найдена")
                }
            }
            15 => {
                if a.private {
                    a.note("Экспорт доступен в обычном окне");
                } else if a.prefs.bookmark_tree_unavailable {
                    a.note("Папки не удалось прочитать. Экспорт остановлен.");
                } else if let Some(file) = choose_file(h, true, "Bookmarks.html", "html", true) {
                    let path = Path::new(&file);
                    match path.try_exists() {
                        Ok(true)
                            if !confirm(
                                h,
                                "Этот файл уже существует. Заменить его файлом закладок?",
                            ) => {}
                        Ok(overwrite) => match a.export_bookmarks(path, overwrite) {
                            Ok(()) => a.note("Закладки и папки сохранены"),
                            Err(e) if e.kind() == std::io::ErrorKind::InvalidInput => {
                                a.note("Имя файла должно заканчиваться на .html или .htm")
                            }
                            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
                                a.note("Не удалось прочитать закладки. Файл экспорта не изменён.")
                            }
                            Err(_) => a.note("Не удалось записать файл закладок"),
                        },
                        Err(_) => a.note("Не удалось проверить файл назначения"),
                    }
                }
            }
            16 => {
                if a.private {
                    a.note("Импорт доступен в обычном окне");
                } else if a.prefs.bookmark_tree_unavailable {
                    a.note("Файл папок не читается. Импорт остановлен.");
                } else if self.bookmark_job.is_some() || self.migration_job.is_some() {
                    a.note("Сначала завершите открытый импорт");
                } else if let Some(path) = choose_file(h, false, "", "", true) {
                    let stars = a.prefs.stars.clone();
                    let tree = a.prefs.bookmark_tree.clone();
                    let (tx, rx) = std::sync::mpsc::channel();
                    if std::thread::Builder::new()
                        .name("bookmarks-import".into())
                        .spawn(move || {
                            let result = migration_native::local_file(Path::new(&path))
                                .ok_or("Выберите обычный файл на локальном диске")
                                .and_then(|file| bookmark_import::read_selected(&file, &stars, &tree));
                            let _ = tx.send(result);
                        })
                        .is_ok()
                    {
                        self.bookmark_job = Some(rx);
                        a.note("Читаем файл закладок…");
                    } else {
                        a.note("Не удалось начать импорт");
                    }
                }
            }
            40..=42 => {
                if let Some(kind) = migration_ui::Kind::from_command(k) {
                    self.start_migration(a, kind);
                }
            }
            17 => {
                if confirm(
                    h,
                    "Вернуть настройки и ярлыки по умолчанию? Закладки и история сохранятся.",
                ) {
                    let p = Prefs::default();
                    a.prefs.exceptions.clear();
                    a.prefs.blocked_domains.clear();
                    a.prefs.v = p.v;
                    a.prefs.pins = p.pins;
                    a.prefs.wallpaper.clear();
                    a.prefs.home = p.home;
                    a.prefs.folder.clear();
                    for t in &mut a.tabs {
                        t.zoom = 100
                    }
                    self.web.apply(a);
                    a.note("Настройки сброшены")
                }
            }
            26 => self.shield_peek(a),
            32 => a.open_panel(RULES),
            34 => {
                self.action(a, Act::SwitchEngine);
            }
            27 => {
                let sites: Vec<_> = a.prefs.exceptions.iter().cloned().collect();
                if sites.is_empty() {
                    a.note("Для исключения сайта нажмите щит рядом с адресом");
                    return;
                }
                let names: Vec<_> = sites
                    .iter()
                    .map(|s| format!("Вернуть защиту для {s}"))
                    .collect();
                let labels: Vec<_> = names.iter().map(String::as_str).collect();
                if let Some(site) = sites.get(menu(h, &labels) as usize) {
                    a.prefs.exceptions.remove(site);
                    self.web.apply(a);
                    a.note("Фильтр включится при следующей загрузке")
                }
            }
            28 => {
                if !bookmark_import::default_apps_handoff(cfg!(feature = "preview"), |uri| open_system(h, uri)) {
                    a.note("Параметры Windows → Приложения → Приложения по умолчанию");
                }
            }
            30 => {
                if let Ok(exe) = std::env::current_exe() {
                    if !open_system(h, &exe.with_file_name("ThirdParty.txt").to_string_lossy()) {
                        a.note("Не удалось открыть лицензии")
                    }
                }
            }
            29 if a.tab().crashed => {
                let url = a.tab().link.url.clone();
                if web(&url) {
                    self.go(a, url)
                } else {
                    a.tabs[a.at] = Tab::new(id, ZOOMS[a.prefs.v[19]])
                }
            }
            20 if self.package.is_some() || self.download.is_some() => {
                if confirm(h, "Отменить обновление и автоматический перезапуск?")
                {
                    self.package = None;
                    self.download = None;
                    a.status = "Обновление отменено".into();
                    a.note("Обновление отменено");
                }
            }
            20 => self.check(a, true),
            33 => signal(Event::Open(update::LATEST.into(), true, a.tab().id)),
            21 => self.browser_menu(a),
            22 => signal(Event::Open(
                "https://github.com/ABambony/noivard-browser".into(),
                true, a.tab().id,
            )),
            23..=25 => signal(Event::Zoom([0, 1, -1][k - 23])),
            19 => {
                let Some(url) = address(&text(self.ed[1])) else {
                    a.note("Введи корректный адрес сайта");
                    return;
                };
                if a.from == Some(BOOK) {
                    let name = text(self.ed[2]);
                    let l = Link::new(
                        if name.trim().is_empty() {
                            host(&url).unwrap_or("Сайт")
                        } else {
                            name.trim()
                        },
                        &url,
                    );
                    match a.store_bookmark(l) {
                        Ok(()) => {
                            a.open_panel(BOOK);
                            a.note("Закладка сохранена");
                        }
                        Err(e) => a.note(e),
                    }
                    return;
                }
                if a.from.take() == Some(GENERAL) {
                    a.prefs.home = url;
                    a.prefs.v[4] = 1;
                    a.open_panel(GENERAL)
                } else {
                    let name = host(&url)
                        .unwrap()
                        .trim_start_matches("www.")
                        .split('.')
                        .next()
                        .unwrap();
                    let label = text(self.ed[2]);
                    let link = Link::new(
                        if label.trim().is_empty() {
                            name
                        } else {
                            label.trim()
                        },
                        &url,
                    );
                    if let Err(e) = a.prefs.pin(link, a.edit_pin) {
                        a.note(e);
                        return;
                    }
                    a.edit_pin = None;
                    a.reset_surface()
                }
                set(self.ed[1], "");
            }
            _ => {}
        }
    }

    unsafe fn close_downloads(&mut self, a: &mut App, restore: bool) {
        let Some(panel) = self.download_flyout.take() else {
            return;
        };
        a.quick_downloads_open = false;
        let edit = panel.restore_edit(self.ed);
        drop(panel);
        if restore {
            if let Some(h) = edit {
                SetFocus(h);
            } else {
                self.show(a, true);
                return;
            }
        }
        self.show(a, false);
    }
    unsafe fn poll_transfers(&mut self, a: &mut App) -> bool {
        if self.transfers.is_empty() {
            return false;
        }
        let mut note = None;
        for e in &mut a.downloads {
            let Some(op) = self.transfers.get(&e.id) else {
                continue;
            };
            op.refresh(e);
            if !e.active() {
                self.transfers.remove(&e.id);
                note = Some(if e.state == downloads::State::Done {
                    if downloads::remember(&a.dir, a.private, e).is_err() {
                        "Файл сохранён, история недоступна".to_owned()
                    } else {
                        "Файл сохранён   ·   Ctrl+J".to_owned()
                    }
                } else {
                    e.label()
                });
            }
        }
        if let Some(msg) = note {
            a.note(&msg);
            return true;
        }
        a.page == Some(DOWNLOADS) || self.download_flyout.is_some()
    }
    unsafe fn transfer(&mut self, a: &mut App, id: u64, cmd: downloads::Command) {
        use downloads::Command::*;
        if cmd == Clear
            && !confirm(
                self.h,
                "Очистить список завершённых загрузок? Файлы останутся на диске.",
            )
        {
            return;
        }
        if matches!(cmd, Clear | Forget) {
            let mut failed = false;
            a.downloads.retain(|e| {
                if e.active() || (cmd == Forget && e.id != id) {
                    return true;
                }
                if !a.private
                    && e.state == downloads::State::Done
                    && downloads::forget(&a.dir, e.id).is_err()
                {
                    failed = true;
                    return true;
                }
                false
            });
            if failed {
                a.note("Не удалось очистить историю загрузок")
            }
            return;
        }
        let Some(e) = a.downloads.iter().find(|e| e.id == id) else {
            return;
        };
        let (primary, secondary) = e.actions();
        if primary != Some(cmd) && secondary != cmd {
            return;
        }
        if cmd == Reveal {
            let path = Path::new(&e.path);
            if !path.is_absolute() || !path.is_file() {
                a.note("Файл перемещён или удалён");
                return;
            }
            #[link(name = "shell32")]
            extern "system" {
                fn ILCreateFromPathW(path: W) -> H;
                fn SHOpenFolderAndSelectItems(pidl: H, n: u32, children: H, flags: u32) -> i32;
                fn ILFree(pidl: H);
            }
            let pidl = ILCreateFromPathW(wide(&e.path).as_ptr());
            if pidl == 0 || SHOpenFolderAndSelectItems(pidl, 0, 0, 0) < 0 {
                a.note("Не удалось показать файл в Проводнике")
            }
            if pidl != 0 {
                ILFree(pidl)
            }
        } else if self.transfers.get(&id).is_some_and(|op| op.command(cmd)) {
            self.poll_transfers(a);
        } else {
            a.note("Действие недоступно для этой загрузки")
        }
    }
    unsafe fn action(&mut self, a: &mut App, act: Act) -> bool {
        let h = self.h;
        let id = a.tab().id;
        if a.full
            && matches!(
                act,
                Act::New
                    | Act::Close(_)
                    | Act::Do(6 | 26 | 32)
                    | Act::LibraryMenu
                    | Act::GroupsMenu
                    | Act::Panel(_)
                    | Act::Home
                    | Act::Tab(_) | Act::ViewTab(_) | Act::GroupView(_)
                    | Act::Split(_)
                    | Act::Set(VERTICAL)
            )
        {
            self.fullscreen(a)
        }
        match act {
            Act::Extension(cmd) => {
                a.extensions.focus = Some(cmd);
                self.extension_command(a, cmd);
            }
            Act::SaveArticle
            | Act::Mark(..)
            | Act::RemoveArticle(_)
            | Act::Article(_)
            | Act::SaveSet
            | Act::RemoveSet(_)
            | Act::RestoreSet(_)
            | Act::RestoreSetWindow(_) => self.library_action(a, act),
            Act::PauseShield
            | Act::UpdateShield
            | Act::ToggleShield
            | Act::AddRule
            | Act::RemoveRule(_)
            | Act::CopyClean
            | Act::CopyAddress => self.protection(a, act),
            Act::Split(target) => self.split_pages(a, target),
            Act::Swap => {
                if let Some(pair) = &mut a.split {
                    pair.swap(0, 1);
                }
            }
            Act::Collapse => {
                a.rail_collapsed = !a.rail_collapsed;
                a.rail_anchor = 0
            }
            Act::RailScroll(d) => a.rail_start = a.rail_start.saturating_add_signed(d as isize),
            Act::Divider => (),
            Act::AddressFocus => {
                focus(self.ed[0]);
                signal(Event::AddressQuick);
            }
            Act::ClearAddress => {
                set(self.ed[0], "");
                focus(self.ed[0]);
                signal(Event::AddressQuick);
            }
            Act::FinderFilter => {
                self.stop_scroll();
                a.finder_toggle();
            }
            Act::FinderMute(id) => { a.finder_mute(id); }
            Act::FinderOpen(id) => {
                if let Some(i) = a.finder_open(id) {
                    return self.action(a, Act::Tab(i));
                }
            }
            Act::Mute(i) => {
                if let Some(t) = a.tabs.get_mut(i) {
                    t.muted = !t.muted;
                }
            }
            Act::Move(d) => {
                let at = a.at;
                if let Some(to) = a.visible_neighbor(at, d) { a.move_tab(at, to); }
            }
            Act::SwitchEngine => {
                let k = choose(h, &ENGINES, Some((usize::MAX, a.prefs.v[0])));
                if k >= 0 {
                    a.prefs.v[0] = k as usize
                }
            }
            Act::Transfer(id, cmd) => self.transfer(a, id, cmd),
            Act::ExitAll => {
                if a.ordinary.is_none() { return true; }
                if !self.transfers.is_empty() || a.downloads.iter().any(|d| d.active()) {
                    a.note("Дождись завершения загрузок перед выходом из всех окон");
                    return true;
                }
                if !confirm(h, "Сохранить вкладки и закрыть все обычные окна? Приватные окна останутся открытыми. Несохранённый текст на сайтах не восстановится.") {
                    return true;
                }
                match restart::quit_all(h, a) {
                    Ok(()) => return false,
                    Err(s) => a.note(s),
                }
            }
            Act::Exit => {
                if a.updating && !confirm(h, "При выходе обновление отменится. Закрыть окно?")
                {
                    return true;
                }
                if !self.transfers.is_empty()
                    && !confirm(h, "При закрытии окна загрузки прервутся. Выйти?")
                {
                    return true;
                }
                if !self.transfers.is_empty()
                    || a.tabs.len() == 1
                    || a.prefs.v[27] == 0
                    || confirm(h, "Закрыть окно со всеми вкладками?")
                {
                    if a.checkpoint_on_exit(false).is_ok() {
                        return false;
                    }
                    a.note("Не удалось сохранить вкладки. Окно оставлено открытым");
                }
            }
            Act::Min => {
                ShowWindow(h, 6);
            }
            Act::Max => {
                ShowWindow(h, if IsZoomed(h) != 0 { 9 } else { 3 });
            }
            Act::Tab(i) => {
                if i >= usize::MAX - 2 {
                    if let Some(to) = a.visible_tab(i) { a.select(to); }
                } else {
                    a.select(i);
                }
                self.wake_layout(a)
            }
            Act::ViewTab(i) => {
                if let Some(to) = a.visible_tab(i) {
                    a.select(to);
                    self.wake_layout(a);
                }
            }
            Act::New => {
                a.add_active(Link::new("Новая вкладка", ""), true);
                set(self.ed[1], "")
            }
            Act::Close(i) => {
                let i = if i == usize::MAX { a.at } else { i };
                if i < a.tabs.len() {
                    if a.downloads
                        .iter()
                        .any(|e| e.active() && e.tab == a.tabs[i].id)
                        && !confirm(h, "Загрузка может прерваться. Закрыть вкладку?")
                    {
                        return true;
                    }
                    if a.tabs.len() == 1 && a.prefs.v[3] == 0 {
                        if a.checkpoint_on_exit(true).is_ok() {
                            return false;
                        }
                        a.note("Не удалось сохранить вкладки. Окно оставлено открытым");
                        return true;
                    }
                    let active = a.at == i;
                    let t = a.remove_for_close(i);
                    self.web.remove(t.id);
                    a.remember_closed(i, t);
                    if a.tabs.is_empty() {
                        set(self.ed[1], "");
                        a.add(Link::new("Новая вкладка", ""), true)
                    } else if active {
                        self.wake_layout(a)
                    }
                    // An explicit close that leaves only a pristine Start tab
                    // must not resurrect the site on the next launch.
                    a.mark_explicit_tab_close();
                }
            }
            Act::Back | Act::Forward if a.service_travel(act == Act::Forward) => {
                self.field_mode = 1000;
            }
            Act::Forward if a.page.is_some() => {}
            Act::Dismiss | Act::Back if a.page == Some(ADD) && a.from == Some(BOOK) => {
                a.open_panel(BOOK)
            }
            Act::Dismiss | Act::Back if a.page.is_some() => {
                if a.service_overlay() || a.page == Some(ADD) {
                    a.reset_surface();
                } else if service_page(&a.tab().link.url).is_some() {
                    let origin = if act == Act::Back { a.tab().invoker } else { None };
                    let keep_running = self.action(a, Act::Close(a.at));
                    if let Some(i) = origin.and_then(|id| a.tabs.iter().position(|t| t.id == id)) {
                        a.select(i);
                        self.wake(a);
                    }
                    return keep_running;
                } else {
                    a.reset_surface();
                }
            }
            Act::Dismiss => a.reset_surface(),
            Act::Panel(i) => {
                if a.page == Some(i) && i == MENU {
                    signal(Event::Key(Act::Dismiss))
                } else {
                    a.open_panel(i);
                    self.field_mode = 1000
                }
            }
            Act::LibraryMenu => self.library_menu(a),
            Act::UtilityRailMode(mode) => a.set_utility_mode(mode),
            Act::HistoryEntry(_) | Act::PinToTableau | Act::SiteControl(_) | Act::SitePermissionStatus
            | Act::ShieldBack | Act::ShieldClose => (),
            Act::GroupsMenu => self.groups_menu(a),
            Act::GroupView(group) => if a.switch_group(group) { self.wake_layout(a); },
            Act::GroupCreate(id) => { self.name_new_group(a, id); }
            Act::GroupRename(id) => {
                if let Some(initial) = a.group_name(id) {
                    if let Some(name) = group_native::prompt(self.h, "Переименовать группу", initial) {
                        if let Err(msg) = a.rename_group(id, &name) { a.note(msg); }
                    }
                }
            }
            Act::GroupDisband(id) => if a.disband_group(id) { self.wake_layout(a); },
            Act::Home => {
                if a.prefs.v[4] == 1 {
                    self.go(a, a.prefs.home.clone())
                } else if !a.home() {
                    a.add_active(Link::new("Новая вкладка", ""), true)
                }
            }
            Act::Reload if a.tab().crashed => self.op(a, 29),
            Act::Reload if a.tab().stopped_retry_url().is_some() => {
                if let Some(url) = a.tab().stopped_retry_url().map(str::to_owned) {
                    self.go(a, url);
                    if a.tab().live { self.wake_layout(a); }
                }
            }
            Act::Back | Act::Forward | Act::Reload => {
                if a.tab().live {
                    a.page = None;
                    if act == Act::Reload && a.tab().busy && self.web.stop_pending_navigation(id) {
                        // Cancel the exact pending request without erasing
                        // the tab's link or automatically waking it again.
                        self.web.remove(id);
                        a.tabs[a.at].stop_initial_load();
                    } else {
                        self.web.action(
                            id,
                            match act {
                                Act::Back => 40,
                                Act::Forward => 41,
                                _ if a.tab().busy => 43,
                                _ => 31,
                            },
                        );
                    }
                }
            }
            Act::Star => {
                if a.tab().live {
                    a.toggle_root_bookmark(a.tab().link.clone())
                }
            }
            Act::Customize => {
                a.customize = !a.customize;
            }
            Act::Style(i, v) => {
                if i == UTILITY_RAIL { a.set_utility_mode(v); } else { a.prefs.v[i] = v; }
                if i == 6 {
                    a.prefs.wallpaper.clear();
                }
            }
            Act::Photo => {
                if let Some(path) = dialog(h, false, "", "") {
                    if graphics::wallpaper(&path).is_some() {
                        a.prefs.wallpaper = path;
                        surface::forget_wall();
                    } else {
                        a.note("Нужен локальный JPG или PNG до 24 МБ");
                    }
                }
            }
            Act::ResetStart => {
                for i in [5, 6, 8, 9, 39, 40, 41, 42, 43, 44, 45, 46, 47] {
                    a.prefs.v[i] = OPTS[i].3;
                }
                a.prefs.wallpaper.clear();
            }
            Act::FocusFilter | Act::ClearFilter => {
                if act == Act::ClearFilter {
                    a.filter.clear();
                    a.setting_pick = None;
                    a.scroll = 0;
                    set(self.ed[1], "");
                }
                focus(self.ed[1]);
            }
            Act::SortLinks(page) => {
                let slot = &mut a.link_sort[page - BOOK];
                let v = choose(
                    h,
                    &[
                        if page == BOOK { "Порядок папки" } else { "Сначала новые" },
                        "По названию", "По сайту",
                    ],
                    Some((usize::MAX, *slot)),
                );
                if v >= 0 {
                    *slot = v as usize;
                    a.scroll = 0;
                }
            }
            Act::SelectTransferFilter(v) => {
                if a.page == Some(DOWNLOADS) && v < downloads::FILTERS.len() {
                    a.transfer_filter = v;
                    a.scroll = 0;
                }
            }
            Act::Organize(cmd) => {
                if a.page!=Some(BOOK){return true}
                let raw=if cmd==bookmark_manager::Cmd::SaveName{text(self.ed[1])}else{String::new()};
                if let Err(msg)=a.organizer_cmd(cmd,&raw){a.note(msg);}
                if matches!(cmd,bookmark_manager::Cmd::Open|bookmark_manager::Cmd::Exit){a.filter.clear();}
            }
            Act::BookmarkFolder(i) => {
                if a.bookmark_enter(i) {
                    set(self.ed[1], "");
                }
            }
            Act::BookmarkParent => {
                a.bookmark_dir.pop();
                a.filter.clear();
                set(self.ed[1], "");
                a.scroll = 0;
            }
            Act::Bookmark(idx) => {
                let old = idx.and_then(|i| a.link_at(BOOK, i).cloned());
                if idx.is_some() && old.is_none() {
                    return true;
                }
                let loc = idx.and_then(|i| a.bookmark_location(i));
                a.open_panel(ADD);
                a.from = Some(BOOK);
                a.bookmark_edit = old;
                a.bookmark_target = loc;
                self.field_mode = 1000;
            }
            Act::SaveVisit(i) => {
                if let Some(l) = a.prefs.history.get(i).cloned() {
                    a.toggle_root_bookmark(l);
                }
            }
            Act::CopyLink(page, i) => {
                if let Some(l) = a.link_at(page, i) {
                    a.note(if clean_link::copy(h, &l.url) {
                        "Адрес скопирован"
                    } else {
                        "Буфер обмена недоступен"
                    });
                }
            }
            Act::CopyPath(id) => {
                if let Some(e) = a.downloads.iter().find(|e| e.id == id) {
                    a.note(if clean_link::copy(h, &e.path) {
                        "Путь скопирован"
                    } else {
                        "Буфер обмена недоступен"
                    });
                }
            }
            Act::UndoLink => a.restore_link(),
            Act::Go => signal(Event::Enter(self.ed[1])),
            Act::Add => {
                a.from = None;
                a.open_panel(ADD)
            }
            Act::Open(p, i) | Act::Del(p, i) => {
                if p == BOOK && i >= a.prefs.stars.len() {
                    if matches!(act, Act::Del(..)) {
                        a.delete_folder_bookmark(i);
                    } else if let Some(l) = a.link_at(BOOK, i) {
                        signal(Event::Open(l.url.clone(), true, id));
                    }
                    return true;
                }
                let list = match p {
                    ADD => &mut a.prefs.pins,
                    BOOK => &mut a.prefs.stars,
                    _ => &mut a.prefs.history,
                };
                if let Some(l) = list.get(i) {
                    if matches!(act, Act::Del(..)) {
                        let l = list.remove(i);
                        if matches!(p, BOOK | HIST) {
                            a.note(if p == BOOK {
                                "Закладка удалена"
                            } else {
                                "Запись удалена"
                            });
                            a.removed = Some((p, i, l));
                        }
                    } else {
                        let url = l.url.clone();
                        if matches!(p, BOOK | HIST) && a.page.is_some() {
                            signal(Event::Open(url, true, a.tab().id));
                        } else {
                            self.go(a, url)
                        }
                    }
                }
            }
            Act::Set(i) => {
                popup::sync_theme(a);
                let opts = if i == 6 { &crate::studio_theme::theme_names(a.prefs.v[5] == 1)[..] } else { OPTS[i].2 };
                let v = if opts.is_empty() {
                    1 - a.prefs.v[i]
                } else {
                    let v = choose(h, opts, Some((i, a.prefs.v[i])));
                    if v < 0 {
                        return true;
                    }
                    v as usize
                };
                if opts.is_empty() {
                    a.motion.switch_from(i, a.prefs.v[i] != 0);
                }
                a.prefs.v[i] = v;
                if i == 6 {
                    a.prefs.wallpaper.clear();
                }
                if i == service::OVERLAY_PREF && v == 0 && a.service_overlay() {
                    if let Some(page) = a.page {
                        a.open_panel(page);
                    }
                }
                if i == 29 {
                    if v == 0 {
                        self.checking.take();
                        self.download.take();
                        self.package.take();
                        a.status = "Проверить вручную".into()
                    } else {
                        self.check(a, true)
                    }
                }
                if i == 19 {
                    for t in &mut a.tabs {
                        t.zoom = ZOOMS[v]
                    }
                }
                if i == 11 && v > 0 {
                    a.note("После выгрузки несохранённые формы могут пропасть")
                }
                if i == 48 {
                    a.note("Лимит кэша изменится после перезапуска всех окон");
                }
                if i == 14 && v == 0 {
                    a.closed.clear();
                    a.favicons.clear();
                    self.cache_task(cache::Task::Clear);
                }
                if matches!(i, 15 | 20 | 21) {
                    a.note("Изменения применятся после перезагрузки сайта")
                }
                self.web.apply(a)
            }
            Act::Do(n) => self.op(a, n),
        }
        true
    }
    unsafe fn stop_scroll(&mut self) {
        if self.scroll_target.take().is_some() {
            KillTimer(self.h, 2);
        }
    }
    unsafe fn scroll_to(&mut self, a: &mut App, offset: usize) {
        let mut r = Rect::default();
        GetClientRect(self.h, &mut r);
        if r.r < 1 || r.b < 1 || a.page.is_none() {
            return;
        }
        a.scroll = offset;
        a.hover = -1;
        a.motion.hover(None);
        let scene = render(a, dp(r.r), dp(r.b));
        a.scroll = offset.min(scene.maxscroll);
        self.tips.sync(a, &scene);
        let utility_window = scene.utility_window;
        SCENE.with(|s| s.replace(Some(scene)));
        self.utility_layer.sync(utility_window);
        self.service.repaint();
        InvalidateRect(self.h, std::ptr::null(), 0);
    }
    unsafe fn run(&mut self, a: &mut App) {
        loop {
            if self.cancel_migration_if_left(a) {
                self.show(a, false);
            }
            let next = QUEUE.with(|q| q.borrow_mut().pop_front());
            let Some(e) = next else {
                if !pump(true) {
                    break;
                }
                continue;
            };
            if matches!(e, Event::Click(..) | Event::Key(_) | Event::Enter(_) | Event::Esc | Event::Resize | Event::PaneFocus(_)) {
                self.tab_history = None;
                self.site_permission_read = None;
            }
            let mut focus = false;
            let mut save = false;
            if matches!(
                e,
                Event::Key(_)
                    | Event::Esc
                    | Event::Change
                    | Event::Resize
                    | Event::Click(..)
                    | Event::Enter(_)
            ) {
                self.stop_scroll();
            }
            match e {
                Event::FindWindow(action) => {
                    let opening = matches!(action, page_find_native::Command::Open);
                    self.find_window(a, action);
                    if opening { self.show(a, false); }
                    continue;
                }
                Event::FindScript(tag, value) => {
                    self.find_reply(a, tag, value);
                    continue;
                }
                Event::DownloadChoice(h, choice) => {
                    if !self.download_flyout.as_ref().is_some_and(|p| p.h == h) {
                        continue;
                    }
                    match choice {
                        downloads::FlyAction::Close => self.close_downloads(a, true),
                        downloads::FlyAction::Full => {
                            self.close_downloads(a, false);
                            a.open_panel(DOWNLOADS);
                            self.pending_save = !a.private;
                            self.show(a, true);
                        }
                        downloads::FlyAction::Folder => {
                            self.close_downloads(a, false);
                            self.op(a, 14);
                            self.show(a, false);
                        }
                        downloads::FlyAction::HideSaved => {
                            if let Some(f) = self.download_flyout.as_mut() {
                                f.toggle_saved();
                                f.sync(a);
                            }
                        }
                        downloads::FlyAction::Highlight(i) => {
                            if let Some(f) = self.download_flyout.as_mut() {
                                f.highlight(i);
                                f.sync(a);
                            }
                        }
                        downloads::FlyAction::Scroll(delta) => {
                            if let Some(f) = self.download_flyout.as_mut() {
                                f.scroll(delta);
                                f.sync(a);
                            }
                        }
                        downloads::FlyAction::Seek(first) => {
                            if let Some(f) = self.download_flyout.as_mut() {
                                f.seek(first);
                                f.sync(a);
                            }
                        }
                        downloads::FlyAction::More(id) => {
                            if let Some(cmd) =
                                self.download_flyout.as_ref().and_then(|f| f.menu(id))
                            {
                                self.transfer(a, id, cmd);
                                self.show(a, false);
                            }
                        }
                        downloads::FlyAction::Transfer(id, cmd) => {
                            self.transfer(a, id, cmd);
                            self.show(a, false);
                        }
                    }
                    continue;
                }
                Event::HideDownloads(h) => {
                    if self.download_flyout.as_ref().is_some_and(|p| p.h == h) {
                        self.close_downloads(a, false);
                    }
                    continue;
                }
                Event::PrepareQuit(owner, pid) => {
                    if self.transfers.is_empty() && self.package.is_none()
                        && restart::quit_peer(self.h, a, owner, pid) { break; }
                    continue;
                }
                Event::PrepareRestart(owner, pid) => {
                    if self.transfers.is_empty()
                        && self.package.is_none()
                        && restart::peer(self.h, a, owner, pid)
                    {
                        break;
                    }
                    continue;
                }
                Event::Animate => {
                    self.animate(a);
                    continue;
                }
                Event::UtilityPoll => {
                    self.poll_utility(a);
                    continue;
                }
                Event::TabHistoryReply(tag, json) => {
                    self.tab_history_reply(a, tag, json);
                }
                Event::NavState(id, back, fwd) => {
                    if let Some(t) = a.tabs.iter_mut().find(|t| t.id == id && t.live) {
                        t.can_back = back;
                        t.can_forward = fwd;
                    }
                }
                Event::SitePermissionQuery(scope, stamp) => {
                    if GetForegroundWindow() == self.h && scope.matches(a)
                        && self.web.site_capabilities(&scope, stamp) == Some(true) {
                        self.site_sequence = self.site_sequence.saturating_add(1);
                        let tag = self.site_sequence;
                        if self.web.read_site_permissions(&scope, stamp, tag) {
                            self.site_permission_read = Some(SitePermissionRead { scope, stamp, tag, since: Instant::now() });
                        } else {
                            self.site_saved_permissions(a, scope, stamp, None);
                        }
                    }
                }
                Event::SitePermissionReply(tag, states) => {
                    if !self.site_permission_read.as_ref().is_some_and(|req| req.tag == tag) { continue; }
                    let Some(read) = self.site_permission_read.take() else { continue; };
                    self.site_saved_permissions(a, read.scope, read.stamp, states);
                }
                Event::SiteControlChoice(scope, stamp, cmd) => {
                    self.run_site_control(a, scope, stamp, cmd);
                }
                Event::SiteControlDone(tag, ok) => {
                    let result = self.site_pending.as_ref().and_then(|p| p.result(tag, ok));
                    if let Some(result) = result {
                        self.site_pending = None;
                        a.note(&result);
                    } else {
                        continue;
                    }
                }
                Event::ShieldPeekAction(view, act) => {
                    let paused = web::paused(a.tab().id, &view.site);
                    let valid = if act == Act::PauseShield { view.can_apply_pause(a, paused) }
                        else { view.matches(a, paused) };
                    if valid && self.web.shield_source_matches(a.tab().id, &a.tab().link.url) {
                        self.protection(a, act);
                        save = act == Act::ToggleShield && !a.private;
                    } else {
                        a.note("Страница или защита уже изменилась; откройте щит заново");
                    }
                }
                Event::OpenDomainRoot(target, stamp) => {
                    let still_painted = SCENE.with(|sc| sc.borrow().as_ref().and_then(|s| s.address_readout.as_ref())
                        .and_then(|r| r.domain_target.as_ref()).is_some_and(|t| t == &target));
                    if GetForegroundWindow() == self.h && GetFocus() != self.ed[0] && !composing(self.ed[0])
                        && still_painted && target.matches(a)
                        && self.web.page_document_matches(&target.page, stamp) {
                        self.go(a, target.root);
                        focus = true;
                        save = true;
                    }
                }
                Event::PageToolsChoice(target, stamp, act) => {
                    if !target.matches(a) || !self.web.duplicate_source_matches(target.tab, &target.url) {
                        a.note("Страница изменилась; откройте меню заново");
                    } else {
                        match act {
                            Act::PinToTableau => {
                                if !stamp.is_some_and(|s| self.web.page_document_matches(&target, s)) {
                                    a.note("Страница изменилась; откройте меню заново");
                                } else {
                                    let result = a.pin_page_to_tableau(&target);
                                    a.note(result.err().unwrap_or("Страница добавлена на Табло"));
                                }
                            }
                            Act::Do(n @ 23..=25) => {
                                let zoom = if n == 23 { ZOOMS[a.prefs.v[19]] } else {
                                    (a.tab().zoom + if n == 24 { 10 } else { -10 }).clamp(30, 400)
                                };
                                a.tabs[a.at].zoom = zoom;
                                a.note(&format!("Масштаб: {zoom}%"));
                                save = !a.private;
                            }
                            Act::Do(4) => {
                                if !self.web.action(target.tab, 114) { a.note("Печать недоступна"); }
                            }
                            Act::Do(7) => if let Some(path) = dialog(self.h, true, "Page.png", "png") {
                                if !target.matches(a) || !self.web.duplicate_source_matches(target.tab, &target.url) {
                                    a.note("Страница изменилась, снимок не сохранён");
                                } else if !self.web.capture(target.tab, &path) {
                                    a.note("Не удалось сохранить снимок");
                                }
                            },
                            _ => {
                                self.action(a, act);
                                save = act == Act::Star && !a.private;
                            }
                        }
                    }
                }
                Event::TabStripMenu => {
                    match menu(
                        self.h,
                        &[
                            "Новая вкладка\tCtrl+T",
                            "Вернуть вкладку\tCtrl+Shift+T",
                            "Поиск по вкладкам\tCtrl+Shift+A",
                            "Сохранить набор вкладок\tCtrl+Shift+D",
                            "",
                            "Вертикальные вкладки\tF9",
                            "Оформление",
                        ],
                    ) {
                        0 => signal(Event::Key(Act::New)),
                        1 => signal(Event::Key(Act::Do(3))),
                        2 => signal(Event::Key(Act::Panel(TABS))),
                        3 => signal(Event::Key(Act::SaveSet)),
                        5 => signal(Event::Key(Act::Set(VERTICAL))),
                        6 => signal(Event::Key(Act::Panel(LOOK))),
                        _ => {}
                    }
                    continue;
                }
                Event::PageMenu(id, request) => {
                    if a.page.is_none()
                        && a.pane(id).is_some()
                        && a.tabs.iter().any(|t| t.id == id && t.live)
                    {
                        let mut rect = Rect::default();
                        GetClientRect(self.h, &mut rect);
                        rect.t = px(a.top() + a.suggestions.height());
                        let area = pane_bounds(a, id, rect);
                        let mut pos = Point {
                            x: area.l + request.location[0],
                            y: area.t + request.location[1],
                        };
                        ClientToScreen(self.h, &mut pos);
                        let tab = a.tabs.iter().find(|t| t.id == id);
                        // Compare callback/deferred metadata only in the disposable
                        // fixture and for its exact non-private loopback document.
                        let compare_deferred = !a.private
                            && std::env::var_os("NOIVARD_FIXTURE_CONTEXT_DIAGNOSTICS").is_some_and(|v| v == "1")
                            && tab.and_then(|t| t.link.url.strip_prefix("http://127.0.0.1:"))
                                .and_then(|tail| tail.strip_suffix("/translate"))
                                .is_some_and(|port| !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit())
                                    && port.parse::<u16>().is_ok_and(|p| p > 0));
                        let diagnostic = if compare_deferred {
                            // Keep genuine native main/frame veto telemetry
                            // confined to the exact synthetic QA document.
                            // No legacy context command can translate.
                            let checked = (|| {
                                if GetForegroundWindow() != self.h { return Err("foreground"); }
                                let ticket = self.web.find_ticket_checked(tab.ok_or("tab-missing")?)?;
                                let requested = request.document.ok_or("request-document")?;
                                if requested != ticket.generation { return Err("document-mismatch"); }
                                if !self.web.owns_context_sender(id, request.sender) { return Err("sender-mismatch"); }
                                if request.translation_origin(true)? != ticket.url.as_str() { return Err("uri-mismatch"); }
                                Ok(())
                            })();
                            checked.err()
                        } else { None };
                        let cmd = popup::context_tree(self.h, &request.entries, pos, diagnostic);
                        request.choose(cmd);
                    }
                    continue;
                }
                Event::TranslateChord(tab, controller, document, at) => {
                    self.begin_owned_translation(a, tab, controller, document, at);
                }
                Event::TranslateCdp(tab, tag, phase, result) => {
                    if matches!(phase, 0 | 1 | 4) {
                        self.web.translation_setup(tab, tag, phase, result.as_deref());
                        continue;
                    }
                    if !self.finish_owned_translation(a, tab, tag, phase, result.as_deref()) { continue; }
                }
                Event::TranslateNavTimeout => {
                    if !self.web.expire_translation_navigations() { KillTimer(self.h, 5); }
                    continue;
                }
                Event::EditMenu(e) => {
                    a.suggestions = Default::default();
                    self.dropdown = None;
                    SUGGEST_EDIT.with(|h| h.set(0));
                    self.edit_menu(a, e);
                    continue;
                }
                Event::OpenTypedTab(edit) => {
                    let field = if edit == self.ed[0] { SuggestField::Address } else { SuggestField::Start };
                    if edit != self.suggestion_edit(field) || GetFocus() != edit || composing(edit)
                        || !field.available(a)
                    {
                        continue;
                    }
                    if let Some(i) = a.suggestions.selected.filter(|_| self.active_suggestions(a, field)) {
                        if let Some(choice) = self.pictured_suggestion(a, field, i) {
                            (save, focus) = self.open_suggestion(a, choice, SuggestWhere::Foreground);
                        }
                    } else if let Some(url) = dest(&text(edit), a.prefs.v[0]) {
                        signal(Event::Open(url, true, a.tab().id));
                    }
                }
                Event::PaneFocus(id) => {
                    if a.service_overlay() {
                        // Ignore late WebView focus notifications. If a page actually
                        // acquired focus, return it to the trusted service surface.
                        if GetForegroundWindow() == self.h && self.web.contains_focus(GetFocus()) {
                            SetFocus(self.h);
                        }
                        continue;
                    }
                    if id == a.tab().id || !a.pair().is_some_and(|pair| pair.contains(&id)) {
                        continue;
                    }
                    if let Some(i) = a.tabs.iter().position(|t| t.id == id) {
                        a.select(i);
                        save = true;
                    }
                }
                Event::Resize => {
                    a.max = IsZoomed(self.h) != 0;
                    a.rail_anchor = 0;
                }
                Event::Move => {
                    self.web.move_window();
                    if self.dropdown.is_none() && self.download_flyout.is_none() {
                        continue;
                    }
                }
                Event::Note(n) => {
                    if n == "Данные очищены" {
                        self.cache_task(cache::Task::Measure);
                    }
                    a.note(n)
                }
                Event::Crashed(id, all) => {
                    let pages = a.fail_pages(id, all);
                    if a.split
                        .is_some_and(|pair| pages.iter().any(|t| pair.contains(t)))
                    {
                        a.split = None
                    }
                    for page in pages {
                        self.web.remove(page)
                    }
                    if a.tab().crashed && a.full {
                        self.fullscreen(a)
                    }
                }
                Event::Favicon(id, origin, bytes) => {
                    if !a
                        .tabs
                        .iter()
                        .any(|t| t.id == id && icon_origin(&t.link.url) == Some(&origin))
                    {
                        continue;
                    }
                    if let Some(pic) = graphics::Picture::from_png(&bytes) {
                        if a.prefs.v[14] != 0 && self.cache.is_some() {
                            self.cache_task(cache::Task::Put(origin.clone(), bytes));
                        }
                        if a.favicons.len() >= 128 && !a.favicons.contains_key(&origin) {
                            if let Some(key) = a.favicons.keys().next().cloned() {
                                a.favicons.remove(&key);
                            }
                        }
                        a.favicons.insert(origin, std::rc::Rc::new(pic));
                    }
                }
                Event::CloseDuplicateReview(selected) => {
                    save = self.finish_duplicate_review(a, selected);
                }
                Event::RefreshGameMemory => {
                    let next = self.web.refresh_background_memory(a);
                    if a.game_memory_status == next {continue;}
                    a.game_memory_status = next;
                }
                Event::Sound(id) => {
                    if !a.refresh_playback(id, || self.web.playing(id)) {
                        continue;
                    }
                }
                Event::Busy(id, b) => {
                    if let Some(t) = a.tabs.iter_mut().find(|t| t.id == id && t.live) {
                        if !b && t.busy {
                            t.game_load_finished();
                        }
                        t.busy = b
                    }
                }
                Event::Open(u, select, source) => {
                    if !web(&u) {
                        continue;
                    }
                    if !a.open_child(source, Link::new(host(&u).unwrap_or("Сайт"), &u), select) {
                        continue;
                    }
                    if select {
                        self.wake(a);
                        focus = true
                    } else {
                        let id = a.tabs.last().unwrap().id;
                        if self.web.create(id, a) && self.web.navigate(id, &u) {
                            let t = a.tabs.last_mut().unwrap();
                            t.live = true;
                            t.busy = true
                        }
                    }
                    save = true
                }
                Event::Update(id, l, done, ok) => {
                    if !web(&l.url) {
                        continue;
                    }
                    if let Some(t) = a.tabs.iter_mut().find(|t| t.id == id && t.live) {
                        if t.link != l && !a.private {
                            self.pending_save = true;
                        }
                        t.link = l.clone();
                        if done {
                            t.busy = false;
                            t.game_load_finished();
                            if ok && !a.private {
                                a.prefs.visit(l);
                                save = true
                            }
                        }
                    }
                }
                Event::SaveAs(tab, p, d, s, ask) => {
                    self.web.protect_background_memory(tab);
                    let path = if ask {
                        let folder = web::download_dir(&a.prefs);
                        let proposed = Path::new(&s);
                        let target = if folder.is_dir() {
                            folder.join(
                                proposed
                                    .file_name()
                                    .unwrap_or_else(|| std::ffi::OsStr::new("download")),
                            )
                        } else {
                            proposed.to_path_buf()
                        };
                        dialog(
                            self.h,
                            true,
                            &target.to_string_lossy(),
                            target.extension().and_then(|s| s.to_str()).unwrap_or(""),
                        )
                    } else {
                        Some(s)
                    };
                    let op = web::save_as(p, d, path.as_deref(), ask);
                    let Some(path) = path else { continue };
                    if let Some(op) = op {
                        let e = downloads::Entry::new(tab, path);
                        self.transfers.insert(e.id, op);
                        a.downloads.insert(0, e);
                        a.note("Загрузка началась   ·   Ctrl+J");
                        self.poll_transfers(a);
                    } else {
                        a.note("Не удалось начать загрузку. Проверьте папку")
                    }
                }
                Event::Key(act) => {
                    let background_close = matches!(act, Act::Close(i) if i < a.tabs.len() && i != a.at);
                    let close_last = matches!(act, Act::Close(0 | usize::MAX))
                        && a.tabs.len() == 1
                        && a.prefs.v[3] == 0;
                    a.motion.clock();
                    a.motion.press(act);
                    if !background_close {
                        self.dropdown = None;
                        a.suggestions = Default::default();
                    }
                    if !self.action(a, act) {
                        break;
                    }
                    focus = !background_close && !matches!(
                        act,
                        Act::Do(6 | 16 | 21 | 26 | 40..=46)
                            | Act::AddressFocus
                            | Act::LibraryMenu
                            | Act::UtilityRailMode(_)
                            | Act::GroupsMenu
                            | Act::RestoreSetWindow(_)
                            | Act::FinderMute(_)
                            | Act::FinderFilter
                            | Act::ClearAddress
                            | Act::Transfer(..)
                            | Act::ClearFilter
                            | Act::FocusFilter
                            | Act::SortLinks(_)
                            | Act::SelectTransferFilter(_)
                            | Act::CopyPath(_)
                            | Act::CopyLink(..)
                            | Act::Set(_)
                            | Act::Del(..)
                            | Act::UndoLink
                            | Act::SaveVisit(_)
                            | Act::Mark(..)
                            | Act::RemoveArticle(_)
                            | Act::RemoveSet(_)
                            | Act::RemoveRule(_)
                            | Act::RailScroll(_)
                            | Act::CopyClean
                            | Act::CopyAddress
                    );
                    save = !close_last
                        && !matches!(
                            act,
                            Act::AddressFocus
                                | Act::LibraryMenu
                                | Act::GroupsMenu
                                | Act::RestoreSetWindow(_)
                                | Act::Do(43 | 44)
                                | Act::ClearAddress
                                | Act::FinderFilter
                                | Act::Transfer(..)
                                | Act::ClearFilter
                                | Act::FocusFilter
                                | Act::SortLinks(_)
                                | Act::SelectTransferFilter(_)
                                | Act::CopyPath(_)
                                | Act::CopyLink(..)
                                | Act::RailScroll(_)
                                | Act::Organize(_)
                                | Act::CopyClean
                                | Act::CopyAddress
                                | Act::Collapse
                                | Act::Do(6 | 16 | 21 | 26 | 40..=42 | 45..=46)
                                | Act::Min
                                | Act::Max
                                | Act::Exit | Act::ExitAll
                        );
                }
                Event::Release(pos) => {
                    if let Some((i, _, _)) = self.pin_press.take() {
                        let dragged = a.pin_drag.take().is_some();
                        if pos.is_some() {
                            ReleaseCapture();
                        }
                        if let Some((x, y)) = pos.filter(|_| a.home() && !a.customize) {
                            let target = SCENE.with(|s| {
                                s.borrow()
                                    .as_ref()
                                    .and_then(|s| s.hits.get(s.hit(x, y) as usize).map(|v| v.1))
                            });
                            if dragged {
                                let dest = match target {
                                    Some(Act::Open(ADD, j)) => j,
                                    Some(Act::Add) => a.prefs.pins.len().saturating_sub(1),
                                    _ => i,
                                };
                                if i != dest {
                                    a.move_pin(i, dest, true);
                                    a.save();
                                }
                            } else if target == Some(Act::Open(ADD, i)) {
                                signal(Event::Key(Act::Open(ADD, i)));
                            }
                        }
                        self.show(a, false);
                        continue;
                    }
                    if self.scroll_grab.take().is_some() {
                        ReleaseCapture();
                        continue;
                    }
                    if self.dividing {
                        self.dividing = false;
                        a.save();
                        ReleaseCapture();
                        continue;
                    }
                    if self.dragging.take().is_some() {
                        ReleaseCapture();
                        a.save()
                    }
                    continue;
                }
                Event::Mouse(x, y) => {
                    if let Some((i, sx, sy)) = self.pin_press {
                        if x >= 0
                            && y >= 0
                            && a.home()
                            && (a.pin_drag.is_some() || (sx - x).abs() + (sy - y).abs() >= 6)
                        {
                            a.pin_drag = Some((i, x, y));
                            self.animate(a);
                        }
                        continue;
                    }
                    if let Some(grab) = self.scroll_grab {
                        if let Some(bar) = SCENE.with(|s| s.borrow().as_ref().and_then(|s| s.bar)) {
                            self.scroll_to(a, bar.offset(y, grab));
                        }
                        continue;
                    }
                    if self.dividing {
                        let mut rect = Rect::default();
                        GetClientRect(self.h, &mut rect);
                        a.set_divider(x, dp(rect.r));
                        self.show(a, false);
                        continue;
                    }
                    if let Some(id) = self.dragging {
                        // Drop against the final slots. An animating neighbour
                        // can otherwise send the same drag back and forth.
                        let mut rect = Rect::default();
                        GetClientRect(self.h, &mut rect);
                        let dest = if a.vertical_rail(dp(rect.r)) == 0 {
                            ui::chrome::tabs(a, dp(rect.r), dp(rect.b))
                                .into_iter()
                                .find_map(|(i, r)| inside(r, x, y).then_some(i))
                        } else {
                            SCENE.with(|s| {
                                s.borrow().as_ref().and_then(|s| {
                                    s.hits.iter().find_map(|(r, act)| match act {
                                        Act::Tab(i) if inside(*r, x, y) => Some(*i),
                                        _ => None,
                                    })
                                })
                            })
                        };
                        if let (Some(i), Some(j)) = (a.tabs.iter().position(|t| t.id == id), dest) {
                            if i != j {
                                a.move_tab(i, j);
                                self.show(a, false);
                            }
                        }
                        continue;
                    }
                    let idx = SCENE.with(|s| s.borrow().as_ref().map_or(-1, |s| s.hit(x, y)));
                    if idx == a.hover {
                        continue;
                    }
                    a.hover = idx;
                    a.motion.clock();
                    let hot = SCENE.with(|s| {
                        s.borrow().as_ref().and_then(|s| {
                            s.hits
                                .get(idx as usize)
                                .filter(|(r, _)| a.page.is_some() || a.home() || r[1] < s.header.1)
                                .map(|item| item.1)
                        })
                    });
                    a.motion.hover(hot);
                    self.animation_clock(a);
                    let mut rect = Rect::default();
                    GetClientRect(self.h, &mut rect);
                    if rect.r < 10 || rect.b < 10 {
                        continue;
                    }
                    let hover_scene = render(a, dp(rect.r), dp(rect.b));
                    SCENE.with(|s| s.replace(Some(hover_scene)));
                    self.service.repaint();
                    InvalidateRect(self.h, std::ptr::null(), 0);
                    continue;
                }
                Event::ScrollFrame => {
                    let Some(target) = self.scroll_target else {
                        continue;
                    };
                    let distance = target as isize - a.scroll as isize;
                    let next = if distance.abs() <= 3 {
                        target
                    } else {
                        a.scroll.saturating_add_signed(distance * 2 / 5)
                    };
                    let previous = a.scroll;
                    self.scroll_to(a, next);
                    if a.scroll == target || a.scroll == previous {
                        self.stop_scroll();
                    }
                    continue;
                }
                Event::OrganizerKey(key,forward)=>{
                    use bookmark_manager::Cmd;
                    let Some(m)=a.organizer.as_mut() else{continue};
                    let visible:Vec<_>=SCENE.with(|sc|sc.borrow().as_ref().map(|s|s.hits.iter().filter_map(|(r,act)|match act{Act::Organize(c) if r[2]>0 && r[3]>0=>Some(*c),_=>None}).collect()).unwrap_or_default());
                    if key==65 && visible.contains(&Cmd::All){signal(Event::Key(Act::Organize(Cmd::All)));continue}
                    if visible.is_empty(){continue}
                    if key==9 {
                        let i=m.key.and_then(|c|visible.iter().position(|v|*v==c));
                        m.key=Some(visible[if forward{i.map_or(0,|v|(v+1)%visible.len())}else{i.map_or(visible.len()-1,|v|(v+visible.len()-1)%visible.len())}]);
                    }else if let Some(c)=m.key.filter(|c|visible.contains(c)){signal(Event::Key(Act::Organize(c)));continue}
                }
                Event::ExtensionStep(forward) => {
                    if a.page != Some(EXTENSIONS) || GetFocus() != self.h {
                        continue;
                    }
                    if let Some((cmd, offset)) = SCENE.with(|sc| {
                        sc.borrow()
                            .as_ref()
                            .and_then(|s| s.extension_step(a.extensions.focus, forward, a.scroll))
                    }) {
                        self.stop_scroll();
                        a.extensions.focus = Some(cmd);
                        a.scroll = offset;
                    }
                }
                Event::ExtensionActivate => {
                    if a.page != Some(EXTENSIONS) || GetFocus() != self.h {
                        continue;
                    }
                    if let Some(cmd) = SCENE.with(|sc| {
                        let active = a.extensions.focus?;
                        let scene = sc.borrow();
                        scene
                            .as_ref()?
                            .extension_keys
                            .iter()
                            .find(|(c, _)| c.same_control(active))
                            .map(|(cmd, _)| *cmd)
                    }) {
                        signal(Event::Key(Act::Extension(cmd)));
                    }
                    continue;
                }
                Event::SettingStep(down) => {
                    if GetFocus() != self.ed[1]
                        || !matches!(a.page, Some(GENERAL..=ABOUT))
                        || a.filter.trim().is_empty()
                    {
                        continue;
                    }
                    if let Some((i, offset)) = SCENE.with(|sc| {
                        sc.borrow()
                            .as_ref()
                            .and_then(|s| s.step_setting(a.setting_pick, down, a.scroll))
                    }) {
                        self.stop_scroll();
                        a.setting_pick = Some(i);
                        a.scroll = offset;
                    }
                }
                Event::FinderStep(down) => {
                    if let Some(height) = SCENE.with(|sc| sc.borrow().as_ref().and_then(|s|s.finder_height)) {
                        self.stop_scroll();
                        a.finder_step(down,height);
                    }
                }
                Event::ScrollKey(k) => {
                    if let Some(bar) = SCENE.with(|s| s.borrow().as_ref().and_then(|s| s.bar)) {
                        self.stop_scroll();
                        let delta = match k {
                            33 => -bar.page(),
                            34 => bar.page(),
                            35 => i32::MAX,
                            36 => i32::MIN,
                            38 => -40,
                            _ => 40,
                        };
                        self.scroll_to(
                            a,
                            a.scroll.saturating_add_signed(delta as isize).min(bar.max),
                        );
                    }
                    continue;
                }
                Event::Wheel(d) => {
                    if a.page.is_some() {
                        if self.scroll_grab.is_some() {
                            continue;
                        }
                        if let Some(bar) = SCENE.with(|s| s.borrow().as_ref().and_then(|s| s.bar)) {
                            let target = self
                                .scroll_target
                                .unwrap_or(a.scroll)
                                .saturating_add_signed(d as isize)
                                .min(bar.max);
                            // Precision touchpads supply their own inertia.
                            if !self.system_motion
                                || a.prefs.v[39] == 0
                                || d.abs() < 120
                                || (self.scroll_target.is_none() && SetTimer(self.h, 2, 16, 0) == 0)
                            {
                                self.stop_scroll();
                                self.scroll_to(a, target);
                            } else {
                                self.scroll_target = Some(target);
                            }
                        }
                        continue;
                    } else {
                        let d = d.signum();
                        let mut pt = Point::default();
                        let mut rc = Rect::default();
                        GetCursorPos(&mut pt);
                        GetWindowRect(self.h, &mut rc);
                        if dp(pt.x - rc.l) < a.vertical_rail(dp(rc.r - rc.l)) && dp(pt.y - rc.t) > a.top() {
                            signal(Event::Key(Act::RailScroll(d * 2)));
                        } else if dp(pt.y - rc.t) < chrome::metrics(a).strip {
                            signal(Event::Key(Act::Tab(if d < 0 {
                                usize::MAX - 1
                            } else {
                                usize::MAX
                            })))
                        }
                        continue;
                    }
                }
                Event::Click(x, y, m) => {
                    if a.service_overlay() {
                        let mut rc = Rect::default();
                        GetClientRect(self.h, &mut rc);
                        let outside = SCENE
                            .with(|s| s.borrow().as_ref().and_then(|s| s.service_window))
                            .is_some_and(|r| !inside(r, x, y));
                        if outside
                            && x >= a.rail(dp(rc.r))
                            && y >= a.top()
                                + if a.pair().is_some() {
                                    workspace::BAR
                                } else {
                                    0
                                }
                        {
                            // The disabled page never receives this click, even if a
                            // link sits directly underneath the edge of the panel.
                            signal(Event::Key(Act::Dismiss));
                            continue;
                        }
                    }
                    if let Some(bar) = SCENE
                        .with(|s| s.borrow().as_ref().and_then(|s| s.bar))
                        .filter(|b| inside(b.track, x, y))
                    {
                        if m == 0x201 {
                            SetFocus(self.h);
                            if (bar.top..bar.top + bar.thumb).contains(&y) {
                                self.scroll_grab = Some(y - bar.top);
                                SetCapture(self.h);
                            } else {
                                signal(Event::ScrollKey(if y < bar.top { 33 } else { 34 }));
                            }
                        }
                        continue;
                    }
                    let act = SCENE.with(|c| {
                        c.borrow()
                            .as_ref()
                            .and_then(|s| s.hits.get(s.hit(x, y) as usize).map(|h| h.1))
                    });
                    if let Some(act) = act {
                        if m == 0x201 {
                            if let Act::Open(ADD, i) = act {
                                if GetKeyState(17) < 0 {
                                    if let Some(l) = a.prefs.pins.get(i) {
                                        signal(Event::Open(l.url.clone(), GetKeyState(16) < 0, a.tab().id));
                                    }
                                } else {
                                    self.pin_press = Some((i, x, y));
                                    SetCapture(self.h);
                                }
                                continue;
                            }
                            if act == Act::Divider {
                                self.dividing = true;
                                SetCapture(self.h);
                                continue;
                            }
                            if let Act::Tab(i) = act {
                                if a.page == Some(TABS)
                                    || (a.pair().is_some()
                                        && y >= a.top()
                                        && y < a.top() + workspace::BAR)
                                {
                                    signal(Event::Key(act));
                                    continue;
                                }
                                if let Some(t) = a.tabs.get(i) {
                                    self.dragging = Some(t.id);
                                    SetCapture(self.h);
                                }
                            }
                            signal(Event::Key(act));
                            continue;
                        }
                        // Preserve native context/middle-click behavior while resolving finder
                        // result identity only when the queued click actually executes.
                        let Some(act) = a.finder_context_action(act, m == 0x207) else {
                            continue;
                        };
                        match act {
                            Act::Set(VERTICAL) if m == 0x204 && y < a.top() => {
                                if menu(self.h, &["Скрыть кнопку вертикальных вкладок"]) == 0 {
                                    signal(Event::Key(Act::Set(SHOW_RAIL_BUTTON)));
                                }
                            }
                            Act::CopyAddress => signal(Event::Key(Act::CopyClean)),
                            Act::AddressFocus | Act::ClearAddress => {
                                signal(Event::EditMenu(self.ed[0]))
                            }
                            Act::Tab(i) | Act::Close(i) | Act::Mute(i) if i < a.tabs.len() => {
                                if m == 0x207 {
                                    signal(Event::Key(Act::Close(i)));
                                    continue;
                                }
                                save = self.tab_menu(a, i);
                            }
                            Act::Panel(READING) => signal(Event::Key(Act::SaveArticle)),
                            Act::Back if m == 0x204 => self.tab_history_menu(a, tab_history::Direction::Back),
                            Act::Forward if m == 0x204 => self.tab_history_menu(a, tab_history::Direction::Forward),
                            Act::Do(26) => self.shield_peek(a),
                            Act::Do(46) => self.page_tools(a),
                            Act::Open(p, i) => {
                                let selection = if m == 0x204 {
                                    if p == ADD {
                                        let items = [
                                            "Открыть в новой вкладке",
                                            "Удалить",
                                            "Изменить ярлык",
                                            "Копировать адрес",
                                            "Переместить влево",
                                            "Переместить вправо",
                                            "Переместить в начало",
                                        ];
                                        let entries: Vec<_> = items
                                            .iter()
                                            .enumerate()
                                            .map(|(n, title)| {
                                                let mut row = popup::Entry::new(title, n as i32);
                                                row.enabled = match n {
                                                    4 | 6 => i > 0,
                                                    5 => i + 1 < a.prefs.pins.len(),
                                                    _ => true,
                                                };
                                                row
                                            })
                                            .collect();
                                        let mut point = Point::default();
                                        GetCursorPos(&mut point);
                                        popup::tree(self.h, &entries, point)
                                    } else {
                                        menu(
                                            self.h,
                                            &[
                                                "Открыть в новой вкладке",
                                                "Удалить",
                                                "На стартовую страницу",
                                                "Копировать адрес",
                                                if p == BOOK {
                                                    "Изменить закладку"
                                                } else {
                                                    "Добавить или убрать закладку"
                                                },
                                            ],
                                        )
                                    }
                                } else {
                                    0
                                };
                                if p != ADD && selection == 3 {
                                    signal(Event::Key(Act::CopyLink(p, i)))
                                } else if p != ADD && selection == 4 {
                                    signal(Event::Key(if p == BOOK {
                                        Act::Bookmark(Some(i))
                                    } else {
                                        Act::SaveVisit(i)
                                    }))
                                } else if p != ADD && selection == 2 {
                                    if let Some(l) = a.link_at(p, i).cloned() {
                                        let result = a.prefs.pin(l, None);
                                        save = result.is_ok();
                                        a.note(result.err().unwrap_or("Ярлык добавлен"));
                                    }
                                } else if p == ADD && selection == 3 {
                                    if let Some(l) = a.prefs.pins.get(i) {
                                        let ok = clean_link::copy(self.h, &l.url);
                                        a.note(if ok {
                                            "Адрес скопирован"
                                        } else {
                                            "Буфер обмена недоступен"
                                        });
                                    }
                                } else if p == ADD && matches!(selection, 4..=6) {
                                    a.move_pin(
                                        i,
                                        match selection {
                                            4 => i.saturating_sub(1),
                                            5 => i + 1,
                                            _ => 0,
                                        },
                                        false,
                                    );
                                    save = true;
                                } else if selection == 2 && p == ADD {
                                    a.open_panel(ADD);
                                    a.edit_pin = Some(i);
                                    focus = true;
                                } else if selection == 1 {
                                    signal(Event::Key(Act::Del(p, i)))
                                } else if selection == 0 {
                                    if let Some(l) = a.link_at(p, i) {
                                        signal(Event::Open(l.url.clone(), false, a.tab().id))
                                    }
                                }
                            }
                            _ => {}
                        }
                    } else {
                        continue;
                    }
                }
                Event::Tick => {
                    if self.site_permission_read.as_ref().is_some_and(|r| r.since.elapsed() >= site_controls::TIMEOUT) {
                        if let Some(read) = self.site_permission_read.take() {
                            self.site_saved_permissions(a, read.scope, read.stamp, None);
                        }
                    }
                    if self.site_pending.as_ref().is_some_and(|p| p.since.elapsed() >= site_controls::TIMEOUT) {
                        if let Some(pending) = self.site_pending.take() {
                            if let Some(result) = pending.result(pending.tag, false) { a.note(&result); }
                        }
                        self.show(a, false);
                    }
                    self.find_tick(a);
                    if a.motion.copied.is_some_and(|v| a.motion.now - v > 1.5) {
                        a.motion.copied = None;
                        self.animate(a);
                    } else {
                        a.motion.clock();
                    }
                    if self.pending_save {
                        self.pending_save = false;
                        a.save();
                    }
                    let transfers_changed = self.poll_transfers(a);
                    let memory_status = self.web.refresh_background_memory(a);
                    let memory_changed = memory_status != a.game_memory_status;
                    a.game_memory_status = memory_status;
                    restart::busy(self.h, a.private || !self.transfers.is_empty());
                    let status = shield_updates::status();
                    let lists_changed = status.revision != self.shield_revision;
                    self.shield_revision = status.revision;
                    let generation = shield_runtime::generation();
                    if generation != self.shield_generation {
                        self.shield_generation = generation;
                        self.web.refresh_lists();
                    }
                    let changed = (lists_changed && a.page == Some(PRIV))
                        | self.web.expire_pauses()
                        | self.poll_bookmarks(a)
                        | self.tick_translate(a)
                        | self.poll_migration(a)
                        | self.poll_cache(a)
                        | self.poll(a)
                        | transfers_changed
                        | memory_changed
                        | (a.tab_blocked
                            != a.page_source().map(|t| web::blocked(t.id)).unwrap_or(0));
                    if self.restarting {
                        break;
                    }
                    let prev = a.time.clone();
                    now(a);
                    self.unload(a, false);
                    if a.notice.is_empty() || Instant::now() < a.until {
                        if !changed && (prev == a.time || !a.home()) {
                            continue;
                        }
                    } else {
                        a.removed = None;
                        a.bookmark_undo = None;
                        a.notice.clear()
                    }
                }
                Event::Loc => {
                    if a.full {
                        self.fullscreen(a);
                        self.show(a, false)
                    }
                    focus_edit(self.ed[0]);
                    signal(Event::AddressQuick);
                    continue;
                }
                Event::AddressQuick => {
                    if GetFocus() != self.ed[0] || composing(self.ed[0]) {
                        continue;
                    }
                    let input = text(self.ed[0]);
                    // A click into a draft must not close its existing matches.
                    if !input.is_empty() && input != a.tab().link.url {
                        continue;
                    }
                    a.address_shortcuts(&input);
                }
                Event::Address => {
                    if GetFocus() != self.ed[0] || composing(self.ed[0]) {
                        continue;
                    }
                    if a.service_overlay() {
                        a.reset_surface();
                    }
                    a.suggest(SuggestField::Address, &text(self.ed[0]));
                }
                Event::Blur(edit) => {
                    if GetFocus() == edit {
                        continue;
                    }
                    if edit == self.suggestion_edit(a.suggestions.field) {
                        a.suggestions = Default::default();
                    }
                }
                Event::Arrow(edit, dir) => {
                    let field = a.suggestions.field;
                    if edit != self.suggestion_edit(field) || !self.active_suggestions(a, field) {
                        continue;
                    }
                    a.suggestions.step(dir);
                }
                Event::SuggestionWheel(field, dir) => {
                    if !self.active_suggestions(a, field) { continue; }
                    a.suggestions.step(dir);
                }
                Event::PickSuggestion(field, index, shown, background) => {
                    if self.pictured_suggestion(a, field, index).as_ref() != Some(&shown) {
                        continue;
                    }
                    let place = if background { SuggestWhere::Background } else { SuggestWhere::Current };
                    (save, focus) = self.open_suggestion(a, shown, place);
                }
                Event::ImeEdit(edit) => {
                    if composing(edit) {
                        if edit == self.suggestion_edit(a.suggestions.field) {
                            a.suggestions = Default::default();
                        }
                    } else if GetFocus() == edit {
                        if edit == self.ed[0] {
                            signal(Event::Address);
                        } else if edit == self.ed[1] {
                            signal(Event::Change);
                        }
                    }
                }
                Event::Esc => {
                    if a.utility_revealed {
                        a.dismiss_utility_peek();
                        self.animate(a);
                        continue;
                    }
                    self.translation.cancel();
                    if let Some(m)=a.organizer.as_ref().filter(|_|a.page==Some(BOOK)){
                        let cmd=if m.mode==bookmark_manager::Mode::Browse{bookmark_manager::Cmd::Exit}else{bookmark_manager::Cmd::Cancel};
                        signal(Event::Key(Act::Organize(cmd)));continue
                    }
                    if a.page == Some(ADD) && a.from == Some(BOOK) {
                        signal(Event::Key(Act::Dismiss));
                        continue;
                    }
                    if a.page.is_some() && !a.filter.is_empty() && GetFocus() == self.ed[1] {
                        signal(Event::Key(Act::ClearFilter));
                        continue;
                    }
                    if self.pin_press.take().is_some() {
                        a.pin_drag = None;
                        ReleaseCapture();
                        self.show(a, false);
                        continue;
                    }
                    if a.home() && a.customize {
                        a.customize = false;
                        self.show(a, true);
                        continue;
                    }
                    if !a.suggestions.list.is_empty() {
                        a.suggestions = Default::default();
                        self.show(a, false);
                        continue;
                    }
                    a.suggestions = Default::default();
                    if a.full {
                        self.fullscreen(a)
                    } else if a.service_overlay() || a.page == Some(ADD) {
                        a.reset_surface()
                    } else {
                        set(self.ed[0], &a.tab().link.url);
                        set(self.ed[1], "")
                    }
                    focus = true
                }
                Event::Enter(e) => {
                    if composing(e) { continue; }
                    if e==self.ed[1] && a.organizer.as_ref().is_some_and(|m|matches!(m.mode,bookmark_manager::Mode::New|bookmark_manager::Mode::Rename)){
                        signal(Event::Key(Act::Organize(bookmark_manager::Cmd::SaveName)));continue
                    }
                    if e == self.ed[1]
                        && matches!(a.page, Some(GENERAL..=ABOUT))
                        && !a.filter.trim().is_empty()
                    {
                        if let Some(i) = a.setting_pick.take() {
                            if let Some(act) = SCENE.with(|sc| {
                                sc.borrow()
                                    .as_ref()
                                    .and_then(|s| s.setting_keys.get(i).map(|r| r.0))
                            }) {
                                signal(Event::Key(act));
                            }
                        }
                        continue;
                    }
                    let field = a.suggestions.field;
                    if e == self.suggestion_edit(field) && self.active_suggestions(a, field) {
                        if let Some(i) = a.suggestions.selected {
                            if let Some(choice) = self.pictured_suggestion(a, field, i) {
                                (save, focus) = self.open_suggestion(a, choice, SuggestWhere::Current);
                                if save { self.pending_save = false; a.save(); }
                                self.show(a, focus);
                            }
                            continue;
                        }
                    }
                    if e == self.ed[0] {
                        if let Some(page) = service_page(text(e).trim()) {
                            a.open_panel(page);
                            self.show(a, true);
                            a.save();
                            continue;
                        }
                    }
                    if e == self.ed[1] && matches!(a.page, Some(SETS | RULES)) {
                        signal(Event::Key(if a.page == Some(SETS) {
                            Act::SaveSet
                        } else {
                            Act::AddRule
                        }));
                        continue;
                    }
                    if e == self.ed[1]
                        && !a.filter.is_empty()
                        && matches!(a.page, Some(BOOK | HIST))
                    {
                        if a.page == Some(BOOK) {
                            if let Some(act) = SCENE.with(|s| {
                                s.borrow().as_ref().and_then(|s| s.bookmark_search_target)
                            }) {
                                signal(Event::Key(act));
                            }
                        } else if let Some((i, _)) = a.listed_links(HIST).first() {
                            signal(Event::Key(Act::Open(HIST, *i)));
                        }
                        continue;
                    }
                    if e == self.ed[1] && a.page == Some(TABS) {
                        if let Some(id) = SCENE.with(|sc|sc.borrow().as_ref().and_then(|s|s.finder_target)) {
                            signal(Event::Key(Act::FinderOpen(id)))
                        }
                        continue;
                    } else if (e == self.ed[1] || e == self.ed[2]) && a.page == Some(ADD) {
                        self.op(a, 19);
                        save = true;
                        focus = true
                    } else if e != self.ed[0] && !(e == self.ed[1] && SuggestField::Start.available(a)) {
                        // Do not interpret the main window's caption or a hidden service edit
                        // as a typed query when Enter is sent to the host.
                        continue;
                    } else if let Some(url) = dest(&text(e), a.prefs.v[0]) {
                        self.go(a, url);
                        focus = true;
                        save = true
                    } else {
                        a.note("Проверь адрес страницы")
                    }
                }
                Event::Change => {
                    if composing(self.ed[1]) { continue; }
                    if a.page==Some(BOOK) && a.organizer.is_some(){continue}
                    if SuggestField::Start.available(a) {
                        if GetFocus() != self.ed[1] {
                            continue;
                        }
                        a.suggest(SuggestField::Start, &text(self.ed[1]));
                    } else if matches!(
                        a.page,
                        Some(GENERAL..=ABOUT | BOOK | HIST | TABS | DOWNLOADS | READING)
                    ) {
                        a.filter = text(self.ed[1]).to_lowercase();
                        a.finder_pick = None;
                        a.setting_pick = None;
                        a.scroll = 0;
                    } else {
                        continue;
                    }
                }
                Event::Zoom(d) => {
                    let z = if d == 0 {
                        ZOOMS[a.prefs.v[19]]
                    } else {
                        (a.tab().zoom + d * 10).clamp(30, 400)
                    };
                    a.tabs[a.at].zoom = z;
                    save = true;
                    a.note(&format!("Масштаб: {z}%"))
                }
                Event::Tools => {
                    self.web.action(a.tab().id, 51);
                    continue;
                }
            }
            if save {
                self.pending_save = false;
                a.save()
            }
            self.show(a, focus);
        }
    }
}
#[link(name = "comctl32")]
extern "system" {
    fn SetWindowSubclass(
        h: H,
        proc: unsafe extern "system" fn(H, u32, H, H, usize, usize) -> H,
        id: usize,
        data: usize,
    ) -> i32;
    fn DefSubclassProc(h: H, m: u32, w: H, l: H) -> H;
}
thread_local! {static CUES:RefCell<[String;3]>=Default::default();}
#[derive(PartialEq, Eq)]
struct DomainHit {
    target: omnibox_readout::DomainTarget,
    box_dip: ui::R,
    edit_dip: ui::R,
    stamp: (u64, u64),
}
struct DomainPress { owner: H, hit: DomainHit, at: (i32, i32), moved: bool }
thread_local! { static DOMAIN_PRESS: RefCell<Option<DomainPress>> = const { RefCell::new(None) }; }
fn domain_modifiers() -> bool {
    unsafe { [16, 17, 18].iter().any(|&k| GetKeyState(k) < 0) }
}
unsafe fn domain_at(h: H, point: (i32, i32)) -> Option<DomainHit> {
    if GetFocus() == h || composing(h) || domain_modifiers() { return None; }
    SCENE.with(|sc| {
        let scene = sc.borrow();
        let scene = scene.as_ref()?;
        let input = scene.input?.0;
        let readout = scene.address_readout.as_ref()?;
        let target = readout.domain_target.as_ref()?;
        if !omnibox_readout::edit_hit(readout.origin_box, input, point, px) { return None; }
        let stamp = web::page_document_stamp(&target.page)?;
        Some(DomainHit { target: target.clone(), box_dip: readout.origin_box, edit_dip: input, stamp })
    })
}
fn domain_point(l: H) -> (i32, i32) { (l as i16 as i32, (l >> 16) as i16 as i32) }
// Native EDIT still owns focus, typing, selection, right click and IME.
// Consume only a real same-rect left press + release while idle.
unsafe extern "system" fn edit_proc(h: H, m: u32, w: H, l: H, i: usize, _data: usize) -> H {
    if i == 0 {
        match m {
            0x201 => if let Some(hit) = domain_at(h, domain_point(l)) {
                SetCapture(h);
                if GetCapture() == h {
                    DOMAIN_PRESS.with(|p| {
                        *p.borrow_mut() = Some(DomainPress { owner: h, hit, at: domain_point(l), moved: false });
                    });
                    return 0;
                }
            }
            0x203 if domain_at(h, domain_point(l)).is_some() => return 0, // Do not arm a second jump.
            0x200 => {
                let (x, y) = domain_point(l);
                DOMAIN_PRESS.with(|p| {
                    if let Some(s) = p.borrow_mut().as_mut().filter(|s| s.owner == h) {
                        let edge = px(5).max(1);
                        s.moved |= (x - s.at.0).abs() > edge || (y - s.at.1).abs() > edge;
                    }
                });
            }
            0x202 => {
                let press = DOMAIN_PRESS.with(|p| p.borrow_mut().take().filter(|s| s.owner == h));
                if let Some(press) = press {
                    let point = domain_point(l);
                    let edge = px(5).max(1);
                    let still_click = GetCapture() == h && !press.moved
                        && (point.0 - press.at.0).abs() <= edge && (point.1 - press.at.1).abs() <= edge
                        && domain_at(h, point).as_ref() == Some(&press.hit);
                    if GetCapture() == h { ReleaseCapture(); }
                    if still_click { signal(Event::OpenDomainRoot(press.hit.target, press.hit.stamp)); }
                    return 0;
                }
            }
            0x215 | 0x001f | 0x0007 | 0x0008 | 0x0082 | 0x10d => {
                let cancelled = DOMAIN_PRESS.with(|p| p.borrow_mut().take().is_some());
                if cancelled && m != 0x215 && GetCapture() == h { ReleaseCapture(); }
            }
            0x20 => { // WM_SETCURSOR: communicate the opted-in link.
                let mut pt = Point::default();
                if GetCursorPos(&mut pt) != 0 && ScreenToClient(h, &mut pt) != 0
                    && domain_at(h, (pt.x, pt.y)).is_some()
                {
                    SetCursor(LoadCursorW(0, 32649 as W));
                    return 1;
                }
            }
            _ => {}
        }
    }
    if i == 0 && m == 0x0007 { // WM_SETFOCUS: invalidate the idle projection immediately.
        let result = DefSubclassProc(h, m, w, l);
        InvalidateRect(h, std::ptr::null(), 1);
        return result;
    }
    if i == 0 && matches!(m, 0xf | 0x318)
        && !omnibox_readout::editable(GetFocus() == h, composing(h), false, false)
    {
        let idle = SCENE.with(|sc| {
            let sc = sc.borrow();
            let s = sc.as_ref()?;
            Some((s.input?, s.address_readout.clone()?))
        });
        if let Some((([x, y, _, _], fill, _), view)) = idle {
            let mut ps: Paint = std::mem::zeroed();
            let dc = if m == 0xf { BeginPaint(h, &mut ps) } else { w };
            if dc != 0 {
                let mut rc = Rect::default();
                GetClientRect(h, &mut rc);
                let state = SaveDC(dc);
                SetDCBrushColor(dc, rgb(fill));
                FillRect(dc, &rc, GetStockObject(18));
                SetBkMode(dc, 1);
                for ([left, top, width, height], label, size, weight, ink, center) in [
                    (view.origin_box, view.origin, 13, 600, view.origin_ink, false),
                    (view.title_box, view.title, 14, 400, view.title_ink, true),
                ] {
                    let area = [px(left - x), px(top - y), px(width), px(height)];
                    SelectObject(dc, font(size, weight));
                    if !graphics::label(dc, area, &label, ink, center) {
                        SetTextColor(dc, rgb(ink));
                        let mut rect = Rect { l: area[0], t: area[1], r: area[0] + area[2], b: area[1] + area[3] };
                        DrawTextW(dc, wide(&label).as_ptr(), -1, &mut rect,
                            4 | 0x20 | 0x800 | 0x8000 | u32::from(center));
                    }
                }
                RestoreDC(dc, state);
            }
            if m == 0xf { EndPaint(h, &ps); }
            return 0;
        }
    }
    if i == 0 && m == 0x202 { // WM_LBUTTONUP; preserve native EDIT selection.
        let result = DefSubclassProc(h, m, w, l);
        signal(Event::AddressQuick);
        return result;
    }
    if m == 0x10d { // WM_IME_STARTCOMPOSITION
        IME_EDIT.with(|tracked| tracked.set(h));
        signal(Event::ImeEdit(h));
    } else if matches!(m, 0x10e | 0x0008 | 0x0082) && composing(h) {
        // Let the native control commit/cancel its text before refreshing.
        let result = DefSubclassProc(h, m, w, l);
        IME_EDIT.with(|tracked| tracked.set(0));
        signal(Event::ImeEdit(h));
        return result;
    }
    if matches!(m, 0xf | 0x318) && GetWindowTextLengthW(h) == 0 {
        let reg = SCENE.with(|s| {
            s.borrow()
                .as_ref()
                .and_then(|s| [s.input, s.field, s.pin_name][i])
        });
        if let Some((_, bg, fg)) = reg {
            let mut ps: Paint = std::mem::zeroed();
            let dc = if m == 0xf { BeginPaint(h, &mut ps) } else { w };
            if dc != 0 {
                let mut r = Rect::default();
                GetClientRect(h, &mut r);
                let state = SaveDC(dc);
                SetDCBrushColor(dc, rgb(bg));
                FillRect(dc, &r, GetStockObject(18));
                SelectObject(dc, SendMessageW(h, 0x31, 0, 0));
                CUES.with(|c| {
                    graphics::label(
                        dc,
                        [px(2), 0, r.r - px(3), r.b],
                        &c.borrow()[i],
                        crate::motion::mix(bg, fg, 0.65),
                        false,
                    )
                });
                RestoreDC(dc, state);
            }
            if m == 0xf {
                EndPaint(h, &ps);
            }
            return 0;
        }
    }
    DefSubclassProc(h, m, w, l)
}
unsafe fn focus_edit(h: H) {
    focus(h)
}
struct SHBrowse;
impl SHBrowse {
    unsafe fn folder(h: H) -> Option<String> {
        Self::named(h, "Папка загрузок")
    }
    unsafe fn named(h: H, prompt: &str) -> Option<String> {
        #[repr(C)]
        struct Info {
            h: H,
            root: H,
            display: *mut u16,
            title: W,
            flags: u32,
            callback: H,
            param: H,
            img: i32,
        }
        #[link(name = "shell32")]
        extern "system" {
            fn SHBrowseForFolderW(p: *mut Info) -> H;
            fn SHGetPathFromIDListW(p: H, s: *mut u16) -> i32;
        }
        #[link(name = "ole32")]
        extern "system" {
            fn CoTaskMemFree(p: H);
        }
        let mut buf = [0u16; 512];
        let title = wide(prompt);
        let mut i = Info {
            h,
            root: 0,
            display: buf.as_mut_ptr(),
            title: title.as_ptr(),
            flags: 0x51,
            callback: 0,
            param: 0,
            img: 0,
        };
        let p = SHBrowseForFolderW(&mut i);
        if p == 0 {
            return None;
        }
        let ok = SHGetPathFromIDListW(p, buf.as_mut_ptr());
        CoTaskMemFree(p);
        (ok != 0).then(|| readw(buf.as_ptr()))
    }
}
#[path = "guide_native.rs"]
mod guide_native;
#[path = "group_native.rs"]
mod group_native;
pub(crate) fn guide_window_live(h:H)->bool{guide_native::live(h)}
pub unsafe fn start() {
    if !cfg!(feature = "preview") && !installed() {
        MessageBoxW(
            0,
            wide("Установите браузер через NOIVARD-Setup.exe.").as_ptr(),
            wide("NOIVARD Browser").as_ptr(),
            16,
        );
        return;
    }
    let since = Instant::now();
    if SetProcessDpiAwarenessContext(-4) == 0 {
        SetProcessDpiAwarenessContext(-2);
    }
    SCALE.with(|s| s.set(GetDpiForSystem().max(96) as i32));
    let inst = GetModuleHandleW(std::ptr::null());
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new(guide::FLAG)) {
        guide_native::run(inst);
        return;
    }
    let name = wide("NOIVARDWindow");
    let wc = Wc {
        style: 0,
        proc,
        cls: 0,
        win: 0,
        inst,
        icon: LoadIconW(inst, 1 as W),
        cursor: LoadCursorW(0, 32512 as W),
        bg: 0,
        menu: std::ptr::null(),
        name: name.as_ptr(),
    };
    RegisterClassW(&wc);
    let h = CreateWindowExW(
        0,
        name.as_ptr(),
        wide("NOIVARD").as_ptr(),
        // WS_POPUP | WS_CLIPCHILDREN | WS_THICKFRAME | WS_SYSMENU |
        // WS_MINIMIZEBOX | WS_MAXIMIZEBOX. No WS_CAPTION on activation.
        0x820f0000,
        0,
        0,
        px(1120),
        px(735),
        0,
        0,
        inst,
        0,
    );
    if h == 0 {
        return;
    }
    HOST.with(|s| s.set(h));
    SCALE.with(|s| s.set(GetDpiForWindow(h).max(96) as i32));
    let m = monitor(h).work;
    let w = px(1190).min(m.r - m.l);
    let b = px(770).min(m.b - m.t);
    SetWindowPos(h, 0, (m.l + m.r - w) / 2, (m.t + m.b - b) / 2, w, b, 0x24);
    let mut ed = [0; 3];
    for (i, e) in ed.iter_mut().enumerate() {
        *e = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            wide("").as_ptr(),
            0x40000080,
            0,
            0,
            1,
            1,
            h,
            101 + i as H,
            inst,
            0,
        );
        SetWindowSubclass(*e, edit_proc, i, 0);
        SendMessageW(*e, 0xc5, if i == 2 { 30 } else { 32767 }, 0);
    }
    ED.with(|v| v.set(ed));
    let private = std::env::args_os().any(|arg| arg == "--private");
    let Some(root) = std::env::var_os("LOCALAPPDATA") else {
        return;
    };
    let legacy = PathBuf::from(&root).join("ValeBrowser");
    let dir = if cfg!(feature = "preview") {
        PathBuf::from(&root).join("NOIVARD Studio").join("Preview")
    } else if legacy.join("profile.txt").exists() {
        legacy
    } else {
        PathBuf::from(root).join("NOIVARD Studio").join("Browser")
    };
    let _ = fs::create_dir_all(&dir);
    let loaded = Prefs::load(&dir).or_else(|e| {
        if !private && e.kind()==std::io::ErrorKind::InvalidData && recovery::repairable(&dir)
            && confirm(h,"Файл профиля повреждён. Сохранить его копию в папке профиля, восстановить вкладки и начать с настройками по умолчанию?") {
            recovery::repair(&dir)
        } else { Err(e) }
    });
    let Ok(mut prefs) = loaded else {
        MessageBoxW(
            h,
            wide("Не удалось прочитать профиль. Проверьте файлы и доступ к папке NOIVARD.")
                .as_ptr(),
            wide("NOIVARD").as_ptr(),
            16,
        );
        return;
    };
    if private {
        prefs.layout = None;
        prefs.tab_zoom.clear();
        prefs.tab_flags.clear();
        prefs.history.clear();
        prefs.session.clear();
        prefs.v[14] = 0;
        prefs.v[17] = 0;
        prefs.v[18] = 0;
    }
    let key = "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS";
    let old = std::env::var(key).unwrap_or_default();
    let args = cache::arguments(&old, prefs.v[48]);
    if old != args {
        if std::env::var_os(key).is_none() { guide_native::mark_app_cache_args(&args); }
        std::env::set_var(key, args);
    }
    let args: Vec<String> = std::env::args_os().skip(1).filter_map(|s| s.into_string().ok()).collect();
    let set_window = workspace_window::parse(&args);
    let Some(mut a) = restart::startup(h, prefs, private, dir, &args, set_window) else {
        DestroyWindow(h);
        return;
    };
    shield_updates::load_cached(&a.dir);
    if private {
        a.cache_info = "Приватное окно".into();
    }
    if let Some(url) = args.iter().find(|s| set_window.is_none() && web(s)) {
        let fresh = a.private
            || a.secondary
            || a.prefs.session.is_empty()
            || std::env::args_os().any(|arg| arg == "--new-window");
        a.startup_link(url, fresh);
    }
    restart::busy(h, a.private);
    now(&mut a);
    let mut f = Frame {
        site_pending: None,
        site_permission_read: None,
        site_sequence: 0,
        tab_history: None,
        history_seq: 0,
        translation: Default::default(),
        service: service_host::Panel::new(h, inst),
        utility_layer: service_host::UtilityLayer::new(h, inst),
        utility_timer: false,
        tips: tips::Tips::new(h),
        dividing: false,
        scroll_grab: None,
        scroll_target: None,
        h,
        ed,
        web: Engine::new(h),
        page_find: Default::default(),
        transfers: HashMap::new(),
        previous: Rect::default(),
        wasmax: false,
        field_mode: 1000,
        cache: cache::Worker::start(&a),
        cache_page: None,
        shield_revision: 0,
        shield_generation: 0,
        pending_save: false,
        migration_job: None,
        bookmark_job: None,
        checking: None,
        package: None,
        restarting: false,
        download: None,
        declined: String::new(),
        manual: false,
        next_check: Instant::now() + Duration::from_secs(5),
        dragging: None,
        pin_press: None,
        download_flyout: None,
        dropdown: None,
        animating: false,
        system_motion: {
            let mut on = 1;
            SystemParametersInfoW(0x1042, 0, &mut on, 0);
            on != 0
        },
    };
    f.show(&mut a, false);
    ShowWindow(h, 5);
    f.show(&mut a, true);
    a.timing = format!("{:.2} мс", since.elapsed().as_secs_f64() * 1000.);
    SetTimer(h, 1, 1000, 0);
    if a.ordinary.is_some() { a.save(); }
    if !a.home() {
        f.wake_layout(&mut a);
        f.show(&mut a, true)
    }
    if !private && !cfg!(feature = "preview") {
        update::cleanup()
    }
    f.run(&mut a);
    drop(f);
    DestroyWindow(h);
    SCENE.with(|s| s.borrow_mut().take());
}
fn installed() -> bool {
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(
            key: H,
            sub: W,
            name: W,
            flags: u32,
            kind: *mut u32,
            out: *mut u16,
            len: *mut u32,
        ) -> i32;
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let Some(local) = std::env::var_os("LOCALAPPDATA") else {
        return false;
    };
    let dir = PathBuf::from(local)
        .join("Programs")
        .join("NOIVARD Browser");
    let mut buf = [0u16; 1024];
    let mut len = 2048;
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\NOIVARDBrowser");
    let ok = unsafe {
        RegGetValueW(
            -2147483647,
            key.as_ptr(),
            wide("DisplayVersion").as_ptr(),
            2,
            std::ptr::null_mut(),
            buf.as_mut_ptr(),
            &mut len,
        )
    };
    ok == 0
        && unsafe { readw(buf.as_ptr()) } == update::VERSION
        && dir.join("Uninstall.exe").is_file()
        && exe
            .canonicalize()
            .ok()
            .is_some_and(|actual| dir.join("NOIVARD.exe").canonicalize().ok() == Some(actual))
}
