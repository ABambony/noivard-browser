//! Browser-owned native surfaces. The web controller never owns the service UI.
//! A disabled page host is still drawn; its descendants can't consume clicks or
//! retain keyboard focus underneath an open service window.
use super::*;

#[link(name = "user32")]
extern "system" {
    fn EnableWindow(window: H, enabled: i32) -> i32;
    fn IsWindowEnabled(window: H) -> i32;
    fn IsChild(parent: H, child: H) -> i32;
    fn MapWindowPoints(from: H, to: H, point: *mut Point, count: u32) -> i32;
    fn SetWindowRgn(window: H, region: H, redraw: i32) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn CreateRoundRectRgn(l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> H;
}

pub(crate) struct WebHost {
    pub(crate) window: H,
    bounds: Option<[i32; 4]>,
}
impl WebHost {
    pub(crate) unsafe fn new(parent: H) -> Option<Self> {
        let window = CreateWindowExW(
            0,
            wide("STATIC").as_ptr(),
            wide("NOIVARD Web").as_ptr(),
            0x46000000, // WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN
            0,
            0,
            1,
            1,
            parent,
            0,
            GetModuleHandleW(std::ptr::null()),
            0,
        );
        (window != 0).then(|| Self {
            window,
            bounds: None,
        })
    }
    pub(crate) unsafe fn contains(&self, hwnd: H) -> bool {
        self.window == hwnd || IsChild(self.window, hwnd) != 0
    }
    pub(crate) unsafe fn layout(&mut self, bounds: Rect, interactive: bool) -> (Rect, bool) {
        let b = [
            bounds.l,
            bounds.t,
            (bounds.r - bounds.l).max(1),
            (bounds.b - bounds.t).max(1),
        ];
        let changed = self.bounds != Some(b);
        if changed {
            SetWindowPos(self.window, 0, b[0], b[1], b[2], b[3], 0x14); // no focus or z-order change
            self.bounds = Some(b);
        }
        if (IsWindowEnabled(self.window) != 0) != interactive {
            EnableWindow(self.window, i32::from(interactive));
        }
        (
            Rect {
                l: 0,
                t: 0,
                r: b[2],
                b: b[3],
            },
            changed,
        )
    }
    pub(crate) unsafe fn show(&self, visible: bool) {
        ShowWindow(self.window, if visible { 8 } else { 0 }); // show without activating
    }
}
impl Drop for WebHost {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.window);
        }
    }
}

pub(super) struct Panel {
    window: H,
    geometry: Option<[i32; 5]>,
}
impl Panel {
    pub(super) unsafe fn new(parent: H, inst: H) -> Self {
        let name = wide("NOIVARDServiceWindow");
        let wc = Wc {
            style: 0,
            proc: panel_proc,
            cls: 0,
            win: 0,
            inst,
            icon: 0,
            cursor: LoadCursorW(0, 32512 as W),
            bg: 0,
            menu: std::ptr::null(),
            name: name.as_ptr(),
        };
        RegisterClassW(&wc);
        let window = CreateWindowExW(
            0,
            name.as_ptr(),
            wide("Служебное окно NOIVARD").as_ptr(),
            0x44000000, // WS_CHILD | WS_CLIPSIBLINGS, owned by this frame only.
            0,
            0,
            1,
            1,
            parent,
            0,
            inst,
            0,
        );
        Self {
            window,
            geometry: None,
        }
    }
    pub(super) fn available(&self) -> bool {
        self.window != 0
    }
    pub(super) unsafe fn sync(&mut self, window: Option<R>, fields: &[H]) {
        if self.window == 0 {
            return;
        }
        let Some([x, y, w, h]) = window else {
            if self.geometry.take().is_some() {
                ShowWindow(self.window, 0);
            }
            return;
        };
        let dims = [px(x), px(y), px(x + w) - px(x), px(y + h) - px(y), px(20)];
        if self.geometry != Some(dims) {
            let rgn = CreateRoundRectRgn(0, 0, dims[2] + 1, dims[3] + 1, dims[4], dims[4]);
            if rgn != 0 && SetWindowRgn(self.window, rgn, 0) == 0 {
                DeleteObject(rgn); // ownership only transfers on success.
            }
            self.geometry = Some(dims);
        }
        SetWindowPos(self.window, 0, dims[0], dims[1], dims[2], dims[3], 0x50);
        // The native inputs stay parented to the main HWND so WM_COMMAND,
        // edit focus and color handling remain identical to a full tab.
        for &field in fields {
            SetWindowPos(field, 0, 0, 0, 0, 0, 0x13); // no move, resize, activation
        }
        self.repaint();
    }
    pub(super) unsafe fn repaint(&self) {
        if self.geometry.is_some() {
            InvalidateRect(self.window, std::ptr::null(), 0);
        }
    }
}
impl Drop for Panel {
    fn drop(&mut self) {
        if self.window != 0 {
            unsafe {
                DestroyWindow(self.window);
            }
        }
    }
}
unsafe extern "system" fn panel_proc(h: H, m: u32, w: H, l: H) -> H {
    match m {
        0xf => {
            let mut ps: Paint = std::mem::zeroed();
            let dst = BeginPaint(h, &mut ps);
            SCENE.with(|s| {
                let s = s.borrow();
                let Some(scene) = s.as_ref() else { return };
                let Some([x, y, _, _]) = scene.service_window else {
                    return;
                };
                let mut rc = Rect::default();
                GetClientRect(h, &mut rc);
                if rc.r <= 0 || rc.b <= 0 {
                    return;
                }
                let dc = CreateCompatibleDC(dst);
                if dc == 0 {
                    return;
                }
                let bitmap = CreateCompatibleBitmap(dst, rc.r, rc.b);
                if bitmap != 0 {
                    let old = SelectObject(dc, bitmap);
                    draw_items_at(dc, &scene.list[scene.service_items.clone()], px(x), px(y));
                    BitBlt(dst, 0, 0, rc.r, rc.b, dc, 0, 0, 0xcc0020);
                    SelectObject(dc, old);
                    DeleteObject(bitmap);
                }
                DeleteDC(dc);
            });
            EndPaint(h, &ps);
            0
        }
        0x14 => 1,
        0x201 | 0x202 | 0x204 | 0x207 | 0x200 => {
            let mut p = Point {
                x: l as i16 as i32,
                y: (l >> 16) as i16 as i32,
            };
            MapWindowPoints(h, HOST.with(Cell::get), &mut p, 1);
            let at = (dp(p.x), dp(p.y));
            if m == 0x200 {
                let mut track = Track {
                    size: size_of::<Track>() as u32,
                    flags: 2,
                    window: h,
                    time: 0,
                };
                TrackMouseEvent(&mut track);
                signal(Event::Mouse(at.0, at.1));
            } else if m == 0x202 {
                signal(Event::Release(Some(at)));
            } else {
                signal(Event::Click(at.0, at.1, m));
            }
            0
        }
        0x2a3 => {
            signal(Event::Mouse(-1, -1));
            0
        }
        0x20a => {
            signal(Event::Wheel(-((w >> 16) as i16 as i32)));
            0
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
