// Owned popup window shared by application menus, context menus and selectors.
use super::*;
thread_local! {pub static LIGHT: Cell<bool> = const {Cell::new(false)};}
#[link(name = "user32")]
extern "system" {
    fn GetWindowLongPtrW(h: H, index: i32) -> H;
    fn SetWindowLongPtrW(h: H, index: i32, value: H) -> H;
    fn SetForegroundWindow(h: H) -> i32;
    fn SetWindowRgn(h: H, region: H, redraw: i32) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn CreateRoundRectRgn(l: i32, t: i32, r: i32, b: i32, x: i32, y: i32) -> H;
}
struct Popup {
    items: Vec<String>,
    selected: Option<usize>,
    hot: usize,
    first: usize,
    answer: i32,
    done: bool,
    width: i32,
    height: i32,
    row_height: i32,
    light: bool,
}
impl Popup {
    fn row(&self, i: usize) -> i32 {
        if self.items[i].is_empty() {
            10
        } else {
            self.row_height
        }
    }
    fn visible(&self) -> Vec<(usize, i32, i32)> {
        let mut y = 46;
        let mut rows = vec![];
        for i in self.first..self.items.len() {
            let rh = self.row(i);
            if y + rh > self.height - 28 {
                break;
            }
            rows.push((i, y, rh));
            y += rh;
        }
        rows
    }
    fn keep_visible(&mut self) {
        if self.hot < self.first {
            self.first = self.hot
        }
        while !self.visible().iter().any(|v| v.0 == self.hot) && self.first < self.hot {
            self.first += 1
        }
    }
    fn move_by(&mut self, d: i32) {
        let n = self.items.len() as i32;
        for _ in 0..n {
            self.hot = (self.hot as i32 + d).rem_euclid(n) as usize;
            if !self.items[self.hot].is_empty() {
                break;
            }
        }
        self.keep_visible()
    }
    fn hit(&self, x: i32, y: i32) -> Option<usize> {
        if x < 8 || x >= self.width - 8 {
            return None;
        }
        self.visible()
            .into_iter()
            .find(|&(i, top, rh)| y >= top && y < top + rh && !self.items[i].is_empty())
            .map(|v| v.0)
    }
    fn paint(&self) -> Vec<Item> {
        let (bg, fg, dim, hover, border) = if self.light {
            (0xfafafe, 0x20212a, 0x686a77, 0xe8e9f0, 0xd4d5df)
        } else {
            (0x202024, 0xf2f2f7, 0xa7a7b6, 0x36363f, 0x42424d)
        };
        let mut out = vec![
            Item::Box([0, 0, self.width, self.height], 12, border),
            Item::Box([1, 1, self.width - 2, self.height - 2], 11, bg),
            Item::Image([16, 14, 20, 18], "mark"),
            Item::Text(
                [48, 8, self.width - 64, 29],
                "NOIVARD".into(),
                12,
                600,
                dim,
                false,
            ),
        ];
        for (i, y, rh) in self.visible() {
            if self.items[i].is_empty() {
                out.push(Item::Box([15, y + 4, self.width - 30, 1], 0, border));
                continue;
            }
            if i == self.hot {
                out.push(Item::Box([7, y, self.width - 14, rh], 7, hover));
            }
            let (label, key) = self.items[i]
                .split_once('\t')
                .unwrap_or((&self.items[i], ""));
            let icon = if self.selected == Some(i) {
                icons::CHECK
            } else if label.contains("астрой") {
                icons::SLIDERS
            } else if label.contains("Поиск") {
                icons::SEARCH
            } else if label.contains("две") || label.contains("Две") {
                icons::SPLIT
            } else if label.contains("ертикал") {
                icons::RAIL
            } else if label.contains("агруз") {
                icons::DOWNLOAD
            } else if label.contains("Заклад") || label.contains("заклад") {
                icons::BOOKMARK
            } else if label.contains("копир") || label.contains("Копир") {
                icons::COPY
            } else if label.contains("тени") || label.contains("позже") {
                icons::READING
            } else if label.contains("Истор") {
                icons::HISTORY
            } else if label.contains("риват") {
                icons::LOCK
            } else if label.contains("Новая") {
                icons::PLUS
            } else if label.contains("Новое") {
                icons::MAX
            } else if label.contains("Вернуть") {
                icons::RELOAD
            } else if label.contains("Увелич") {
                icons::PLUS
            } else if label.contains("Уменьш") {
                icons::MIN
            } else if label.contains("Масштаб") {
                icons::SEARCH
            } else if label.contains("экран") {
                icons::MAX
            } else if label.contains("Производ") {
                icons::SPEED
            } else if label.contains("NOIVARD") {
                icons::INFO
            } else if label.contains("Выход") || label.contains("Удалить") {
                icons::CLOSE
            } else if label.contains("Печать") || label.contains("Снимок") {
                icons::DOCUMENT
            } else {
                icons::STACK
            };
            out.push(Item::Glyph(
                [17, y + (rh - 16) / 2, 16, 16],
                icon,
                if self.selected == Some(i) {
                    0x8acfff
                } else {
                    dim
                },
            ));
            let keyw = if key.is_empty() { 0 } else { 116 };
            out.push(Item::Text(
                [44, y, self.width - 59 - keyw, rh],
                label.into(),
                13,
                400,
                fg,
                false,
            ));
            if keyw > 0 {
                out.push(Item::Text(
                    [self.width - keyw - 10, y, keyw, rh],
                    key.into(),
                    12,
                    400,
                    dim,
                    true,
                ));
            }
        }
        let footer = if self.first > 0
            || self
                .visible()
                .last()
                .is_some_and(|v| v.0 + 1 < self.items.len())
        {
            "↑ ↓  Прокрутка     ·     Esc  Закрыть"
        } else {
            "Esc  Закрыть"
        };
        out.push(Item::Text(
            [15, self.height - 25, self.width - 30, 20],
            footer.into(),
            11,
            400,
            dim,
            false,
        ));
        out
    }
}
unsafe extern "system" fn proc(h: H, m: u32, w: H, l: H) -> H {
    let ptr = GetWindowLongPtrW(h, -21) as *mut Popup;
    if ptr.is_null() {
        return DefWindowProcW(h, m, w, l);
    }
    let p = &mut *ptr;
    match m {
        0xf | 0x317 | 0x318 => {
            let mut ps: Paint = std::mem::zeroed();
            let dc = if m == 0xf { BeginPaint(h, &mut ps) } else { w };
            let d = CreateCompatibleDC(dc);
            let b = CreateCompatibleBitmap(dc, px(p.width), px(p.height));
            let old = SelectObject(d, b);
            draw_items(d, &p.paint());
            BitBlt(dc, 0, 0, px(p.width), px(p.height), d, 0, 0, 0xcc0020);
            SelectObject(d, old);
            DeleteObject(b);
            DeleteDC(d);
            if m == 0xf {
                EndPaint(h, &ps);
            }
            return 0;
        }
        0x14 => return 1,
        0x200 => {
            if let Some(i) = p.hit(dp(l as i16 as i32), dp((l >> 16) as i16 as i32)) {
                if p.hot != i {
                    p.hot = i;
                    InvalidateRect(h, std::ptr::null(), 0);
                }
            }
        }
        0x201 | 0x204 => {
            if p.hit(dp(l as i16 as i32), dp((l >> 16) as i16 as i32))
                .is_none()
            {
                p.done = true
            }
        }
        0x202 => {
            if let Some(i) = p.hit(dp(l as i16 as i32), dp((l >> 16) as i16 as i32)) {
                p.answer = i as i32;
                p.done = true;
            }
        }
        0x20a => {
            let down = ((w >> 16) as i16) < 0;
            p.move_by(if down { 1 } else { -1 });
            InvalidateRect(h, std::ptr::null(), 0);
        }
        0x100 => {
            match w {
                27 => p.done = true,
                13 | 32 => {
                    p.answer = p.hot as i32;
                    p.done = true;
                }
                38 => p.move_by(-1),
                40 | 9 => p.move_by(1),
                36 => {
                    p.hot = 0;
                    p.keep_visible();
                }
                35 => {
                    p.hot = p.items.len() - 1;
                    p.keep_visible();
                }
                _ => (),
            }
            InvalidateRect(h, std::ptr::null(), 0);
        }
        0x102 => {
            if let Some(c) = char::from_u32(w as u32).filter(|c| !c.is_control()) {
                let prefix = c.to_lowercase().to_string();
                for j in 1..=p.items.len() {
                    let i = (p.hot + j) % p.items.len();
                    if p.items[i].to_lowercase().starts_with(&prefix) {
                        p.hot = i;
                        p.keep_visible();
                        break;
                    }
                }
                InvalidateRect(h, std::ptr::null(), 0);
            }
        }
        8 | 0x10 => p.done = true,
        _ => (),
    }
    DefWindowProcW(h, m, w, l)
}
pub(super) unsafe fn show(owner: H, items: &[&str], selected: Option<usize>, at: Point) -> i32 {
    if items.iter().all(|v| v.is_empty()) {
        return -1;
    }
    let name = wide("NOIVARDPopup");
    let instance = GetModuleHandleW(std::ptr::null());
    let wc = Wc {
        style: 0x20000,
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
    let width = if items.iter().any(|s| s.contains('\t')) {
        392
    } else {
        300
    };
    let width = width.min(dp(work.r - work.l) - 16);
    let available = dp(work.b - work.t) - 16;
    let separators = items.iter().filter(|s| s.is_empty()).count() as i32;
    let count = items.len() as i32 - separators;
    let row_height = ((available - 74 - separators * 10) / count.max(1)).clamp(24, 30);
    let height = (count * row_height + separators * 10 + 74).min(available);
    let mut p = Popup {
        items: items.iter().map(|v| v.to_string()).collect(),
        selected,
        hot: selected
            .filter(|i| *i < items.len())
            .unwrap_or_else(|| items.iter().position(|v| !v.is_empty()).unwrap()),
        first: 0,
        answer: -1,
        done: false,
        width,
        height,
        row_height,
        light: LIGHT.with(|v| v.get()),
    };
    p.keep_visible();
    let x =
        at.x.clamp(work.l + 4, (work.r - px(width) - 4).max(work.l + 4));
    let y =
        at.y.clamp(work.t + 4, (work.b - px(height) - 4).max(work.t + 4));
    let h = CreateWindowExW(
        0x80,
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
    let region = CreateRoundRectRgn(0, 0, px(width) + 1, px(height) + 1, px(24), px(24));
    if SetWindowRgn(h, region, 0) == 0 {
        DeleteObject(region);
    }
    let focus = GetFocus();
    ShowWindow(h, 5);
    SetForegroundWindow(h);
    SetFocus(h);
    SetCapture(h);
    UpdateWindow(h);
    let mut msg: Msg = std::mem::zeroed();
    while !p.done {
        let result = GetMessageW(&mut msg, 0, 0, 0);
        if result <= 0 {
            if result == 0 {
                PostQuitMessage(msg.w as i32)
            }
            break;
        }
        // Closing the owner while a menu is open must leave this nested loop
        // so the browser can process its queued exit action.
        if msg.hw == owner && msg.m == 0x10 {
            p.done = true;
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    ReleaseCapture();
    DestroyWindow(h);
    SetForegroundWindow(owner);
    if focus != 0 {
        SetFocus(focus);
    }
    p.answer
}
