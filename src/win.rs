// Minimal Win32 bindings for 64-bit Windows. Native controls are confined to this UI thread.
#![allow(non_snake_case)]
use super::*;
#[path = "commands.rs"]
mod commands;
#[path = "graphics.rs"]
pub(super) mod graphics;
#[path = "popup.rs"]
pub(crate) mod popup;
#[path = "restart.rs"]
pub(super) mod restart;
#[path = "surface.rs"]
mod surface;
#[path = "tips.rs"]
mod tips;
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
    PrepareRestart(H, u32),
    Key(Act),
    Note(&'static str),
    Update(usize, Link, bool, bool),
    Busy(usize, bool),
    Crashed(usize, bool),
    Sound(usize, bool),
    PaneFocus(usize),
    Open(String, bool),
    SaveAs(usize, H, H, String, bool),
    Resize,
    Tick,
    Animate,
    NavState(usize, bool, bool),
    TabStripMenu,
    EditMenu(H),
    PageMenu(usize, web::context::Request),
    OpenAddressTab,
    Move,
    Click(i32, i32, u32),
    Wheel(i32),
    ScrollFrame,
    ScrollKey(i32),
    Enter(H),
    Esc,
    Change,
    Address,
    Favicon(usize, String, Vec<u8>),
    Arrow(H, i32),
    Blur(H),
    PickSuggestion(SuggestField, usize, bool),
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
 static FONTS:RefCell<HashMap<(i32,i32),H>>=RefCell::new(HashMap::new());
 static FULL:Cell<bool>=const{Cell::new(false)};static IGNORE:Cell<bool>=const{Cell::new(false)};
 static SUGGEST_EDIT:Cell<H>=const{Cell::new(0)};
}
pub fn signal(e: Event) {
    let posted = QUEUE.with(|q| {
        let mut queue = q.borrow_mut();
        if matches!(e, Event::Animate) && queue.iter().any(|v| matches!(v, Event::Animate)) {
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
    FONTS.with(|m| {
        *m.borrow_mut().entry((px(size), weight)).or_insert_with(|| {
            CreateFontW(
                -px(size),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                wide("Segoe UI").as_ptr(),
            )
        })
    })
}
unsafe fn draw_items(d: H, items: &[Item]) {
    SelectObject(d, GetStockObject(8));
    SelectObject(d, GetStockObject(18));
    SetBkMode(d, 1);
    for item in items {
        match item {
            Item::Backdrop([x, y, w, h], theme, light, style, path, tint) => surface::backdrop(
                d,
                [px(*x), px(*y), px(*w), px(*h)],
                *theme,
                *light,
                *style,
                path,
                *tint,
            ),
            Item::Clip([x, y, w, h]) => {
                SaveDC(d);
                IntersectClipRect(d, px(*x), px(*y), px(x + w), px(y + h));
            }
            Item::EndClip => {
                RestoreDC(d, -1);
            }
            Item::TabFace([x, y, w, h], col) => graphics::tab_face(
                d,
                [px(*x), px(*y), px(x + w) - px(*x), px(y + h) - px(*y)],
                *col,
            ),
            Item::Glyph(r, path, col) => graphics::glyph(d, r.map(px), path, *col),
            Item::Favicon(r, pic) => pic.draw(d, r.map(px)),
            Item::Image(r, name) => graphics::draw(d, name, r.map(px)),
            Item::Box([x, y, w, b], rad, col) => {
                SetDCBrushColor(d, rgb(*col));
                let rr = px(*rad * 2);
                if rr == 0 {
                    Rectangle(d, px(*x), px(*y), px(x + w) + 1, px(y + b) + 1);
                } else if !graphics::rounded(
                    d,
                    [px(*x), px(*y), px(x + w) - px(*x), px(y + b) - px(*y)],
                    px(*rad),
                    *col,
                ) {
                    RoundRect(d, px(*x), px(*y), px(x + w), px(y + b), rr, rr);
                }
            }
            Item::Text([x, y, w, b], v, z, wt, col, center) => {
                SelectObject(d, font(*z, *wt));
                if graphics::label(d, [px(*x), px(*y), px(*w), px(*b)], v, *col, *center) {
                    continue;
                }
                SetTextColor(d, rgb(*col));
                let mut area = Rect {
                    l: px(*x),
                    t: px(*y),
                    r: px(x + w),
                    b: px(y + b),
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
        surface::draw(d, s, r.r, top_only);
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
        0x84 => {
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
                    let mut rc = Rect::default();
                    GetClientRect(h, &mut rc);
                    surface::draw(w, s, rc.r, false);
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
        0x10 => signal(Event::Key(Act::Exit)),
        2 => PostQuitMessage(0),
        5 => signal(Event::Resize),
        3 => signal(Event::Move),
        0xa5 if w == 2 => signal(Event::TabStripMenu),
        0x113 if w == 3 => signal(Event::Animate),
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
pub unsafe fn shortcut(k: i32) -> Option<Event> {
    let shift = GetKeyState(16) < 0;
    let act = if GetKeyState(17) < 0 {
        match k {
            65 if shift => Act::Panel(TABS),
            46 if shift => Act::Panel(PRIV),
            76 if shift => Act::SaveArticle,
            76 | 75 => return Some(Event::Loc),
            84 if shift => Act::Do(3),
            84 => Act::New,
            87 if shift => Act::Exit,
            87 => Act::Close(usize::MAX),
            78 => Act::Do(if shift { 2 } else { 1 }),
            33 if shift => Act::Move(-1),
            34 if shift => Act::Move(1),
            33 => Act::Tab(usize::MAX - 1),
            34 => Act::Tab(usize::MAX),
            9 => Act::Tab(if shift { usize::MAX - 1 } else { usize::MAX }),
            57 => Act::Tab(usize::MAX - 2),
            49..=56 => Act::Tab(k as usize - 49),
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
pub unsafe fn pump(keys: bool) -> bool {
    let mut m = Msg::default();
    if GetMessageW(&mut m, 0, 0, 0) <= 0 {
        PostQuitMessage(0);
        return false;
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
            if matches!(m.m, 0x100 | 0x104) && m.w == 13 && GetKeyState(18) < 0 {
                signal(Event::OpenAddressTab);
                return true;
            }
        }
    }
    if keys
        && matches!(m.m, 0x100 | 0x104)
        && (ED.with(Cell::get).contains(&m.hw) || HOST.with(Cell::get) == m.hw)
    {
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
    let caption = wide(if save {
        "NOIVARD — Сохранить файл"
    } else {
        "NOIVARD — Открыть файл"
    });
    f.caption = caption.as_ptr();
    f.flags = 0x80808 | if save { 2 } else { 0x1000 };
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
        if let Some([x, y, w, height]) = rect {
            p = Point {
                x: px(x + w - (w * 39 / 100).clamp(170, 254) - 14),
                y: px(y + height / 2 + 16),
            };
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
struct Frame {
    tips: tips::Tips,
    dividing: bool,
    scroll_grab: Option<i32>,
    scroll_target: Option<usize>,
    h: H,
    ed: [H; 3],
    transfers: HashMap<u64, web::Operation>,
    web: Engine,
    previous: Rect,
    wasmax: bool,
    field_mode: usize,
    cache: Option<cache::Worker>,
    cache_page: Option<usize>,
    pending_save: bool,
    checking: Option<update::Check>,
    package: Option<update::Pending>,
    restarting: bool,
    download: Option<update::Download>,
    declined: String,
    manual: bool,
    next_check: Instant,
    dragging: Option<usize>,
    pin_press: Option<(usize, i32, i32)>,
    dropdown: Option<popup::Dropdown>,
    animating: bool,
    system_motion: bool,
}
impl Frame {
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
        if !a.home() && a.page.is_none() {
            rc.b = px(scene.header.1);
        }
        DRAG.with(|d| d.set(scene.drag));
        if !self.animating {
            self.tips.sync(a, &scene);
        }
        SCENE.with(|s| s.replace(Some(scene)));
        if rc.b > 0 {
            InvalidateRect(self.h, &rc, 0);
        }
    }
    fn cache_task(&self, task: cache::Task) {
        if let Some(c) = &self.cache {
            let _ = c.tx.send(task);
        }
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
        a.updating = self.package.is_some() || self.download.is_some();
        if a.page != self.cache_page {
            self.cache_page = a.page;
            if matches!(a.page, Some(SMART | PRIV)) {
                self.cache_task(cache::Task::Measure);
            }
        }
        popup::LIGHT.with(|v| v.set(a.prefs.v[5] != 0));
        if IsIconic(self.h) != 0 {
            return;
        }
        let mut r = Rect::default();
        GetClientRect(self.h, &mut r);
        if r.r < 1 || r.b < 1 {
            return;
        }
        let (w, h) = (dp(r.r), dp(r.b));
        if a.rail(w) > 0 {
            a.rail_start = a.rail_offset(w, h);
            a.rail_anchor = a.tab().id
        }
        a.tab_blocked = web::blocked(a.tab().id);
        if a.page == Some(SHIELD) {
            a.report = web::report(a.tab().id)
        } else {
            a.report.clear()
        }
        if a.rail(w) == 0 {
            a.fit_tabs(w, h);
        }
        if !a.home() {
            a.customize = false;
            a.pin_drag = None;
        }
        a.address_focus = GetFocus() == self.ed[0];
        let enabled = a.prefs.v[39] != 0 && self.system_motion;
        popup::ANIMATE.with(|v| v.set(enabled));
        a.finder_focus = GetFocus() == self.ed[1] || (activate && a.home() && !a.customize);
        a.sync_motion(w, h, enabled);
        self.animation_clock(a);
        a.blocked = web::count();
        let scene = render(a, w, h);
        self.tips.sync(a, &scene);
        a.scroll = a.scroll.min(scene.maxscroll);
        DRAG.with(|d| d.set(scene.drag));
        let field = a.suggestions.field;
        let edit = self.suggestion_edit(field);
        let anchor =
            (!activate && GetFocus() == edit && field.available(a) && a.suggestions.from(field))
                .then(|| scene.suggestion_anchor(field))
                .flatten();
        if anchor.is_none() {
            a.suggestions = Default::default();
        }
        popup::Dropdown::sync(&mut self.dropdown, self.h, a, anchor);
        SUGGEST_EDIT.with(|h| h.set(if self.dropdown.is_some() { edit } else { 0 }));
        let regions = [scene.input, scene.field, scene.pin_name];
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
                let mode = if i == 0 { 100 } else { a.page.unwrap_or(101) };
                let cue = if i == 0 {
                    "Поиск или адрес сайта".into()
                } else if mode <= ABOUT {
                    "Поиск по всем настройкам".into()
                } else if i == 2 {
                    "Название (необязательно)".into()
                } else if mode == ADD {
                    "example.org".into()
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
                    set(e, "");
                    self.field_mode = mode
                }
                if i == 0 && (activate || GetFocus() != e) {
                    set(e, &a.tab().link.url);
                }
                CUES.with(|c| c.borrow_mut()[i] = cue);
                SendMessageW(
                    e,
                    0x30,
                    font(
                        if i == 0 {
                            14
                        } else if mode == 101 {
                            16
                        } else {
                            14
                        },
                        400,
                    ),
                    0,
                );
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
        self.web.layout(a, r, activate);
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
            && field.available(a)
            && a.suggestions.from(field)
    }
    unsafe fn go(&mut self, a: &mut App, url: String) {
        a.suggestions = Default::default();
        if !web(&url) || !self.ensure(a) {
            return;
        }
        if self.web.navigate(a.tab().id, &url) {
            a.page = None;
            let t = &mut a.tabs[a.at];
            t.live = true;
            t.crashed = false;
            t.busy = true;
            t.link = Link::new(host(&url).unwrap_or("Сайт"), &url);
            set(self.ed[1], "");
        } else {
            a.note("Сайт не открылся")
        }
    }
    unsafe fn wake(&mut self, a: &mut App) {
        if !a.tab().live && !a.tab().crashed && web(&a.tab().link.url) {
            self.go(a, a.tab().link.url.clone());
            if !a.tab().live {
                a.add(Link::new("Новая вкладка", ""), true)
            }
        }
    }
    unsafe fn wake_layout(&mut self, a: &mut App) {
        self.wake(a);
        let Some(ids) = a.split.filter(|pair| pair.contains(&a.tab().id)) else {
            return;
        };
        let other = if ids[0] == a.tab().id { ids[1] } else { ids[0] };
        if let Some(i) = a
            .tabs
            .iter()
            .position(|t| t.id == other && !t.live && !t.crashed)
        {
            let url = a.tabs[i].link.url.clone();
            if self.web.create(other, a) && self.web.navigate(other, &url) {
                a.tabs[i].live = true;
                a.tabs[i].busy = true;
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
        let mut n = 0;
        for (i, t) in a.tabs.iter_mut().enumerate() {
            if i != a.at
                && !a.split.is_some_and(|pair| pair.contains(&t.id))
                && t.live
                && !t.pinned
                && !t.busy
                && !(t.playing && a.prefs.v[13] > 0)
                && !a.downloads.iter().any(|e| e.tab == t.id && e.active())
                && (force || t.sleepy(&a.prefs))
            {
                self.web.remove(t.id);
                t.live = false;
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
    unsafe fn tab_menu(&mut self, a: &mut App, i: usize) {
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
                i > 0 && a.tabs[i - 1].pinned == tab.pinned,
            ),
            (
                8,
                "Переместить вправо",
                a.tabs.get(i + 1).is_some_and(|v| v.pinned == tab.pinned),
            ),
            (-1, "", false),
            (9, "Закрыть вкладку", true),
            (
                10,
                "Закрыть остальные",
                a.tabs.iter().any(|t| t.id != id && !t.pinned),
            ),
            (
                11,
                "Закрыть вкладки справа",
                a.tabs.iter().skip(i + 1).any(|t| !t.pinned),
            ),
            (12, "Вернуть вкладку\tCtrl+Shift+T", !a.closed.is_empty()),
            (14, "Закрыть дубликаты", !a.duplicates(i).is_empty()),
        ] {
            let mut entry = Entry::new(label, command);
            entry.enabled = enabled;
            rows.push(entry);
        }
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
                a.add(link, true);
                if k == 1 {
                    a.tabs[a.at].zoom = zoom;
                    a.tabs[a.at].muted = muted;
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
            7 => a.move_tab(i, i.saturating_sub(1)),
            8 => a.move_tab(i, i + 1),
            9 => signal(Event::Key(Act::Close(i))),
            k @ (10..=11 | 14) => {
                let closing = if k == 14 {
                    a.duplicates(i)
                } else {
                    a.bulk_close_targets(i, k == 11)
                };
                let active = a.tab().id;
                if !closing.is_empty()
                    && confirm(
                        self.h,
                        if k == 14 {
                            "Закрыть вкладки с одинаковым адресом? Несохранённые формы могут пропасть."
                        } else if self.transfers.is_empty() {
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
                    self.wake_layout(a);
                }
            }
            12 => signal(Event::Key(Act::Do(3))),
            _ => {}
        }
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
            8 => signal(Event::OpenAddressTab),
            9 => signal(Event::Key(Act::CopyClean)),
            _ => {}
        }
    }
    unsafe fn browser_menu(&mut self, a: &mut App) {
        popup::LIGHT.with(|v| v.set(a.prefs.v[5] != 0));
        let zoom = format!("Масштаб  {}%\tCtrl+0", a.tab().zoom);
        let opts = [
            ("Новая вкладка\tCtrl+T", Act::New),
            ("Новое окно\tCtrl+N", Act::Do(1)),
            ("Приватное окно\tCtrl+Shift+N", Act::Do(2)),
            ("Вернуть вкладку\tCtrl+Shift+T", Act::Do(3)),
            ("", Act::Do(99)),
            ("Две страницы рядом\tF8", Act::Split(None)),
            ("Вертикальные вкладки\tF9", Act::Set(VERTICAL)),
            ("Сохранить набор вкладок\tCtrl+Shift+D", Act::SaveSet),
            ("Наборы вкладок", Act::Panel(SETS)),
            ("Поиск по вкладкам\tCtrl+Shift+A", Act::Panel(TABS)),
            ("Читать позже\tCtrl+Shift+L", Act::SaveArticle),
            ("Список чтения", Act::Panel(READING)),
            ("Копировать ссылку без меток\tCtrl+Shift+C", Act::CopyClean),
            ("История\tCtrl+H", Act::Panel(HIST)),
            ("Загрузки\tCtrl+J", Act::Do(6)),
            ("Закладки\tCtrl+B", Act::Panel(BOOK)),
            (
                if a.prefs.v[10] == 0 {
                    "Показать панель закладок\tCtrl+Shift+B"
                } else {
                    "Скрыть панель закладок\tCtrl+Shift+B"
                },
                Act::Set(10),
            ),
            ("", Act::Do(99)),
            (zoom.as_str(), Act::Do(23)),
            ("Увеличить\tCtrl++", Act::Do(24)),
            ("Уменьшить\tCtrl+−", Act::Do(25)),
            ("Полный экран\tF11", Act::Do(5)),
            ("Печать\tCtrl+P", Act::Do(4)),
            ("Снимок страницы\tCtrl+Shift+S", Act::Do(7)),
            ("", Act::Do(99)),
            ("Настройки\tCtrl+,", Act::Panel(GENERAL)),
            ("Производительность", Act::Panel(SMART)),
            ("О NOIVARD и обновления", Act::Panel(ABOUT)),
            ("Выход", Act::Exit),
        ];
        use popup::Entry;
        let row = |i: usize| Entry::new(opts[i].0, i as i32);
        let group = |label: &str, ids: &[usize]| {
            let mut parent = Entry::new(label, -1);
            parent.children = ids.iter().map(|&i| row(i)).collect();
            parent
        };
        let mut entries = vec![
            row(0),
            row(1),
            row(2),
            row(3),
            row(4),
            group("Вкладки и наборы", &[9, 5, 6, 7, 8]),
            row(13),
            row(14),
            row(15),
            row(11),
            row(4),
            group(&format!("Масштаб   {}%", a.tab().zoom), &[18, 19, 20, 21]),
            group("Действия со страницей", &[10, 12, 16, 22, 23]),
            row(4),
            row(25),
            row(26),
            row(27),
            row(28),
        ];
        entries[3].enabled = !a.closed.is_empty();
        let mut rect = Rect::default();
        GetClientRect(self.h, &mut rect);
        let mut at = Point {
            x: rect.r - px(15),
            y: px(a.top() - 4 - if a.prefs.v[10] > 0 { 30 } else { 0 }),
        };
        ClientToScreen(self.h, &mut at);
        let choice = popup::tree(self.h, &entries, at);
        if let Some((_, act)) = opts.get(choice as usize) {
            signal(Event::Key(*act))
        }
    }
    unsafe fn op(&mut self, a: &mut App, k: usize) {
        let h = self.h;
        let id = a.tab().id;
        match k {
            0 => signal(Event::Key(Act::New)),
            1 | 2 => {
                if let Ok(exe) = std::env::current_exe() {
                    let mut cmd = std::process::Command::new(exe);
                    if k == 2 || a.private {
                        cmd.arg("--private");
                    } else {
                        cmd.arg("--new-window");
                    }
                    let _ = cmd.spawn();
                }
                a.page = None
            }
            3 => {
                if a.reopen() {
                    self.wake(a)
                } else {
                    a.note("Нет закрытых вкладок")
                }
            }
            4 | 5 | 7 => {
                a.page = None;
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
                if a.page == Some(DOWNLOADS) {
                    a.page = None
                } else {
                    a.open_panel(DOWNLOADS)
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
                    a.prefs.history.clear();
                    a.closed.clear();

                    a.filter.clear();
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
            12 => self.unload(a, true),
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
                if let Some(path) = dialog(h, true, "Bookmarks.html", "html") {
                    if fs::write(path, export(&a.prefs.stars)).is_ok() {
                        a.note("Закладки сохранены")
                    } else {
                        a.note("Ошибка записи")
                    }
                }
            }
            16 => {
                if let Some(path) = dialog(h, false, "", "html") {
                    if fs::metadata(&path).is_ok_and(|x| x.len() < 16_000_000) {
                        if let Ok(s) = fs::read_to_string(path) {
                            let n = import(&mut a.prefs.stars, &s);
                            a.note(&format!("Добавлено закладок: {n}"));
                            return;
                        }
                    }
                    a.note("Ожидается HTML в UTF-8 до 16 МБ")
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
            26 => {
                if a.page == Some(SHIELD) {
                    a.page = None
                } else {
                    a.open_panel(SHIELD)
                }
            }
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
                if !open_system(h, "ms-settings:defaultapps") {
                    a.note("Откройте приложения по умолчанию в параметрах Windows")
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
            33 => signal(Event::Open(update::LATEST.into(), true)),
            21 => self.browser_menu(a),
            22 => signal(Event::Open(
                "https://github.com/ABambony/noivard-browser".into(),
                true,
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
                    a.page = None
                }
                set(self.ed[1], "");
            }
            _ => {}
        }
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
        a.page == Some(DOWNLOADS)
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
                    | Act::Panel(_)
                    | Act::Home
                    | Act::Tab(_)
                    | Act::Split(_)
                    | Act::Set(VERTICAL)
            )
        {
            self.fullscreen(a)
        }
        match act {
            Act::SaveArticle
            | Act::Mark(..)
            | Act::RemoveArticle(_)
            | Act::Article(_)
            | Act::SaveSet
            | Act::RemoveSet(_)
            | Act::RestoreSet(_) => self.library_action(a, act),
            Act::ToggleShield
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
            Act::AddressFocus => focus(self.ed[0]),
            Act::ClearAddress => {
                set(self.ed[0], "");
                focus(self.ed[0]);
            }
            Act::Mute(i) => {
                if let Some(t) = a.tabs.get_mut(i) {
                    t.muted = !t.muted;
                }
            }
            Act::Move(d) => {
                let at = a.at;
                a.move_tab(at, at.saturating_add_signed(d as isize));
            }
            Act::SwitchEngine => {
                let k = choose(h, &ENGINES, Some((usize::MAX, a.prefs.v[0])));
                if k >= 0 {
                    a.prefs.v[0] = k as usize
                }
            }
            Act::Suggest(i) => {
                let choices = std::mem::take(&mut a.suggestions);
                if let Some(choice) = choices.list.get(i) {
                    if let Some(idx) = choice
                        .tab
                        .and_then(|id| a.tabs.iter().position(|t| t.id == id))
                    {
                        a.select(idx);
                        self.wake(a)
                    } else {
                        self.go(a, choice.link.url.clone())
                    }
                }
            }
            Act::Transfer(id, cmd) => self.transfer(a, id, cmd),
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
                let n = a.tabs.len();
                a.select(if i == usize::MAX {
                    (a.at + 1) % n
                } else if i == usize::MAX - 1 {
                    (a.at + n - 1) % n
                } else {
                    i.min(n - 1)
                });
                self.wake_layout(a)
            }
            Act::New => {
                a.add(Link::new("Новая вкладка", ""), true);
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
                    let t = a.tabs.remove(i);
                    if a.split.is_some_and(|pair| pair.contains(&t.id)) {
                        a.split = None
                    }
                    self.web.remove(t.id);
                    a.remember_closed(i, t);
                    if a.tabs.is_empty() {
                        set(self.ed[1], "");
                        a.add(Link::new("Новая вкладка", ""), true)
                    } else {
                        a.select(if i < a.at {
                            a.at - 1
                        } else {
                            a.at.min(a.tabs.len() - 1)
                        });
                        self.wake(a)
                    }
                }
            }
            Act::Dismiss | Act::Back if a.page == Some(ADD) && a.from == Some(BOOK) => {
                a.open_panel(BOOK)
            }
            Act::Dismiss => {
                a.page = None;
                a.from = None;
            }
            Act::Panel(i) => {
                if a.page == Some(i) && i == MENU {
                    a.page = None
                } else {
                    a.open_panel(i);
                    self.field_mode = 1000
                }
            }
            Act::Home => {
                if a.prefs.v[4] == 1 {
                    self.go(a, a.prefs.home.clone())
                } else if !a.home() {
                    a.add(Link::new("Новая вкладка", ""), true)
                }
            }
            Act::Back if a.page.is_some() => a.page = None,
            Act::Reload if a.tab().crashed => self.op(a, 29),
            Act::Back | Act::Forward | Act::Reload => {
                if a.tab().live {
                    a.page = None;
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
            Act::Star => {
                if a.tab().live {
                    a.prefs.star(a.tab().link.clone())
                }
            }
            Act::Customize => {
                a.customize = !a.customize;
            }
            Act::Style(i, v) => {
                a.prefs.v[i] = v;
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
                    a.scroll = 0;
                    set(self.ed[1], "");
                }
                focus(self.ed[1]);
            }
            Act::SortLinks(page) => {
                let slot = &mut a.link_sort[page - BOOK];
                let v = choose(
                    h,
                    &["Сначала новые", "По названию", "По сайту"],
                    Some((usize::MAX, *slot)),
                );
                if v >= 0 {
                    *slot = v as usize;
                    a.scroll = 0;
                }
            }
            Act::TransferFilter => {
                let v = choose(
                    h,
                    &downloads::FILTERS,
                    Some((usize::MAX, a.transfer_filter)),
                );
                if v >= 0 {
                    a.transfer_filter = v as usize;
                    a.scroll = 0;
                }
            }
            Act::Bookmark(idx) => {
                let old = match idx {
                    Some(i) => {
                        let Some(l) = a.prefs.stars.get(i) else {
                            return true;
                        };
                        Some(l.clone())
                    }
                    None => None,
                };
                a.open_panel(ADD);
                a.from = Some(BOOK);
                a.bookmark_edit = old;
                self.field_mode = 1000;
            }
            Act::SaveVisit(i) => {
                if let Some(l) = a.prefs.history.get(i).cloned() {
                    let had = a.prefs.stars.iter().any(|b| b.url == l.url);
                    a.prefs.star(l);
                    a.note(if had {
                        "Закладка удалена"
                    } else {
                        "Добавлено в закладки"
                    });
                }
            }
            Act::CopyLink(page, i) => {
                let list = if page == BOOK {
                    &a.prefs.stars
                } else {
                    &a.prefs.history
                };
                if let Some(l) = list.get(i) {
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
                        self.go(a, url)
                    }
                }
            }
            Act::Set(i) => {
                popup::LIGHT.with(|v| v.set(a.prefs.v[5] != 0));
                let opts = OPTS[i].2;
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
        SCENE.with(|s| s.replace(Some(scene)));
        InvalidateRect(self.h, std::ptr::null(), 0);
    }
    unsafe fn run(&mut self, a: &mut App) {
        loop {
            let next = QUEUE.with(|q| q.borrow_mut().pop_front());
            let Some(e) = next else {
                if !pump(true) {
                    break;
                }
                continue;
            };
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
                Event::NavState(id, back, fwd) => {
                    if let Some(t) = a.tabs.iter_mut().find(|t| t.id == id && t.live) {
                        t.can_back = back;
                        t.can_forward = fwd;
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
                        let cmd = popup::tree(self.h, &request.entries, pos);
                        request.choose(cmd);
                    }
                    continue;
                }
                Event::EditMenu(e) => {
                    a.suggestions = Default::default();
                    self.dropdown = None;
                    SUGGEST_EDIT.with(|h| h.set(0));
                    self.edit_menu(a, e);
                    continue;
                }
                Event::OpenAddressTab => {
                    let target = self
                        .active_suggestions(a, SuggestField::Address)
                        .then_some(a.suggestions.selected)
                        .flatten()
                        .and_then(|i| a.suggestions.list.get(i))
                        .map(|s| s.link.url.clone())
                        .or_else(|| dest(&text(self.ed[0]), a.prefs.v[0]));
                    if let Some(url) = target {
                        signal(Event::Open(url, true));
                    }
                    continue;
                }
                Event::PaneFocus(id) => {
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
                    if self.dropdown.is_none() {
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
                Event::Sound(id, play) => {
                    if let Some(t) = a.tabs.iter_mut().find(|t| t.id == id && t.live) {
                        t.playing = play
                    }
                }
                Event::Busy(id, b) => {
                    if let Some(t) = a.tabs.iter_mut().find(|t| t.id == id && t.live) {
                        t.busy = b
                    }
                }
                Event::Open(u, select) => {
                    a.suggestions = Default::default();
                    a.add(Link::new(host(&u).unwrap_or("Сайт"), &u), select);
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
                    if let Some(t) = a.tabs.iter_mut().find(|t| t.id == id && t.live) {
                        if t.link != l && !a.private {
                            self.pending_save = true;
                        }
                        t.link = l.clone();
                        if done {
                            t.busy = false;
                            if ok && !a.private {
                                a.prefs.visit(l);
                                save = true
                            }
                        }
                    }
                }
                Event::SaveAs(tab, p, d, s, ask) => {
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
                    let close_last = matches!(act, Act::Close(0 | usize::MAX))
                        && a.tabs.len() == 1
                        && a.prefs.v[3] == 0;
                    a.motion.clock();
                    a.motion.press(act);
                    self.dropdown = None;
                    if !matches!(act, Act::Suggest(_)) {
                        a.suggestions = Default::default()
                    }
                    if !self.action(a, act) {
                        break;
                    }
                    focus = !matches!(
                        act,
                        Act::AddressFocus
                            | Act::ClearAddress
                            | Act::Transfer(..)
                            | Act::ClearFilter
                            | Act::FocusFilter
                            | Act::SortLinks(_)
                            | Act::TransferFilter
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
                                | Act::ClearAddress
                                | Act::Transfer(..)
                                | Act::ClearFilter
                                | Act::FocusFilter
                                | Act::SortLinks(_)
                                | Act::TransferFilter
                                | Act::CopyPath(_)
                                | Act::CopyLink(..)
                                | Act::RailScroll(_)
                                | Act::CopyClean
                                | Act::CopyAddress
                                | Act::Collapse
                                | Act::Do(6 | 26)
                                | Act::Min
                                | Act::Max
                                | Act::Exit
                                | Act::Panel(_)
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
                        let dest = if a.rail(dp(rect.r)) == 0 {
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
                        if dp(pt.x - rc.l) < a.rail(dp(rc.r - rc.l)) && dp(pt.y - rc.t) > a.top() {
                            signal(Event::Key(Act::RailScroll(d * 2)));
                        } else if dp(pt.y - rc.t) < 40 {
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
                                        signal(Event::Open(l.url.clone(), GetKeyState(16) < 0));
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
                        match act {
                            Act::CopyAddress => signal(Event::Key(Act::CopyClean)),
                            Act::AddressFocus | Act::ClearAddress => {
                                signal(Event::EditMenu(self.ed[0]))
                            }
                            Act::Tab(i) | Act::Close(i) | Act::Mute(i) if i < a.tabs.len() => {
                                if m == 0x207 {
                                    signal(Event::Key(Act::Close(i)));
                                    continue;
                                }
                                self.tab_menu(a, i);
                                save = true;
                            }
                            Act::Panel(READING) => signal(Event::Key(Act::SaveArticle)),
                            Act::Do(26) => {
                                match menu(
                                    self.h,
                                    &[
                                        "Копировать ссылку без меток",
                                        "Копировать исходную ссылку",
                                        "Свой фильтр",
                                    ],
                                ) {
                                    0 => signal(Event::Key(Act::CopyClean)),
                                    1 => signal(Event::Key(Act::CopyAddress)),
                                    2 => signal(Event::Key(Act::Panel(RULES))),
                                    _ => {}
                                }
                            }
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
                                    let list = if p == BOOK {
                                        &a.prefs.stars
                                    } else {
                                        &a.prefs.history
                                    };
                                    if let Some(l) = list.get(i).cloned() {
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
                                    let list = if p == BOOK {
                                        &a.prefs.stars
                                    } else if p == ADD {
                                        &a.prefs.pins
                                    } else {
                                        &a.prefs.history
                                    };
                                    if let Some(l) = list.get(i) {
                                        signal(Event::Open(l.url.clone(), false))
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
                    restart::busy(self.h, a.private || !self.transfers.is_empty());
                    let changed = self.poll_cache(a)
                        | self.poll(a)
                        | transfers_changed
                        | (a.tab_blocked != web::blocked(a.tab().id));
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
                        a.notice.clear()
                    }
                }
                Event::Loc => {
                    if a.full {
                        self.fullscreen(a);
                        self.show(a, false)
                    }
                    focus_edit(self.ed[0]);
                    continue;
                }
                Event::Address => {
                    if GetFocus() != self.ed[0] {
                        continue;
                    }
                    a.page = None;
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
                Event::PickSuggestion(field, index, background) => {
                    if !self.active_suggestions(a, field) {
                        continue;
                    }
                    let Some(choice) = a.suggestions.list.get(index) else {
                        continue;
                    };
                    signal(if background {
                        Event::Open(choice.link.url.clone(), false)
                    } else {
                        Event::Key(Act::Suggest(index))
                    });
                    continue;
                }
                Event::Esc => {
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
                    } else if a.page.is_some() {
                        a.page = None
                    } else {
                        set(self.ed[0], &a.tab().link.url);
                        set(self.ed[1], "")
                    }
                    focus = true
                }
                Event::Enter(e) => {
                    let field = a.suggestions.field;
                    if e == self.suggestion_edit(field) && self.active_suggestions(a, field) {
                        if let Some(i) = a.suggestions.selected {
                            signal(Event::Key(Act::Suggest(i)));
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
                        let page = a.page.unwrap();
                        if let Some((i, _)) = a.listed_links(page).first() {
                            signal(Event::Key(Act::Open(page, *i)));
                        }
                        continue;
                    }
                    if e == self.ed[1] && a.page == Some(TABS) {
                        if let Some((i, _)) = a.matching_tabs().nth(a.scroll / 54) {
                            signal(Event::Key(Act::Tab(i)))
                        }
                        continue;
                    } else if (e == self.ed[1] || e == self.ed[2]) && a.page == Some(ADD) {
                        self.op(a, 19);
                        save = true;
                        focus = true
                    } else if e == self.ed[1] && a.page.is_some() {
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
// Native cue banners have a fixed low-contrast colour in dark mode. Keep
// all actual editing, IME, selection and accessibility on the EDIT control.
unsafe extern "system" fn edit_proc(h: H, m: u32, w: H, l: H, i: usize, _data: usize) -> H {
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
        let title = wide("Папка загрузок");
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
    let Ok(mut prefs) = Prefs::load(&dir) else {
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
        std::env::set_var(key, args);
    }
    let mut a = restart::startup(prefs, private, dir);
    if private {
        a.cache_info = "Приватное окно".into();
    }
    if let Some(url) = std::env::args_os()
        .skip(1)
        .filter_map(|s| s.into_string().ok())
        .find(|s| web(s))
    {
        let fresh = a.private
            || a.secondary
            || a.prefs.session.is_empty()
            || std::env::args_os().any(|arg| arg == "--new-window");
        a.startup_link(&url, fresh);
    }
    restart::busy(h, a.private);
    now(&mut a);
    let mut f = Frame {
        tips: tips::Tips::new(h),
        dividing: false,
        scroll_grab: None,
        scroll_target: None,
        h,
        ed,
        web: Engine::new(h),
        transfers: HashMap::new(),
        previous: Rect::default(),
        wasmax: false,
        field_mode: 1000,
        cache: cache::Worker::start(&a),
        cache_page: None,
        pending_save: false,
        checking: None,
        package: None,
        restarting: false,
        download: None,
        declined: String::new(),
        manual: false,
        next_check: Instant::now() + Duration::from_secs(5),
        dragging: None,
        pin_press: None,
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
