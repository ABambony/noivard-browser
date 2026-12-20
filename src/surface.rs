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

type WallKey = (usize, bool, usize, String, usize);
thread_local! {static WALL:RefCell<Option<(WallKey,Surface)>>=const{RefCell::new(None)};}
pub fn forget_wall() {
    WALL.with(|v| v.replace(None));
}
pub(super) unsafe fn backdrop(
    dc: H,
    [x, y, w, h]: R,
    theme: usize,
    light: bool,
    style: usize,
    path: &str,
    tint: usize,
) {
    let key = (theme, light, style, path.to_owned(), tint);
    WALL.with(|slot| {
        let mut cache = slot.borrow_mut();
        if !cache
            .as_ref()
            .is_some_and(|(k, s)| *k == key && s.width == w && s.height == h)
        {
            *cache = None;
            let Some(mut surface) = Surface::new(w, h) else {
                return;
            };
            let base = if light { 0xeff2fa } else { 0x141620 };
            surface.pixels().fill(base);
            let photo = if path.is_empty() {
                None
            } else {
                graphics::wallpaper(path)
            };
            if let Some((pic, iw, ih)) = photo {
                let scale = (w as f64 / iw as f64).max(h as f64 / ih as f64);
                let (dw, dh) = (
                    (iw as f64 * scale).ceil() as i32,
                    (ih as f64 * scale).ceil() as i32,
                );
                pic.draw(surface.dc, [(w - dw) / 2, (h - dh) / 2, dw, dh]);
                for c in surface.pixels() {
                    *c = crate::motion::mix(*c, base, [0.27, 0.50, 0.72][tint]);
                }
            } else if theme != 3 && style == 1 {
                graphics::draw(surface.dc, ["ice", "ember", "mono"][theme], [0, 0, w, h]);
                for c in surface.pixels() {
                    *c = crate::motion::mix(*c, base, if light { 0.83 } else { 0.23 });
                }
            } else if theme != 3 {
                aurora(&mut surface, theme, light);
                if style == 2 {
                    for c in surface.pixels() {
                        *c = crate::motion::mix(*c, base, 0.49);
                    }
                }
            }
            *cache = Some((key, surface));
        }
        if let Some((_, s)) = cache.as_ref() {
            BitBlt(dc, x, y, w, h, s.dc, 0, 0, 0xcc0020);
        }
    })
}
// Precompute the sweep of the ribbons once per column. The resulting bitmap
// is shared by all animation frames until the size or background changes.
unsafe fn aurora(s: &mut Surface, theme: usize, light: bool) {
    use crate::motion::mix;
    let (w, h) = (s.width as usize, s.height);
    let (base, deep, a, b, edge) = if light {
        (
            0xf5f7ff,
            0xe4e9f6,
            [0x80daed, 0xffbf9d, 0xa3bcff][theme],
            [0x86a3fb, 0xeb96b1, 0xc3adff][theme],
            0xffffff,
        )
    } else {
        (
            0x171923,
            0x0e101b,
            [0x1484bc, 0xd55c33, 0x456fc6][theme],
            [0x256cbb, 0xa93263, 0x7a53c2][theme],
            [0x92f8ff, 0xffbb85, 0xaacbff][theme],
        )
    };
    let cols: Vec<_> = (0..w)
        .map(|i| {
            let u = i as f32 / w as f32;
            let top = 0.81 + 0.112 * (u * 5.7 - 0.5).sin() + 0.096 * (u * 2.9).sin();
            let mid = 0.915 + 0.11 * (u * 6. + 0.85).sin();
            let low = 0.94 + 0.07 * (u * 7. - 1.1).sin();
            (top, mid, low, mix(a, b, u), mix(b, a, u), u)
        })
        .collect();
    let mut seed = 87657u32;
    for (j, row) in s.pixels().chunks_exact_mut(w).enumerate() {
        let v = j as f32 / h as f32;
        for (pixel, &(top, mid, low, left, right, u)) in row.iter_mut().zip(&cols) {
            let d = v - top;
            let halo = 0.23 / (1. + 7. * (u - 0.8).powi(2) + 10. * (v - 0.56).powi(2))
                + 0.12 / (1. + 14. * (u - 0.2).powi(2) + 12. * (v - 0.27).powi(2));
            let mut c = mix(mix(deep, base, 1. - (v - 0.35).abs()), left, halo);
            c = mix(c, left, 0.29 / (1. + 27. * d * d));
            if v > 0.53 {
                for (dist, tone, k) in [
                    (d, left, 0.43),
                    (v - mid, right, 0.56),
                    (v - low, deep, 0.72),
                ] {
                    let line = (1. - (dist * h as f32).abs() / 1.35).max(0.);
                    let mask = (0.5 + dist * h as f32).clamp(0., 1.);
                    c = mix(c, tone, mask * k / (1. + dist.abs() * 9.));
                    c = mix(c, edge, line * 0.34);
                }
            }
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            *pixel = mix(
                c,
                if seed >> 31 == 1 { 0xffffff } else { 0 },
                ((seed >> 23) & 3) as f32 / 256.,
            );
        }
    }
}
