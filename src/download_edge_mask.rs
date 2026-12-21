//! Native-pixel silhouette. No captured desktop, key colour, scaled bitmap or
//! separately stroked triangle: one continuous outline, in premultiplied BGRA.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outline {
    pub w: i32,
    pub h: i32,
    pub radius: i32,
    pub tip: i32,
    pub top: bool,
    pub rise: i32,
}
impl Outline {
    pub fn distance(self, x: f32, y: f32) -> f32 {
        let w = self.w as f32;
        let h = self.h as f32;
        let y = if self.top { y } else { h - y };
        let rise = if self.tip >= 0 { self.rise as f32 } else { 0. };
        // Mirror around the tip: the nearest part is either the diagonal
        // segment or the adjoining horizontal half-line, including their join.
        let a = (x - self.tip as f32).abs();
        if rise > 0.
            && a < rise + 3.
            && y < rise + 4.
            && x > self.radius as f32
            && x < w - self.radius as f32
        {
            let along = ((a + y) * 0.5).clamp(0., rise);
            let diagonal = (a - along).hypot(y - along);
            let flat = (rise - a).max(0.).hypot(y - rise);
            return diagonal.min(flat) * if y >= a.min(rise) { -1. } else { 1. };
        }
        let r = (self.radius as f32).min(w * 0.5).min((h - rise) * 0.5);
        let dx = (x - w * 0.5).abs() - w * 0.5 + r;
        let dy = (y - (h + rise) * 0.5).abs() - (h - rise) * 0.5 + r;
        dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - r
    }
    pub fn pixel(self, x: f32, y: f32, pad: i32, fill: u32, line: u32, light: bool) -> u32 {
        let d = self.distance(x, y);
        if d <= -1.5 {
            return 0xff00_0000 | fill;
        }
        let coverage = (0.5 - d).clamp(0., 1.);
        // The border stays a single device pixel, even at 125%/200%.
        let inside = (-0.5 - d).clamp(0., 1.);
        let shadow = (1. - d.max(0.) / pad.max(1) as f32).clamp(0., 1.).powi(3)
            * if light { 0.14 } else { 0.25 };
        let alpha = ((coverage + (1. - coverage) * shadow) * 255.).round() as u32;
        let c = |s: u32| {
            ((((fill >> s) & 255) as f32 * inside
                + ((line >> s) & 255) as f32 * (coverage - inside))
                .round() as u32)
                << s
        };
        (alpha << 24) | c(16) | c(8) | c(0)
    }
    pub fn raster(self, dst: &mut [u32], pad: i32, fill: u32, line: u32, light: bool) {
        let w = (self.w + pad * 2) as usize;
        assert_eq!(dst.len(), w * (self.h + 2 * pad) as usize);
        let side = pad + self.radius + 2;
        let top = side + self.rise;
        for (y, row) in dst.chunks_exact_mut(w).enumerate() {
            let core =
                y as i32 >= top && (y as i32) < self.h + pad * 2 - top && 2 * (side as usize) < w;
            let set = |x: usize| {
                self.pixel(
                    x as f32 - pad as f32 + 0.5,
                    y as f32 - pad as f32 + 0.5,
                    pad,
                    fill,
                    line,
                    light,
                )
            };
            if core {
                let side = side as usize;
                for (x, v) in row[..side].iter_mut().enumerate() {
                    *v = set(x)
                }
                row[side..w - side].fill(0xff00_0000 | fill);
                for (i, v) in row[w - side..].iter_mut().enumerate() {
                    *v = set(w - side + i)
                }
            } else {
                for (x, v) in row.iter_mut().enumerate() {
                    *v = set(x)
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn corners_and_tip_have_real_partial_coverage_at_each_dpi() {
        for dpi in [96, 120, 144, 168, 192] {
            let px = |n| (n * dpi + 48) / 96;
            for top in [true, false] {
                let o = Outline {
                    w: px(376),
                    h: px(200),
                    radius: px(15),
                    tip: px(240),
                    rise: px(8),
                    top,
                };
                let pad = px(8);
                let draw = |x: i32, y: i32| {
                    o.pixel(
                        x as f32 + 0.5,
                        if top {
                            y as f32 + 0.5
                        } else {
                            o.h as f32 - y as f32 - 0.5
                        },
                        pad,
                        0xf2f4ef,
                        0x889588,
                        true,
                    )
                };
                // Boundary samples carry coloured, partially covered ink, not just black shadow.
                for area in [
                    (0, o.rise, o.radius, o.radius),
                    (o.tip - o.rise, 0, o.rise * 2, o.rise),
                ] {
                    let (x, y, w, h) = area;
                    let mut n = 0;
                    for yy in y..y + h {
                        for xx in x..x + w {
                            let v = draw(xx, yy);
                            let a = v >> 24;
                            if a > 0 && a < 255 && v & 0xffffff != 0 {
                                n += 1;
                                for s in [0, 8, 16] {
                                    assert!((v >> s) & 255 <= a)
                                }
                            }
                        }
                    }
                    assert!(n >= 3, "dpi={dpi} top={top}, area={area:?}");
                }
                assert_eq!(draw(-pad, -pad), 0);
                assert_eq!(draw(o.tip, o.rise + 1), 0xfff2f4ef); // no stroke across pointer base
                let edge = draw(o.tip - 3, 2);
                let a = edge >> 24;
                assert!(a > 0 && a < 255);
                for backdrop in [0x000000u32, 0xffffff, 0xf51d77, 0x092668] {
                    for s in [0, 8, 16] {
                        let over = ((edge >> s) & 255) + ((backdrop >> s) & 255) * (255 - a) / 255;
                        assert!(over <= 255);
                    }
                }
            }
        }
    }
}
