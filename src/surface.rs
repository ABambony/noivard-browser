//! Native 32-bit DIBs. Draw the small, high-contrast surfaces at 2x and
//! resolve a 2x2 box in physical pixels, including at fractional Windows DPI.
use super::*;
#[link(name = "gdi32")]
extern "system" {
    fn CreateDIBSection(
        dc: H,
        info: *const u32,
        usage: u32,
        bits: *mut *mut u32,
        section: H,
        offset: u32,
    ) -> H;
    fn GdiFlush() -> i32;
}
pub(super) struct Surface {
    pub dc: H,
    bitmap: H,
    old: H,
    bits: *mut u32,
    pub width: i32,
    pub height: i32,
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
impl Surface {
    pub unsafe fn new(w: i32, h: i32) -> Option<Self> {
        if w < 1 || h < 1 || w as i64 * h as i64 > 32_000_000 {
            return None;
        }
        let dc = CreateCompatibleDC(0);
        if dc == 0 {
            return None;
        }
        let mut bits = std::ptr::null_mut();
        let info = [40, w as u32, (-h) as u32, 1 | (32 << 16), 0, 0, 0, 0, 0, 0];
        let bitmap = CreateDIBSection(dc, info.as_ptr(), 0, &mut bits, 0, 0);
        if bitmap == 0 {
            DeleteDC(dc);
            return None;
        }
        let old = SelectObject(dc, bitmap);
        if old == 0 {
            DeleteObject(bitmap);
            DeleteDC(dc);
            return None;
        }
        Some(Self {
            dc,
            bitmap,
            old,
            bits,
            width: w,
            height: h,
        })
    }
    pub unsafe fn pixels(&mut self) -> &mut [u32] {
        GdiFlush();
        std::slice::from_raw_parts_mut(self.bits, (self.width * self.height) as usize)
    }
    pub unsafe fn render(&mut self, items: &[Item], large: &mut Surface) {
        assert_eq!(
            (large.width, large.height),
            (self.width * 2, self.height * 2)
        );
        let dpi = SCALE.with(|s| s.replace(s.get() * 2));
        draw_items(large.dc, items);
        SCALE.with(|s| s.set(dpi));
        let w = self.width as usize;
        let high = large.pixels();
        for (row, pair) in self
            .pixels()
            .chunks_exact_mut(w)
            .zip(high.chunks_exact(w * 4))
        {
            let (a, b) = pair.split_at(w * 2);
            for ((pixel, p), q) in row.iter_mut().zip(a.chunks_exact(2)).zip(b.chunks_exact(2)) {
                let avg = |mask| {
                    ((p[0] & mask) + (p[1] & mask) + (q[0] & mask) + (q[1] & mask)) >> 2 & mask
                };
                *pixel = 0xff000000u32 | avg(0xff00ff) | avg(0xff00);
            }
        }
    }
}
struct Buffers {
    small: Surface,
    large: Surface,
}
thread_local! {static TOP_BUFFERS:RefCell<Option<Buffers>>=const{RefCell::new(None)};}
pub(super) unsafe fn draw(dc: H, scene: &Scene, width: i32, top_only: bool) {
    let (end, h) = scene.header;
    let height = px(h);
    let mut rendered = false;
    if end > 0 && width > 0 && height > 0 {
        TOP_BUFFERS.with(|buf| {
            let mut buf = buf.borrow_mut();
            if !buf
                .as_ref()
                .is_some_and(|b| b.small.width == width && b.small.height == height)
            {
                *buf = None;
                if let (Some(small), Some(large)) = (
                    Surface::new(width, height),
                    Surface::new(width * 2, height * 2),
                ) {
                    *buf = Some(Buffers { small, large });
                }
            }
            if let Some(b) = buf.as_mut() {
                b.small.render(&scene.list[..end], &mut b.large);
                BitBlt(dc, 0, 0, width, height, b.small.dc, 0, 0, 0xcc0020);
                rendered = true;
            }
        });
    }
    if !rendered {
        draw_items(dc, &scene.list[..end]);
    }
    if !top_only {
        draw_items(dc, &scene.list[end..]);
    }
}
