//! Native checklist for the tab-strip action, separate from the omnibox popup.
use super::*;
use crate::tab_duplicates::{Candidate, Review, Selection};

const UNAVAILABLE: &str = "Не удалось показать список одинаковых вкладок";
const STALE: &str = "Вкладки изменились. Откройте список дубликатов заново.";
const LVM: u32 = 0x1000;
const CHECKED: H = 0x2000;

#[repr(C)]
#[derive(Default)]
struct Column {
    mask: u32,
    fmt: i32,
    cx: i32,
    text: *mut u16,
    text_max: i32,
    sub: i32,
    image: i32,
    order: i32,
    min: i32,
    default_width: i32,
    ideal: i32,
}
#[repr(C)]
#[derive(Default)]
struct Row {
    mask: u32,
    item: i32,
    sub: i32,
    state: u32,
    state_mask: u32,
    text: *mut u16,
    text_max: i32,
    image: i32,
    data: H,
    indent: i32,
    group: i32,
    ncol: u32,
    columns: *mut u32,
    formats: *mut i32,
    group_index: i32,
}
#[repr(C)]
struct Nm {
    from: H,
    id: usize,
    code: i32,
}
#[link(name = "comctl32")]
extern "system" {
    fn InitCommonControlsEx(init: *const [u32; 2]) -> i32;
}
#[link(name = "user32")]
extern "system" {
    fn EnableWindow(h: H, enabled: i32) -> i32;
    fn SetActiveWindow(h: H) -> H;
    fn IsDialogMessageW(h: H, message: *mut Msg) -> i32;
    fn SetWindowLongPtrW(h: H, index: i32, value: H) -> H;
    fn GetWindowLongPtrW(h: H, index: i32) -> H;
    fn IsWindow(h: H) -> i32;
}
struct Dialog<'a> {
    done: bool,
    confirmed: bool,
    list: H,
    approve: H,
    address: H,
    focused: Option<usize>,
    rows: &'a [Candidate],
}
impl Dialog<'_> {
    unsafe fn marked(&self, i: usize) -> bool {
        SendMessageW(self.list, LVM + 44, i as H, 0xf000) == CHECKED
    }
}
unsafe extern "system" fn proc(h: H, m: u32, w: H, l: H) -> H {
    let state = GetWindowLongPtrW(h, -21) as *mut Dialog<'_>;
    if let Some(d) = state.as_mut() {
        match m {
            0x10 => {
                d.done = true;
                return 0;
            }
            0x111 => match w as u16 {
                1 => {
                    if (0..d.rows.len()).any(|i| d.marked(i)) {
                        d.confirmed = true;
                        d.done = true;
                    }
                    return 0;
                }
                2 => {
                    d.done = true;
                    return 0;
                }
                _ => (),
            },
            0x4e if l != 0 => {
                let notice = &*(l as *const Nm);
                if notice.from == d.list && notice.code == -101 {
                    let selected = SendMessageW(d.list, LVM + 12, -1, 1); // LVNI_FOCUSED
                    let row = usize::try_from(selected).ok().filter(|&i| i < d.rows.len());
                    let address = if d.focused != row {
                        d.focused = row;
                        Some(wide(
                            &row.map(|i| clean(&d.rows[i].url)).unwrap_or_default(),
                        ))
                    } else {
                        None
                    };
                    let approve = d.approve;
                    let edit = d.address;
                    let checked = (0..d.rows.len()).any(|i| d.marked(i));
                    if let Some(address) = address {
                        SetWindowTextW(edit, address.as_ptr());
                    }
                    EnableWindow(approve, i32::from(checked));
                }
            }
            _ => (),
        }
    }
    DefWindowProcW(h, m, w, l)
}
unsafe fn control(parent: H, class: &str, title: &str, style: u32, [x, y, w, h]: R, id: H) -> H {
    let window = CreateWindowExW(
        if matches!(class, "SysListView32" | "EDIT") {
            0x200
        } else {
            0
        },
        wide(class).as_ptr(),
        wide(title).as_ptr(),
        0x5000_0000 | style,
        x,
        y,
        w,
        h,
        parent,
        id,
        GetModuleHandleW(std::ptr::null()),
        0,
    );
    if window != 0 {
        SendMessageW(window, 0x30, font(14, 400), 0);
    }
    window
}
unsafe fn column(list: H, n: i32, label: &str, width: i32) -> bool {
    let mut text = wide(label);
    let column = Column {
        mask: 14,
        cx: width,
        text: text.as_mut_ptr(),
        sub: n,
        ..Default::default()
    };
    SendMessageW(list, LVM + 97, n as H, (&column as *const Column) as H) != -1
}
fn display(text: &str, limit: usize) -> String {
    let text = clean(text);
    let mut iter = text.chars();
    let mut shown: String = iter.by_ref().take(limit).collect();
    if iter.next().is_some() {
        shown.push('…');
    }
    shown
}
unsafe fn populate(list: H, review: &Review, width: i32) -> bool {
    SendMessageW(list, LVM + 54, 0, 0x0001_0024); // double buffer, full row, checkboxes
    SendMessageW(list, 0x000b, 0, 0); // WM_SETREDRAW
    let title_width = (width * 43 / 100).max(px(120));
    let mut ok = column(list, 0, "Вкладка", title_width)
        && column(
            list,
            1,
            "Адрес",
            (width - title_width - px(22)).max(px(120)),
        );
    if ok {
        for (i, item) in review.rows.iter().enumerate() {
            let title = if item.title.is_empty() {
                "Сайт".into()
            } else {
                display(&item.title, 120)
            };
            let mut label = wide(&format!("{} · {title}", item.position + 1));
            let mut row = Row {
                mask: 1,
                item: i as i32,
                text: label.as_mut_ptr(),
                ..Default::default()
            };
            if SendMessageW(list, LVM + 77, 0, (&row as *const Row) as H) != i as H {
                ok = false;
                break;
            }
            let mut url = wide(&display(&item.url, 360));
            row.text = url.as_mut_ptr();
            row.sub = 1;
            if SendMessageW(list, LVM + 116, i as H, (&row as *const Row) as H) == 0 {
                ok = false;
                break;
            }
        }
    }
    if ok {
        let first = Row {
            state: 3,
            state_mask: 3,
            ..Default::default()
        };
        SendMessageW(list, LVM + 43, 0, (&first as *const Row) as H);
    }
    SendMessageW(list, 0x000b, 1, 0);
    ok
}
unsafe fn checklist(owner: H, review: &Review) -> Result<Option<Vec<usize>>, &'static str> {
    let work = monitor(owner).work;
    let w = px(720).min(work.r - work.l - px(16));
    let h = px(475).min(work.b - work.t - px(16));
    if w < px(370) || h < px(275) || InitCommonControlsEx(&[size_of::<[u32; 2]>() as u32, 1]) == 0 {
        return Err(UNAVAILABLE);
    }
    let inst = GetModuleHandleW(std::ptr::null());
    let name = wide("NOIVARDDuplicateReview");
    RegisterClassW(&Wc {
        style: 0,
        proc,
        cls: 0,
        win: 0,
        inst,
        icon: 0,
        cursor: LoadCursorW(0, 32512 as W),
        bg: 16,
        menu: std::ptr::null(),
        name: name.as_ptr(),
    });
    let mut bounds = Rect::default();
    if GetWindowRect(owner, &mut bounds) == 0 {
        bounds = work;
    }
    let x = (bounds.l + (bounds.r - bounds.l - w) / 2).clamp(work.l, work.r - w);
    let y = (bounds.t + (bounds.b - bounds.t - h) / 2).clamp(work.t, work.b - h);
    let dialog = CreateWindowExW(
        0x0001_0001,
        name.as_ptr(),
        wide("Одинаковые вкладки").as_ptr(),
        0x80c8_0000,
        x,
        y,
        w,
        h,
        owner,
        0,
        inst,
        0,
    );
    if dialog == 0 {
        return Err(UNAVAILABLE);
    }
    let mut client = Rect::default();
    GetClientRect(dialog, &mut client);
    let w = client.r;
    let h = client.b;
    let margin = px(18);
    let tail = if review.more {
        " Показаны первые 400 совпадений."
    } else {
        ""
    };
    let caption=format!("Отметьте вкладки, которые хотите закрыть. Для каждого адреса одна останется открытой. Несохранённые изменения на закрываемых вкладках могут пропасть.{tail}");
    let header = control(
        dialog,
        "STATIC",
        &caption,
        0,
        [margin, px(12), w - 2 * margin, px(73)],
        0,
    );
    let list_w = w - 2 * margin;
    let list = control(
        dialog,
        "SysListView32",
        "",
        0x0001_000d,
        [margin, px(90), list_w, h - px(181)],
        10,
    );
    let address = control(
        dialog,
        "EDIT",
        &clean(&review.rows[0].url),
        0x0001_0880,
        [margin, h - px(82), list_w, px(26)],
        11,
    );
    let approve = control(
        dialog,
        "BUTTON",
        "Закрыть отмеченные",
        0x0001_0000,
        [w - margin - px(174), h - px(47), px(174), px(31)],
        1,
    );
    let cancel = control(
        dialog,
        "BUTTON",
        "Отмена",
        0x0001_0000,
        [w - margin - px(274), h - px(47), px(90), px(31)],
        2,
    );
    if [header, list, address, approve, cancel].contains(&0) || !populate(list, review, list_w) {
        DestroyWindow(dialog);
        return Err(UNAVAILABLE);
    }
    let mut d = Dialog {
        done: false,
        confirmed: false,
        list,
        approve,
        address,
        focused: Some(0),
        rows: &review.rows,
    };
    SetWindowLongPtrW(dialog, -21, (&mut d as *mut Dialog<'_>) as H);
    let focus_before = GetFocus();
    EnableWindow(approve, 0);
    EnableWindow(owner, 0);
    ShowWindow(dialog, 5);
    SetFocus(list);
    while !d.done {
        let mut msg = Msg::default();
        let result = GetMessageW(&mut msg, 0, 0, 0);
        if result <= 0 {
            if result == 0 {
                PostQuitMessage(msg.w as i32);
            }
            break;
        }
        if msg.m == 0x100 && msg.w == 27 && GetForegroundWindow() == dialog {
            break;
        }
        // A focused item in the list is not the close command. Space checks
        // it, and Enter only invokes the actual focused close button.
        if msg.m == 0x100 && msg.w == 13 && (msg.hw == list || msg.hw == address) {
            continue;
        }
        if msg.m == 0x100 && msg.w == 65 && msg.hw == address && GetKeyState(17) < 0 {
            SendMessageW(address, 0xb1, 0, -1);
            continue;
        }
        if IsDialogMessageW(dialog, &mut msg) == 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    let result = d
        .confirmed
        .then(|| (0..d.rows.len()).filter(|&i| d.marked(i)).collect());
    SetWindowLongPtrW(dialog, -21, 0);
    EnableWindow(owner, 1);
    DestroyWindow(dialog);
    if IsWindow(owner) != 0 {
        SetActiveWindow(owner);
        if focus_before != 0 && IsWindow(focus_before) != 0 {
            SetFocus(focus_before);
        }
    }
    Ok(result)
}
impl Frame {
    pub(super) unsafe fn review_duplicates(&mut self, a: &mut App, context: usize) {
        let review = a.duplicate_review(context);
        if review.rows.is_empty() {
            return;
        }
        match checklist(self.h, &review) {
            Ok(Some(indices)) if !indices.is_empty() => {
                // The modal forwards window callbacks but doesn't run Frame.
                // Apply only after events already queued have run.
                signal(Event::CloseDuplicateReview(review.select(&indices)));
            }
            Ok(_) => (),
            Err(msg) => a.note(msg),
        }
    }
    pub(super) unsafe fn finish_duplicate_review(
        &mut self,
        a: &mut App,
        selected: Selection,
    ) -> bool {
        let Some(indices) = a.checked_duplicate_indices(&selected) else {
            a.note(STALE);
            return false;
        };
        if indices.is_empty() {
            return false;
        }
        let live_invalid = indices.iter().any(|&i| {
            let t = &a.tabs[i];
            t.live && (t.busy || !self.web.matches_quiet_tab(t.id, &t.link.url))
        });
        let ids: std::collections::HashSet<_> = selected.rows.iter().map(|t| t.id).collect();
        let desired: std::collections::HashSet<_> =
            selected.rows.iter().map(|t| t.url.as_str()).collect();
        let mut retained: HashMap<_, _> = HashMap::new();
        for t in &a.tabs {
            let url = t.link.url.as_str();
            if !ids.contains(&t.id)
                && desired.contains(url)
                && !retained.contains_key(url)
                && (!t.live || (!t.busy && self.web.duplicate_source_matches(t.id, url)))
            {
                retained.insert(url, t.id);
            }
        }
        let updates = QUEUE.with(|q| {
            q.borrow().iter().any(|e| {
                let affects = |id| ids.contains(&id);
                match e {
                    Event::SaveAs(id, ..) | Event::Sound(id) => affects(*id),
                    Event::Crashed(_, true) => true,
                    Event::Crashed(id, false) | Event::Busy(id, true) => {
                        affects(*id) || retained.values().any(|&keep| keep == *id)
                    }
                    Event::Update(id, link, ..) => {
                        selected
                            .rows
                            .iter()
                            .any(|r| r.id == *id && r.url != link.url)
                            || retained
                                .iter()
                                .any(|(url, keep)| *keep == *id && *url != link.url)
                    }
                    _ => false,
                }
            })
        });
        if live_invalid || updates || retained.len() != desired.len() {
            a.note(STALE);
            return false;
        }
        let active = a.tab().id;
        let n = indices.len();
        for i in indices.into_iter().rev() {
            let tab = a.tabs.remove(i);
            self.web.remove(tab.id);
            a.remember_closed(i, tab);
        }
        a.at = a
            .tabs
            .iter()
            .position(|t| t.id == active)
            .expect("active tab is protected");
        a.mark_explicit_tab_close();
        a.note(&format!("Закрыто одинаковых вкладок: {n}"));
        true
    }
}
