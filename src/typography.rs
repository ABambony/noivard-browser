// These are the named optical cuts of the Windows UI family, not a web font.
// Choose from design-space DIPs before scaling to pixels: moving a caption to
// a higher-DPI display must not promote it to the display cut.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Cut {
    Small,
    Text,
    Display,
    Settings,
}
impl Cut {
    pub fn for_dip(size: i32) -> Self {
        match size {
            ..=12 => Self::Small,
            13..=23 => Self::Text,
            _ => Self::Display,
        }
    }
    pub fn preferred(self) -> &'static str {
        match self {
            Self::Small => "Segoe UI Variable Small",
            Self::Text => "Segoe UI Variable Text",
            Self::Display => "Segoe UI Variable Display",
            Self::Settings => CLASSIC,
        }
    }
}

// Windows 10 and GDI setups which don't expose a variable named instance.
pub const CLASSIC: &str = "Segoe UI";
pub fn tab_weight(active: bool) -> i32 {
    if active {
        600
    } else {
        400
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn captions_body_and_headings_keep_distinct_optical_sizes() {
        assert_eq!(Cut::for_dip(12).preferred(), "Segoe UI Variable Small");
        assert_eq!(Cut::for_dip(13), Cut::for_dip(14)); // tabs and omnibox
        assert_eq!(Cut::for_dip(14).preferred(), "Segoe UI Variable Text");
        assert_eq!(Cut::for_dip(26).preferred(), "Segoe UI Variable Display");
        assert_ne!(Cut::for_dip(12), Cut::for_dip(24)); // same pixels at 200% / 100%
        assert_eq!((tab_weight(false), tab_weight(true)), (400, 600));
    }
    #[test]
    fn narrow_tab_keeps_long_cyrillic_title_out_of_close_button() {
        use crate::{ui::*, *};
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        let name = "Налаштування української мови та русский текст — документы за декабрь";
        a.add(Link::new(name, "https://example.org/"), true);
        for width in [660, 1000] {
            a.sync_motion(width, 650, false);
            let s = render(&a, width, 650);
            let title = s
                .list
                .iter()
                .find_map(|i| match i {
                    Item::Text(r, t, _, w, _, _) if t == name => Some((*r, *w)),
                    _ => None,
                })
                .unwrap();
            let close = s
                .hits
                .iter()
                .find(|(_, action)| *action == Act::Close(a.at))
                .unwrap()
                .0;
            assert_eq!(title.1, 600);
            assert!(title.0[2] > 0 && title.0[0] + title.0[2] <= close[0]);
        }
    }
}
