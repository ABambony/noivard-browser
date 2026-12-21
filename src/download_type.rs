//! Device-grid fitted, grayscale text. Native child controls keep their own
//! HWND, names, roles and hit-testing; no desktop RGB-stripe assumptions.
use super::*;
struct Book(HashMap<(i32, i32), H>);
impl Drop for Book {
    fn drop(&mut self) {
        for &h in self.0.values() {
            unsafe {
                if h != GetStockObject(17) {
                    DeleteObject(h);
                }
            }
        }
    }
}
thread_local! {static BOOK:RefCell<Book>=RefCell::new(Book(HashMap::new()));}
pub(super) unsafe fn font(dip: i32, weight: i32) -> H {
    let pixels = px(dip);
    BOOK.with(|b| {
        *b.borrow_mut().0.entry((pixels, weight)).or_insert_with(|| {
            super::native_type::grayscale(crate::typography::Cut::for_dip(dip), pixels, weight)
        })
    })
}
pub(super) unsafe fn label(dc: H, mut r: Rect, label: &str, f: H, ink: u32, center: bool) {
    let save = SaveDC(dc);
    SelectObject(dc, f);
    SetBkMode(dc, 1);
    SetTextColor(dc, rgb(ink));
    DrawTextW(
        dc,
        wide(label).as_ptr(),
        -1,
        &mut r,
        0x8824 | u32::from(center),
    );
    RestoreDC(dc, save);
}
#[link(name = "gdi32")]
extern "system" {
    fn GetTextExtentPoint32W(dc: H, s: W, n: i32, size: *mut Point) -> i32;
}
pub(super) unsafe fn width(label: &str) -> i32 {
    let dc = CreateCompatibleDC(0);
    if dc == 0 {
        return label.chars().count() as i32 * 9;
    }
    let old = SelectObject(dc, font(14, 500));
    let text = wide(label);
    let mut size = Point::default();
    let valid = GetTextExtentPoint32W(dc, text.as_ptr(), (text.len() - 1) as i32, &mut size);
    SelectObject(dc, old);
    DeleteDC(dc);
    if valid == 0 {
        label.chars().count() as i32 * 9
    } else {
        dp(size.x) + 1
    }
}
