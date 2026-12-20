//! Explicit clipboard action only. Never rewrite a navigation or a stored URL.

// Use complete names only. Keys like "ref", "source", "id" or "si" can be
// essential to a site's routing, attribution or sharing permissions.
const MARKETING: &[&str] = &[
    "utm_source",
    "utm_medium",
    "utm_campaign",
    "utm_content",
    "utm_term",
    "utm_id",
    "utm_source_platform",
    "utm_creative_format",
    "utm_marketing_tactic",
    "gclid",
    "dclid",
    "gbraid",
    "wbraid",
    "fbclid",
    "msclkid",
    "yclid",
    "ttclid",
    "twclid",
    "igshid",
    "mc_cid",
    "mc_eid",
    "_ga",
    "_gl",
];

fn protected(key: &str) -> bool {
    // Leave ambiguous encodings and common signed/authenticated URLs intact.
    key.contains('%')
        || key.split(['-', '_', '.']).any(|part| {
            [
                "sig",
                "sign",
                "signature",
                "signed",
                "token",
                "auth",
                "hmac",
                "hash",
                "jwt",
                "policy",
                "expires",
                "key",
                "checksum",
                "hdnts",
                "hdnea",
            ]
            .iter()
            .any(|word| part.eq_ignore_ascii_case(word))
        })
}

pub fn clean_url(url: &str) -> Option<String> {
    if !super::web(url) {
        return None;
    }
    let (before_fragment, fragment) = url.split_at(url.find('#').unwrap_or(url.len()));
    let Some((base, query)) = before_fragment.split_once('?') else {
        return Some(url.to_owned());
    };
    if query.contains(';') {
        return Some(url.to_owned());
    }
    // Retain the original bytes, order, duplicates and empty values. Never
    // decode and re-encode a URL just to remove an unrelated key.
    let mut out = base.to_owned();
    let mut separator = '?';
    for pair in query.split('&') {
        let key = pair.split_once('=').map_or(pair, |(name, _)| name);
        if protected(key) {
            return Some(url.to_owned());
        }
        if MARKETING.iter().any(|name| key.eq_ignore_ascii_case(name)) {
            continue;
        }
        out.push(separator);
        out.push_str(pair);
        separator = '&';
    }
    out.push_str(fragment);
    Some(out)
}

/// The owner must be a live window on the calling UI thread.
#[cfg(windows)]
pub unsafe fn copy(h: isize, text: &str) -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn OpenClipboard(owner: isize) -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(format: u32, memory: isize) -> isize;
        fn CloseClipboard() -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> isize;
        fn GlobalLock(memory: isize) -> *mut u16;
        fn GlobalUnlock(memory: isize) -> i32;
        fn GlobalFree(memory: isize) -> isize;
    }
    if h == 0 || text.is_empty() || text.contains('\0') {
        return false;
    }
    let utf16: Vec<_> = text.encode_utf16().chain([0]).collect();
    // Prepare CF_UNICODETEXT before opening or emptying the clipboard.
    let mem = GlobalAlloc(0x0042, std::mem::size_of_val(utf16.as_slice()));
    if mem == 0 {
        return false;
    }
    let dst = GlobalLock(mem);
    if dst.is_null() {
        GlobalFree(mem);
        return false;
    }
    std::ptr::copy_nonoverlapping(utf16.as_ptr(), dst, utf16.len());
    GlobalUnlock(mem);
    if OpenClipboard(h) == 0 {
        GlobalFree(mem);
        return false;
    }
    let transferred = EmptyClipboard() != 0 && SetClipboardData(13, mem) != 0;
    let closed = CloseClipboard() != 0;
    // Ownership transfers to Windows only on a successful SetClipboardData.
    if !transferred {
        GlobalFree(mem);
    }
    transferred && closed
}

#[cfg(test)]
mod tests {
    use super::clean_url;

    #[test]
    fn removes_only_known_keys_and_leaves_fragment_untouched() {
        let url =
            "https://site.test/текст?UTM_Source=x&a=%2f+b&fbclid=9&a=2&ref=&yclid#?gclid=stay";
        assert_eq!(
            clean_url(url).as_deref(),
            Some("https://site.test/текст?a=%2f+b&a=2&ref=#?gclid=stay")
        );
        assert_eq!(
            clean_url("http://[::1]:81/p?gclid&msclkid=#ф").as_deref(),
            Some("http://[::1]:81/p#ф")
        );
    }

    #[test]
    fn leaves_ambiguous_and_signed_queries_unchanged() {
        for key in [
            "X-Amz-Signature",
            "X-Goog-Signature",
            "Signature",
            "sig",
            "oauth_signature",
            "auth_token",
            "%73ig",
            "hdnts",
            "Hash",
        ] {
            let url = format!("https://cdn.test/a?utm_campaign=summer&{key}=value&gclid=42");
            assert_eq!(clean_url(&url), Some(url));
        }
        for suffix in [
            "",
            "?",
            "#?utm_source=keep",
            "?utm_source=x;keep=y",
            "?utm_custom=z&source=x&si=a&ref=b",
            "?q=x%26gclid%3D1&&id=3&",
        ] {
            let url = format!("https://site.test/{suffix}");
            assert_eq!(clean_url(&url), Some(url));
        }
    }

    #[test]
    fn rejects_non_web_or_unsafe_addresses() {
        for url in [
            "",
            "about:blank",
            "javascript:alert(1)",
            "file:///a",
            "https://name:pass@host/",
            "https://host/\r\n",
        ] {
            assert_eq!(clean_url(url), None);
        }
    }
}
