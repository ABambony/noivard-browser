// Windows x64 COM ABI. Slot numbers follow Microsoft WebView2 SDK 1.0.2903.40.
// All browser objects are used on one STA. Callbacks enqueue work for the UI thread.
use super::*;
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    rc::{Rc, Weak},
    sync::atomic::{AtomicU32, Ordering},
};
use win::{readw, signal, wide, Event, Rect, H};
#[path = "ext_options.rs"]
mod ext_options;
#[path = "ids.rs"]
mod ids;
use ids::*;
#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(a: H, b: u32) -> i32;
    fn CoTaskMemFree(p: H);
}
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(p: *const u16, f: H, flags: u32) -> H;
    fn GetProcAddress(p: H, f: *const u8) -> H;
}
#[link(name = "shlwapi")]
extern "system" {
    fn SHCreateStreamOnFileEx(
        path: *const u16,
        mode: u32,
        attrs: u32,
        create: i32,
        template: H,
        out: *mut H,
    ) -> i32;
}
unsafe fn slot<T: Copy>(p: H, i: usize) -> T {
    assert!(p != 0);
    std::mem::transmute_copy(&*(*(p as *const *const H)).add(i))
}
macro_rules! call{($p:expr,$i:expr $(,$ty:ty=>$v:expr)*)=>{{let p=$p;slot::<unsafe extern "system" fn(H,$($ty),*)->i32>(p,$i)(p,$($v),*)}}}
#[path = "guide_web.rs"]
mod guide_web;
pub(crate) use guide_web::GuideView;
#[path = "context.rs"]
pub(crate) mod context;
#[path = "ext_web.rs"]
mod ext_web;
pub(crate) use ext_web::TIMEOUT as EXTENSION_TIMEOUT;
#[path = "ext_picker.rs"]
mod ext_picker;
pub(crate) use ext_picker::folder as choose_extension_folder;

unsafe fn dropref(p: H) {
    if p != 0 {
        slot::<unsafe extern "system" fn(H) -> u32>(p, 2)(p);
    }
}
unsafe fn addref(p: H) {
    if p != 0 {
        slot::<unsafe extern "system" fn(H) -> u32>(p, 1)(p);
    }
}
fn guid(n: u128) -> [u8; 16] {
    let mut a = n.to_be_bytes();
    a[..4].reverse();
    a[4..6].reverse();
    a[6..8].reverse();
    a
}
unsafe fn qi(p: H, n: u128) -> H {
    let mut r = 0;
    if p != 0 {
        call!(p,0,*const u8=>guid(n).as_ptr(),*mut H=>&mut r);
    }
    r
}
unsafe fn obj(p: H, i: usize) -> H {
    let mut r = 0;
    call!(p,i,*mut H=>&mut r);
    r
}
unsafe fn get(p: H, i: usize) -> i32 {
    let mut v = 0;
    call!(p,i,*mut i32=>&mut v);
    v
}
unsafe fn strval(p: H, i: usize) -> String {
    let v = obj(p, i);
    if v == 0 {
        return String::new();
    }
    let s = readw(v as _);
    CoTaskMemFree(v);
    s
}
thread_local! {
 static FIND_DOCUMENTS:RefCell<HashMap<usize,u64>>=Default::default();
 static TRANSLATE_CONTEXTS:RefCell<HashMap<u64,HashMap<String,String>>>=Default::default();
 static ADDRESS_DOCUMENTS:RefCell<HashMap<usize,(u64,omnibox_readout::Document)>>=Default::default();
 static FIND_EPOCH:Cell<u64>=const{Cell::new(0)};
 static READY:Cell<Option<H>>=const{Cell::new(None)};
 static POLICY:Cell<[usize;OPTS.len()]>=const{Cell::new([0;OPTS.len()])};
 static RULES:RefCell<privacy::Rules>=Default::default();
 static BLOCKED:RefCell<HashMap<usize,privacy::Counters>>=Default::default();
 static ORIGINS:RefCell<HashMap<usize,String>>=RefCell::new(HashMap::new());
 static PAUSES:RefCell<privacy::SitePauses>=Default::default();
 static COUNT:Cell<u64>=const{Cell::new(0)};
 static HAD_STYLE:RefCell<HashSet<usize>>=RefCell::new(HashSet::new());
 static CSS_SEQUENCE:Cell<u32>=const{Cell::new(0)};
}
fn denied(id: usize, url: &str, kind: &str, method: &str) -> Option<String> {
    ORIGINS.with(|origins| {
        let origins = origins.borrow();
        let site = origins.get(&id).map_or("", String::as_str);
        if paused(id, site) {
            return None;
        }
        RULES.with(|r| network_shield::blocked(&r.borrow(), url, site, kind, method))
    })
}
fn count_denied(id: usize, host: String, context: i32) {
    BLOCKED.with(|m| m.borrow_mut().entry(id).or_default().record(host, context));
    COUNT.with(|q| q.set(q.get().saturating_add(1)));
}
unsafe fn refresh_style(v: H, id: usize) {
    let url = strval(v, 4);
    let Some(origin) = cosmetic::origin(&url) else {
        return;
    };
    let enabled = POLICY.with(|p| {
        let c = p.get();
        c[15] != 0 && c[20] != 0
    });
    let enabled = enabled && !paused(id, &privacy::site(&url).unwrap_or_default());
    let sheet = RULES.with(|r| cosmetic::sheet(&url, enabled, &r.borrow().exceptions));
    // If this tab has never received a stylesheet, there's nothing to remove.
    // Otherwise retain the knowledge across document navigations for BFCache.
    if sheet.is_none() && !HAD_STYLE.with(|h| h.borrow().contains(&id)) {
        return;
    }
    let sequence = CSS_SEQUENCE.with(|s| {
        let n = s.get().saturating_add(1);
        s.set(n);
        n
    });
    let payload = cosmetic::payload(&origin, sheet.as_deref().unwrap_or_default(), sequence);
    let callback = cb(ExecuteScriptCompletedHandler, id, 0);
    if call!(v,29,*const u16=>wide(&payload).as_ptr(),H=>callback.0) >= 0 && sheet.is_some() {
        HAD_STYLE.with(|h| h.borrow_mut().insert(id));
    }
}
fn new_find_document(id: usize) -> u64 {
    let generation = FIND_EPOCH.with(|v| { let n=v.get().saturating_add(1); v.set(n); n });
    FIND_DOCUMENTS.with(|m|m.borrow_mut().insert(id,generation));
    generation
}
fn advance_find_document(id:usize) {
    if find_document(id).is_some() {new_find_document(id);}
}
fn find_document(id: usize) -> Option<u64> {
    FIND_DOCUMENTS.with(|m|m.borrow().get(&id).copied())
}
pub(crate) fn page_document_stamp(t: &page_menu::Target) -> Option<(u64, u64)> {
    let generation = find_document(t.tab)?;
    ADDRESS_DOCUMENTS.with(|map| {
        let map = map.borrow();
        let (controller, doc) = map.get(&t.tab)?;
        doc.is_current(&t.url).then_some((*controller, generation))
    })
}


unsafe fn request_target(req: H) -> String {
    // Sec-Fetch-Dest is browser-generated. Missing/unknown means leave the
    // document alone, never infer frame-ness from domain or URL.
    let headers = obj(req, 9);
    if headers == 0 {
        return String::new();
    }
    let mut value: H = 0;
    call!(headers,3,*const u16=>wide("Sec-Fetch-Dest").as_ptr(),*mut H=>&mut value);
    dropref(headers);
    if value == 0 {
        return String::new();
    }
    let dest = readw(value as _);
    CoTaskMemFree(value);
    dest
}
pub fn blocked(id: usize) -> u64 {
    BLOCKED.with(|m| m.borrow().get(&id).map_or(0, |stats| stats.total))
}
pub fn report(id: usize) -> Vec<privacy::BlockedHost> {
    BLOCKED.with(|m| {
        m.borrow()
            .get(&id)
            .map(privacy::Counters::report)
            .unwrap_or_default()
    })
}
fn origin(id: usize, url: &str) {
    let site = privacy::site(url).unwrap_or_default();
    PAUSES.with(|p| p.borrow_mut().navigate(id, &site));
    ORIGINS.with(|o| o.borrow_mut().insert(id, site));
}
pub fn paused(id: usize, site: &str) -> bool {
    PAUSES.with(|p| p.borrow().paused(id, site, Instant::now()))
}
pub fn count() -> u64 {
    COUNT.with(Cell::get)
}
#[repr(C)]
struct Handler {
    table: *const [H; 4],
    vt: [H; 4],
    refs: AtomicU32,
    iid: [u8; 16],
    tab: usize,
    kind: u128,
    origin: Option<String>,
    env: H,
    suspend_pending: Option<Weak<Cell<bool>>>,
    find_tag: u64,
    address_owner: u64,
}
unsafe extern "system" fn query(s: *mut Handler, i: *const [u8; 16], out: *mut H) -> i32 {
    if out.is_null() || i.is_null() {
        return -2147467261;
    }
    *out = 0;
    if *i == (*s).iid || *i == guid(0x0000000000000000c000000000000046) {
        *out = s as H;
        retain(s);
        0
    } else {
        -2147467262
    }
}
unsafe extern "system" fn retain(s: *mut Handler) -> u32 {
    (*s).refs.fetch_add(1, Ordering::Relaxed) + 1
}
unsafe extern "system" fn release(s: *mut Handler) -> u32 {
    let n = (*s).refs.fetch_sub(1, Ordering::AcqRel) - 1;
    if n == 0 {
        drop(Box::from_raw(s))
    }
    n
}
unsafe extern "system" fn created(_s: *mut Handler, hr: i32, p: H) -> i32 {
    let v = if hr >= 0 { p } else { 0 };
    addref(v);
    READY.with(|q| q.set(Some(v)));
    0
}
unsafe extern "system" fn result(s: *mut Handler, hr: i32) -> i32 {
    let m = if hr < 0 {
        "Операция не выполнена"
    } else if (*s).kind == ClearBrowsingDataCompletedHandler {
        "Данные очищены"
    } else {
        "Снимок сохранён"
    };
    signal(Event::Note(m));
    0
}

// Read the PNG produced by the runtime, without fetching any site URLs ourselves.
unsafe extern "system" fn favicon(s: *mut Handler, hr: i32, stream: H) -> i32 {
    if hr < 0 || stream == 0 {
        return 0;
    }
    let Some(origin) = &(*s).origin else { return 0 };
    let mut png = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let mut n = 0;
        let hr =
            call!(stream,3,*mut u8=>chunk.as_mut_ptr(),u32=>chunk.len() as u32,*mut u32=>&mut n);
        if hr < 0 || n as usize > chunk.len() || png.len() + n as usize > 256 * 1024 {
            return 0;
        }
        png.extend_from_slice(&chunk[..n as usize]);
        if hr == 1 || n == 0 {
            break;
        }
    }
    if valid_icon(&png) {
        signal(Event::Favicon((*s).tab, origin.clone(), png))
    }
    0
}
unsafe extern "system" fn styled(_: H, _: i32, _: *const u16) -> i32 {
    // CSS may be refused by the document's policy. No error fallback or telemetry.
    0
}
unsafe fn bounded_protocol_json(raw: *const u16, max: usize) -> Option<String> {
    if raw.is_null() { return None; }
    let mut n = 0;
    while n <= max && *raw.add(n) != 0 { n += 1; }
    if n > max { return None; }
    String::from_utf16(std::slice::from_raw_parts(raw, n)).ok()
}
unsafe extern "system" fn translation_world(h: *mut Handler, _: H, args: H) -> i32 {
    if args == 0 { return 0; }
    let mut raw: H = 0;
    let result = call!(args,3,*mut H=>&mut raw);
    let context = if result >= 0 {
        bounded_protocol_json(raw as _, 2048).as_deref().and_then(translate_owned::context)
    } else { None };
    if raw != 0 { CoTaskMemFree(raw); }
    if let Some((frame, unique)) = context {
        TRANSLATE_CONTEXTS.with(|m| {
            if let Some(owner) = m.borrow_mut().get_mut(&(*h).address_owner) {
                if owner.len() < 32 || owner.contains_key(&frame) { owner.insert(frame, unique); }
            }
        });
    }
    0
}
unsafe extern "system" fn translation_cdp_reply(h: *mut Handler, hr: i32, raw: *const u16) -> i32 {
    let result = if hr >= 0 { bounded_protocol_json(raw, translate_owned::MAX_FRAME) } else { None };
    signal(Event::TranslateCdp((*h).tab, (*h).find_tag, (*h).env, result));
    0
}
struct TranslationEvents(H, i64, u64);
impl Drop for TranslationEvents {
    fn drop(&mut self) {
        TRANSLATE_CONTEXTS.with(|m| { m.borrow_mut().remove(&self.2); });
        unsafe { call!(self.0,4,i64=>self.1); dropref(self.0); }
    }
}
unsafe fn translation_listen(page: H, id: usize, owner: u64) -> Option<TranslationEvents> {
    // WebView2 SDK 1.0.2903.40: receiver factory slot 42, add/remove 3/4.
    let mut receiver: H = 0;
    let hr = call!(page,42,*const u16=>wide("Runtime.executionContextCreated").as_ptr(),*mut H=>&mut receiver);
    if hr < 0 || receiver == 0 { dropref(receiver); return None; }
    let cb = cb(0xe2fda4be5456406ca2613d452138362c, id, 0);
    let handler = &mut *(cb.0 as *mut Handler);
    handler.vt[3] = translation_world as *const () as H;
    handler.address_owner = owner;
    let mut token = 0i64;
    if call!(receiver,3,H=>cb.0,*mut i64=>&mut token) < 0 {
        dropref(receiver);
        return None;
    }
    TRANSLATE_CONTEXTS.with(|m| { m.borrow_mut().insert(owner, HashMap::new()); });
    Some(TranslationEvents(receiver, token, owner))
}
unsafe fn translation_cdp(page: H, id: usize, tag: u64, phase: H, method: &str, params: &str) -> bool {
    let callback = cb(CallDevToolsProtocolMethodCompletedHandler, id, phase);
    let handler = &mut *(callback.0 as *mut Handler);
    handler.vt[3] = translation_cdp_reply as *const () as H;
    handler.find_tag = tag;
    call!(page,36,*const u16=>wide(method).as_ptr(),*const u16=>wide(params).as_ptr(),H=>callback.0) >= 0
}
unsafe extern "system" fn suspended(s: *mut Handler, _: i32, _: i32) -> i32 {
    if let Some(pending) = (*s).suspend_pending.as_ref().and_then(Weak::upgrade) {
        pending.set(false);
        signal(Event::RefreshGameMemory);
    }
    0
}
unsafe extern "system" fn find_result(h: *mut Handler, hr: i32, value: *const u16) -> i32 {
    // The WebView owns this NUL-terminated pointer only for this call.
    let mut result = None;
    if hr >= 0 && !value.is_null() {
        let max = page_find::MAX_REPLY;
        let mut size = 0usize;
        while size <= max && *value.add(size) != 0 {size += 1;}
        if size <= max {
            result = String::from_utf16(std::slice::from_raw_parts(value,size)).ok();
        }
    }
    signal(Event::FindScript((*h).find_tag, result));
    0
}
unsafe extern "system" fn tab_history_result(h: *mut Handler, hr: i32, raw: *const u16) -> i32 {
    let tag = (*h).find_tag;
    if tag == 0 { return 0; }
    let mut result = None;
    if hr >= 0 && !raw.is_null() {
        let mut len = 0;
        while len <= tab_history::MAX_REPLY && *raw.add(len) != 0 { len += 1; }
        if len <= tab_history::MAX_REPLY {
            result = String::from_utf16(std::slice::from_raw_parts(raw, len)).ok();
        }
    }
    signal(Event::TabHistoryReply(tag, result));
    0
}
unsafe extern "system" fn site_storage_result(h: *mut Handler, hr: i32, raw: *const u16) -> i32 {
    let mut ok = false;
    if hr >= 0 && !raw.is_null() {
        let mut len = 0;
        while len <= 4096 && *raw.add(len) != 0 { len += 1; }
        if len <= 4096 {
            ok = String::from_utf16(std::slice::from_raw_parts(raw, len)).ok()
                .is_some_and(|json| site_controls::confirmed_storage_reply(&json));
        }
    }
    signal(Event::SiteControlDone((*h).find_tag, ok));
    0
}
unsafe extern "system" fn site_permission_result(h: *mut Handler, hr: i32) -> i32 {
    signal(Event::SiteControlDone((*h).find_tag, hr >= 0));
    0
}
unsafe fn scoped_saved_permissions(
    expected: &str, collection: H,
) -> Option<site_controls::PermissionStates> {
    if collection == 0 { return None; }
    let mut count = 0u32;
    if call!(collection,4,*mut u32=>&mut count) < 0 || count > site_controls::MAX_RULES_TO_FILTER {
        return None;
    }
    let mut state = site_controls::PermissionStates::new();
    for i in 0..count {
        let mut entry = 0;
        if call!(collection,3,u32=>i,*mut H=>&mut entry) < 0 || entry == 0 { return None; }
        let checked = (|| {
            let mut raw = 0;
            if call!(entry,4,*mut H=>&mut raw) < 0 || raw == 0 { return None; }
            let mut len = 0;
            let ptr = raw as *const u16;
            while len <= 4096 && *ptr.add(len) != 0 { len += 1; }
            let exact = (len <= 4096).then(|| String::from_utf16(std::slice::from_raw_parts(ptr, len)).ok()).flatten();
            CoTaskMemFree(raw);
            let origin_key = exact?;
            // All members' keys have to be examined because the official API
            // is a collection. Never read a nonmatching origin's kind/state.
            if site_controls::origin_for(&origin_key).as_deref() != Some(expected) {
                return Some(());
            }
            let mut kind = -1;
            let mut value = -1;
            if call!(entry,3,*mut i32=>&mut kind) < 0 || call!(entry,5,*mut i32=>&mut value) < 0 {
                return None;
            }
            state.insert(kind, value)
        })();
        dropref(entry);
        checked?;
    }
    Some(state)
}
unsafe extern "system" fn site_permissions_result(h: *mut Handler, hr: i32, collection: H) -> i32 {
    let saved = if hr >= 0 {
        (*h).origin.as_deref().and_then(|expected| scoped_saved_permissions(expected, collection))
    } else { None };
    signal(Event::SitePermissionReply((*h).find_tag, saved));
    0
}
struct Callback(H);
impl Drop for Callback {
    fn drop(&mut self) {
        unsafe { dropref(self.0) }
    }
}
fn cb(kind: u128, tab: usize, env: H) -> Callback {
    let f = if kind == CreateCoreWebView2EnvironmentCompletedHandler
        || kind == CreateCoreWebView2ControllerCompletedHandler
    {
        created as *const ()
    } else if kind == GetFaviconCompletedHandler {
        favicon as *const ()
    } else if kind == ExecuteScriptCompletedHandler {
        styled as *const ()
    } else if kind == CallDevToolsProtocolMethodCompletedHandler {
        tab_history_result as *const ()
    } else if kind == SetPermissionStateCompletedHandler {
        site_permission_result as *const ()
    } else if kind == GetNonDefaultPermissionSettingsCompletedHandler {
        site_permissions_result as *const ()
    } else if kind == TrySuspendCompletedHandler {
        suspended as *const ()
    } else if kind == ClearBrowsingDataCompletedHandler || kind == CapturePreviewCompletedHandler {
        result as *const ()
    } else {
        invoke as *const ()
    };
    let mut b = Box::new(Handler {
        table: std::ptr::null(),
        vt: [
            query as *const () as H,
            retain as *const () as H,
            release as *const () as H,
            f as H,
        ],
        refs: AtomicU32::new(1),
        iid: guid(kind),
        tab,
        kind,
        origin: None,
        env,
        suspend_pending: None,
        find_tag: 0,
        address_owner: 0,
    });
    b.table = &b.vt;
    Callback(Box::into_raw(b) as H)
}
unsafe fn navigation_id(args: H, vtable_index: usize) -> Option<u64> {
    let mut id = 0u64;
    (args != 0 && call!(args, vtable_index, *mut u64 => &mut id) >= 0).then_some(id)
}

unsafe fn navigation_flag(args: H, vtable_index: usize) -> Option<bool> {
    let mut value = 0i32;
    (args != 0 && call!(args, vtable_index, *mut i32 => &mut value) >= 0).then_some(value != 0)
}

fn address_document(h: &Handler, update: impl FnOnce(&mut omnibox_readout::Document)) {
    ADDRESS_DOCUMENTS.with(|state| {
        if let Some((owner, document)) = state.borrow_mut().get_mut(&h.tab) {
            if *owner == h.address_owner { update(document); }
        }
    })
}

unsafe extern "system" fn invoke(s: *mut Handler, v: H, a: H) -> i32 {
    let h = &*s;
    let id = h.tab;
    let cfg = POLICY.with(Cell::get);
    if v == 0 {
        return 0;
    }
    if h.kind == ContextMenuRequestedEventHandler && a != 0 {
        context::request(id, v, a, h.env != 0);
    } else if h.kind == HistoryChangedEventHandler {
        signal(Event::NavState(id, get(v, 38) != 0, get(v, 39) != 0));
    } else if h.kind == FocusChangedEventHandler {
        signal(Event::PaneFocus(id));
    } else if h.kind == ContentLoadingEventHandler {
        if a != 0 && get(a, 3) == 0 {
            refresh_style(v, id);
        }
    } else if h.kind == DocumentTitleChangedEventHandler
        || h.kind == SourceChangedEventHandler
        || h.kind == NavigationCompletedEventHandler
    {
        if h.kind == SourceChangedEventHandler {
            advance_find_document(id);
        }
        let u = strval(v, 4);
        let title = strval(v, 48);
        if h.kind == NavigationCompletedEventHandler {
            // ICoreWebView2NavigationCompletedEventArgs::get_NavigationId.
            let ticket = navigation_id(a, 5);
            let ok = navigation_flag(a, 3) == Some(true);
            address_document(h, |d| d.complete(ticket, ok, &u, &title));
        } else if h.kind == SourceChangedEventHandler {
            // Missing args cannot prove this remains the same document.
            let new_document = navigation_flag(a, 3) != Some(false);
            address_document(h, |d| d.source(new_document, &u, &title));
        } else {
            address_document(h, |d| d.title(&u, &title));
        }
        if web(&u) {
            origin(id, &u);
            // Same-document route changes can enter an auth/payment screen.
            // Completion also covers a document restored from the back-forward cache.
            if a != 0
                && ((h.kind == SourceChangedEventHandler && get(a, 3) == 0)
                    || (h.kind == NavigationCompletedEventHandler && get(a, 3) != 0))
            {
                refresh_style(v, id);
            }
            signal(Event::Update(
                id,
                Link::new(
                    if title.is_empty() {
                        host(&u).unwrap_or("")
                    } else {
                        &title
                    },
                    &u,
                ),
                h.kind == NavigationCompletedEventHandler,
                a != 0 && h.kind == NavigationCompletedEventHandler && get(a, 3) != 0,
            ));
        } else if h.kind == NavigationCompletedEventHandler {
            signal(Event::Busy(id, false))
        }
    } else if h.kind == FaviconChangedEventHandler {
        if let Some(origin) = icon_origin(&strval(v, 4)) {
            let q = qi(v, _15);
            if q != 0 {
                let callback = cb(GetFaviconCompletedHandler, id, 0);
                (*(callback.0 as *mut Handler)).origin = Some(origin.into());
                call!(q,112,i32=>0,H=>callback.0);
                dropref(q);
            }
        }
    } else if h.kind == IsDocumentPlayingAudioChangedEventHandler {
        // This controller may disappear before the event is drained. Pass
        // a hint to read the live controller, not a snapshot from this one.
        signal(Event::Sound(id));
    } else if a != 0 {
        if h.kind == ProcessFailedEventHandler {
            match get(a, 3) {
                kind @ (0 | 1) => signal(Event::Crashed(id, kind == 0)),
                2 => signal(Event::Note("Страница не отвечает")),
                _ => {}
            }
        } else if h.kind == NavigationStartingEventHandler {
            advance_find_document(id);
            let url = strval(a, 3);
            if !web(&url) && url != "about:blank" {
                call!(a,8,i32=>1);
            } else {
                // ICoreWebView2NavigationStartingEventArgs::get_NavigationId.
                let ticket = navigation_id(a, 9);
                address_document(h, |d| d.start(ticket));
                BLOCKED.with(|m| m.borrow_mut().remove(&id));
                origin(id, &url);
                signal(Event::Busy(id, true))
            }
        } else if h.kind == NewWindowRequestedEventHandler {
            call!(a,6,i32=>1);
            let u = strval(a, 3);
            if web(&u) {
                let blocked_host = (cfg[15] != 0)
                    .then(|| denied(id, &u, "popup", "GET"))
                    .flatten();
                if let Some(host) = blocked_host {
                    count_denied(id, host, -1);
                } else if cfg[16] == 0 || get(a, 8) != 0 {
                    signal(Event::Open(u, cfg[2] == 0, id));
                }
            }
        } else if h.kind == PermissionRequestedEventHandler {
            let i = match get(a, 4) {
                1 => 23,
                2 => 22,
                3 => 24,
                4 => 25,
                _ => 29,
            };
            if i < 29 && cfg[i] != 0 {
                // A global denial still applies to this request, but must not
                // silently become a saved site override after a site reset.
                let saved = qi(a, PermissionRequestedEventArgs3);
                if saved != 0 {
                    call!(saved,12,i32=>0);
                    dropref(saved);
                }
                call!(a,7,i32=>2);
            }
        } else if h.kind == AcceleratorKeyPressedEventHandler {
            if matches!(get(a, 3), 0 | 2) {
                let key = get(a, 4);
                // SDK physical status, slot 6. Match the same QWERTY
                // position as DOM KeyY, independent of VK_Y/QWERTZ.
                let mut physical = [0i32; 6];
                let translation = h.env != 0 && win::translate_modifiers()
                    && call!(a,6,*mut i32=>physical.as_mut_ptr()) >= 0
                    && physical[1] == 0x15 && physical[2] == 0;
                if translation {
                    // Leave the chord unhandled so the actual focused root
                    // can receive it. Never synthesize a DOM key.
                    if physical[0] == 1 && physical[4] == 0 && physical[5] == 0 {
                        if let (Some(generation), Ok(at)) =
                            (find_document(id), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)) {
                            signal(Event::TranslateChord(id, h.address_owner, generation, at.as_millis() as u64));
                        }
                    }
                } else if let Some(e) = win::shortcut(key) {
                    call!(a,8,i32=>1);
                    signal(e)
                }
            }
        } else if h.kind == WebResourceRequestedEventHandler {
            let k = get(a, 7);
            if k >= 1 && (cfg[15] != 0 || cfg[21] == 0) {
                let hide_image = k == 3 && cfg[21] == 0;
                let mut denied_host = None;
                if !hide_image && cfg[15] != 0 {
                    let req = obj(a, 3);
                    if req != 0 {
                        let dest = if k == 1 {
                            request_target(req)
                        } else {
                            String::new()
                        };
                        if let Some(kind) = network_shield::resource(k, &dest) {
                            denied_host = denied(id, &strval(req, 3), kind, &strval(req, 5));
                        }
                        dropref(req);
                    }
                }
                if hide_image || denied_host.is_some() {
                    let mut r = 0;
                    call!(h.env,4,H=>0,i32=>403,*const u16=>wide("Blocked").as_ptr(),*const u16=>wide("Cache-Control: no-store").as_ptr(),*mut H=>&mut r);
                    if r != 0 {
                        let hr = call!(a,5,H=>r);
                        dropref(r);
                        if hr < 0 {
                            return 0;
                        }
                        if let Some(host) = denied_host {
                            count_denied(id, host, k);
                        }
                    }
                }
            }
        } else if h.kind == DownloadStartingEventHandler {
            let d = obj(a, 10);
            if d != 0 {
                addref(a);
                signal(Event::SaveAs(id, a, d, strval(a, 6), cfg[26] != 0))
            } else {
                call!(a,5,i32=>1);
            }
        }
    }
    0
}

pub unsafe fn download_dir(prefs: &Prefs) -> PathBuf {
    if !prefs.folder.is_empty() {
        return prefs.folder.clone().into();
    }
    #[link(name = "shell32")]
    extern "system" {
        fn SHGetKnownFolderPath(id: *const u8, flags: u32, token: H, out: *mut H) -> i32;
    }
    let mut p = 0;
    let downloads = guid(0x374de290123f4565916439c4925e467b);
    if SHGetKnownFolderPath(downloads.as_ptr(), 0, 0, &mut p) >= 0 && p != 0 {
        let path = readw(p as _);
        CoTaskMemFree(p);
        return path.into();
    }
    PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Downloads")
}

// The operation owns the reference returned by get_DownloadOperation until
// the final state, independently of the deferred DownloadStarting callback.
pub struct Operation(H);
impl Drop for Operation {
    fn drop(&mut self) {
        unsafe { dropref(self.0) }
    }
}
impl Operation {
    pub unsafe fn refresh(&self, e: &mut downloads::Entry) {
        use downloads::State::*;
        let p = self.0;
        let mut state = 0;
        if call!(p,16,*mut i32=>&mut state) < 0 {
            e.update(Error(-1), false, e.received, e.total);
            return;
        }
        let mut total = 0i64;
        let mut received = e.received as i64;
        call!(p,12,*mut i64=>&mut total);
        call!(p,13,*mut i64=>&mut received);
        let reason = if state == 1 { get(p, 17) } else { 0 };
        let result = match (state, reason) {
            (2, _) => Done,
            (0, _) => Running,
            (1, 26) => Cancelled,
            (1, 28) => Paused,
            _ => Error(reason),
        };
        if result == Done {
            let path = strval(p, 15);
            if !path.is_empty() {
                e.path = path
            }
        }
        e.update(
            result,
            state == 1 && get(p, 21) != 0,
            received.max(0) as u64,
            total.max(0) as u64,
        );
    }
    pub unsafe fn command(&self, cmd: downloads::Command) -> bool {
        use downloads::Command::*;
        let i = match cmd {
            Cancel => 18,
            Pause => 19,
            Resume => 20,
            _ => return false,
        };
        call!(self.0, i) >= 0
    }
}
pub unsafe fn save_as(a: H, d: H, path: Option<&str>, ask: bool) -> Option<Operation> {
    let op = obj(a, 3);
    let ok = op != 0
        && path.is_some_and(|s| {
            Path::new(s).is_absolute() && (!ask || call!(a,7,*const u16=>wide(s).as_ptr()) >= 0)
        })
        && call!(a,9,i32=>1) >= 0;
    if !ok {
        call!(a,5,i32=>1);
    }
    let hr = call!(d, 3);
    dropref(d);
    dropref(a);
    if ok && hr >= 0 {
        Some(Operation(op))
    } else {
        dropref(op);
        None
    }
}
unsafe fn listen(p: H, idx: usize, kind: u128, id: usize, env: H) {
    let c = cb(kind, id, env);
    if [NavigationStartingEventHandler, NavigationCompletedEventHandler,
        SourceChangedEventHandler, DocumentTitleChangedEventHandler, AcceleratorKeyPressedEventHandler].contains(&kind)
    {
        let owner = ADDRESS_DOCUMENTS.with(|m| m.borrow().get(&id).map_or(0, |x| x.0));
        (*(c.0 as *mut Handler)).address_owner = owner;
    }
    let mut token = 0i64;
    call!(p,idx,H=>c.0,*mut i64=>&mut token);
}
unsafe fn wait(hr: i32) -> H {
    if hr < 0 {
        return 0;
    }
    loop {
        if let Some(x) = READY.with(Cell::take) {
            return x;
        }
        if !win::pump(false) {
            return 0;
        }
    }
}
struct Page {
    find_controller: u64,
    translation_events: Option<TranslationEvents>,
    translation_ready: bool,
    translation_last: Option<(u64, u64)>,
    translation_until: Cell<Option<Instant>>,
    translation_navigation: RefCell<Option<String>>,
    host: win::service_host::WebHost,
    c: H,
    v: H,
    audio: H,
    suspend: H,
    suspend_pending: Rc<Cell<bool>>,
    memory: H,
    memory_policy: game_bridge::Policy,
    memory_applied: Option<((bool, bool, bool, bool), Instant)>,
    normal_at: Option<Instant>,
    shown: bool,
    zoom: i32,
}
impl Drop for Page {
    fn drop(&mut self) {
        self.translation_events.take();
        unsafe {
            if self.memory_policy.low && self.memory != 0 && !self.suspend_pending.get() {
                // Best-effort only; a user-requested close is never blocked by a hint.
                call!(self.memory,120,i32=>0);
            }
            call!(self.c, 24);
            for p in [self.memory, self.audio, self.suspend, self.v, self.c] {
                dropref(p)
            }
        }
    }
}
const MEMORY_RETRY: Duration = Duration::from_secs(1);
const LEGACY_HANDOFF: Duration = Duration::from_millis(250);

struct MemoryApi<'a> {
    id: usize,
    controller: H,
    suspend: H,
    audio: H,
    memory: H,
    pending: &'a Rc<Cell<bool>>,
    normal_at: &'a mut Option<Instant>,
}
impl game_bridge::View for MemoryApi<'_> {
    fn suspended(&mut self) -> Option<bool> {
        let mut value = 0i32;
        (self.suspend != 0 && unsafe { call!(self.suspend,70,*mut i32=>&mut value) } >= 0)
            .then_some(value != 0)
    }
    fn resume(&mut self) -> bool {
        self.suspend != 0 && unsafe { call!(self.suspend, 69) } >= 0
    }
    fn try_suspend(&mut self) {
        if self.suspend == 0 || self.pending.replace(true) {
            return;
        }
        let cb = cb(TrySuspendCompletedHandler, self.id, 0);
        unsafe {
            (*(cb.0 as *mut Handler)).suspend_pending = Some(Rc::downgrade(self.pending));
            if call!(self.suspend,68,H=>cb.0) < 0 {
                self.pending.set(false);
            }
        }
    }
    fn quiet(&mut self) -> bool {
        // _8 treats muted but currently playing documents as playing. A
        // missing interface or failed get cannot certify a quiet view.
        let mut visible=1i32;
        let mut playing=1i32;
        self.audio != 0
            && unsafe { call!(self.controller,3,*mut i32=>&mut visible) } >= 0
            && visible == 0
            && unsafe { call!(self.audio,87,*mut i32=>&mut playing) } >= 0
            && playing == 0
    }
    fn hint(&mut self, low: bool) -> bool {
        if self.memory == 0 || unsafe { call!(self.memory,120,i32=>i32::from(low)) } < 0 {
            return false;
        }
        *self.normal_at = (!low).then(Instant::now);
        true
    }
}

impl Page {
    fn supported(&self) -> bool {
        self.memory != 0 && self.audio != 0 && self.suspend != 0
    }
    fn reconcile_memory(&mut self, id: usize, active: bool, eligible: bool, protected: bool) {
        let pending = self.suspend_pending.get();
        let key = (active, eligible, protected, pending);
        let now = Instant::now();
        if self
            .memory_applied
            .is_some_and(|(previous, t)| previous == key && now.duration_since(t) < MEMORY_RETRY)
        {
            return;
        }
        self.memory_applied = Some((key, now));
        let eligible = eligible && self.supported();
        let mut view = MemoryApi {
            id,
            controller: self.c,
            suspend: self.suspend,
            audio: self.audio,
            memory: self.memory,
            pending: &self.suspend_pending,
            normal_at: &mut self.normal_at,
        };
        if active {
            self.memory_policy
                .game(pending, eligible, protected, &mut view);
        } else {
            self.memory_policy.normalize(pending, &mut view);
        }
    }
    fn legacy_sleep(&mut self, id: usize, sleep: bool) {
        if self.suspend == 0 || self.normal_at.is_some_and(|t| t.elapsed() < LEGACY_HANDOFF) {
            return;
        }
        self.normal_at = None;
        let mut view = MemoryApi {
            id,
            controller: self.c,
            suspend: self.suspend,
            audio: self.audio,
            memory: self.memory,
            pending: &self.suspend_pending,
            normal_at: &mut self.normal_at,
        };
        self.memory_policy
            .legacy(sleep, view.pending.get(), &mut view);
    }
}

fn legacy_sleep_target(a: &App, t: &Tab, show: bool) -> bool {
    !show
        && a.prefs.v[12] > 0
        && !t.playing
        && !t.pinned
        && !t.busy
        && t.id != a.tab().id
        && !a.downloads.iter().any(|e| e.tab == t.id && e.active())
}
pub struct Engine {
    ext_allowed: bool,
    ext_manager: Option<ext_web::Manager>,
    dll: H,
    env: H,
    pages: HashMap<usize, Page>,
    h: H,
    profile: H,
}
impl Drop for Engine {
    fn drop(&mut self) {
        self.ext_manager.take();
        self.pages.clear();
        unsafe {
            dropref(self.profile);
            dropref(self.env)
        }
    }
}
impl Engine {
    pub unsafe fn new(h: H) -> Self {
        CoInitializeEx(0, 2);
        Self {
            ext_allowed: false,
            ext_manager: None,
            dll: 0,
            env: 0,
            pages: HashMap::new(),
            h,
            profile: 0,
        }
    }
    unsafe fn init(&mut self, dir: &Path, private: bool) -> bool {
        if self.env != 0 {
            return true;
        }
        let Some(path) = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|v| v.join("WebView2Loader.dll")))
        else {
            return false;
        };
        if self.dll == 0 {
            self.dll = LoadLibraryExW(wide(&path.to_string_lossy()).as_ptr(), 0, 0x900);
        }
        let dll = self.dll;
        if dll == 0 {
            return false;
        }
        let f = GetProcAddress(dll, b"CreateCoreWebView2EnvironmentWithOptions\0".as_ptr());
        if f == 0 {
            return false;
        }
        let create: unsafe extern "system" fn(H, *const u16, H, H) -> i32 = std::mem::transmute(f);
        let callback = cb(CreateCoreWebView2EnvironmentCompletedHandler, 0, 0);
        // InPrivate controllers also use a separate data folder and never opt in.
        // A still-running older browser may own the normal folder with incompatible
        // environment options. Keep browsing available, but never claim extension support.
        let folder = wide(
            &dir.join(if private { "PrivateWeb" } else { "Web" })
                .to_string_lossy(),
        );
        self.ext_allowed = false;
        if !private {
            let options = ext_options::enabled();
            self.env = wait(create(0, folder.as_ptr(), options.0, callback.0));
            self.ext_allowed = self.env != 0;
        }
        if self.env == 0 {
            self.env = wait(create(0, folder.as_ptr(), 0, callback.0));
        }
        self.env != 0
    }
    pub unsafe fn create(&mut self, id: usize, a: &App) -> bool {
        if self.pages.contains_key(&id) {
            return true;
        }
        if !self.init(&a.dir, a.private) {
            return false;
        }
        let Some(host) = win::service_host::WebHost::new(self.h) else {
            return false;
        };
        let callback = cb(CreateCoreWebView2ControllerCompletedHandler, id, 0);
        let c = if a.private {
            let e = qi(self.env, Environment10);
            if e == 0 {
                return false;
            }
            let opts = obj(e, 20);
            let val = if opts == 0 || call!(opts,6,i32=>1) < 0 {
                0
            } else {
                wait(call!(e,21,H=>host.window,H=>opts,H=>callback.0))
            };
            dropref(opts);
            dropref(e);
            val
        } else {
            wait(call!(self.env,3,H=>host.window,H=>callback.0))
        };
        if c == 0 {
            return false;
        }
        call!(c,4,i32=>0);
        let v = obj(c, 25);
        if v == 0 {
            dropref(c);
            return false;
        }
        let controller = new_find_document(id);
        ADDRESS_DOCUMENTS.with(|m| m.borrow_mut().insert(id, (controller, Default::default())));
        listen(c, 15, FocusChangedEventHandler, id, 0);
        let translation_events = if a.private { None } else { translation_listen(v, id, controller) };
        let translation_starting = translation_events.is_some()
            && translation_cdp(v, id, controller, 0, "Runtime.enable", "{}");
        listen(c, 19, AcceleratorKeyPressedEventHandler, id, if translation_events.is_some() { 1 } else { 0 });
        for (idx, kind) in [
            (7, NavigationStartingEventHandler),
            (9, ContentLoadingEventHandler),
            (11, SourceChangedEventHandler),
            (13, HistoryChangedEventHandler),
            (15, NavigationCompletedEventHandler),
            (23, PermissionRequestedEventHandler),
            (25, ProcessFailedEventHandler),
            (44, NewWindowRequestedEventHandler),
            (46, DocumentTitleChangedEventHandler),
            (55, WebResourceRequestedEventHandler),
        ] {
            listen(v, idx, kind, id, self.env)
        }
        // The source-kinds API also covers cross-origin iframe resources.
        // Do not attribute profile-wide service/shared worker requests to an
        // arbitrary tab (its site opt-out and per-tab counts would be wrong).
        let frames = qi(v, _22);
        let modern =
            frames != 0 && call!(frames,123,*const u16=>wide("*").as_ptr(),i32=>0,i32=>1) >= 0;
        dropref(frames);
        if !modern {
            call!(v,57,*const u16=>wide("*").as_ptr(),i32=>0);
        }
        let menus = qi(v, _11);
        if menus != 0 {
            // Legacy translation offers no right-click action. Metadata is
            // observed only for the disposable fixture's native-veto proof.
            let diagnostic = !a.private && std::env::var_os("NOIVARD_FIXTURE_CONTEXT_DIAGNOSTICS").is_some_and(|v| v == "1");
            listen(menus, 100, ContextMenuRequestedEventHandler, id, if diagnostic { 1 } else { 0 });
            dropref(menus);
        }
        let icons = qi(v, _15);
        if icons != 0 {
            listen(icons, 109, FaviconChangedEventHandler, id, 0);
            dropref(icons)
        }
        let dl = qi(v, _4);
        if dl != 0 {
            listen(dl, 75, DownloadStartingEventHandler, id, self.env);
            dropref(dl)
        }
        let audio = qi(v, _8);
        if audio != 0 {
            listen(
                audio,
                85,
                IsDocumentPlayingAudioChangedEventHandler,
                id,
                self.env,
            );
        }
        if self.profile == 0 {
            let q = qi(v, _13);
            if q != 0 {
                self.profile = obj(q, 105);
                dropref(q)
            }
        }
        self.pages.insert(
            id,
            Page {
                find_controller: controller,
                translation_events,
                translation_ready: false,
                translation_last: None,
                translation_until: Cell::new(translation_starting.then(|| Instant::now() + Duration::from_millis(750))),
                translation_navigation: RefCell::new(None),
                host,
                c,
                v,
                audio,
                suspend: qi(v, _3),
                suspend_pending: Default::default(),
                memory: qi(v, _19),
                memory_policy: Default::default(),
                memory_applied: None,
                normal_at: None,
                shown: false,
                zoom: 0,
            },
        );
        self.apply(a);
        // Refresh even before the first playback transition; the queue will
        // read the page that is actually present when this hint is handled.
        signal(Event::Sound(id));
        true
    }
    pub(crate) unsafe fn current_source(&self, id: usize) -> Option<String> {
        let page=self.pages.get(&id)?;
        let url = strval(page.v,4);
        web(&url).then_some(url)
    }
    pub(crate) fn owns_find_controller(&self, ticket: &page_find::Ticket) -> bool {
        self.pages.get(&ticket.tab).is_some_and(|p|p.find_controller==ticket.controller)
    }
    pub(crate) unsafe fn find_ticket(&self,t:&Tab) -> Option<page_find::Ticket> {
        self.find_ticket_checked(t).ok()
    }
    pub(crate) unsafe fn find_ticket_checked(&self,t:&Tab) -> Result<page_find::Ticket, &'static str> {
        if !t.live { return Err("ticket-not-live"); }
        if t.busy { return Err("ticket-busy"); }
        if t.crashed { return Err("ticket-crashed"); }
        let p=self.pages.get(&t.id).ok_or("ticket-controller")?;
        let mut asleep = 1i32;
        // Without a positive IsSuspended query, never execute against this
        // controller: ExecuteScript should not wake a sleeping tab.
        if p.suspend_pending.get() { return Err("ticket-suspend-pending"); }
        if p.suspend==0 { return Err("ticket-suspend-interface"); }
        if call!(p.suspend,70,*mut i32=>&mut asleep)<0 { return Err("ticket-suspend-query"); }
        if asleep!=0 { return Err("ticket-asleep"); }
        let generation=find_document(t.id).ok_or("ticket-document")?;
        let url=self.current_source(t.id).ok_or("ticket-source")?;
        if url!=t.link.url { return Err("ticket-source-mismatch"); }
        if tab_migration::checked_url(&url).is_none() { return Err("ticket-url"); }
        Ok(page_find::Ticket{tab:t.id,controller:p.find_controller,generation,url})
    }
    pub(crate) unsafe fn find_valid(&self,ticket:&page_find::Ticket,a:&App)->bool {
        !a.private && a.tabs.iter().find(|t|t.id==ticket.tab)
            .and_then(|t| self.find_ticket(t)).as_ref()==Some(ticket)
    }
    pub(crate) unsafe fn find_script(
        &self,ticket:&page_find::Ticket,tag:u64,args:&serde_json::Value,a:&App
    )->bool {
        if !self.find_valid(ticket,a) {return false}
        let Some(p)=self.pages.get(&ticket.tab) else {return false};
        // The only interpolated input is JSON data; scanning never receives
        // typed words and reveal only receives an anchor from this document.
        let script=format!("({})({})",include_str!("page_find_probe.js"),args);
        let cb=cb(ExecuteScriptCompletedHandler,ticket.tab,0);
        let handler=&mut *(cb.0 as *mut Handler);
        handler.vt[3]=find_result as *const () as H;
        handler.find_tag=tag;
        call!(p.v,29,*const u16=>wide(&script).as_ptr(),H=>cb.0)>=0
    }
    pub unsafe fn playing(&self, id: usize) -> bool {
        self.pages.get(&id).is_some_and(|p| {
            // ICoreWebView2_8::get_IsDocumentPlayingAudio includes active
            // playback from muted documents; this is not an output peak meter.
            p.audio != 0 && get(p.audio, 87) != 0
        })
    }
    pub(crate) unsafe fn translation_setup(&mut self, id: usize, controller: u64, phase: H, raw: Option<&str>) {
        let Some(p) = self.pages.get_mut(&id).filter(|p| p.find_controller == controller && p.translation_events.is_some()) else { return; };
        let parsed = raw.and_then(|r| serde_json::from_str::<serde_json::Value>(r).ok());
        let empty = parsed.as_ref().and_then(serde_json::Value::as_object).is_some_and(|m| m.is_empty());
        if phase == 0 && empty && translation_cdp(p.v, id, controller, 1, "Page.enable", "{}") { return; }
        if phase == 1 && empty && translation_cdp(p.v, id, controller, 4,
            "Page.addScriptToEvaluateOnNewDocument", &translate_owned::install_script().to_string()) { return; }
        if phase == 4 && parsed.as_ref().and_then(|p| p.get("identifier"))
            .and_then(serde_json::Value::as_str).is_some_and(|t| !t.is_empty() && t.len() <= 128) {
            p.translation_ready = true;
        }
        Self::finish_translation_navigation(p, id);
    }

    unsafe fn navigate_now(p: &Page, id: usize, url: &str) -> bool {
        origin(id, url);
        call!(p.v,5,*const u16=>wide(url).as_ptr()) >= 0
    }
    unsafe fn finish_translation_navigation(p: &Page, id: usize) {
        p.translation_until.set(None);
        let pending = p.translation_navigation.borrow_mut().take();
        if let Some(url) = pending {
            if !Self::navigate_now(p, id, &url) {
                signal(Event::Busy(id, false));
                signal(Event::Note("Не удалось открыть страницу"));
            }
        }
    }
    pub(crate) unsafe fn expire_translation_navigations(&self) -> bool {
        let mut pending = false;
        for (&id,p) in &self.pages {
            if p.translation_until.get().is_some_and(|until| Instant::now() >= until) {
                Self::finish_translation_navigation(p, id);
            }
            pending |= p.translation_navigation.borrow().is_some();
        }
        pending
    }
    pub(crate) unsafe fn translation_root(&self, ticket: &page_find::Ticket, tag: u64, a: &App) -> bool {
        if !self.find_valid(ticket, a) { return false; }
        let Some(p) = self.pages.get(&ticket.tab).filter(|p| p.translation_ready) else { return false; };
        translation_cdp(p.v, ticket.tab, tag, 2, "Page.getFrameTree", "{}")
    }
    pub(crate) unsafe fn translation_read(&self, ticket: &page_find::Ticket, tag: u64, frame: &str, at: u64, a: &App) -> bool {
        if !self.find_valid(ticket, a) { return false; }
        let Some(p) = self.pages.get(&ticket.tab).filter(|p| p.translation_ready) else { return false; };
        let world = TRANSLATE_CONTEXTS.with(|m| m.borrow().get(&ticket.controller).and_then(|c| c.get(frame)).cloned());
        let Some(world) = world else { return false; };
        let request = translate_owned::evaluate(&world, &ticket.url, at);
        translation_cdp(p.v, ticket.tab, tag, 3, "Runtime.evaluate", &request.to_string())
    }
    pub(crate) unsafe fn accept_translation_receipt(&mut self, ticket: &page_find::Ticket, receipt: u64, a: &App) -> bool {
        if !self.find_valid(ticket, a) { return false; }
        let Some(page) = self.pages.get_mut(&ticket.tab) else { return false; };
        if page.translation_last.is_some_and(|(generation, seen)| generation == ticket.generation && seen >= receipt) {
            return false;
        }
        page.translation_last = Some((ticket.generation, receipt));
        true
    }
    pub(crate) unsafe fn owns_context_sender(&self, id: usize, sender: H) -> bool {
        let Some(p) = self.pages.get(&id) else { return false };
        if sender == 0 || p.v == 0 {
            return false;
        }
        if p.v == sender {
            return true;
        }
        // A COM interface tear-off can change pointers; IUnknown identity
        // is definitive. Both refs are local to this owning STA.
        const IUNKNOWN: u128 = 0x0000000000000000c000000000000046;
        let current = qi(p.v, IUNKNOWN);
        let reported = qi(sender, IUNKNOWN);
        let same = current != 0 && current == reported;
        dropref(reported);
        dropref(current);
        same
    }
    pub(crate) unsafe fn address_title(&self, t: &Tab) -> Option<String> {
        if !t.live || t.busy || t.crashed { return None; }
        let page = self.pages.get(&t.id)?;
        let title = ADDRESS_DOCUMENTS.with(|m| {
            let m = m.borrow();
            let (owner, document) = m.get(&t.id)?;
            if *owner != page.find_controller { return None; }
            document.current_title(&t.link.url).map(str::to_owned)
        })?;
        (strval(page.v, 4) == t.link.url).then_some(title)
    }
    pub(crate) unsafe fn tab_history_stamp(&self, t: &tab_history::Target) -> Option<(u64, u64)> {
        let p = self.pages.get(&t.tab)?;
        if strval(p.v, 4) != t.source { return None; }
        let slot = if t.direction == tab_history::Direction::Back { 38 } else { 39 };
        let mut enabled = 0;
        if call!(p.v,slot,*mut i32=>&mut enabled) < 0 || enabled == 0 { return None; }
        Some((p.find_controller, find_document(t.tab)?))
    }
    pub(crate) unsafe fn tab_history_call(
        &self, t: &tab_history::Target, owner: (u64,u64), tag: u64, entry: Option<i32>,
    ) -> bool {
        if self.tab_history_stamp(t) != Some(owner) { return false; }
        let p = &self.pages[&t.tab];
        let (method, parameters) = match entry {
            Some(id) if id > 0 => ("Page.navigateToHistoryEntry", format!(r#"{{"entryId":{id}}}"#)),
            Some(_) => return false,
            None => ("Page.getNavigationHistory", "{}".into()),
        };
        let callback = cb(CallDevToolsProtocolMethodCompletedHandler, t.tab, 0);
        (*(callback.0 as *mut Handler)).find_tag = tag;
        // Public WebView2 SDK 1.0.2903.40, ICoreWebView2 slot 36.
        call!(p.v,36,*const u16=>wide(method).as_ptr(),*const u16=>wide(&parameters).as_ptr(),H=>callback.0) >= 0
    }
    /// Query the actual targeted WebView's profile, never the cached global
    /// profile pointer. Fail closed if native visibility cannot be established.
    unsafe fn site_profile(&self, scope: &site_controls::Scope, stamp: (u64, u64)) -> H {
        if !self.page_document_matches(&scope.page, stamp) { return 0; }
        let active = qi(self.pages[&scope.page.tab].v, _13);
        if active == 0 { return 0; }
        let profile = obj(active, 105);
        dropref(active);
        if profile == 0 { return 0; }
        let mut private = 1;
        if call!(profile,4,*mut i32=>&mut private) < 0 || private != 0 {
            dropref(profile);
            return 0;
        }
        profile
    }
    pub(crate) unsafe fn site_capabilities(
        &self, scope: &site_controls::Scope, stamp: (u64, u64),
    ) -> Option<bool> {
        let profile = self.site_profile(scope, stamp);
        if profile == 0 { return None; }
        let permissions = qi(profile, Profile4);
        let support = permissions != 0;
        dropref(permissions);
        dropref(profile);
        Some(support)
    }
    pub(crate) unsafe fn read_site_permissions(
        &self, scope: &site_controls::Scope, stamp: (u64, u64), tag: u64,
    ) -> bool {
        let profile = self.site_profile(scope, stamp);
        if profile == 0 { return false; }
        let permissions = qi(profile, Profile4);
        dropref(profile);
        if permissions == 0 { return false; }
        let callback = cb(GetNonDefaultPermissionSettingsCompletedHandler, scope.page.tab, 0);
        let state = &mut *(callback.0 as *mut Handler);
        state.find_tag = tag;
        state.origin = Some(scope.origin().to_owned());
        let ok = call!(permissions,16,H=>callback.0) >= 0;
        dropref(permissions);
        ok
    }

    pub(crate) unsafe fn site_control(
        &self, scope: &site_controls::Scope, stamp: (u64, u64), cmd: site_controls::Command, tag: u64,
    ) -> bool {
        use site_controls::Command;
        let profile = self.site_profile(scope, stamp);
        if profile == 0 { return false; }
        let result = match cmd {
            Command::ClearStorage => {
                let callback = cb(CallDevToolsProtocolMethodCompletedHandler, scope.page.tab, 0);
                let handler = &mut *(callback.0 as *mut Handler);
                handler.vt[3] = site_storage_result as *const () as H;
                handler.find_tag = tag;
                let view = self.pages[&scope.page.tab].v;
                call!(view,36,*const u16=>wide(site_controls::DATA_METHOD).as_ptr(),
                    *const u16=>wide(&scope.storage_json()).as_ptr(),H=>callback.0) >= 0
            }
            Command::Permission(kind, rule) => {
                let permissions = qi(profile, Profile4);
                if permissions == 0 { false }
                else {
                    let callback = cb(SetPermissionStateCompletedHandler, scope.page.tab, 0);
                    (*(callback.0 as *mut Handler)).find_tag = tag;
                    // SDK 1.0.2903.40 Profile4 slot 15: origin-scoped and async.
                    let ok = call!(permissions,15,i32=>kind as i32,*const u16=>wide(scope.origin()).as_ptr(),
                        i32=>rule as i32,H=>callback.0) >= 0;
                    dropref(permissions);
                    ok
                }
            }
        };
        dropref(profile);
        result
    }
    pub(crate) unsafe fn page_document_matches(&self, t: &page_menu::Target, stamp: (u64, u64)) -> bool {
        self.pages.get(&t.tab).is_some_and(|p| p.find_controller == stamp.0
            && page_document_stamp(t) == Some(stamp) && strval(p.v, 4) == t.url)
    }
    pub unsafe fn duplicate_source_matches(&self, id: usize, url: &str) -> bool {
        self.pages.get(&id).is_some_and(|p| strval(p.v,4)==url)
    }
    pub unsafe fn shield_source_matches(&self, id: usize, url: &str) -> bool {
        let Some(site) = privacy::site(url) else { return false; };
        self.duplicate_source_matches(id, url)
            && ORIGINS.with(|origins| origins.borrow().get(&id).is_some_and(|live| *live == site))
    }
    /// Recheck the native live page before an explicit duplicate close.
    pub unsafe fn matches_quiet_tab(&self, id:usize, url:&str)->bool {
        self.pages.get(&id).is_some_and(|p|{
            if p.audio==0 {return false;}
            let mut playing=0;
            call!(p.audio,87,*mut i32=>&mut playing)>=0 && playing==0 && strval(p.v,4)==url
        })
    }
    pub unsafe fn apply(&self, a: &App) {
        let cfg = a.prefs.v;
        let old = POLICY.with(|q| q.replace(cfg));
        let changed_exceptions = RULES.with(|r| {
            let mut rules = r.borrow_mut();
            let changed = rules.exceptions != a.prefs.exceptions;
            rules.exceptions.clone_from(&a.prefs.exceptions);
            rules.blocked.clone_from(&a.prefs.blocked_domains);
            changed
        });
        if old[15] != cfg[15] || old[20] != cfg[20] || changed_exceptions {
            for (&id, p) in &self.pages {
                refresh_style(p.v, id);
            }
        }
        if self.profile != 0 && !self.tracking(cfg[30]) {
            signal(Event::Note(
                "Обновите WebView2 для настройки защиты от слежки",
            ))
        }
        for p in self.pages.values() {
            let s = obj(p.v, 3);
            if s == 0 {
                continue;
            }
            call!(s,4,i32=>cfg[20] as i32);
            call!(s,6,i32=>0);
            call!(s,16,i32=>0);
            let q = qi(s, Settings4);
            if q != 0 {
                call!(q,26,i32=>(!a.private&&cfg[17]==1)as i32);
                call!(q,28,i32=>(!a.private&&cfg[18]==1)as i32);
                dropref(q)
            }
            dropref(s)
        }
        if self.profile != 0 {
            let path = download_dir(&a.prefs);
            if call!(self.profile,7,*const u16=>wide(&path.to_string_lossy()).as_ptr()) < 0 {
                signal(Event::Note("Не удалось выбрать папку для загрузок"))
            }
        }
    }
    // The command is scoped to the tab that invoked the shield, even when the
    // shield itself lives in a separate service tab. Do not act on a stale host.
    pub unsafe fn toggle_pause(&self, id: usize, expected: &str) -> Option<bool> {
        let p = self.pages.get(&id)?;
        if privacy::site(&strval(p.v, 4)).as_deref() != Some(expected)
            || !ORIGINS.with(|o| o.borrow().get(&id).is_some_and(|site| site == expected))
        {
            return None;
        }
        let paused = PAUSES.with(|v| v.borrow_mut().toggle(id, expected, Instant::now()));
        refresh_style(p.v, id);
        Some(paused)
    }
    pub unsafe fn refresh_lists(&self) {
        for (&id, p) in &self.pages {
            refresh_style(p.v, id);
        }
    }
    pub unsafe fn expire_pauses(&self) -> bool {
        let ids = PAUSES.with(|p| p.borrow_mut().expire(Instant::now()));
        for id in &ids {
            if let Some(p) = self.pages.get(id) {
                refresh_style(p.v, *id);
            }
        }
        !ids.is_empty()
    }
    pub unsafe fn clear_pause(&self, id: usize) {
        PAUSES.with(|p| p.borrow_mut().close(id));
        if let Some(p) = self.pages.get(&id) {
            refresh_style(p.v, id);
        }
    }
    pub unsafe fn tracking(&self, level: usize) -> bool {
        if self.profile == 0 {
            return true;
        }
        // ICoreWebView2Profile3::put_PreferredTrackingPreventionLevel
        let q = qi(self.profile, 0xb188e65956854e05bdbafc640e0f1992);
        if q == 0 {
            return false;
        }
        let ok = call!(q,14,i32=>level as i32) >= 0;
        dropref(q);
        ok
    }
    pub unsafe fn navigate(&self, id: usize, url: &str) -> bool {
        if !web(url) {
            return false;
        }
        let Some(p) = self.pages.get(&id) else {
            return false;
        };
        // Keep a single newest first navigation only while the optional
        // document-start handler is being registered. Failure/timeout never
        // blocks browsing or installs the listener late on the current page.
        if p.translation_until.get().is_some_and(|until| Instant::now() < until)
            && win::translation_nav_timer(self.h) {
            p.translation_navigation.replace(Some(url.to_owned()));
            return true;
        }
        p.translation_until.set(None);
        p.translation_navigation.borrow_mut().take();
        Self::navigate_now(p, id, url)
    }
    pub fn remove(&mut self, id: usize) {
        FIND_DOCUMENTS.with(|m| { m.borrow_mut().remove(&id); });
        PAUSES.with(|p| p.borrow_mut().close(id));
        HAD_STYLE.with(|h| h.borrow_mut().remove(&id));
        BLOCKED.with(|m| m.borrow_mut().remove(&id));
        ADDRESS_DOCUMENTS.with(|m| m.borrow_mut().remove(&id));
        self.pages.remove(&id);
        if self.pages.is_empty() && self.ext_manager.is_none() {
            unsafe {
                dropref(self.profile);
                dropref(self.env);
            }
            self.profile = 0;
            self.env = 0;
        }
        ORIGINS.with(|o| o.borrow_mut().remove(&id));
    }
    pub unsafe fn contains_focus(&self, hwnd: H) -> bool {
        hwnd != 0 && self.pages.values().any(|p| p.host.contains(hwnd))
    }
    pub(crate) fn refresh_background_memory(&mut self, a: &App) -> (usize, usize, usize) {
        if !a.game_mode_active()
            && !self
                .pages
                .values()
                .any(|p| p.memory_policy.low || p.normal_at.is_some())
        {
            return (0, 0, 0);
        }
        let plan = a.game_memory_plan();
        let mut status = (0, 0, 0);
        for t in &a.tabs {
            let Some(p) = self.pages.get_mut(&t.id) else {
                continue;
            };
            if !t.live {
                continue;
            }
            if plan.active() || p.memory_policy.low {
                // Model changes can precede native layout when split closes.
                // A still visible controller is protected in both layers.
                let protected = plan.protected(t.id) || p.shown;
                p.reconcile_memory(t.id, plan.active(), plan.low(t.id) && !p.shown, protected);
            }
            if !plan.active() && p.normal_at.is_some() {
                let sleep = legacy_sleep_target(a, t, p.shown);
                p.legacy_sleep(t.id, sleep);
            }
            status.0 += usize::from(p.memory_policy.low);
            status.1 += usize::from(p.supported());
            status.2 += 1;
        }
        status
    }
    pub(crate) fn protect_background_memory(&mut self, id: usize) {
        if let Some(p) = self.pages.get_mut(&id) {
            if p.memory_policy.low {
                // A Save As prompt is about to run an inner message loop.
                // Give restoration one immediate attempt before it opens.
                p.memory_applied = None;
                p.reconcile_memory(id, true, false, true);
            }
        }
    }
    pub(crate) fn normal_target_pending(&self, id: usize) -> bool {
        self.pages
            .get(&id)
            .is_some_and(|p| p.memory_policy.low || p.normal_at.is_some())
    }
    pub unsafe fn layout(&mut self, a: &App, r: Rect, focus: bool) {
        for t in &a.tabs {
            let Some(p) = self.pages.get_mut(&t.id) else {
                continue;
            };
            let overlay = a.service_overlay();
            let show = (a.page.is_none() || overlay) && a.pane(t.id).is_some() && t.live;
            if show {
                let (local, moved) = p.host.layout(win::pane_bounds(a, t.id, r), !overlay);
                call!(p.c,6,Rect=>local);
                if moved {
                    call!(p.c, 23);
                }
            }
            if show != p.shown {
                call!(p.c,4,i32=>show as i32);
                p.host.show(show);
                p.shown = show
            }
            if !a.game_mode_active() {
                p.legacy_sleep(t.id, legacy_sleep_target(a, t, show));
            }
            if p.audio != 0 {
                call!(p.audio,84,i32=>(t.muted||(t.id!=a.tab().id&&a.prefs.v[28]==1))as i32);
            }
            if show {
                if p.zoom != t.zoom {
                    call!(p.c,8,f64=>t.zoom as f64/100.);
                    p.zoom = t.zoom
                }
                if focus && t.id == a.tab().id {
                    call!(p.c,12,i32=>0);
                }
            }
        }
    }
    pub unsafe fn move_window(&self) {
        for p in self.pages.values() {
            call!(p.c, 23);
        }
    }
    pub unsafe fn action(&self, id: usize, idx: usize) -> bool {
        let Some(p) = self.pages.get(&id) else {
            return false;
        };
        match idx {
            40 | 41 => get(p.v, idx - 2) != 0 && call!(p.v, idx) >= 0,
            114 => {
                let q = qi(p.v, _16);
                if q == 0 {
                    return false;
                }
                let hr = call!(q,114,i32=>0);
                dropref(q);
                hr >= 0
            }
            31 | 43 | 51 => call!(p.v, idx) >= 0,
            _ => false,
        }
    }
    pub unsafe fn clear(&self, kind: i32) -> bool {
        let q = qi(self.profile, Profile2);
        if q == 0 {
            return false;
        }
        let c = cb(ClearBrowsingDataCompletedHandler, 0, 0);
        let hr = call!(q,10,i32=>kind,H=>c.0);
        dropref(q);
        hr >= 0
    }
    pub unsafe fn capture(&self, id: usize, path: &str) -> bool {
        let Some(p) = self.pages.get(&id) else {
            return false;
        };
        let mut stream = 0;
        if SHCreateStreamOnFileEx(wide(path).as_ptr(), 0x1011, 0x80, 1, 0, &mut stream) < 0 {
            return false;
        }
        let c = cb(CapturePreviewCompletedHandler, id, 0);
        let hr = call!(p.v,30,i32=>0,H=>stream,H=>c.0);
        dropref(stream);
        hr >= 0
    }
}
