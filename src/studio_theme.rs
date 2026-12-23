//! Studio surface roles. The saved background remains a separate choice from
//! light/dark appearance and the private-window state; none changes geometry.
use super::App;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Palette {
    pub bg: u32,
    pub panel: u32,
    pub well: u32,
    pub hover: u32,
    pub active: u32,
    pub line: u32,
    pub text: u32,
    pub soft: u32,
    pub accent: u32,
    pub on_accent: u32,
    pub mark: u32,
    pub danger: u32,
    pub success: u32,
}

pub(crate) const TRICOLOR: usize = 4;
pub(crate) const THEME_COUNT: usize = TRICOLOR + 1;
pub(crate) const TRICOLOR_NAME: &str = "НАШИНСКАЯ";
pub(crate) const DARK_THEME_NAMES: [&str; THEME_COUNT] = ["Лёд", "Огонь", "Графит", "Нейтральный", TRICOLOR_NAME];
const LIGHT_THEME_NAMES: [&str; THEME_COUNT] = ["Лёд", "Огонь", "Шалфей", "Нейтральный", TRICOLOR_NAME];

pub(crate) fn theme_names(light: bool) -> &'static [&'static str; THEME_COUNT] {
    if light { &LIGHT_THEME_NAMES } else { &DARK_THEME_NAMES }
}
pub(crate) fn theme_name(light: bool, wallpaper: usize) -> &'static str {
    theme_names(light)
        .get(wallpaper)
        .copied()
        .unwrap_or("Нейтральный")
}

// Only the three original palettes ship raster wave assets. Other palettes
// use the procedural renderer; a saved theme must never index this table.
pub(crate) fn wave_asset(theme: usize, style: usize) -> Option<&'static str> {
    if style == 1 {
        ["ice", "ember", "mono"].get(theme).copied()
    } else {
        None
    }
}

pub(crate) fn for_app(a: &App) -> Palette {
    for_mode(a.prefs.v[5] == 1, a.prefs.v[6], a.private)
}

// Shared by the real Windows paint code and the source preview exporter.
pub(crate) fn start_stops(light: bool, theme: usize) -> [u32; 3] {
    use crate::motion::mix;
    let p = for_mode(light, theme, false);
    if theme == TRICOLOR {
        return if light { [0xeef2fa, 0xf9fafe, 0xf5eaf0] } else { [0x162138, 0x212a40, 0x291e2b] };
    }
    if theme == 3 {
        return if light { [0xf3f1ee, 0xf9f7f3, 0xece8e2] } else { [0x1e1e20, 0x272625, 0x1b1b1d] };
    }
    if light {
        [mix(p.bg, p.well, 0.56), p.well, mix(p.bg, p.mark, 0.06)]
    } else {
        [mix(p.bg, p.panel, 0.38), mix(p.panel, p.mark, 0.055), mix(p.bg, p.well, 0.48)]
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Pool {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub color: u32,
    pub strength: f32,
}

// Original tonal washes, sampled by GDI and represented by the same gradient
// stops in the source preview. A user's own photograph skips this path.
pub(crate) fn start_pools(light: bool, theme: usize) -> [Pool; 2] {
    use crate::motion::mix;
    let p = for_mode(light, theme, false);
    let (top, lower) = if theme == TRICOLOR {
        if light { (0xa7bdf4, 0xeab3be) } else { (0x395589, 0x643b4f) }
    } else if theme == 3 {
        if light { (0xe1c9b1, 0xd8c7bd) } else { (0x6b5246, 0x433e44) }
    } else if light {
        (mix(p.well, p.mark, 0.28), mix(p.well, p.hover, 0.74))
    } else {
        (mix(p.bg, p.mark, 0.36), mix(p.active, p.mark, 0.23))
    };
    [
        Pool { x: 0.30, y: 0.30, radius: 0.68, color: top, strength: if light { 0.42 } else { 0.52 } },
        Pool { x: 0.78, y: 0.60, radius: 0.62, color: lower, strength: if light { 0.34 } else { 0.39 } },
    ]
}

pub(crate) fn for_mode(light: bool, wallpaper: usize, private: bool) -> Palette {
    // Frame / raised surface / recessed field / hover / selected tab / divider /
    // primary text / secondary text / action / active mark.
    let [bg, panel, well, hover, active, line, text, soft, accent, mark] = match (light, wallpaper)
    {
        (false, 0) => [
            0x162326, 0x203034, 0x122025, 0x35494c, 0x34484c, 0x43585b, 0xecf5f3, 0xb3c9ca,
            0x9cd3dc, 0x94c6d0,
        ],
        (false, 1) => [
            0x251b18, 0x302421, 0x1d1513, 0x47352f, 0x48362e, 0x5a453d, 0xf9eee5, 0xd0b9aa,
            0xe9b494, 0xe5ae8c,
        ],
        (false, 2) => [
            0x1a1a1a, 0x242424, 0x151515, 0x383838, 0x2c2c2c, 0x484848, 0xeeeeee, 0xb8b8b8,
            0xc1d1c0, 0x9caf9b,
        ],
        (false, TRICOLOR) => [
            0x171f32, 0x202b44, 0x1a243c, 0x344763, 0x2f405e, 0x4c5d80, 0xf3f6ff, 0xb9c8e5,
            0x9bbbff, 0xee8d9c,
        ],
        (false, _) => [
            0x1d1d1f, 0x29292b, 0x202022, 0x3a393b, 0x39383a, 0x515052, 0xf4f0eb, 0xbdb7b3,
            0xe0ab90, 0xd29475,
        ],
        (true, 0) => [
            0xe9f1f1, 0xf5faf9, 0xfafdfc, 0xd7e7e8, 0xfafdfd, 0xb6cbd0, 0x172d33, 0x445d65,
            0x245f6d, 0x326d7a,
        ],
        (true, 1) => [
            0xf4e9e0, 0xfcf5ee, 0xfffaf5, 0xeedacd, 0xfffaf6, 0xd2bcac, 0x37251e, 0x695246,
            0x844c32, 0x8a5237,
        ],
        (true, 2) => [
            0xe7eae4, 0xf2f4ef, 0xfbfcf8, 0xd5ded2, 0xfafbf7, 0xb9c2b6, 0x273027, 0x535e50,
            0x435e45, 0x4f6950,
        ],
        (true, TRICOLOR) => [
            0xeaf0fb, 0xf4f7ff, 0xffffff, 0xdde6fa, 0xffffff, 0xb9c7e2, 0x1f2e4b, 0x495a76,
            0x284f98, 0xa83246,
        ],
        (true, _) => [
            0xeeeae5, 0xfaf8f5, 0xf6f3ee, 0xe9e1d9, 0xffffff, 0xd8cfc7, 0x2b2521, 0x635952,
            0x914c37, 0xa3593e,
        ],
    };
    let mut p = Palette {
        bg,
        panel,
        well,
        hover,
        active,
        line,
        text,
        soft,
        accent,
        mark,
        on_accent: if light { 0xffffff } else { 0x151816 },
        danger: if light { 0x973c40 } else { 0xf1a5a5 },
        success: if light { 0x386745 } else { 0xaad5b2 },
    };
    if private {
        // A second, persistent non-colour cue is the labelled padlock on the strip.
        let tint = if light { 0xe0d5ec } else { 0x302437 };
        for surface in [
            &mut p.bg,
            &mut p.panel,
            &mut p.well,
            &mut p.hover,
            &mut p.active,
            &mut p.line,
        ] {
            *surface = crate::motion::mix(*surface, tint, 0.36);
        }
        p.accent = if light { 0x654574 } else { 0xdec3eb };
        p.mark = if light { 0x71517e } else { 0xd1b1dd };
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Prefs;
    fn luminance(rgb: u32) -> f64 {
        let channel = |shift: u32| {
            let x = ((rgb >> shift) & 0xff) as f64 / 255.0;
            if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }
    fn contrast(a: u32, b: u32) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    #[test]
    fn optional_palette_appends_to_persisted_choices_and_preserves_existing_default() {
        assert_eq!(Prefs::default().v[6], if cfg!(feature = "preview") { 3 } else { 2 });
        assert_eq!(&theme_names(false)[..TRICOLOR], &["Лёд", "Огонь", "Графит", "Нейтральный"]);
        assert_eq!(&theme_names(true)[..TRICOLOR], &["Лёд", "Огонь", "Шалфей", "Нейтральный"]);
        for light in [0, 1] {
            for id in 0..THEME_COUNT {
                let mut p = Prefs::default();
                p.v[5] = light;
                p.v[6] = id;
                let decoded = Prefs::decode(&p.encode());
                assert_eq!(decoded.v[6], id);
                assert_eq!(decoded.v[5], light);
            }
            assert_eq!(theme_name(light == 1, TRICOLOR), "НАШИНСКАЯ");
        }
    }
    #[test]
    fn saved_wave_style_is_safe_for_every_palette() {
        let expected = [Some("ice"), Some("ember"), Some("mono"), None, None];
        for light in [0, 1] {
            for theme in 0..THEME_COUNT {
                for style in [0, 1] {
                    let mut p = Prefs::default();
                    p.v[5] = light;
                    p.v[6] = theme;
                    p.v[45] = style;
                    let restored = Prefs::decode(&p.encode());
                    assert_eq!(restored.v[6], theme);
                    assert_eq!(restored.v[45], style);
                    let asset = wave_asset(restored.v[6], restored.v[45]);
                    assert_eq!(asset, if style == 1 { expected[theme] } else { None });
                }
            }
        }
        assert_eq!(wave_asset(usize::MAX, 1), None);
    }

    #[test]
    fn optional_palette_keeps_readable_main_and_secondary_ink() {
        for light in [false, true] {
            for private in [false, true] {
                let p = for_mode(light, TRICOLOR, private);
                for text in [p.text, p.soft] {
                    for surface in [p.bg, p.panel, p.well, p.active] {
                        assert!(contrast(text, surface) >= 4.5, "{light} {private} {text:x} {surface:x}");
                    }
                }
                assert!(contrast(p.accent, p.well) >= 4.5);
                assert!(contrast(p.on_accent, p.accent) >= 4.5);
            }
        }
    }
}
