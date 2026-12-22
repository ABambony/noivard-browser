//! A bounded, trusted name dialog. It never handles page content.
use super::*;

#[link(name = "user32")]
extern "system" {
    fn EnableWindow(h: H, enabled: i32) -> i32;
    fn IsWindowEnabled(h: H) -> i32;
    fn SetActiveWindow(h: H) -> H;
    fn IsDialogMessageW(h: H, m: *mut Msg) -> i32;
    fn GetWindowLongPtrW(h: H, index: i32) -> H;
    fn SetWindowLongPtrW(h: H, index: i32, v: H) -> H;
}

struct State { edit: H, done: bool, value: Option<String> }
unsafe extern "system" fn proc(h: H, m: u32, w: H, l: H) -> H {
    let state = GetWindowLongPtrW(h, -21) as *mut State;
    if let Some(s) = state.as_mut() {
        if m == 0x10 || (m == 0x111 && matches!(w as u16, 1 | 2)) {
            if m == 0x111 && w as u16 == 1 { s.value = Some(text(s.edit)); }
            s.done = true;
            return 0;
        }
    }
    DefWindowProcW(h, m, w, l)
}

unsafe fn control(owner: H, class: &str, caption: &str, style: u32, pos: R, id: H) -> H {
    let h = CreateWindowExW(if class == "EDIT" { 0x200 } else { 0 },
        wide(class).as_ptr(), wide(caption).as_ptr(), 0x5000_0000 | style,
        px(pos[0]), px(pos[1]), px(pos[2]), px(pos[3]), owner, id,
        GetModuleHandleW(std::ptr::null()), 0);
    if h != 0 { SendMessageW(h, 0x30, font(14, 400), 0); }
    h
}

pub(super) unsafe fn prompt(owner: H, caption: &str, initial: &str) -> Option<String> {
    let class = wide("NOIVARDGroupName");
    let inst = GetModuleHandleW(std::ptr::null());
    RegisterClassW(&Wc {
        style: 0, proc, cls: 0, win: 0, inst, icon: 0,
        cursor: LoadCursorW(0, 32512usize as W), bg: 16, menu: std::ptr::null(),
        name: class.as_ptr(),
    });
    let work = monitor(owner).work;
    let (width, height) = (px(380), px(175));
    if width > work.r - work.l || height > work.b - work.t { return None; }
    let mut parent = work;
    GetWindowRect(owner, &mut parent);
    let x = (parent.l + (parent.r - parent.l - width) / 2).clamp(work.l, work.r - width);
    let y = (parent.t + (parent.b - parent.t - height) / 2).clamp(work.t, work.b - height);
    let dialog = CreateWindowExW(0x0001_0001, class.as_ptr(), wide(caption).as_ptr(),
        0x80c8_0000, x, y, width, height, owner, 0, inst, 0);
    if dialog == 0 { return None; }
    control(dialog, "STATIC", "Название группы (до 28 символов)", 0, [16, 12, 325, 23], 10);
    let edit = control(dialog, "EDIT", initial, 0x0001_0080, [16, 40, 331, 28], 100);
    let ok = control(dialog, "BUTTON", "Сохранить", 0x0001_0001, [158, 85, 93, 30], 1);
    let cancel = control(dialog, "BUTTON", "Отмена", 0x0001_0000, [258, 85, 89, 30], 2);
    if edit == 0 || ok == 0 || cancel == 0 {
        DestroyWindow(dialog);
        return None;
    }
    SendMessageW(edit, 0xc5, (tab_groups::MAX_NAME * 2) as H, 0);
    let mut s = State { edit, done: false, value: None };
    SetWindowLongPtrW(dialog, -21, (&mut s as *mut State) as H);
    let previous = GetFocus();
    let enabled = IsWindowEnabled(owner) != 0;
    if enabled { EnableWindow(owner, 0); }
    ShowWindow(dialog, 5);
    focus(edit);
    let mut msg = Msg::default();
    while !s.done {
        let result = GetMessageW(&mut msg, 0, 0, 0);
        if result <= 0 {
            if result == 0 { PostQuitMessage(msg.w as i32); }
            break;
        }
        if msg.m == 0x100 && msg.w == 27 && GetForegroundWindow() == dialog {
            break;
        }
        if msg.m == 0x100 && msg.w == 13 && msg.hw == edit {
            s.value = Some(text(edit));
            break;
        }
        if IsDialogMessageW(dialog, &mut msg) == 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    SetWindowLongPtrW(dialog, -21, 0);
    if enabled { EnableWindow(owner, 1); }
    DestroyWindow(dialog);
    SetActiveWindow(owner);
    if previous != 0 { SetFocus(previous); }
    s.value
}
