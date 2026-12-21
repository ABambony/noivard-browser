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

pub(crate) fn theme_names(light: bool) -> &'static [&'static str; 4] {
    if light {
        &["Лёд", "Огонь", "Шалфей", "Однотонный"]
    } else {
        &["Лёд", "Огонь", "Графит", "Однотонный"]
    }
}
pub(crate) fn theme_name(light: bool, wallpaper: usize) -> &'static str {
    theme_names(light)
        .get(wallpaper)
        .copied()
        .unwrap_or("Однотонный")
}

pub(crate) fn for_app(a: &App) -> Palette {
    for_mode(a.prefs.v[5] == 1, a.prefs.v[6], a.private)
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
        (false, _) => [
            0x1d1d1d, 0x272727, 0x181818, 0x393939, 0x363636, 0x4a4a4a, 0xf2f2f2, 0xbdbdbd,
            0xd6d6d6, 0xc9c9c9,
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
        (true, _) => [
            0xeaeaea, 0xf5f5f5, 0xfdfdfd, 0xdfdfdf, 0xffffff, 0xc2c2c2, 0x272727, 0x545454,
            0x505050, 0x575757,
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
