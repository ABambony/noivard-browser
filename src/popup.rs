// Owned menus use one premultiplied BGRA surface, including the shadow.
// No binary window region or shadow window is needed.
use super::surface::Surface;
use super::*;
use crate::motion::{ease, mix};
thread_local! {
    pub static ANIMATE:Cell<bool>=const{Cell::new(true)};
    pub static LIGHT: Cell<bool> = const {Cell::new(false)};
    static PALETTE:Cell<crate::studio_theme::Palette> = Cell::new(crate::studio_theme::for_mode(false,2,false));
}
#[link(name = "user32")]
extern "system" {
    fn GetWindowLongPtrW(h: H, index: i32) -> H;
    fn MonitorFromRect(rect: *const Rect, flags: u32) -> H;
    fn SetWindowLongPtrW(h: H, index: i32, value: H) -> H;
    fn UpdateLayeredWindow(
        h: H,
        dst: H,
        at: *const Point,
        size: *const Point,
        dc: H,
        src: *const Point,
        key: u32,
        blend: *const u8,
        flags: u32,
    ) -> i32;
}
pub(super) fn sync_theme(a: &App) {
    LIGHT.with(|v| v.set(a.prefs.v[5] == 1));
    PALETTE.with(|v| v.set(crate::studio_theme::for_app(a)));
}
const PAD: i32 = crate::browser_menu::PAD;
const EDGE: i32 = crate::browser_menu::EDGE;
#[derive(Clone)]
pub(crate) struct Entry {
    suggestion: Option<suggestions::Suggestion>,
    deck: Option<crate::browser_menu::Row>,
    pub label: String,
    pub key: String,
    pub enabled: bool,
    pub checked: bool,
    pub command: i32,
    pub children: Vec<Entry>,
    pub name: String,
}
impl Entry {
    pub fn new(text: &str, i: i32) -> Self {
        let (label, key) = text.split_once('\t').unwrap_or((text, ""));
        Self {
            suggestion: None,
            deck: None,
            label: label.into(),
            key: key.into(),
            enabled: !label.is_empty(),
            checked: false,
            command: i,
            children: vec![],
            name: String::new(),
        }
    }
    fn icon(&self) -> icons::Icon {
        use icons::*;
        if self.checked {
            return DONE;
        }
        match self.name.as_str() {
            "browser:game-mode" => return SPEED,
            "browser:translate" => return DOCUMENT,
            "shield:site" => return SHIELD,
            "shield:state" => return CHECK,
            "shield:count" => return INFO,
            "shield:pause" => return PAUSE,
            "shield:resume" => return PLAY,
            "file:folder" => return FOLDER,
            "file:remove" => return CLOSE,
            "file:pause" => return PAUSE,
            "file:resume" => return PLAY,
            "file:cancel" => return CLOSE,
            _ => {}
        }
        let t = if self.name.is_empty() {
            self.label.to_lowercase()
        } else {
            self.name.to_lowercase()
        };
        for (keys, icon) in [
            ("inspect|source", CODE),
            ("tools|инструменты", SLIDERS),
            ("вырез|cut", CUT),
            ("выделить всё|selectall", SELECT_ALL),
            ("закреп|откреп", PIN),
            ("закрыть|выход|удалить|delete", CLOSE),
            ("выключить звук|mute", MUTED),
            ("включить звук", AUDIO),
            ("обновить|перезагруз|reload|вернуть|отменить|undo", RELOAD),
            ("без меток|ссылк|link", LINK),
            ("копир|дублир|copy", COPY),
            ("встав|paste|буфер", DOCUMENT),
            ("назад|влево|back", BACK),
            ("вперёд|вправо|перейти|forward", FORWARD),
            ("настрой|оформлен", SLIDERS),
            ("поиск|search|масштаб|найти", SEARCH),
            ("рядом|две страницы", SPLIT),
            ("вертикал", RAIL),
            ("загруз|download|save", DOWNLOAD),
            ("заклад", BOOKMARK),
            ("чтени|позже", READING),
            ("истор", HISTORY),
            ("приват", LOCK),
            ("новая|увелич", PLUS),
            ("новое|экран", MAX),
            ("уменьш", MIN),
            ("производ", SPEED),
            ("noivard|сведения", INFO),
            ("печать|снимок|print|страниц", DOCUMENT),
            ("изменить", SLIDERS),
            ("защит|фильтр", SHIELD),
            ("панель|вкладк|набор", STACK),
        ] {
            if keys.split('|').any(|k| t.contains(k)) {
                return icon;
            }
        }
        GLOBE
    }
}
struct Popup {
    suggest: Option<SuggestField>,
    pointer: Option<usize>,
    pressed: Option<(usize, suggestions::Suggestion, bool)>,
    deck_pressed: Option<usize>,
    launch_pointer: Option<Point>,
    items: Vec<Entry>,
    selector: bool,
    file: bool,
    hot: usize,
    first: usize,
    answer: i32,
    done: bool,
    width: i32,
    height: i32,
    rh: i32,
    light: bool,
    theme: crate::studio_theme::Palette,
    animate: bool,
    opened: Instant,
    changed: Instant,
    old: Option<usize>,
    at: Point,
    frame: Surface,
    grab: Option<i32>,
    dirty: bool,
}
impl Popup {
    fn is_deck(&self) -> bool {
        self.items.first().is_some_and(|row| row.deck.is_some())
    }
    fn row(&self, i: usize) -> i32 {
        if let Some(row) = &self.items[i].deck {
            row.height()
        } else if self.items[i].label.is_empty() {
            11
        } else {
            self.rh
        }
    }
    fn visible(&self) -> Vec<(usize, i32, i32)> {
        let mut y = EDGE;
        let mut rows = Vec::new();
        for i in self.first..self.items.len() {
            let rh = self.row(i);
            if y + rh > self.height - EDGE {
                break;
            }
            rows.push((i, y, rh));
            y += rh;
        }
        rows
    }
    fn max_first(&self) -> usize {
        let mut rem = self.height - 2 * EDGE;
        for i in (0..self.items.len()).rev() {
            rem -= self.row(i);
            if rem < 0 {
                return i + 1;
            }
        }
        0
    }
    fn keep_visible(&mut self) {
        if self.hot >= self.items.len() { return; }
        self.first = self.first.min(self.hot);
        while self.first < self.hot && !self.visible().iter().any(|v| v.0 == self.hot) {
            self.first += 1;
        }
        self.first = self.first.min(self.max_first());
    }
    fn select(&mut self, i: usize) {
        if self.hot != i {
            self.old = Some(self.hot);
            self.changed = Instant::now();
            self.hot = i;
            self.dirty = true;
        }
    }
    fn step(&mut self, d: i32) {
        let from = if d > 0 && self.hot == usize::MAX
            && self.items.first().and_then(|e| e.deck.as_ref()).is_some_and(|r|r.is_site_header()) { 0 }
            else { self.hot };
        if let Some(i) = crate::browser_menu::next_enabled(self.items.len(), from, d, |i| self.items[i].enabled) {
            self.select(i);
            self.keep_visible();
        }
    }
    fn hit(&self, x: i32, y: i32) -> Option<usize> {
        if x < EDGE - 2 || x >= self.width - EDGE + 2 {
            return None;
        }
        let shift = if self.max_first() > 0 { 6 } else { 0 };
        self.visible()
            .into_iter()
            .find(|&(i, t, r)| y >= t && y < t + r && self.items[i].enabled
                && self.items[i].deck.as_ref()
                    .filter(|row| row.is_site_header())
                    .is_none_or(|row| row.accepts_point([EDGE, t, self.width - 2 * EDGE - shift, r], x, y)))
            .map(|v| v.0)
    }
    fn suggestion_hit(&self, x: i32, y: i32) -> Option<usize> {
        let right = self.width - EDGE - if self.max_first() > 0 { 6 } else { 0 };
        (x >= EDGE && x < right).then(|| self.hit(x, y)).flatten()
    }
    fn scroll(&mut self, i: usize) {
        self.deck_pressed = None;
        self.first = i.min(self.max_first());
        self.dirty = true;
        if !self.visible().iter().any(|v| v.0 == self.hot) {
            if let Some((j, _, _)) = self
                .visible()
                .iter()
                .filter(|v| self.items[v.0].enabled)
                .min_by_key(|v| v.0.abs_diff(self.hot))
            {
                self.select(*j);
            }
        }
    }
    fn bar(&self) -> (i32, i32) {
        let height = self.height - 2 * EDGE;
        let max = self.max_first();
        let span = (height * (self.items.len() - max) as i32 / self.items.len() as i32).max(24);
        (
            EDGE + ((height - span) * self.first as i32) / max.max(1) as i32,
            span,
        )
    }
    fn paint(&self) -> Vec<Item> {
        let t = self.theme;
        let (bg, fg, dim, hover, border, accent) =
            (t.panel, t.text, t.soft, t.hover, t.line, t.accent);
        let w = self.width;
        let h = self.height;
        let mut out = vec![Item::Box([0, 0, w, h], 0, mix(bg, border, 0.68))];
        if self.is_deck() {
            crate::browser_menu::frame(&mut out, [PAD, PAD, w - 2 * PAD, h - 2 * PAD], t);
        } else {
            out.push(Item::Box([PAD + 1, PAD + 1, w - 2 * PAD - 2, h - 2 * PAD - 2], 14, bg));
        }
        let shift = if self.max_first() > 0 { 6 } else { 0 };
        let k = if self.animate && self.old.is_some() {
            ease(self.changed.elapsed().as_secs_f32() / 0.135)
        } else {
            1.
        };
        for (i, y, rh) in self.visible() {
            let item = &self.items[i];
            if item.label.is_empty() {
                out.push(Item::Box(
                    [EDGE + 7, y + 5, w - 2 * EDGE - 14, 1],
                    0,
                    border,
                ));
                continue;
            }
            let hot = if i == self.hot {
                k
            } else if self.old == Some(i) {
                1. - k
            } else {
                0.
            };
            if let Some(row) = &item.deck {
                crate::browser_menu::paint_row(&mut out, [EDGE, y, w - 2 * EDGE - shift, rh], row, t, hot);
                continue;
            }
            if let Some(suggestion) = &item.suggestion {
                ui::suggestion_row(
                    &mut out, [EDGE, y, w - 2 * EDGE - shift, rh],
                    suggestion, t, hot, self.pointer == Some(i),
                );
                continue;
            }
            let warn = item.label.starts_with("Удалить")
                || item.label.starts_with("Закрыть")
                || item.label == "Выход";
            let tint = if warn && hot > 0. {
                self.theme.danger
            } else {
                accent
            };
            if hot > 0. || item.checked {
                let shade = if warn { mix(bg, tint, 0.13) } else { hover };
                out.push(Item::Box(
                    [EDGE, y, w - 2 * EDGE - shift, rh],
                    9,
                    if item.checked {
                        mix(bg, accent, 0.14 + hot * 0.06)
                    } else {
                        mix(bg, shade, hot)
                    },
                ));
            }
            let col = if !item.enabled {
                match item.name.as_str() {
                    "shield:site" => fg,
                    "shield:state" | "shield:count" => dim,
                    _ => mix(dim, bg, 0.48),
                }
            } else if item.checked {
                accent
            } else if warn {
                mix(fg, tint, hot)
            } else {
                fg
            };
            let mid = y + rh / 2;
            if !self.selector || item.checked {
                out.push(Item::Glyph(
                    [EDGE + 11, mid - 9, 18, 18],
                    item.icon(),
                    if item.checked {
                        accent
                    } else if !item.enabled {
                        col
                    } else {
                        mix(dim, tint, hot)
                    },
                ));
            }
            let keyw = if item.key.is_empty() {
                if item.children.is_empty() {
                    0
                } else {
                    22
                }
            } else {
                (item.key.chars().count() as i32 * 7 + 13).clamp(32, 122)
            };
            let x = EDGE + 37;
            let right = w - EDGE - 12 - shift;
            out.push(Item::Text(
                [x, y, right - x - keyw - 4, rh],
                item.label.clone(),
                14,
                if item.checked {
                    600
                } else if self.file {
                    500
                } else {
                    400
                },
                col,
                false,
            ));
            if !item.children.is_empty() {
                out.push(Item::Glyph(
                    [right - 17, mid - 8, 16, 16],
                    icons::FORWARD,
                    dim,
                ));
            } else if !item.key.is_empty() {
                out.push(Item::Text(
                    [right - keyw, y, keyw, rh],
                    item.key.clone(),
                    12,
                    400,
                    if item.enabled { dim } else { col },
                    true,
                ));
            }
        }
        if shift > 0 {
            let (y, h) = self.bar();
            out.push(Item::Box([w - EDGE - 2, y, 4, h], 2, mix(bg, dim, 0.6)));
        }
        out
    }
    unsafe fn rasterize(&mut self) {
        let items = self.paint();
        if self.file {
            // Transfer commands use the same grayscale, grid-fitted font as the
            // visible list. Draw into the opaque panel at its exact target DPI.
            let (texts, shapes): (Vec<_>, Vec<_>) =
                items.into_iter().partition(|i| matches!(i, Item::Text(..)));
            self.frame.render_opaque(&shapes);
            for item in texts {
                if let Item::Text([x, y, w, h], v, size, weight, col, center) = item {
                    download_type::label(
                        self.frame.dc,
                        Rect {
                            l: px(x),
                            t: px(y),
                            r: px(x + w),
                            b: px(y + h),
                        },
                        &v,
                        download_type::font(size, weight),
                        col,
                        center,
                    );
                }
            }
            for c in self.frame.pixels() {
                *c |= 0xff000000;
            }
        } else {
            self.frame.render_opaque(&items);
        }
        let (w, h) = (self.frame.width, self.frame.height);
        let pad = px(PAD);
        let r = px(if self.is_deck() { 18 } else { 15 }) as f32;
        let pixels = self.frame.pixels();
        // Signed distance to the rounded menu. The outermost pixel receives
        // fractional alpha and the shadow fades out over the transparent margin.
        let span = pad + r.ceil() as i32 + 1;
        for y in 0..h {
            let dy = (y.min(h - 1 - y) - pad) as f32 + 0.5;
            let mut x = 0;
            while x < w {
                if dy > r && x == span && w > span * 2 {
                    x = w - span;
                }
                let dx = (x.min(w - 1 - x) - pad) as f32 + 0.5;
                let u = (r - dx).max(0.);
                let v = (r - dy).max(0.);
                let d = (u * u + v * v).sqrt() - r;
                if d > -0.5 {
                    let pixel = &mut pixels[(y * w + x) as usize];
                    let cover = (0.5 - d).clamp(0., 1.);
                    let shadow = (1. - d.max(0.) / pad as f32).max(0.).powi(3)
                        * if self.light { 0.21 } else { 0.42 };
                    let alpha = ((cover + (1. - cover) * shadow) * 255.) as u32;
                    let c = *pixel;
                    let channel = |s: u32| ((((c >> s) & 255) as f32 * cover) as u32) << s;
                    *pixel = (alpha << 24) | channel(16) | channel(8) | channel(0);
                }
                x += 1;
            }
        }
        self.dirty = false;
    }
    unsafe fn present(&mut self, h: H) {
        let t = if self.animate {
            ease(self.opened.elapsed().as_secs_f32() / 0.165)
        } else {
            1.
        };
        let moving = self.animate && self.old.is_some() && self.changed.elapsed().as_millis() < 140;
        if self.dirty || self.old.is_some() {
            self.rasterize();
        }
        if !moving {
            self.old = None;
        }
        let at = Point {
            x: self.at.x,
            // Menus may glide in. Suggestions stay on the exact hit target,
            // especially when the popup has been placed above the edit.
            y: self.at.y - if self.suggest.is_none() { ((1. - t) * 9.).round() as i32 } else { 0 },
        };
        let size = Point {
            x: self.frame.width,
            y: self.frame.height,
        };
        let alpha = [0, 0, (45. + 210. * t) as u8, 1];
        UpdateLayeredWindow(
            h,
            0,
            &at,
            &size,
            self.frame.dc,
            &Point::default(),
            0,
            alpha.as_ptr(),
            2,
        );
        if moving || t < 1. {
            SetTimer(h, 1, 15, 0);
        } else {
            KillTimer(h, 1);
        }
    }
}
unsafe extern "system" fn proc(h: H, m: u32, w: H, l: H) -> H {
    let ptr = GetWindowLongPtrW(h, -21) as *mut Popup;
    if ptr.is_null() {
        return DefWindowProcW(h, m, w, l);
    }
    let p = &mut *ptr;
    let (x, y) = (dp(l as i16 as i32), dp((l >> 16) as i16 as i32));
    if let Some(field) = p.suggest {
        match m {
            0x100 | 0x102 => return 0,
            0x21 => return 3, // MA_NOACTIVATE. The edit keeps its caret.
            0x200 | 0x2a3 => {
                let next = if m == 0x200 { p.suggestion_hit(x, y) } else { None };
                if m == 0x200 {
                    let mut track = Track { size: size_of::<Track>() as u32, flags: 2, window: h, time: 0 };
                    TrackMouseEvent(&mut track);
                }
                if m == 0x2a3 { p.pressed = None; }
                if p.pointer != next {
                    p.pointer = next;
                    p.dirty = true;
                    p.present(h);
                }
                return 0;
            }
            0x201 | 0x207 => {
                p.pressed = p.suggestion_hit(x, y).and_then(|i| {
                    p.items[i].suggestion.clone().map(|choice| (i, choice, m == 0x207))
                });
                return 0;
            }
            0x202 | 0x208 => {
                if let Some((i, choice, background)) = p.pressed.take() {
                    if background == (m == 0x208) && p.suggestion_hit(x, y) == Some(i)
                        && p.items[i].suggestion.as_ref() == Some(&choice)
                    {
                        signal(Event::PickSuggestion(field, i, choice, background));
                    }
                }
                return 0;
            }
            0x20a => {
                let delta = (w >> 16) as i16;
                if delta != 0 {
                    signal(Event::SuggestionWheel(field, if delta < 0 { 1 } else { -1 }));
                }
                return 0;
            }
            0x204 | 0x205 | 8 | 0x215 => { p.pressed = None; return 0; },
            _ => {}
        }
    }
    match m {
        0x317 | 0x318 => {
            BitBlt(
                w,
                0,
                0,
                p.frame.width,
                p.frame.height,
                p.frame.dc,
                0,
                0,
                0xcc0020,
            );
            return 0;
        }
        0x14 => return 1,
        0x113 => {
            p.present(h);
            return 0;
        }
        0x200 => {
            if let Some(start) = &p.launch_pointer {
                let mut current = Point::default();
                if GetCursorPos(&mut current) != 0 && start.x == current.x && start.y == current.y {
                    return 0;
                }
                p.launch_pointer = None;
            }
            if let Some(grab) = p.grab {
                let travel = (p.height - 2 * EDGE - p.bar().1).max(1);
                let pos = (y - EDGE - grab).clamp(0, travel) as usize;
                p.scroll((pos * p.max_first() + travel as usize / 2) / travel as usize);
            } else if let Some(i) = p.hit(x, y) {
                p.select(i);
            }
        }
        0x201 | 0x204 => {
            if x >= p.width - EDGE - 5 && x < p.width - PAD && p.max_first() > 0 && m == 0x201 {
                let (top, span) = p.bar();
                if (top..top + span).contains(&y) {
                    p.grab = Some(y - top);
                } else {
                    p.scroll(p.first.saturating_add_signed(if y < top { -4 } else { 4 }));
                }
            } else if x < PAD || x >= p.width - PAD || y < PAD || y >= p.height - PAD {
                p.done = true;
            } else if p.is_deck() && m == 0x201 {
                p.deck_pressed = p.hit(x, y);
            }
        }
        0x202 => {
            if p.grab.take().is_none() {
                let released = p.hit(x, y);
                // Opening from the chrome happens on button-down. Never let
                // that initial release pick a row in a clamped menu.
                if let Some(i) = released.filter(|i| !p.is_deck() || p.deck_pressed == Some(*i)) {
                    p.answer = i as i32;
                    p.done = true;
                }
                p.deck_pressed = None;
            }
        }
        0x20a => {
            p.scroll(
                p.first
                    .saturating_add_signed(if ((w >> 16) as i16) < 0 { 2 } else { -2 }),
            )
        }
        0x100 => match w {
            37 if p.items.first().and_then(|v| v.deck.as_ref()).is_some_and(|r|r.is_site_header()) => {
                if let Some(i) = p.items.iter().position(|e| e.deck.as_ref().is_some_and(|r| r.act == Some(Act::ShieldBack))) {
                    p.answer = i as i32;
                }
                p.done = true;
            }
            37 if p.items.first().and_then(|v|v.deck.as_ref()).is_some_and(|r| r.label == crate::browser_menu::BACK) => {
                p.answer = 0;
                p.done = true;
            }
            27 | 37 => p.done = true,
            13 | 32 | 39
                if p.items.get(p.hot).is_some_and(|row| row.enabled && (w != 39 || !row.children.is_empty())) =>
            {
                p.answer = p.hot as i32;
                p.done = true;
            }
            38 => p.step(-1),
            40 | 9 => p.step(1),
            33 | 34 => {
                for _ in 0..p.visible().len().saturating_sub(1) {
                    p.step(if w == 33 { -1 } else { 1 });
                }
            }
            36 | 35 => {
                let i = if w == 36 {
                    p.items.iter().position(|v| v.enabled)
                } else {
                    p.items.iter().rposition(|v| v.enabled)
                };
                if let Some(i) = i {
                    p.select(i);
                    p.keep_visible();
                }
            }
            _ => (),
        },
        0x102 => {
            if let Some(c) = char::from_u32(w as u32).filter(|c| !c.is_control()) {
                let prefix = c.to_lowercase().to_string();
                for j in 1..=p.items.len() {
                    let at = if p.hot < p.items.len() { p.hot } else { p.items.len() - 1 };
                    let i = (at + j) % p.items.len();
                    if p.items[i].enabled && p.items[i].label.to_lowercase().starts_with(&prefix) {
                        p.select(i);
                        p.keep_visible();
                        break;
                    }
                }
            }
        }
        0x21 => return 3,
        8 | 0x10 | 0x1f | 0x215 => p.done = true,
        _ => return DefWindowProcW(h, m, w, l),
    }
    if !p.done && p.dirty {
        p.present(h);
    }
    0
}

pub(super) unsafe fn show(owner: H, items: &[&str], selected: Option<usize>, at: Point) -> i32 {
    let entries: Vec<_> = items
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let mut row = Entry::new(s, i as i32);
            row.checked = selected == Some(i);
            row
        })
        .collect();
    run(owner, entries, selected, at)
}
pub(super) unsafe fn tree(owner: H, items: &[Entry], at: Point) -> i32 {
    context_tree(owner, items, at, None)
}
pub(super) unsafe fn context_tree(owner: H, items: &[Entry], at: Point, diagnostic: Option<&str>) -> i32 {
    let mut stack = vec![items];
    while let Some(&items) = stack.last() {
        let offset = usize::from(stack.len() > 1);
        let mut rows = Vec::new();
        if offset > 0 {
            rows.push(Entry::new("Назад", -1));
        }
        rows.extend_from_slice(items);
        let i = run_mode_named(owner, rows, None, at, None, false, diagnostic.filter(|_| offset == 0));
        if i < 0 {
            break;
        }
        if offset > 0 && i == 0 {
            stack.pop();
            continue;
        }
        let item = &items[i as usize - offset];
        if item.children.is_empty() {
            return item.command;
        }
        stack.push(&item.children);
    }
    -1
}
pub(super) unsafe fn browser_deck(owner: H, rows: &[crate::browser_menu::Row], button: Rect) -> Option<Act> {
    anchored_deck(owner, rows, button, false)
}
pub(super) unsafe fn shield_deck(owner: H, rows: &[crate::browser_menu::Row], button: Rect) -> Option<Act> {
    anchored_deck(owner, rows, button, true)
}
unsafe fn anchored_deck(owner: H, rows: &[crate::browser_menu::Row], button: Rect, centered: bool) -> Option<Act> {
    use crate::browser_menu::Row;
    let mut branch = None;
    let columns = |rows: &[Row], back: bool| {
        let strip = back.then(Row::back);
        strip.iter().chain(rows).map(|r| {
            let mut e = Entry::new(&r.label, -1);
            e.enabled = r.enabled;
            if !r.children.is_empty() {
                // The keyboard Right key uses the native branch indicator.
                e.children.push(Entry::new("", -1));
            }
            e.deck = Some(r.clone());
            e
        }).collect()
    };
    let mut restore = None;
    loop {
        let child = branch.is_some();
        let entries = columns(branch.unwrap_or(rows), child);
        let pick = run_mode(owner, entries, if child { None } else { restore.take() },
            Point { x: button.r, y: button.b }, Some(button), centered);
        if pick < 0 {
            return None;
        }
        if child && pick == 0 {
            branch = None;
            continue;
        }
        let index = pick as usize - usize::from(child);
        let chosen = branch.unwrap_or(rows).get(index)?;
        if chosen.children.is_empty() {
            return chosen.act;
        }
        branch = Some(&chosen.children);
        restore = Some(index);
    }
}

/// The Site panel keeps its own compact header and stable breadcrumb
/// depth, leaving the general command and history decks unchanged.
pub(super) unsafe fn site_deck(owner: H, rows: &[crate::browser_menu::Row], button: Rect) -> Option<Act> {
    let mut stack = vec![(rows, None)];
    loop {
        let depth = stack.len();
        let (level, resume) = stack.last_mut()?;
        let current = *level;
        let entries = current.iter().map(|r| {
            let mut e = Entry::new(&r.label, -1);
            e.enabled = r.enabled;
            if !r.children.is_empty() || r.act == Some(Act::SitePermissionStatus) {
                e.children.push(Entry::new("", -1));
            }
            e.deck = Some(r.clone());
            e
        }).collect();
        let at = Point { x: button.r, y: button.b };
        let pick = run_mode(owner, entries, resume.take(), at, Some(button), true);
        if pick < 0 { return None; }
        let row = current.get(pick as usize)?;
        match row.act {
            Some(Act::ShieldClose) => return None,
            Some(Act::ShieldBack) if depth > 1 => { stack.pop(); }
            Some(act) => return Some(act),
            None if !row.children.is_empty() => {
                let children = row.children.as_slice();
                *resume = Some(pick as usize);
                stack.push((children, None));
            }
            None => return None,
        }
    }
}

pub(super) unsafe fn file_actions(
    owner: H,
    choices: &[(downloads::Command, &str)],
    button: Rect,
) -> i32 {
    use downloads::Command::*;
    let items = choices
        .iter()
        .enumerate()
        .map(|(i, (cmd, label))| {
            let mut e = Entry::new(label, i as i32);
            e.name = match cmd {
                Reveal => "file:folder",
                Pause => "file:pause",
                Resume => "file:resume",
                Cancel => "file:cancel",
                Forget | Clear => "file:remove",
            }
            .into();
            e
        })
        .collect();
    run_mode(
        owner,
        items,
        None,
        Point {
            x: button.r,
            y: button.b,
        },
        Some(button),
        false,
    )
}
unsafe fn run(owner: H, items: Vec<Entry>, selected: Option<usize>, at: Point) -> i32 {
    run_mode(owner, items, selected, at, None, false)
}
unsafe fn run_mode(
    owner: H,
    items: Vec<Entry>,
    selected: Option<usize>,
    at: Point,
    file_anchor: Option<Rect>,
    centered: bool,
) -> i32 {
    run_mode_named(owner, items, selected, at, file_anchor, centered, None)
}
unsafe fn run_mode_named(
    owner: H,
    items: Vec<Entry>,
    selected: Option<usize>,
    at: Point,
    file_anchor: Option<Rect>,
    centered: bool,
    diagnostic: Option<&str>,
) -> i32 {
    if !items.iter().any(|v| v.enabled) {
        return -1;
    }
    let name = wide("NOIVARDPopup");
    let instance = GetModuleHandleW(std::ptr::null());
    let wc = Wc {
        style: 0,
        proc,
        cls: 0,
        win: 0,
        inst: instance,
        icon: 0,
        cursor: LoadCursorW(0, 32512usize as W),
        bg: 0,
        menu: std::ptr::null(),
        name: name.as_ptr(),
    };
    RegisterClassW(&wc);
    let work = if let Some(button) = file_anchor.filter(|_| centered) {
        // A window can straddle two displays. Keep the shield with the
        // displayed button, not with the monitor that owns most of the window.
        let mut m: Monitor = std::mem::zeroed();
        m.size = size_of::<Monitor>() as u32;
        if GetMonitorInfoW(MonitorFromRect(&button, 2), &mut m) != 0 {
            m.work
        } else { monitor(owner).work }
    } else { monitor(owner).work };
    let longest = items
        .iter()
        .map(|v| v.label.chars().count() * 8 + v.key.chars().count() * 7)
        .max()
        .unwrap_or(0);
    let deck = items.first().is_some_and(|e|e.deck.is_some());
    let natural_width = if deck {
        let site = items.first().and_then(|r| r.deck.as_ref()).is_some_and(|r|r.is_site_header());
        (if site { crate::browser_menu::SITE_WIDTH } else { crate::browser_menu::WIDTH }) - PAD * 2
    } else if file_anchor.is_some() {
        // Content, icon, gutters and hover inset; never a fixed 300-DIP menu.
        (items
            .iter()
            .map(|v| download_type::width(&v.label))
            .max()
            .unwrap_or(0)
            + 70)
            .clamp(176, 268)
    } else {
        (longest as i32 + 84).clamp(if selected.is_some() { 232 } else { 300 }, 460)
    };
    let width = (natural_width + PAD * 2).min(dp(work.r - work.l));
    let available = dp(work.b - work.t);
    let separators = items.iter().filter(|s| s.label.is_empty()).count() as i32;
    let rows = items.len() as i32 - separators;
    let rh = ((available - EDGE * 2 - separators * 11) / rows.max(1))
        .clamp(31, if file_anchor.is_some() { 34 } else { 36 });
    let total = if deck {
        crate::browser_menu::total(items.iter().filter_map(|v| v.deck.as_ref()))
    } else { rows * rh + separators * 11 + EDGE * 2 };
    let mut above = false;
    let available = if let Some(btn) = file_anchor.filter(|_| deck) {
        let down = dp(work.b - btn.b) - crate::browser_menu::GAP + PAD;
        let up = dp(btn.t - work.t) - crate::browser_menu::GAP + PAD;
        let (visible, open_up) = crate::browser_menu::fit(total, down, up);
        above = open_up;
        visible.min(available)
    } else { available };
    let height = total.min(available);
    if height < rh + 2 * EDGE || width < 120 {
        return -1;
    }
    let Some(frame) = Surface::new(px(width), px(height)) else {
        return -1;
    };
    let (left, top) = if let Some(btn) = file_anchor {
        // Align the painted edge, not the transparent margin, to the ellipsis.
        let below = btn.b + px(4) - px(PAD);
        (
            if centered { crate::browser_menu::centered_anchor(btn.l, btn.r, px(width)) }
            else { btn.r - px(width) + px(PAD) },
            if (deck && !above) || (!deck && below + px(height) <= work.b) {
                below
            } else {
                btn.t - px(4) - px(height) + px(PAD)
            },
        )
    } else {
        (at.x - px(PAD), at.y - px(PAD))
    };
    let x = left.clamp(work.l, (work.r - px(width)).max(work.l));
    let y = top.clamp(work.t, (work.b - px(height)).max(work.t));
    let hot = selected
        .filter(|i| *i < items.len())
        .unwrap_or_else(|| if deck { usize::MAX } else { items.iter().position(|v| v.enabled).unwrap() });
    let mut pointer = Point::default();
    let launch_pointer = (deck && GetCursorPos(&mut pointer) != 0).then_some(pointer);
    let mut p = Popup {
        suggest: None,
        pointer: None,
        pressed: None,
        deck_pressed: None,
        launch_pointer,
        items,
        selector: selected.is_some() && !deck,
        file: file_anchor.is_some() && !deck,
        hot,
        first: 0,
        answer: -1,
        done: false,
        width,
        height,
        rh,
        light: LIGHT.with(Cell::get),
        theme: PALETTE.with(Cell::get),
        animate: ANIMATE.with(Cell::get),
        opened: Instant::now(),
        changed: Instant::now(),
        old: None,
        at: Point { x, y },
        frame,
        grab: None,
        dirty: true,
    };
    p.keep_visible();
    // Give the native window a useful accessible name only when the
    // browser-owned translation command is its first enabled action.
    let diagnostic_caption = diagnostic.map(|code| format!("NOIVARD — Меню [fixture:{code}]"));
    let caption = if p.items.first().is_some_and(|row|
        row.enabled && row.children.is_empty() && row.name == "browser:translate"
            && row.command == translate_native::COMMAND
    ) {
        "NOIVARD — Меню: Перевести выделенное…"
    } else {
        diagnostic_caption.as_deref().unwrap_or("NOIVARD — Меню")
    };
    let h = CreateWindowExW(
        0x08080080,
        name.as_ptr(),
        wide(caption).as_ptr(),
        0x80000000,
        x,
        y,
        px(width),
        px(height),
        owner,
        0,
        instance,
        0,
    );
    if h == 0 {
        return -1;
    }
    SetWindowLongPtrW(h, -21, &mut p as *mut Popup as H);
    p.rasterize();
    p.opened = Instant::now();
    p.present(h);
    // Capture pointer events without deactivating the owner or blurring EDIT.
    ShowWindow(h, 4);
    SetCapture(h);
    let mut msg: Msg = std::mem::zeroed();
    while !p.done {
        let result = GetMessageW(&mut msg, 0, 0, 0);
        if result <= 0 {
            if result == 0 {
                PostQuitMessage(msg.w as i32);
            }
            break;
        }
        if msg.hw == owner && msg.m == 0x10 {
            p.done = true;
        }
        // Keep navigation, type-ahead and the wheel inside the modal menu.
        if matches!(msg.m, 0x100..=0x103 | 0x20a) {
            msg.hw = h;
        }
        if msg.m == 0x104 {
            p.done = true;
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    SetWindowLongPtrW(h, -21, 0);
    KillTimer(h, 1);
    if GetCapture() == h {
        ReleaseCapture();
    }
    DestroyWindow(h);
    p.answer
}

// An owned, non-activating dropdown never resizes the site or steals keyboard
// focus. The boxed state stays at the same address until GWLP_USERDATA is clear.
pub(super) struct Dropdown {
    h: H,
    state: Box<Popup>,
}
impl Drop for Dropdown {
    fn drop(&mut self) {
        unsafe {
            SetWindowLongPtrW(self.h, -21, 0);
            KillTimer(self.h, 1);
            DestroyWindow(self.h);
        }
    }
}
impl Dropdown {
    pub(super) fn visible_choice(&self, index: usize) -> Option<&suggestions::Suggestion> {
        self.state.visible().iter().any(|(i, _, _)| *i == index)
            .then(|| self.state.items.get(index)?.suggestion.as_ref()).flatten()
    }
    pub unsafe fn sync(slot: &mut Option<Self>, owner: H, a: &App, bar: Option<R>) {
        let Some([x, y, w, h]) = bar else {
            *slot = None;
            return;
        };
        let field = a.suggestions.field;
        let work = monitor(owner).work;
        let width = (w + PAD * 2).min(dp(work.r - work.l));
        if width < 165 {
            *slot = None;
            return;
        }
        let mut below = Point { x: px(x - PAD), y: px(y + h + 5 - PAD) };
        let mut above = Point { x: px(x - PAD), y: px(y - 5 + PAD) };
        ClientToScreen(owner, &mut below);
        ClientToScreen(owner, &mut above);
        let count = a.suggestions.list.len();
        let (rows, up) = suggestions::fit_rows(
            dp(work.b - below.y.max(work.t)),
            dp(above.y.min(work.b) - work.t),
            count, EDGE * 2, ui::SUGGEST_ROW,
        );
        if rows == 0 {
            *slot = None;
            return;
        }
        let height = EDGE * 2 + ui::SUGGEST_ROW * rows as i32;
        let at = Point {
            x: below.x.clamp(work.l, (work.r - px(width)).max(work.l)),
            y: (if up { above.y - px(height) } else { below.y })
                .clamp(work.t, (work.b - px(height)).max(work.t)),
        };
        let entries: Vec<_> = a.suggestions.list.iter().enumerate().map(|(i, suggestion)| {
            // The generic menu title is not presentation data for these rows.
            let mut row = Entry::new("Подсказка", i as i32);
            row.suggestion = Some(suggestion.clone());
            row
        }).collect();
        let hot = a.suggestions.selected.unwrap_or(usize::MAX);
        if let Some(dd) = slot.as_mut() {
            let p = &mut dd.state;
            if p.suggest == Some(field)
                && p.width == width
                && p.height == height
                && p.frame.width == px(width)
                && p.frame.height == px(height)
            {
                let same_rows = p.items.iter().map(|r| &r.suggestion)
                    .eq(entries.iter().map(|r| &r.suggestion));
                if !same_rows || hot != p.hot || at.x != p.at.x || at.y != p.at.y {
                    p.pointer = None;
                    p.pressed = None;
                }
                p.items = entries;
                p.at = at;
                p.select(hot);
                if hot < p.items.len() {
                    p.keep_visible();
                } else {
                    p.first = 0;
                }
                p.dirty = true;
                p.present(dd.h);
                return;
            }
        }
        let opening = slot
            .as_ref()
            .map_or_else(Instant::now, |dd| dd.state.opened);
        *slot = None;
        let Some(frame) = Surface::new(px(width), px(height)) else {
            return;
        };
        let name = wide("NOIVARDSuggestions");
        let instance = GetModuleHandleW(std::ptr::null());
        let wc = Wc {
            style: 0,
            proc,
            cls: 0,
            win: 0,
            inst: instance,
            icon: 0,
            cursor: LoadCursorW(0, 32512usize as W),
            bg: 0,
            menu: std::ptr::null(),
            name: name.as_ptr(),
        };
        RegisterClassW(&wc);
        let mut state = Box::new(Popup {
            file: false,
            suggest: Some(field),
            pointer: None,
            pressed: None,
            deck_pressed: None,
            launch_pointer: None,
            items: entries,
            selector: false,
            hot,
            first: 0,
            answer: -1,
            done: false,
            width,
            height,
            rh: ui::SUGGEST_ROW,
            light: LIGHT.with(Cell::get),
            theme: PALETTE.with(Cell::get),
            animate: ANIMATE.with(Cell::get),
            opened: opening,
            changed: Instant::now(),
            old: None,
            at,
            frame,
            grab: None,
            dirty: true,
        });
        let h = CreateWindowExW(
            0x08080080,
            name.as_ptr(),
            wide("NOIVARD — Подсказки").as_ptr(),
            0x80000000,
            at.x,
            at.y,
            px(width),
            px(height),
            owner,
            0,
            instance,
            0,
        );
        if h == 0 {
            return;
        }
        SetWindowLongPtrW(h, -21, &mut *state as *mut Popup as H);
        if hot < state.items.len() {
            state.keep_visible();
        }
        state.present(h);
        ShowWindow(h, 4);
        *slot = Some(Self { h, state });
    }
}
