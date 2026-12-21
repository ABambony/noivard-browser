use super::*;
use crate::typography::{Cut, CLASSIC};
const SEMIBOLD: &str = "Segoe UI Semibold";
#[link(name = "gdi32")]
extern "system" {
    fn GetTextFaceW(dc: H, len: i32, face: *mut u16) -> i32;
    fn GetGlyphIndicesW(dc: H, text: W, n: i32, glyphs: *mut u16, flags: u32) -> u32;
}
unsafe fn create(px_height: i32, weight: i32, name: &str, quality: u32) -> H {
    CreateFontW(
        -px_height,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        1,
        0,
        0,
        quality,
        0,
        wide(name).as_ptr(),
    )
}
// CreateFontW succeeds even for a missing family by silently substituting a
// different one. Check the selected face and Cyrillic glyphs on the cache miss.
unsafe fn exact_face(dc: H, name: &str) -> bool {
    let mut face = [0; 64];
    if GetTextFaceW(dc, face.len() as i32, face.as_mut_ptr()) == 0 {
        return false;
    }
    let len = face.iter().position(|c| *c == 0).unwrap_or(face.len());
    if !String::from_utf16_lossy(&face[..len]).eq_ignore_ascii_case(name) {
        return false;
    }
    let sample = wide("ЩжЁёЇїЄєҐґ");
    let mut ids = [0xffff; 10];
    GetGlyphIndicesW(dc, sample.as_ptr(), ids.len() as i32, ids.as_mut_ptr(), 1) == ids.len() as u32
        && !ids.contains(&0xffff)
}
unsafe fn resolve(pixels: i32, weight: i32, preferred: &str, quality: u32) -> H {
    let f = create(pixels, weight, preferred, quality);
    if f != 0 {
        let dc = CreateCompatibleDC(0);
        let ok = if dc != 0 {
            let old = SelectObject(dc, f);
            let valid = old != 0 && exact_face(dc, preferred);
            if old != 0 {
                SelectObject(dc, old);
            }
            DeleteDC(dc);
            valid
        } else {
            false
        };
        if ok {
            return f;
        }
        DeleteObject(f);
    }
    let fallback = create(pixels, weight, CLASSIC, quality);
    if fallback != 0 {
        fallback
    } else {
        GetStockObject(17)
    }
}
pub(super) unsafe fn at(cut: Cut, pixels: i32, weight: i32) -> H {
    if cut == Cut::Settings {
        // GDI's legacy family mapping may round 600 to Bold when using the
        // regular family name. Prefer the explicitly installed Semibold face.
        let face = if weight == 600 { SEMIBOLD } else { CLASSIC };
        return resolve(pixels, weight, face, 4);
    }
    resolve(pixels, weight, cut.preferred(), 5)
}

pub(super) unsafe fn grayscale(cut: Cut, pixels: i32, weight: i32) -> H {
    resolve(pixels, weight, cut.preferred(), 4)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_faces_cover_cyrillic_at_common_dpis() {
        unsafe {
            let dc = CreateCompatibleDC(0);
            assert_ne!(dc, 0);
            for dpi in [96, 120, 144, 168, 192] {
                for weight in [400, 600] {
                    let f = at(Cut::Settings, (15 * dpi + 48) / 96, weight);
                    let old = SelectObject(dc, f);
                    assert!(exact_face(dc, CLASSIC) || (weight == 600 && exact_face(dc, SEMIBOLD)));
                    SelectObject(dc, old);
                    if f != GetStockObject(17) {
                        DeleteObject(f);
                    }
                }
            }
            DeleteDC(dc);
        }
    }
    #[test]
    fn missing_named_instance_falls_back_to_segoe_with_cyrillic() {
        unsafe {
            let f = resolve(14, 400, "Noivard Nonexistent Font", 5);
            let dc = CreateCompatibleDC(0);
            assert_ne!(dc, 0);
            let old = SelectObject(dc, f);
            assert!(exact_face(dc, CLASSIC));
            SelectObject(dc, old);
            DeleteDC(dc);
            if f != GetStockObject(17) {
                DeleteObject(f);
            }
        }
    }
}
