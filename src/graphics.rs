// Keep decoded PNGs and their source streams alive together on the UI thread.
use super::H;
use std::{cell::RefCell, collections::HashMap};
#[repr(C)]
struct Startup {
    version: u32,
    hook: H,
    no_thread: i32,
    no_codecs: i32,
}
#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const Startup, output: H) -> i32;
    fn GdiplusShutdown(token: usize);
    fn GdipLoadImageFromStream(stream: H, image: *mut H) -> i32;
    fn GdipDisposeImage(image: H) -> i32;
    fn GdipCreateFromHDC(dc: H, g: *mut H) -> i32;
    fn GdipDeleteGraphics(g: H) -> i32;
    fn GdipSetInterpolationMode(g: H, mode: i32) -> i32;
    fn GdipDrawImageRectI(g: H, img: H, x: i32, y: i32, w: i32, h: i32) -> i32;
}
#[link(name = "shlwapi")]
extern "system" {
    fn SHCreateMemStream(data: *const u8, len: u32) -> H;
}
unsafe fn release(p: H) {
    let f: unsafe extern "system" fn(H) -> u32 =
        std::mem::transmute(*(*(p as *const *const H)).add(2));
    f(p);
}
pub struct Picture {
    image: H,
    stream: H,
}
impl Picture {
    pub unsafe fn from_png(data: &[u8]) -> Option<Self> {
        let stream = SHCreateMemStream(data.as_ptr(), data.len() as _);
        if stream == 0 {
            return None;
        }
        let mut image = 0;
        if GdipLoadImageFromStream(stream, &mut image) != 0 {
            release(stream);
            return None;
        }
        Some(Self { image, stream })
    }
    pub unsafe fn draw(&self, dc: H, [x, y, w, h]: [i32; 4]) {
        let mut g = 0;
        if GdipCreateFromHDC(dc, &mut g) == 0 {
            GdipSetPixelOffsetMode(g, 4);
            GdipSetInterpolationMode(g, if w > 600 { 3 } else { 7 });
            GdipDrawImageRectI(g, self.image, x, y, w, h);
            GdipDeleteGraphics(g);
        }
    }
}
impl Drop for Picture {
    fn drop(&mut self) {
        unsafe {
            GdipDisposeImage(self.image);
            release(self.stream);
        }
    }
}
struct Cache {
    token: usize,
    images: HashMap<&'static str, Picture>,
}
impl Cache {
    unsafe fn new() -> Self {
        let mut token = 0;
        GdiplusStartup(
            &mut token,
            &Startup {
                version: 1,
                hook: 0,
                no_thread: 0,
                no_codecs: 1,
            },
            0,
        );
        Self {
            token,
            images: HashMap::new(),
        }
    }
}
impl Drop for Cache {
    fn drop(&mut self) {
        unsafe {
            self.images.clear();
            if self.token != 0 {
                GdiplusShutdown(self.token)
            }
        }
    }
}
thread_local! {static CACHE:RefCell<Cache>=RefCell::new(unsafe{Cache::new()});}
pub unsafe fn draw(dc: H, name: &'static str, r: [i32; 4]) {
    CACHE.with(|c|{
    let mut cache=c.borrow_mut();
    if cache.token==0{return}
    if !cache.images.contains_key(name){
        macro_rules! pngs {($($key:literal),*)=>{ match name {$($key=>include_bytes!(concat!("../assets/",$key,".png")).as_slice(),)* _=>return} }}
        let bytes=pngs!("mono","ice","ember","mark","word","google","gmail","youtube","reddit","github","chatgpt");
        let Some(pic)=Picture::from_png(bytes) else{return};
        cache.images.insert(name,pic);
    }
    cache.images[name].draw(dc,r);
 })
}

#[link(name = "gdiplus")]
extern "system" {
    fn GdipSetPixelOffsetMode(g: H, m: i32) -> i32;
    fn GdipSetSmoothingMode(g: H, m: i32) -> i32;
    fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut H) -> i32;
    fn GdipSetPenStartCap(p: H, cap: i32) -> i32;
    fn GdipSetPenEndCap(p: H, cap: i32) -> i32;
    fn GdipSetPenLineJoin(p: H, join: i32) -> i32;
    fn GdipDeletePen(p: H) -> i32;
    fn GdipCreatePath(mode: i32, path: *mut H) -> i32;
    fn GdipStartPathFigure(p: H) -> i32;
    fn GdipClosePathFigure(p: H) -> i32;
    fn GdipAddPathLine(p: H, x: f32, y: f32, u: f32, v: f32) -> i32;
    fn GdipAddPathBezier(
        p: H,
        x: f32,
        y: f32,
        a: f32,
        b: f32,
        c: f32,
        d: f32,
        u: f32,
        v: f32,
    ) -> i32;
    fn GdipDrawPath(g: H, pen: H, path: H) -> i32;
    fn GdipDeletePath(path: H) -> i32;
}
pub unsafe fn glyph(dc: H, [x, y, w, _]: [i32; 4], icon: crate::icons::Icon, col: u32) {
    use crate::icons::Segment::*;
    if !CACHE.with(|c| c.borrow().token != 0) {
        return;
    }
    let scale = w as f32 / 24.;
    let xx = |n: u8| x as f32 + n as f32 * scale;
    let yy = |n: u8| y as f32 + n as f32 * scale;
    let (mut g, mut pen, mut path) = (0, 0, 0);
    if GdipCreateFromHDC(dc, &mut g) == 0 {
        GdipSetSmoothingMode(g, 4);
        if GdipCreatePen1(0xff000000 | col, 1.9 * scale, 2, &mut pen) == 0 {
            GdipSetPenStartCap(pen, 2);
            GdipSetPenEndCap(pen, 2);
            GdipSetPenLineJoin(pen, 2);
            if GdipCreatePath(0, &mut path) == 0 {
                let mut pos = (0., 0.);
                for &seg in icon {
                    pos = match seg {
                        M(u, v) => {
                            GdipStartPathFigure(path);
                            (xx(u), yy(v))
                        }
                        L(u, v) => {
                            GdipAddPathLine(path, pos.0, pos.1, xx(u), yy(v));
                            (xx(u), yy(v))
                        }
                        C(a, b, c, d, u, v) => {
                            GdipAddPathBezier(
                                path,
                                pos.0,
                                pos.1,
                                xx(a),
                                yy(b),
                                xx(c),
                                yy(d),
                                xx(u),
                                yy(v),
                            );
                            (xx(u), yy(v))
                        }
                        Z => {
                            GdipClosePathFigure(path);
                            pos
                        }
                    }
                }
                GdipDrawPath(g, pen, path);
                GdipDeletePath(path);
            }
            GdipDeletePen(pen);
        }
        GdipDeleteGraphics(g);
    }
}

// GDI RoundRect stair-steps on small radii. Use the same antialiased paths
// as the toolbar icons and fall back to GDI when GDI+ is unavailable.
#[link(name = "gdiplus")]
extern "system" {
    fn GdipCreateSolidFill(color: u32, brush: *mut H) -> i32;
    fn GdipDeleteBrush(brush: H) -> i32;
    fn GdipAddPathArc(path: H, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> i32;
    fn GdipFillPath(g: H, brush: H, path: H) -> i32;
}
pub unsafe fn rounded(dc: H, [x, y, w, h]: [i32; 4], radius: i32, color: u32) -> bool {
    if !CACHE.with(|c| c.borrow().token != 0) || w <= 0 || h <= 0 {
        return false;
    }
    let (mut g, mut path, mut brush) = (0, 0, 0);
    if GdipCreateFromHDC(dc, &mut g) != 0 {
        return false;
    }
    GdipSetSmoothingMode(g, 4);
    GdipSetPixelOffsetMode(g, 4);
    let mut ok = false;
    if GdipCreateSolidFill(0xff000000 | color, &mut brush) == 0 {
        if GdipCreatePath(0, &mut path) == 0 {
            let d = (2 * radius).min(w).min(h);
            for (u, v, angle) in [
                (x, y, 180.),
                (x + w - d, y, 270.),
                (x + w - d, y + h - d, 0.),
                (x, y + h - d, 90.),
            ] {
                GdipAddPathArc(path, u as f32, v as f32, d as f32, d as f32, angle, 90.);
            }
            GdipClosePathFigure(path);
            ok = GdipFillPath(g, brush, path) == 0;
            GdipDeletePath(path);
        }
        GdipDeleteBrush(brush);
    }
    GdipDeleteGraphics(g);
    ok
}

#[link(name = "gdiplus")]
extern "system" {
    fn GdipSetTextRenderingHint(g: H, hint: i32) -> i32;
    fn GdipCreateFontFromDC(dc: H, font: *mut H) -> i32;
    fn GdipDeleteFont(font: H) -> i32;
    fn GdipCreateStringFormat(flags: i32, lang: u16, fmt: *mut H) -> i32;
    fn GdipSetStringFormatTrimming(fmt: H, mode: i32) -> i32;
    fn GdipSetStringFormatAlign(fmt: H, align: i32) -> i32;
    fn GdipSetStringFormatLineAlign(fmt: H, align: i32) -> i32;
    fn GdipDeleteStringFormat(fmt: H) -> i32;
    fn GdipDrawString(
        g: H,
        text: *const u16,
        len: i32,
        font: H,
        rect: *const f32,
        fmt: H,
        brush: H,
    ) -> i32;
}

// Use fractional glyph placement without subpixel color fringes on our back buffer.
// The EDIT controls still use native fonts for caret and selection metrics.
pub unsafe fn label(dc: H, area: [i32; 4], text: &str, color: u32, center: bool) -> bool {
    if text.is_empty() || area[2] <= 0 || area[3] <= 0 {
        return true;
    }
    if !CACHE.with(|c| c.borrow().token != 0) {
        return false;
    }
    let (mut g, mut font, mut brush, mut fmt) = (0, 0, 0, 0);
    if GdipCreateFromHDC(dc, &mut g) != 0 {
        return false;
    }
    let mut ok = false;
    if GdipCreateFontFromDC(dc, &mut font) == 0 {
        if GdipCreateSolidFill(0xff000000 | color, &mut brush) == 0 {
            if GdipCreateStringFormat(0x1000, 0, &mut fmt) == 0 {
                GdipSetTextRenderingHint(g, 4);
                GdipSetStringFormatTrimming(fmt, 3);
                GdipSetStringFormatAlign(fmt, center as i32);
                GdipSetStringFormatLineAlign(fmt, 1);
                let rect = area.map(|x| x as f32);
                ok = GdipDrawString(
                    g,
                    super::wide(text).as_ptr(),
                    -1,
                    font,
                    rect.as_ptr(),
                    fmt,
                    brush,
                ) == 0;
                GdipDeleteStringFormat(fmt);
            }
            GdipDeleteBrush(brush);
        }
        GdipDeleteFont(font);
    }
    GdipDeleteGraphics(g);
    ok
}

// A continuous silhouette with concave shoulders meeting the navigation row.
pub unsafe fn tab_face(dc: H, [x, y, w, h]: [i32; 4], color: u32) {
    if !CACHE.with(|c| c.borrow().token != 0) || w <= 0 || h <= 0 {
        return;
    }
    let (mut g, mut path, mut brush) = (0, 0, 0);
    if GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    GdipSetSmoothingMode(g, 4);
    GdipSetPixelOffsetMode(g, 4);
    if GdipCreateSolidFill(0xff000000 | color, &mut brush) == 0 {
        if GdipCreatePath(0, &mut path) == 0 {
            let (l, t, r, b) = (x as f32, y as f32, (x + w) as f32, (y + h) as f32);
            let a = (h as f32 * 0.34).min(w as f32 * 0.4);
            let k = a * 0.44;
            let j = a * 0.76;
            GdipAddPathBezier(path, l - j, b, l - j * 0.4, b, l, b - j * 0.4, l, b - j);
            GdipAddPathLine(path, l, b - j, l, t + a);
            GdipAddPathBezier(path, l, t + a, l, t + k, l + k, t, l + a, t);
            GdipAddPathLine(path, l + a, t, r - a, t);
            GdipAddPathBezier(path, r - a, t, r - k, t, r, t + k, r, t + a);
            GdipAddPathLine(path, r, t + a, r, b - j);
            GdipAddPathBezier(path, r, b - j, r, b - j * 0.4, r + j * 0.4, b, r + j, b);
            GdipClosePathFigure(path);
            GdipFillPath(g, brush, path);
            GdipDeletePath(path);
        }
        GdipDeleteBrush(brush);
    }
    GdipDeleteGraphics(g);
}
