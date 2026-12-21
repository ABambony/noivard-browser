// Owned menus use one premultiplied BGRA surface, including the shadow.
// No binary window region or shadow window is needed.
use super::surface::Surface;
use super::*;
use crate::motion::{ease, mix};
thread_local! {
    pub static ANIMATE:Cell<bool>=const{Cell::new(true)};
    pub static LIGHT: Cell<bool> = const {Cell::new(false)};
}
#[link(name = "user32")]
extern "system" {
    fn GetWindowLongPtrW(h: H, index: i32) -> H;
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
const PAD: i32 = 14;
const EDGE: i32 = PAD + 8;
#[derive(Clone)]
pub(crate) struct Entry {
    pub url: Option<String>,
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
            url: None,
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
    items: Vec<Entry>,
    selector: bool,
    hot: usize,
    first: usize,
    answer: i32,
    done: bool,
    width: i32,
    height: i32,
    rh: i32,
    light: bool,
    animate: bool,
    opened: Instant,
    changed: Instant,
    old: Option<usize>,
    at: Point,
    frame: Surface,
    large: Surface,
    grab: Option<i32>,
    dirty: bool,
}
impl Popup {
    fn row(&self, i: usize) -> i32 {
        if self.items[i].label.is_empty() {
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
        let n = self.items.len() as i32;
        for t in 1..=n {
            let i = (self.hot as i32 + t * d).rem_euclid(n) as usize;
            if self.items[i].enabled {
                self.select(i);
                self.keep_visible();
                break;
            }
        }
    }
    fn hit(&self, x: i32, y: i32) -> Option<usize> {
        if x < EDGE - 2 || x >= self.width - EDGE + 2 {
            return None;
        }
        self.visible()
            .into_iter()
            .find(|&(i, t, r)| y >= t && y < t + r && self.items[i].enabled)
            .map(|v| v.0)
    }
    fn scroll(&mut self, i: usize) {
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
        let (bg, fg, dim, hover, border, accent) = if self.light {
            (0xffffff, 0x1e2532, 0x5e6779, 0xeef1fb, 0xdadee8, 0x334fc3)
        } else {
            (0x242630, 0xf4f5fc, 0xb8bece, 0x393d4d, 0x434652, 0xb1c2ff)
        };
        let w = self.width;
        let h = self.height;
        let mut out = vec![
            Item::Box([0, 0, w, h], 0, border),
            Item::Box([PAD + 1, PAD + 1, w - 2 * PAD - 2, h - 2 * PAD - 2], 14, bg),
        ];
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
            let warn = item.label.starts_with("Удалить")
                || item.label.starts_with("Закрыть")
                || item.label == "Выход";
            let tint = if warn && hot > 0. {
                if self.light {
                    0xb43744
                } else {
                    0xff9eaa
                }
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
                mix(dim, bg, 0.48)
            } else if item.checked {
                accent
            } else if warn {
                mix(fg, tint, hot)
            } else {
                fg
            };
            let mid = y + rh / 2;
            if let Some(url) = &item.url {
                let x = EDGE + 45;
                let sw = if w > 460 { 110 } else { 0 };
                let label_width = w - x - EDGE - sw - 8;
                let icon = match item.key.as_str() {
                    "Вкладка" => icons::STACK,
                    "Закладка" => icons::BOOKMARK,
                    "История" => icons::HISTORY,
                    _ => icons::GLOBE,
                };
                if let Some(name) = ui::site_icon(url) {
                    out.push(Item::Image([EDGE + 14, mid - 9, 18, 18], name));
                } else {
                    out.push(Item::Glyph([EDGE + 13, mid - 10, 20, 20], icon, dim));
                }
                out.push(Item::Text(
                    [x, y + 4, label_width, 22],
                    item.label.clone(),
                    14,
                    500,
                    fg,
                    false,
                ));
                out.push(Item::Text(
                    [x, y + 25, label_width, 19],
                    clean(url),
                    12,
                    400,
                    dim,
                    false,
                ));
                if sw > 0 {
                    let link = if item.key == "Вкладка" {
                        "Перейти"
                    } else {
                        item.key.as_str()
                    };
                    let right = w - EDGE - sw;
                    out.push(Item::Box(
                        [right + 12, mid - 12, 86, 24],
                        12,
                        mix(bg, accent, 0.11 + 0.1 * hot),
                    ));
                    out.push(Item::Text(
                        [right + 12, mid - 12, 86, 24],
                        link.into(),
                        12,
                        500,
                        accent,
                        true,
                    ));
                }
                continue;
            }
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
                if item.checked { 600 } else { 400 },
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
        self.frame.render(&self.paint(), &mut self.large);
        let (w, h) = (self.frame.width, self.frame.height);
        let pad = px(PAD);
        let r = px(15) as f32;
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
            y: self.at.y - ((1. - t) * 9.).round() as i32,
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
            0x201 | 0x207 => {
                if let Some(i) = p.hit(x, y) {
                    signal(Event::PickSuggestion(field, i, m == 0x207));
                }
                return 0;
            }
            0x202 | 0x204 | 0x205 | 8 | 0x215 => return 0,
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
            }
        }
        0x202 => {
            if p.grab.take().is_none() {
                if let Some(i) = p.hit(x, y) {
                    p.answer = i as i32;
                    p.done = true;
                }
            }
        }
        0x20a => {
            p.scroll(
                p.first
                    .saturating_add_signed(if ((w >> 16) as i16) < 0 { 2 } else { -2 }),
            )
        }
        0x100 => match w {
            27 | 37 => p.done = true,
            13 | 32 | 39
                if p.items[p.hot].enabled && (w != 39 || !p.items[p.hot].children.is_empty()) =>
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
                    let i = (p.hot + j) % p.items.len();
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
    let mut stack = vec![items];
    while let Some(&items) = stack.last() {
        let offset = usize::from(stack.len() > 1);
        let mut rows = Vec::new();
        if offset > 0 {
            rows.push(Entry::new("Назад", -1));
        }
        rows.extend_from_slice(items);
        let i = run(owner, rows, None, at);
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
unsafe fn run(owner: H, items: Vec<Entry>, selected: Option<usize>, at: Point) -> i32 {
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
    let work = monitor(owner).work;
    let longest = items
        .iter()
        .map(|v| v.label.chars().count() * 8 + v.key.chars().count() * 7)
        .max()
        .unwrap_or(0);
    let width = ((longest as i32 + 84).clamp(if selected.is_some() { 232 } else { 300 }, 460)
        + PAD * 2)
        .min(dp(work.r - work.l));
    let available = dp(work.b - work.t);
    let separators = items.iter().filter(|s| s.label.is_empty()).count() as i32;
    let rows = items.len() as i32 - separators;
    let rh = ((available - EDGE * 2 - separators * 11) / rows.max(1)).clamp(31, 36);
    let height = (rows * rh + separators * 11 + EDGE * 2).min(available);
    if height < rh + 2 * EDGE || width < 120 {
        return -1;
    }
    let Some(frame) = Surface::new(px(width), px(height)) else {
        return -1;
    };
    let Some(large) = Surface::new(px(width) * 2, px(height) * 2) else {
        return -1;
    };
    let x = (at.x - px(PAD)).clamp(work.l, (work.r - px(width)).max(work.l));
    let y = (at.y - px(PAD)).clamp(work.t, (work.b - px(height)).max(work.t));
    let hot = selected
        .filter(|i| *i < items.len())
        .unwrap_or_else(|| items.iter().position(|v| v.enabled).unwrap());
    let mut p = Popup {
        suggest: None,
        items,
        selector: selected.is_some(),
        hot,
        first: 0,
        answer: -1,
        done: false,
        width,
        height,
        rh,
        light: LIGHT.with(Cell::get),
        animate: ANIMATE.with(Cell::get),
        opened: Instant::now(),
        changed: Instant::now(),
        old: None,
        at: Point { x, y },
        frame,
        large,
        grab: None,
        dirty: true,
    };
    p.keep_visible();
    let h = CreateWindowExW(
        0x08080080,
        name.as_ptr(),
        wide("NOIVARD — Меню").as_ptr(),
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
    pub unsafe fn sync(slot: &mut Option<Self>, owner: H, a: &App, bar: Option<R>) {
        let Some([x, y, w, h]) = bar else {
            *slot = None;
            return;
        };
        let field = a.suggestions.field;
        let mut at = Point {
            x: px(x - PAD),
            y: px(y + h + 5 - PAD),
        };
        ClientToScreen(owner, &mut at);
        let width = w + PAD * 2;
        let count = a.suggestions.list.len();
        let height = if field == SuggestField::Start {
            let work = monitor(owner).work;
            let mut above = Point {
                x: at.x,
                y: px(y - 5 + PAD),
            };
            ClientToScreen(owner, &mut above);
            let (rows, up) = suggestions::fit_rows(
                dp(work.b - at.y.max(work.t)),
                dp(above.y.min(work.b) - work.t),
                count,
                EDGE * 2,
                48,
            );
            if rows == 0 || px(width) > work.r - work.l {
                *slot = None;
                return;
            }
            let height = EDGE * 2 + 48 * rows as i32;
            at.x = at.x.clamp(work.l, work.r - px(width));
            at.y = if up { above.y - px(height) } else { at.y }.clamp(work.t, work.b - px(height));
            height
        } else {
            EDGE * 2 + 48 * count as i32
        };
        let entries: Vec<_> = a
            .suggestions
            .list
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let label = if s.link.label.is_empty() {
                    host(&s.link.url).unwrap_or(&s.link.url)
                } else {
                    &s.link.label
                };
                let mut row = Entry::new(label, i as i32);
                row.key = s.source.into();
                row.url = Some(s.link.url.clone());
                row
            })
            .collect();
        let hot = a.suggestions.selected.unwrap_or(usize::MAX);
        if let Some(dd) = slot.as_mut() {
            let p = &mut dd.state;
            if p.suggest == Some(field)
                && p.width == width
                && p.height == height
                && p.frame.width == px(width)
                && p.frame.height == px(height)
            {
                p.items = entries;
                p.at = at;
                p.select(hot);
                if hot < p.items.len() {
                    p.keep_visible();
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
        let Some(large) = Surface::new(px(width) * 2, px(height) * 2) else {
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
            suggest: Some(field),
            items: entries,
            selector: false,
            hot,
            first: 0,
            answer: -1,
            done: false,
            width,
            height,
            rh: 48,
            light: LIGHT.with(Cell::get),
            animate: ANIMATE.with(Cell::get),
            opened: opening,
            changed: Instant::now(),
            old: None,
            at,
            frame,
            large,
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
