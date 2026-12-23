//! Native-resolution DIBs. The host already buffers its paint in physical pixels.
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
    // GDI does not maintain DIB alpha. Inside a layered menu, pixels must
    // be fully opaque before its edge/shadow mask is applied.
    pub unsafe fn render_opaque(&mut self, items: &[Item]) {
        draw_items(self.dc, items);
        for pixel in self.pixels() {
            *pixel |= 0xff000000;
        }
    }
}
pub(super) unsafe fn draw(dc: H, scene: &Scene, top_only: bool) {
    let end = if top_only {
        scene.header.0
    } else {
        scene.list.len()
    };
    draw_items(dc, &scene.list[..end]);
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
            let base = crate::studio_theme::for_mode(light, theme, false).bg;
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
            } else if let Some(asset) = crate::studio_theme::wave_asset(theme, style) {
                graphics::draw(surface.dc, asset, [0, 0, w, h]);
                for c in surface.pixels() {
                    *c = crate::motion::mix(*c, base, if light { 0.83 } else { 0.23 });
                }
            } else if style == 0 {
                let [top, mid, bottom] = crate::studio_theme::start_stops(light, theme);
                let pools = crate::studio_theme::start_pools(light, theme);
                let hh = h.saturating_sub(1).max(1) as f32;
                let ww = w.saturating_sub(1).max(1) as f32;
                let terms: Vec<_> = (0..w).map(|x| {
                    let u = x as f32 / ww;
                    pools.map(|p| (u - p.x).powi(2))
                }).collect();
                for (y, row) in surface.pixels().chunks_exact_mut(w as usize).enumerate() {
                    let v = y as f32 / hh;
                    let base = if v <= 0.5 { crate::motion::mix(top, mid, v * 2.) }
                        else { crate::motion::mix(mid, bottom, (v - 0.5) * 2.) };
                    let above = pools.map(|p| (v - p.y).powi(2));
                    for (pixel, dx) in row.iter_mut().zip(&terms) {
                        let mut c = base;
                        for (i, p) in pools.iter().enumerate() {
                            let d = (dx[i] + above[i]).sqrt() / p.radius;
                            c = crate::motion::mix(c, p.color, p.strength * (1. - d).max(0.));
                        }
                        *pixel = c;
                    }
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
    // The fabric keeps the named wallpaper's hue instead of borrowing a
    // saturated blue gradient (particularly noticeable on graphite).
    let p = crate::studio_theme::for_mode(light, theme, false);
    let (base, deep, a, b, edge) = (
        p.bg,
        p.well,
        mix(p.bg, p.mark, 0.33),
        mix(p.bg, p.active, 0.80),
        mix(p.bg, p.mark, 0.51),
    );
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_new_theme_waves_render_without_crashing() {
        // Go through the actual native backdrop dispatcher and DIB cache, not
        // the SVG preview, which previously skipped this crashing branch.
        unsafe {
            let mut target = Surface::new(320, 180).unwrap();
            for light in [false, true] {
                // Raster-backed old themes are covered by the asset mapping test.
                // Loading GDI+ images on a libtest worker can hang on thread teardown;
                // this regression targets the non-raster theme that crashed.
                for theme in [3, crate::studio_theme::TRICOLOR] {
                    for style in [0, 1] {
                        eprintln!("native backdrop {theme}/{style}/{light}");
                        forget_wall();
                        target.pixels().fill(0);
                        backdrop(target.dc, [0, 0, 320, 180], theme, light, style, "", 1);
                        let pixels = target.pixels();
                        assert!(pixels.iter().any(|p| p & 0xffffff != 0),
                            "empty backdrop for {theme}/{style}/{light}");
                        if theme == crate::studio_theme::TRICOLOR && style == 1 {
                            let first = pixels[0] & 0xffffff;
                            assert!(pixels.iter().any(|p| p & 0xffffff != first),
                                "tricolor waves must retain visible texture");
                            let expected = pixels.to_vec();
                            target.pixels().fill(0);
                            backdrop(target.dc, [0, 0, 320, 180], theme, light, style, "", 1);
                            assert_eq!(target.pixels(), expected.as_slice());
                        }
                    }
                }
            }
            forget_wall();
        }
    }

    #[test]
    fn chrome_join_has_no_dark_pixels_at_native_monitor_scales() {
        let mut a = App::new(Prefs::default(), false, std::path::PathBuf::new());
        a.tabs[0].link = Link::new("Reference", "https://example.org/");
        let prior = SCALE.with(Cell::get);
        for dpi in [96, 120, 144, 168, 192] {
            SCALE.with(|s| s.set(dpi));
            for light in [0, 1] {
                a.prefs.v[5] = light;
                for compact in [0, 1] {
                    a.prefs.v[7] = compact;
                    let width = 1176;
                    let scene = crate::ui::render(&a, width, 766);
                    let strip = crate::ui::chrome::metrics(&a).strip;
                    let color = crate::ui::chrome::shell_color(&a);
                    unsafe {
                        let stride = px(width) as usize;
                        let mut target = Surface::new(px(width), px(a.top())).unwrap();
                        draw(target.dc, &scene, true);
                        let pixels = target.pixels();
                        for y in px(strip + 1)..px(strip + 3) {
                            let row = &pixels[y as usize * stride..(y as usize + 1) * stride];
                            assert!(row.iter().all(|p| p & 0xffffff == color),
                                "seam at native y={y}; DPI={dpi}; light={light}; compact={compact}");
                        }
                    }
                }
            }
        }
        SCALE.with(|s| s.set(prior));
    }

    #[test]
    fn native_toolbar_and_menu_match_physical_glyph_raster_at_each_monitor_scale() {
        let mut a = App::new(Prefs::default(), false, std::path::PathBuf::new());
        a.tabs[0].link = Link::new("Закладка · Їжак", "https://example.org/");
        let mut scene = crate::ui::render(&a, 400, 150);
        scene.list = vec![
            Item::Box([0, 0, 250, 40], 0, 0x27272b),
            Item::Text(
                [7, 4, 233, 31],
                "Вкладка · Їжак".into(),
                14,
                400,
                0xeeeeee,
                false,
            ),
        ];
        scene.header = (scene.list.len(), 40);
        let prior = SCALE.with(Cell::get);
        for dpi in [96, 120, 144, 192] {
            SCALE.with(|s| s.set(dpi));
            unsafe {
                let (w, h) = (px(250), px(40));
                let mut reference = Surface::new(w, h).unwrap();
                draw_items(reference.dc, &scene.list);
                let expected: Vec<_> = reference.pixels().iter().map(|p| p & 0xffffff).collect();
                assert!(expected.iter().any(|&p| p == 0xeeeeee || (p & 0xff) > 0x90));
                let mut toolbar = Surface::new(w, h).unwrap();
                draw(toolbar.dc, &scene, true);
                assert!(toolbar
                    .pixels()
                    .iter()
                    .zip(&expected)
                    .all(|(p, e)| (p & 0xffffff) == *e));
                let mut menu = Surface::new(w, h).unwrap();
                menu.render_opaque(&scene.list);
                assert!(menu
                    .pixels()
                    .iter()
                    .zip(&expected)
                    .all(|(p, e)| *p == (0xff000000 | *e)));
            }
        }
        SCALE.with(|s| s.set(prior));
    }
}
