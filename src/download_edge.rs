//! The owned, non-activating surface behind the real accessible controls.
//! Its only job is the few pixels that a binary HWND region cannot represent.
use super::surface::Surface;
use super::*;
use crate::downloads::edge_mask::Outline;
use crate::studio_theme::Palette;
#[link(name = "user32")]
extern "system" {
    fn UpdateLayeredWindow(
        h: H,
        dst: H,
        at: *const Point,
        size: *const Point,
        dc: H,
        src: *const Point,
        key: u32,
        blend: *const u8,
        flags: u32,
    ) -> i32;
}
unsafe extern "system" fn edge_proc(h: H, m: u32, w: H, l: H) -> H {
    match m {
        0x84 => -1,
        0x21 => 3,
        _ => DefWindowProcW(h, m, w, l),
    }
}
pub(super) struct Edge {
    h: H,
    key: Option<(Outline, i32, u32, u32, bool)>,
    pos: Option<(i32, i32)>,
}
impl Drop for Edge {
    fn drop(&mut self) {
        unsafe {
            if self.h != 0 {
                DestroyWindow(self.h);
            }
        }
    }
}
impl Edge {
    pub unsafe fn new(owner: H) -> Self {
        let inst = GetModuleHandleW(std::ptr::null());
        let cls = wide("NOIVARDDownloadEdge");
        let wc = Wc {
            style: 0,
            proc: edge_proc,
            cls: 0,
            win: 0,
            inst,
            icon: 0,
            cursor: 0,
            bg: 0,
            menu: std::ptr::null(),
            name: cls.as_ptr(),
        };
        RegisterClassW(&wc);
        // WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT:
        // even the nonzero-alpha shadow cannot intercept website/toolbar clicks.
        let h = CreateWindowExW(
            0x080800a0,
            cls.as_ptr(),
            wide("").as_ptr(),
            0x80000000,
            0,
            0,
            1,
            1,
            owner,
            0,
            inst,
            0,
        );
        Self {
            h,
            key: None,
            pos: None,
        }
    }
    pub unsafe fn sync(
        &mut self,
        front: H,
        x: i32,
        y: i32,
        o: Outline,
        p: Palette,
        light: bool,
    ) -> bool {
        if self.h == 0 {
            return false;
        }
        let pad = px(8).max(1);
        let k = (o, pad, p.panel, p.line, light);
        let at = Point {
            x: x - pad,
            y: y - pad,
        };
        if self.key != Some(k) {
            let size = Point {
                x: o.w + 2 * pad,
                y: o.h + 2 * pad,
            };
            let Some(mut s) = Surface::new(size.x, size.y) else {
                ShowWindow(self.h, 0);
                self.key = None;
                return false;
            };
            o.raster(s.pixels(), pad, p.panel, p.line, light);
            if UpdateLayeredWindow(
                self.h,
                0,
                &at,
                &size,
                s.dc,
                &Point::default(),
                0,
                [0, 0, 255, 1].as_ptr(),
                2,
            ) == 0
            {
                ShowWindow(self.h, 0);
                self.key = None;
                return false;
            }
            self.key = Some(k);
            self.pos = None;
        }
        if self.pos != Some((x, y)) {
            // Same owner as front; immediately behind front, never topmost.
            if SetWindowPos(self.h, front, at.x, at.y, 0, 0, 0x51) == 0 {
                ShowWindow(self.h, 0);
                self.pos = None;
                return false;
            }
            self.pos = Some((x, y));
        }
        true
    }
}
