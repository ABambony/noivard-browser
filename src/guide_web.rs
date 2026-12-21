//! A dedicated viewer. No regular App, page callbacks, extension manager,
//! profile preferences, saved credentials or session journal are attached.
use super::*;
const ENV7: u128 = 0x43c222963bbd43a49c005c0df6dd29a2;
const EXTERNAL: u128 = 0x74f712e0816543a9a13f0cce597e75df;
const BASIC_AUTH: u128 = 0x58b4d6c218d4497eb39b9a96533fa278;
const CLIENT_CERT: u128 = 0xd7175ba2bcc311eb85290242ac130003;
const V18: u128 = 0x7a62601728be49b2b8653ba2b3522d90;

struct Com(H);
impl Drop for Com {
    fn drop(&mut self) {
        unsafe { dropref(self.0) }
    }
}

#[allow(non_upper_case_globals)] // SDK event interface names
unsafe extern "system" fn guard(s: *mut Handler, _view: H, args: H) -> i32 {
    if args == 0 {
        return -2147467261;
    }
    match (*s).kind {
        NavigationStartingEventHandler => {
            if crate::guide::origin(&strval(args, 3)).as_deref() != (*s).origin.as_deref() {
                return call!(args,8,i32=>1);
            }
            0
        }
        NewWindowRequestedEventHandler => call!(args,6,i32=>1),
        PermissionRequestedEventHandler => call!(args,7,i32=>2),
        DownloadStartingEventHandler => {
            let hr = call!(args,5,i32=>1);
            call!(args,9,i32=>1);
            hr
        }
        EXTERNAL | BASIC_AUTH => call!(args,7,i32=>1),
        CLIENT_CERT => {
            let hr = call!(args,11,i32=>1);
            call!(args,13,i32=>1);
            hr
        }
        _ => -2147467263,
    }
}

pub(crate) struct GuideView {
    controller: Com,
    view: Com,
    host: win::service_host::WebHost,
    _engine: Engine,
}
impl Drop for GuideView {
    fn drop(&mut self) {
        unsafe {
            call!(self.controller.0, 24);
        }
    }
}
impl GuideView {
    pub(crate) unsafe fn open(h: H, dir: &Path, url: &str) -> Option<Self> {
        let expected = crate::guide::origin(url)?;
        let mut engine = Engine::new(h);
        if !engine.init(dir, true) {
            return None;
        }
        let env = engine.env;
        let e7 = Com(qi(env, ENV7));
        if e7.0 == 0 {
            return None;
        }
        let intended = dir.join("PrivateWeb").canonicalize().ok()?;
        let actual = std::path::PathBuf::from(strval(e7.0, 15))
            .canonicalize()
            .ok()?;
        if actual != intended {
            return None;
        }
        let host = win::service_host::WebHost::new(h)?;
        let env10 = Com(qi(env, Environment10));
        if env10.0 == 0 {
            return None;
        }
        let opts = Com(obj(env10.0, 20));
        if opts.0 == 0 || call!(opts.0,6,i32=>1) < 0 {
            return None;
        }
        let c = cb(CreateCoreWebView2ControllerCompletedHandler, 1, 0);
        let controller = Com(wait(call!(env10.0,21,H=>host.window,H=>opts.0,H=>c.0)));
        if controller.0 == 0 {
            return None;
        }
        let view = Com(obj(controller.0, 25));
        if view.0 == 0 {
            call!(controller.0, 24);
            return None;
        }
        let viewer = Self {
            controller,
            view,
            host,
            _engine: engine,
        };
        let v = viewer.view.0;
        let q = Com(qi(v, _13));
        if q.0 == 0 {
            return None;
        }
        let profile = Com(obj(q.0, 105));
        if profile.0 == 0 || get(profile.0, 4) != 1 {
            return None;
        }
        let settings = Com(obj(v, 3));
        let settings4 = Com(qi(settings.0, Settings4));
        if settings4.0 == 0 {
            return None;
        }
        // Normal page scripting is needed for interactive maps; no host bridge,
        // default JS dialogs, saved logins, devtools or browser accelerators.
        if call!(settings4.0,4,i32=>1) < 0 {
            return None;
        }
        for i in [6, 8, 12, 14, 16, 24, 26, 28] {
            if call!(settings4.0,i,i32=>0) < 0 {
                return None;
            }
        }
        // Every critical event must bind BEFORE the first URL is loaded.
        let v18 = Com(qi(v, V18));
        if v18.0 == 0 {
            return None;
        }
        for (i, kind) in [
            (7, NavigationStartingEventHandler),
            (17, NavigationStartingEventHandler),
            (23, PermissionRequestedEventHandler),
            (44, NewWindowRequestedEventHandler),
            (75, DownloadStartingEventHandler),
            (77, CLIENT_CERT),
            (97, BASIC_AUTH),
            (117, EXTERNAL),
        ] {
            let c = cb(kind, 1, 0);
            let payload = &mut *(c.0 as *mut Handler);
            payload.vt[3] = guard as *const () as H;
            payload.origin = Some(expected.clone());
            let mut token = 0i64;
            if call!(v18.0,i,H=>c.0,*mut i64=>&mut token) < 0 {
                return None;
            }
        }
        let mut policy = Prefs::default().v;
        policy[15] = 1;
        policy[21] = 1; // built-in shield, images on; no user profile read
        POLICY.with(|p| p.set(policy));
        origin(1, url);
        let blocker = cb(WebResourceRequestedEventHandler, 1, env);
        let mut token = 0i64;
        if call!(v,55,H=>blocker.0,*mut i64=>&mut token) < 0 {
            return None;
        }
        let frames = Com(qi(v, _22));
        let modern =
            frames.0 != 0 && call!(frames.0,123,*const u16=>wide("*").as_ptr(),i32=>0,i32=>1) >= 0;
        if !modern && call!(v,57,*const u16=>wide("*").as_ptr(),i32=>0) < 0 {
            return None;
        }
        if !win::guide_window_live(h) || call!(v,5,*const u16=>wide(url).as_ptr()) < 0 {
            return None;
        }
        Some(viewer)
    }
    pub(crate) unsafe fn layout(&mut self, r: Rect, visible: bool) {
        let (local, changed) = self.host.layout(r, true);
        if changed {
            call!(self.controller.0,6,Rect=>local);
        }
        self.host.show(visible);
        call!(self.controller.0,4,i32=>i32::from(visible));
        call!(self.controller.0, 23);
    }
}
