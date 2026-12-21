//! Explicitly reopening an ordinary page, not transferring a signed-in tab.
use super::App;

pub(crate) const FLAG: &str = "--noivard-guide";
pub(crate) const MAX_URL: usize = 8192;

// Deliberately narrower than the address bar. No search, local literals,
// single-label hosts, userinfo, known login URLs, non-default ports or
// ambiguous Chromium/IP spellings. Not a DNS or network sandbox.
pub(crate) fn origin(url: &str) -> Option<String> {
    if url.len() > MAX_URL || url.bytes().any(|c| c <= b' ' || c == 127 || c == b'\\') {
        return None;
    }
    let (scheme, rest) = url.split_once("://")?;
    if !matches!(scheme, "https" | "http") {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next()?;
    let (host, port) = match authority.split_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (authority, None),
    };
    if port.is_some_and(|p| !matches!((scheme, p), ("http", "80") | ("https", "443"))) {
        return None;
    }
    let h = host.to_ascii_lowercase();
    if h.len() > 253
        || h.split('.').count() < 2
        || !h.split('.').all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        || !h
            .rsplit('.')
            .next()?
            .bytes()
            .all(|c| c.is_ascii_alphabetic())
        || [
            "localhost",
            "local",
            "internal",
            "intranet",
            "lan",
            "home",
            "corp",
            "test",
            "invalid",
            "onion",
            "arpa",
        ]
        .iter()
        .any(|s| h.rsplit('.').next() == Some(*s))
    {
        return None;
    }
    // Do not replay common authentication/payment links, even where a reset
    // secret lives in the path or an OAuth code is supplied without state.
    let risky = |s: &str| {
        matches!(
            s,
            "accounts"
                | "auth"
                | "authentication"
                | "billing"
                | "checkout"
                | "login"
                | "oauth"
                | "oauth2"
                | "oidc"
                | "payment"
                | "signin"
                | "sign-in"
                | "verify"
                | "authorize"
                | "password-reset"
                | "reset-password"
                | "magic-link"
                | "sso"
        )
    };
    if risky(h.split('.').next()?) {
        return None;
    }
    let suffix = rest.get(authority.len()..)?;
    let decoded = super::tab_migration::percent_ascii(suffix);
    let path = decoded.split(['?', '#']).next()?;
    if path.split(['/', ';']).any(risky)
        || decoded
            .split(['?', '#', '&', ';'])
            .filter_map(|p| p.split_once('='))
            .any(|(k, v)| k == "code" && !v.is_empty())
    {
        return None;
    }
    super::tab_migration::checked_url(url)?;
    Some(format!("{scheme}://{h}"))
}

// A single bounded, length-prefixed message. The sender keeps the pipe open
// as the lifetime lease; no URL in command lines, files or named IPC.
pub(crate) fn read_target(mut input: impl std::io::Read) -> Option<String> {
    let mut size = [0u8; 4];
    input.read_exact(&mut size).ok()?;
    let size = u32::from_le_bytes(size) as usize;
    if !(1..=MAX_URL).contains(&size) {
        return None;
    }
    let mut bytes = vec![0u8; size];
    input.read_exact(&mut bytes).ok()?;
    let url = String::from_utf8(bytes).ok()?;
    origin(&url)?;
    Some(url)
}
pub(crate) fn write_target(mut output: impl std::io::Write, url: &str) -> std::io::Result<()> {
    if origin(url).is_none() {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    output.write_all(&(url.len() as u32).to_le_bytes())?;
    output.write_all(url.as_bytes())?;
    output.flush()
}

pub(crate) fn selected(a: &App, id: usize) -> Option<&str> {
    let t = a.tabs.get(a.at)?;
    if a.private
        || a.recovery_copy
        || a.page.is_some()
        || a.overlay_host.is_some()
        || t.id != id
        || !t.live
        || t.busy
        || t.crashed
    {
        return None;
    }
    origin(&t.link.url)?;
    Some(&t.link.url)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selected_requires_ordinary_current_stable_page() {
        let mut a = App::new(Default::default(), false, Default::default());
        let public = "https://map.example.org/guide";
        a.add(crate::Link::new("Map", public), true);
        let i = a.at;
        let id = a.tabs[i].id;
        assert!(selected(&a, id).is_none());
        a.tabs[i].live = true;
        assert_eq!(selected(&a, id), Some(public));
        assert!(selected(&a, id + 1).is_none());
        a.tabs[i].busy = true;
        assert!(selected(&a, id).is_none());
        a.tabs[i].busy = false;
        a.tabs[i].crashed = true;
        assert!(selected(&a, id).is_none());
        a.tabs[i].crashed = false;
        a.page = Some(1);
        assert!(selected(&a, id).is_none());
        a.page = None;
        a.overlay_host = Some(0);
        assert!(selected(&a, id).is_none());
        a.overlay_host = None;
        a.private = true;
        assert!(selected(&a, id).is_none());
        a.private = false;
        a.recovery_copy = true;
        assert!(selected(&a, id).is_none());
        a.recovery_copy = false;
        a.tabs[i].link.url = "https://map.example.org/?access_token=s".into();
        assert!(selected(&a, id).is_none());
    }
    #[test]
    fn bounded_handoff_preserves_exact_url_and_does_not_read_past_it() {
        let raw = "https://map.example.org/guide?q=map#north";
        let mut buf = vec![];
        write_target(&mut buf, raw).unwrap();
        buf.push(77);
        let mut slice = buf.as_slice();
        assert_eq!(read_target(&mut slice).as_deref(), Some(raw));
        assert_eq!(slice, [77]);
        for corrupt in [
            vec![],
            vec![1, 0],
            vec![255; 4],
            vec![10, 0, 0, 0, b'h'],
            vec![1, 0, 0, 0, 255],
        ] {
            assert!(read_target(corrupt.as_slice()).is_none());
        }
        assert!(write_target(vec![], "file:///x").is_err());
    }
    #[test]
    fn public_origins_and_boundaries() {
        assert_eq!(
            origin("https://Wiki.example.org:443/game?q=walkthrough#chapter"),
            Some("https://wiki.example.org".into())
        );
        assert_eq!(
            origin("http://docs.example.org/how-to"),
            Some("http://docs.example.org".into())
        );
        assert_ne!(
            origin("http://docs.example.org/how-to"),
            origin("https://docs.example.org/how-to")
        );
        assert_ne!(
            origin("https://docs.example.org/"),
            origin("https://docs.example.org.evil.org/")
        );
    }
    #[test]
    fn private_or_ambiguous_input_never_opens() {
        for u in [
            "https://a:b@wiki.example.org/",
            "file:///local",
            "noivard://history",
            "about:blank",
            "https://localhost./",
            "http://foo.local:80/",
            "http://10.2.0.1/",
            "http://[::1]/",
            "http://0x7f.0x1/",
            "http://0177.1/",
            "https://intranet/",
            "https://one.example.org:8080/",
            "https://wiki.example.org/\nsecret",
            "https://wiki.example.org/?access_token=secret",
            "https://wiki.example.org/#code=one&state=two",
            "https://wiki.example.org/@/../?password=test",
            "https://wiki.example.org\\@example.org/",
            "https://a.home.arpa/",
            "https://accounts.example.org/",
            "https://map.example.org/reset-password/this-is-a-token",
            "https://map.example.org/lo%67in/",
            "https://map.example.org/?code=private",
        ] {
            assert!(origin(u).is_none(), "{u}");
        }
    }
}
