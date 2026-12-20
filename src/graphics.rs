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
struct Cache {
    token: usize,
    images: HashMap<&'static str, (H, H)>,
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
            for (_, (image, stream)) in self.images.drain() {
                GdipDisposeImage(image);
                release(stream);
            }
            if self.token != 0 {
                GdiplusShutdown(self.token)
            }
        }
    }
}
thread_local! {static CACHE:RefCell<Cache>=RefCell::new(unsafe{Cache::new()});}
pub unsafe fn draw(dc: H, name: &'static str, [x, y, w, h]: [i32; 4]) {
    CACHE.with(|c|{
    let mut cache=c.borrow_mut();
    if cache.token==0{return}
    if !cache.images.contains_key(name){
        macro_rules! pngs {($($key:literal),*)=>{ match name {$($key=>include_bytes!(concat!("../assets/",$key,".png")).as_slice(),)* _=>return} }}
        let bytes=pngs!("mono","ice","ember","mark","word","google","gmail","youtube","reddit","github","chatgpt");
        let stream=SHCreateMemStream(bytes.as_ptr(),bytes.len() as _);
        if stream==0{return}
        let mut image=0;
        if GdipLoadImageFromStream(stream,&mut image)!=0{release(stream);return}
        cache.images.insert(name,(image,stream));
    }
    let mut g=0;
    if GdipCreateFromHDC(dc,&mut g)==0{
        GdipSetInterpolationMode(g,if w>600 {3} else {7});
        GdipDrawImageRectI(g,cache.images[name].0,x,y,w,h);
        GdipDeleteGraphics(g);
    }
 })
}
