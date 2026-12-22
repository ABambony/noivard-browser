//! Browser-owned display only. Neither title nor abbreviated origin is ever
//! written into the editable URL buffer.
use crate::{host, icon_origin, page_menu, ui::R, App, DOMAIN_ROOT_CLICK};

#[derive(Clone)]
pub(crate) struct Readout {
    pub origin: String,
    pub title: String,
    pub origin_box: R,
    pub title_box: R,
    pub origin_ink: u32,
    pub title_ink: u32,
    pub domain_target: Option<DomainTarget>,
}

#[derive(Default)]
pub(crate) struct Document {
    loading: Option<u64>,
    ready: Option<(String, String)>,
}
impl Document {
    pub(crate) fn start(&mut self, id: Option<u64>) {
        self.loading = id;
        self.ready = None;
    }
    pub(crate) fn complete(&mut self, id: Option<u64>, ok: bool, url: &str, title: &str) {
        if id.is_none() || self.loading != id { return; }
        self.loading = None;
        self.ready = (ok && host(url).is_some()).then(|| (url.to_owned(), title.chars().take(120).collect()));
    }
    pub(crate) fn source(&mut self, new_document: bool, url: &str, title: &str) {
        if new_document {
            self.ready = None;
        } else if let Some((old, _)) = &self.ready {
            if icon_origin(old).zip(icon_origin(url)).is_some_and(|(a, b)|a == b) {
                self.ready = Some((url.to_owned(), title.chars().take(120).collect()));
            } else {
                self.ready = None;
            }
        }
    }
    pub(crate) fn title(&mut self, url: &str, title: &str) {
        if let Some((current, value)) = &mut self.ready {
            if current == url { *value = title.chars().take(120).collect(); }
        }
    }
    pub(crate) fn is_current(&self, expected: &str) -> bool {
        self.ready.as_ref().is_some_and(|(url, _)| url == expected)
    }
    pub(crate) fn current_title(&self, expected: &str) -> Option<&str> {
        let (url, title) = self.ready.as_ref()?;
        (url == expected && !title.trim().is_empty()).then_some(title)
    }
}

/// HTTPS may omit the scheme in this presentation, HTTP never does. Ports,
/// IPv6 brackets, trailing root dots and all authority characters stay visible.
/// Use the checked UTS #46 ASCII form for IDNs, never ambiguous Unicode.
pub(crate) fn authority(url: &str) -> Option<String> {
    let hostname = host(url)?;
    let (scheme, _) = url.split_once("://")?;
    let (_, suffix) = icon_origin(url)?.split_once("://")?;
    let ascii = if hostname.starts_with('[') {
        hostname.to_ascii_lowercase()
    } else {
        let root = hostname.ends_with('.');
        let base = hostname.strip_suffix('.').unwrap_or(hostname);
        let mut ascii = idna::domain_to_ascii_strict(base).ok()?;
        if root && !ascii.is_empty() { ascii.push('.'); }
        ascii
    };
    if ascii.is_empty() { return None; }
    let prefix = if scheme.eq_ignore_ascii_case("http") { "http://" } else { "" };
    Some(format!("{prefix}{ascii}{}", &suffix[hostname.len()..]))
}

/// Derive the root only from the validated native URL. Do not guess a
/// primary domain, upgrade the scheme, or accept a title as a destination.
pub(crate) fn site_root(url: &str) -> Option<String> {
    let value = authority(url)?;
    if value.starts_with("http://") { Some(format!("{value}/")) }
    else { Some(format!("https://{value}/")) }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DomainTarget {
    pub page: page_menu::Target,
    pub root: String,
}
impl DomainTarget {
    pub(crate) fn current(a: &App) -> Option<Self> {
        if a.private || a.address_focus || a.prefs.v[DOMAIN_ROOT_CLICK] == 0 { return None; }
        let page = page_menu::Target::current(a)?;
        let root = site_root(&page.url)?;
        (page.url != root).then_some(Self { page, root })
    }
    pub(crate) fn matches(&self, a: &App) -> bool {
        Self::current(a).as_ref() == Some(self)
    }
}

/// Compare in physical pixels using the same local transform as EDIT paint;
/// separately rounded native child dimensions can differ by one pixel.
pub(crate) fn edit_hit(origin: R, input: R, point: (i32, i32), pixels: impl Fn(i32) -> i32) -> bool {
    let [x, y, w, h] = origin;
    let [left, top, iw, ih] = input;
    let (dx, dy) = (pixels(x - left), pixels(y - top));
    let (right, bottom) = ((dx + pixels(w)).min(pixels(iw)), (dy + pixels(h)).min(pixels(ih)));
    (dx.max(0)..right).contains(&point.0) && (dy.max(0)..bottom).contains(&point.1)
}
pub(crate) fn editable(focused: bool, composing: bool, retained_draft: bool, service: bool) -> bool {
    focused || composing || retained_draft || service
}

fn title_width(ch: char) -> i32 {
    match ch {
        'i' | 'l' | 'I' | '.' | ' ' | ':' | '!' | '|' => 5,
        'm' | 'w' | 'M' | 'W' => 12,
        c if c.is_ascii() => 8,
        _ => 14,
    }
}

fn shortened_title(title: &str, width: i32) -> String {
    if title.chars().map(title_width).sum::<i32>() + 8 <= width {
        return title.into();
    }
    let mut used = 0;
    let mut prefix: String = title.chars().take_while(|c| {
        used += title_width(*c);
        used <= width - 22 // ellipsis + a little renderer padding
    }).collect();
    prefix.truncate(prefix.trim_end().len());
    prefix.push('…');
    prefix
}

pub(crate) fn layout(
    url: &str, title: &str, [x, y, w, h]: R, center: i32, origin_ink: u32, title_ink: u32,
) -> Option<Readout> {
    let origin = authority(url)?;
    // Strip bidi/zero-width formatting from document-supplied chrome text.
    let clean: String = title.chars().filter(|c| !c.is_control() &&
        !matches!(*c, '\u{061c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'))
        .take(120).collect();
    let title = clean.trim();
    if title.is_empty() || title.eq_ignore_ascii_case(&origin) || title.eq_ignore_ascii_case(url) {
        return None;
    }
    // Conservative width for printable ASCII at 13 DIP. Never truncate an
    // authority to make room for a title, even at a narrower or scaled window.
    let origin_width: i32 = origin.bytes().map(|b| match b {
        b'm' | b'w' => 13,
        b'.' | b':' | b'-' | b'i' | b'l' | b'1' => 8,
        _ => 10,
    }).sum::<i32>() + 8;
    let half = (center - x - origin_width - 15).min(x + w - center - 2);
    if half < 42 { return None; }
    Some(Readout {
        origin, title: shortened_title(title, 2 * half),
        origin_box: [x + 1, y, origin_width - 1, h],
        title_box: [center - half, y, 2 * half, h],
        origin_ink, title_ink, domain_target: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn root_preserves_native_scheme_authority_port_and_idn_without_paths() {
        for (source, root) in [
            ("https://Example.test:8443/path?q=1#x", "https://example.test:8443/"),
            ("HTTP://[2001:DB8::2]:8888/path", "http://[2001:db8::2]:8888/"),
            ("https://bücher.example:444/abc", "https://xn--bcher-kva.example:444/"),
            ("https://example.test./a", "https://example.test./"),
            ("http://example.test?q=x", "http://example.test/"),
        ] { assert_eq!(site_root(source).as_deref(), Some(root)); }
        for source in ["https://user:pass@evil.test/a", "https://name%2eexample/a", "file:///local", "noivard://settings", "https://test:70000/a"] {
            assert_eq!(site_root(source), None, "{source}");
        }
    }

    #[test]
    fn real_renderer_bounds_click_to_the_idle_authority_and_keeps_normal_url_edit() {
        use crate::{Link, Prefs};
        let mut a = App::new(Prefs::default(), false, Default::default());
        let url = "http://example.test:8888/section";
        a.tabs[0].link = Link::new("Path", url);
        a.tabs[0].live = true;
        a.address_title = Some((a.tab().id, Link::new("Guide to this website", url)));
        for width in [660, 1176, 1866] {
            for l in [0, 1] {
                for compact in [0, 1] {
                    a.prefs.v[5] = l;
                    a.prefs.v[7] = compact;
                    a.prefs.v[DOMAIN_ROOT_CLICK] = 0;
                    let disabled = crate::ui::render(&a, width, 640);
                    assert!(disabled.address_readout.as_ref().and_then(|a| a.domain_target.as_ref()).is_none());
                    a.prefs.v[DOMAIN_ROOT_CLICK] = 1;
                    let enabled = crate::ui::render(&a, width, 640);
                    assert_eq!(enabled.input, disabled.input);
                    if width >= 1176 { assert!(enabled.address_readout.is_some()); }
                    if let Some(view) = enabled.address_readout {
                        assert_eq!(view.domain_target.as_ref().unwrap().root, "http://example.test:8888/");
                        let edit = enabled.input.unwrap().0;
                        for dpi in [96,120,144,168,192] {
                            let px = |n| (n * dpi + 48) / 96;
                            let [x, y, w, h] = view.origin_box;
                            let left = px(x - edit[0]); let top = px(y - edit[1]);
                            assert!(edit_hit(view.origin_box, edit, (left + px(w)/2, top + px(h)/2), px));
                            assert!(!edit_hit(view.origin_box, edit, (left - 1, top), px));
                            assert!(!edit_hit(view.origin_box, edit, (left + px(w), top), px));
                            assert!(!edit_hit(view.origin_box, edit, (px(view.title_box[0] - edit[0]), top + 1), px));
                        }
                    }
                    assert_eq!(a.tab().link.url, url);
                }
            }
        }
        assert_eq!(Prefs::decode(&a.prefs.encode()).v[DOMAIN_ROOT_CLICK], 1);
        assert_eq!(Prefs::default().v[DOMAIN_ROOT_CLICK], 0);
        let target = DomainTarget::current(&a).unwrap();
        a.address_focus = true;
        assert!(!target.matches(&a));
        assert!(crate::ui::render(&a, 1176, 640).address_readout.is_none());
        a.address_focus = false;
        a.private = true;
        assert!(!target.matches(&a));
        a.private = false;
        a.tabs[0].link.url = "http://example.test:8888/new".into();
        assert!(!target.matches(&a));
        a.tabs[0].link.url = target.root;
        assert!(DomainTarget::current(&a).is_none());
    }
    #[test]
    fn native_edit_owns_focus_composition_retained_drafts_and_services() {
        for flags in 0..16 {
            assert_eq!(editable(flags & 1 != 0, flags & 2 != 0, flags & 4 != 0, flags & 8 != 0), flags != 0);
        }
    }

    #[test]
    fn origin_presentation_uses_ascii_preserves_port_and_marks_plain_http() {
        for (url, label) in [
            ("https://github.com/a/b", "github.com"),
            ("HTTPS://EXAMPLE.com:8443/a", "example.com:8443"),
            ("http://[::1]:9123/path", "http://[::1]:9123"),
            ("https://bücher.example:444/path", "xn--bcher-kva.example:444"),
            ("https://xn--bcher-kva.example/a", "xn--bcher-kva.example"),
            ("https://example.test./a", "example.test."),
        ] {
            assert_eq!(authority(url).as_deref(), Some(label), "{url}");
        }
        for url in ["https://github.com@other.test/", "https://host%2eexample/", "noivard://settings", "https://good.test:70000/", "https://a\\bad"] {
            assert_eq!(authority(url), None, "{url}");
        }
    }
    #[test]
    fn verified_real_document_title_never_leaks_across_navigation_failure_or_overlap() {
        let mut s = Document::default();
        let a = "https://one.test/a";
        let b = "https://two.test/b";
        s.start(Some(1));
        s.source(true, a, "Old stale text");
        s.title(a, "No completion yet");
        assert_eq!(s.current_title(a), None);
        s.complete(Some(1), true, a, "Real page A");
        s.title(a, "A later title");
        assert_eq!(s.current_title(a), Some("A later title"));
        s.source(false, "https://one.test/a#here", "Same document");
        assert_eq!(s.current_title(a), None);
        assert_eq!(s.current_title("https://one.test/a#here"), Some("Same document"));
        s.start(Some(2));
        s.start(Some(3));
        s.complete(Some(2), true, b, "Stale completion");
        assert_eq!(s.current_title(b), None);
        s.complete(Some(3), false, b, "Error page");
        assert_eq!(s.current_title(b), None);
        s.start(Some(4));
        s.complete(Some(4), true, b, "Real page B");
        assert_eq!(s.current_title(b), Some("Real page B"));
        s.source(false, a, "Wrong origin");
        assert_eq!(s.current_title(a), None);
    }
    #[test]
    fn readout_never_overlaps_labels_or_shows_an_origin_prefix_as_an_origin() {
        let r = layout("https://github.com/a/b", "\u{202e}A real title", [40, 20, 680, 20], 380, 0, 0).unwrap();
        assert_eq!((&*r.origin, &*r.title), ("github.com", "A real title"));
        assert!(r.origin_box[0] + r.origin_box[2] < r.title_box[0]);
        assert_eq!(r.title_box[0]+r.title_box[2]/2, 380);
        let narrow = layout("https://github.com/a", "Release NOIVARD Browser 0.8.9 · Windows x64",
            [40, 20, 395, 20], 207, 0, 0).unwrap();
        assert_eq!(narrow.origin, "github.com");
        assert!(narrow.title.starts_with("Release ") && narrow.title.ends_with('…'));
        assert!(layout("https://really.long.example.test:8443", "Title", [40, 20, 320, 20], 198, 0, 0).is_none());
        assert!(layout("https://github.com", "  \u{200f} ", [40, 20, 680, 20], 380, 0, 0).is_none());
    }
}
