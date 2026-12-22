//! Fixed browser-driven CDP messages for the ordinary-document shortcut.
//! Never accept a page message, arbitrary expression, or numeric context ID.
use serde_json::{json, Value};
use std::{cell::{Cell, RefCell}, time::{Duration, Instant}};

// During document-start registration keep at most one ordinary navigation.
// Stop discards its URL without leaving the optional setup state stuck.
pub struct FirstNavigation {
    until: Cell<Option<Instant>>,
    url: RefCell<Option<String>>,
}
impl FirstNavigation {
    pub fn new(started: Option<Instant>) -> Self {
        Self { until: Cell::new(started.map(|t| t + Duration::from_millis(750))), url: RefCell::new(None) }
    }
    pub fn stage(&self, url: &str, now: Instant, start_timer: impl FnOnce() -> bool) -> bool {
        if !self.until.get().is_some_and(|until| now < until) || !start_timer() { return false; }
        self.url.replace(Some(url.to_owned()));
        true
    }
    pub fn expired(&self, now: Instant) -> bool {
        self.until.get().is_some_and(|until| now >= until)
    }
    pub fn waiting(&self) -> bool { self.url.borrow().is_some() }
    pub fn stop(&self) -> bool { self.url.borrow_mut().take().is_some() }
    pub fn finish(&self) -> Option<String> {
        self.until.set(None);
        self.url.borrow_mut().take()
    }
}


pub const WORLD: &str = "NOIVARD.main.selection.v1";
pub const MAX_FRAME: usize = 16 * 1024;
pub const MAX_RESULT: usize = crate::translate::MAX_BRIDGE_RESULT + 512;

pub fn install_script() -> Value {
    json!({
        "source": include_str!("translate_witness.js").replace("/* SELECTION */", include_str!("translate_selection.js")),
        "worldName": WORLD
    })
}

fn ident(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}

pub fn root(raw: &str, source: &str) -> Option<String> {
    if raw.len() > MAX_FRAME { return None; }
    let v: Value = serde_json::from_str(raw).ok()?;
    let tree = v.get("frameTree")?.as_object()?;
    // Deliberately only frame-free pages in the first version. The private
    // world also requires a real key delivered to the very same root document.
    if tree.get("childFrames").is_some_and(|c| !c.as_array().is_some_and(Vec::is_empty)) { return None; }
    let f = tree.get("frame")?.as_object()?;
    if f.contains_key("parentId") { return None; }
    let url = f.get("url")?.as_str()?;
    let fragment = match f.get("urlFragment") {
        Some(x) => x.as_str().filter(|x| x.is_empty() || x.starts_with('#'))?,
        None => "",
    };
    if url.len() > 8192 || fragment.len() > 8192 || format!("{url}{fragment}") != source { return None; }
    f.get("id")?.as_str().filter(|s| ident(s)).map(str::to_owned)
}

pub fn context(raw: &str) -> Option<(String, String)> {
    if raw.len() > 2048 { return None; }
    let v: Value = serde_json::from_str(raw).ok()?;
    let c = v.get("context")?;
    if c.get("name")?.as_str()? != WORLD { return None; }
    let aux = c.get("auxData")?;
    if aux.get("isDefault")?.as_bool()? || aux.get("type")?.as_str()? != "isolated" { return None; }
    let frame = aux.get("frameId")?.as_str().filter(|s| ident(s))?;
    let unique = c.get("uniqueId")?.as_str().filter(|s| ident(s))?;
    Some((frame.to_owned(), unique.to_owned()))
}

pub fn evaluate(context: &str, source: &str, after_ms: u64) -> Value {
    // The only dynamic parameters are inert JSON string and integer data
    // inside a fixed call to the isolated world's private, frozen capability.
    json!({
        "expression": format!("globalThis.noivardMainSelectionV1?.take({}, {}) ?? null", json!(source), after_ms),
        "uniqueContextId": context, "returnByValue": true, "awaitPromise": true,
        "silent": true, "userGesture": false, "includeCommandLineAPI": false
    })
}

pub fn reply(raw: &str) -> Result<(u64, String), &'static str> {
    let no = crate::translate::EMPTY;
    if raw.len() > MAX_RESULT * 3 { return Err(no); }
    let outer: Value = serde_json::from_str(raw).map_err(|_| no)?;
    if outer.get("exceptionDetails").is_some() { return Err(no); }
    let result = outer.get("result").ok_or(no)?;
    if result.get("type").and_then(Value::as_str) != Some("object") ||
        result.get("subtype").is_some() || result.get("objectId").is_some() { return Err(no); }
    let value = result.get("value").and_then(Value::as_object).ok_or(no)?;
    if value.len() != 2 { return Err(no); }
    let receipt = value.get("receipt").and_then(Value::as_u64)
        .filter(|n| (1..=9_007_199_254_740_991).contains(n)).ok_or(no)?;
    let selected = value.get("selection").ok_or(no)?;
    crate::translate::decode_probe(&selected.to_string()).map(|text| (receipt, text))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stop_prevents_registration_or_timeout_from_reissuing_the_first_url() {
        let now = Instant::now();
        let nav = FirstNavigation::new(Some(now));
        assert!(nav.stage("https://a.test/", now, || true));
        assert!(nav.waiting() && nav.stop());
        assert!(!nav.waiting() && !nav.stop());
        assert_eq!(nav.finish(), None);
        assert!(!nav.stage("https://a.test/", now, || panic!("timer must not restart after setup")));
    }
    #[test]
    fn a_new_request_after_stop_uses_only_the_latest_url_until_timeout() {
        let now = Instant::now();
        let nav = FirstNavigation::new(Some(now));
        assert!(nav.stage("https://old.test/", now, || true));
        assert!(nav.stop());
        assert!(nav.stage("https://new.test/", now, || true));
        assert!(nav.stage("https://last.test/", now, || true));
        let timeout = now + Duration::from_millis(750);
        assert!(nav.expired(timeout) && !nav.stage("https://late.test/", timeout, || true));
        assert_eq!(nav.finish().as_deref(), Some("https://last.test/"));
        assert_eq!(nav.finish(), None);
        assert!(!FirstNavigation::new(None).stage("https://private.test/", now, || panic!("no setup")));
    }
    #[test]
    fn root_matches_exact_document_never_child_or_same_url_frame() {
        const SOURCE: &str = "https://a.test/";
        let tree = |kids: Value, url: &str| json!({"frameTree":{"frame":{"id":"R1","url":url}, "childFrames":kids}}).to_string();
        assert_eq!(root(&tree(json!([]), SOURCE),SOURCE).as_deref(),Some("R1"));
        assert!(root(&tree(json!([{"frame":{"id":"same","url":SOURCE}}]), SOURCE),SOURCE).is_none());
        assert!(root(&tree(Value::Null,SOURCE),SOURCE).is_none());
        assert!(root(&tree(json!([]),"https://b.test/"),SOURCE).is_none());
        let f = json!({"frameTree":{"frame":{"id":"R1","url":SOURCE,"urlFragment":"#a"}}}).to_string();
        assert_eq!(root(&f,"https://a.test/#a").as_deref(),Some("R1"));
        assert!(root(&f,SOURCE).is_none());
    }
    #[test]
    fn no_plain_context_or_exception_possible() {
        let context_json = |aux: Value| json!({"context":{"id":4,"name":WORLD,"uniqueId":"-123.5","auxData":aux}}).to_string();
        assert_eq!(context(&context_json(json!({"isDefault":false,"type":"isolated","frameId":"A"}))),
            Some(("A".into(),"-123.5".into())));
        assert!(context(&context_json(json!({"isDefault":true,"type":"default","frameId":"A"}))).is_none());
        assert!(context(&context_json(json!({"isDefault":false,"type":"isolated","frameId":5}))).is_none());
        assert_eq!(evaluate("-123.5","https://a.test/?s=%22",120)["uniqueContextId"],"-123.5");
        assert!(evaluate("-123.5","https://a.test/",0).get("contextId").is_none());
        assert_eq!(reply(r#"{"result":{"type":"object","value":{"receipt":9,"selection":{"status":"ok","text":"hello"}}}}"#),Ok((9,"hello".into())));
        assert!(reply(r#"{"result":{"type":"object","value":{"receipt":0,"selection":{"status":"ok","text":"hello"}}}}"#).is_err());
        assert!(reply(r#"{"result":{"type":"object","value":{"receipt":9007199254740992,"selection":{"status":"ok","text":"hello"}}}}"#).is_err());
        assert!(reply(r#"{"result":{"type":"object","value":{"status":"ok","text":"legacy"}}}"#).is_err());
        assert!(install_script().get("runImmediately").is_none());
        for invalid in [r#"{"result":{"type":"object","subtype":"null","value":null}}"#,
            r#"{"result":{"type":"object","objectId":"A"}}"#,
            r#"{"exceptionDetails":{},"result":{"type":"object","value":{"status":"ok","text":"bad"}}}"#] {
            assert!(reply(invalid).is_err());
        }
    }
}
