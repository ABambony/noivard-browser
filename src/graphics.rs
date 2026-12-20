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
