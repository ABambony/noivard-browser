//! Shared controls for settings, saved links and transfers.
use super::*;
pub(super) fn card(s: &mut Scene, p: &Ink, [x, y, w, h]: R, k: f32) {
    s.rect(
        [x, y, w, h],
        16,
        mix(mix(p.panel, p.line, 0.65), p.accent, 0.68 * k),
    );
    s.rect(
        [x + 1, y + 1, w - 2, h - 2],
        15,
        mix(p.panel, p.accent, 0.045 * k),
    );
}
pub(super) fn icon(s: &mut Scene, a: &App, p: &Ink, b: R, act: Act, path: icons::Icon, col: C) {
    let [x, y, w, h] = b;
    let k = a.motion.heat(act);
    s.hits.push((b, act));
    let warn = matches!(
        act,
        Act::Del(..) | Act::Transfer(_, downloads::Command::Cancel | downloads::Command::Forget)
    );
    let tint = if warn {
        if a.prefs.v[5] == 1 {
            0xbf3547
        } else {
            0xff9aac
        }
    } else {
        p.accent
    };
    if k > 0. {
        s.rect(b, h / 2, mix(p.panel, tint, k * 0.19));
    }
    s.glyph(
        x + w / 2,
        y + h / 2,
        17 + (2. * k - a.motion.pulse(act) * 3.).round() as i32,
        path,
        mix(col, tint, k),
    );
}
pub(super) fn search(s: &mut Scene, a: &App, p: &Ink, b: R) {
    let [x, y, w, h] = b;
    s.hits.push((b, Act::FocusFilter));
    let k = a.motion.search_focus();
    let col = mix(
        p.line,
        p.accent,
        k.max(0.42 * a.motion.heat(Act::FocusFilter)),
    );
    s.rect(b, h / 2, col);
    s.rect([x + 1, y + 1, w - 2, h - 2], h / 2 - 1, p.panel);
    s.glyph(
        x + 22,
        y + h / 2,
        18,
        icons::SEARCH,
        mix(p.sub, p.accent, k),
    );
    let clear = !a.filter.is_empty();
    s.field = Some((
        [x + 40, y + h / 2 - 11, w - if clear { 81 } else { 55 }, 22],
        p.panel,
        p.fg,
    ));
    if clear {
        icon(
            s,
            a,
            p,
            [x + w - 36, y + h / 2 - 14, 28, 28],
            Act::ClearFilter,
            icons::CLOSE,
            p.sub,
        );
    }
}
pub(super) fn setting_icon(s: &mut Scene, p: &Ink, x: i32, y: i32, i: usize, heat: f32) {
    use icons::*;
    let path = match i {
        0 => SEARCH,
        1 | 4 | 38 => HOME,
        2 | 20 | 21 => GLOBE,
        3 | 27 => CLOSE,
        5 | 6 | 43 | 45 | 46 => PALETTE,
        7 | 31 => RAIL,
        8 | 14 => HISTORY,
        9 | 10 | 35 | 37 => BOOKMARK,
        11 | 12 | 39 => SPEED,
        13 | 28 => AUDIO,
        15 | 30 | 34 => SHIELD,
        16..=18 | 22..=25 => LOCK,
        19 => PLUS,
        26 | 36 => DOWNLOAD,
        29 => RELOAD,
        32 => SPLIT,
        33 => READING,
        44 => STACK,
        _ => SLIDERS,
    };
    s.rect(
        [x - 18, y - 18, 36, 36],
        12,
        mix(p.panel, p.accent, 0.11 + 0.1 * heat),
    );
    s.glyph(x, y, 18, path, p.accent)
}
pub(super) fn button(
    s: &mut Scene,
    a: &App,
    p: &Ink,
    b: R,
    act: Act,
    ic: icons::Icon,
    label: &str,
    primary: bool,
) {
    let [x, y, w, h] = b;
    let k = a.motion.heat(act);
    let c = if primary { p.on } else { p.fg };
    s.hits.push((b, act));
    s.rect(
        b,
        h / 2,
        if primary {
            mix(p.accent, p.fg, 0.14 * k)
        } else {
            mix(p.panel, p.accent, 0.07 + 0.14 * k)
        },
    );
    let dx = (k * 2.) as i32;
    s.glyph(
        x + 19 + dx,
        y + h / 2,
        17,
        ic,
        if primary { c } else { p.accent },
    );
    s.text([x + 33 + dx, y, w - 38 - dx, h], label, 13, 500, c, false);
}
fn empty(s: &mut Scene, p: &Ink, [x, y, w, h]: R, ic: icons::Icon, title: &str, description: &str) {
    let cy = y + (h / 2).min(138);
    s.rect(
        [x + w / 2 - 29, cy - 59, 58, 58],
        20,
        mix(p.panel, p.accent, 0.13),
    );
    s.glyph(x + w / 2, cy - 30, 28, ic, p.accent);
    s.text([x, cy + 10, w, 28], title, 18, 600, p.fg, true);
    s.text([x, cy + 41, w, 23], description, 13, 400, p.sub, true);
}
pub(super) fn library(s: &mut Scene, a: &App, [x, y, w, h]: R, page: usize, p: &Ink) {
    if page == DOWNLOADS {
        return transfers(s, a, p, [x, y, w, h]);
    }
    let book = page == BOOK;
    let rows = a.listed_links(page);
    let total = if book {
        a.prefs.stars.len()
    } else {
        a.prefs.history.len()
    };
    if book {
        button(
            s,
            a,
            p,
            [x + w - 180, y, 134, 36],
            Act::Bookmark(None),
            icons::PLUS,
            "Добавить",
            true,
        );
    } else if total > 0 {
        button(
            s,
            a,
            p,
            [x + w - 181, y, 135, 36],
            Act::Do(11),
            icons::TRASH,
            "Очистить",
            false,
        );
    }
    search(s, a, p, [x, y + 54, w - 150, 40]);
    button(
        s,
        a,
        p,
        [x + w - 140, y + 54, 140, 40],
        Act::SortLinks(page),
        icons::SORT,
        ["Сначала новые", "По названию", "По сайту"][a.link_sort[page - BOOK]],
        false,
    );
    let range = [x, y + 110, w, h - 128];
    if rows.is_empty() {
        let (title, desc) = if !a.filter.is_empty() {
            ("Нет совпадений", "Попробуйте другое название или адрес")
        } else if book {
            (
                "Пока нет закладок",
                "Нажмите Ctrl+D на странице, которую хотите сохранить",
            )
        } else if a.private {
            ("Приватное окно", "Посещённые сайты не сохраняются")
        } else if a.prefs.v[14] == 0 {
            (
                "Запись истории отключена",
                "Включить её можно в разделе «Приватность»",
            )
        } else {
            ("История пока пуста", "Здесь появятся посещённые сайты")
        };
        empty(
            s,
            p,
            range,
            if book {
                icons::BOOKMARK
            } else {
                icons::HISTORY
            },
            title,
            desc,
        );
        return;
    }
    let view = s.begin_list(a, range, rows.len(), 74);
    for (j, &(i, l)) in rows.iter().skip(view.start).take(view.count).enumerate() {
        let y = view.y + j as i32 * 74 + a.motion.row_offset(j);
        let act = Act::Open(page, i);
        let k = a.motion.heat(act);
        let r = [x, y, w, 66];
        s.hits.push((r, act));
        card(s, p, r, k);
        let cx = x + 33;
        let cy = y + 33;
        s.rect(
            [cx - 19, cy - 19, 38, 38],
            13,
            mix(p.well, p.accent, k * 0.12),
        );
        let size = 20 + (k * 3.) as i32;
        if let Some(pic) = s.site_image(a, &l.url, [cx - size / 2, cy - size / 2, size, size]) {
            s.list.push(pic);
        } else {
            let first = host(&l.url)
                .unwrap_or("?")
                .trim_start_matches("www.")
                .chars()
                .next()
                .unwrap_or('?')
                .to_uppercase()
                .to_string();
            s.text([cx - 19, cy - 19, 38, 38], &first, 17, 600, p.accent, true);
        }
        let dest = x + 64 + (k * 3.) as i32;
        let width = x + w - dest - 130;
        s.text([dest, y + 9, width, 25], &l.label, 15, 600, p.fg, false);
        s.text([dest, y + 34, width, 21], &l.url, 13, 400, p.sub, false);
        let (cmd, glyph, col) = if book {
            (Act::Bookmark(Some(i)), icons::PEN, p.sub)
        } else if a.prefs.stars.iter().any(|b| b.url == l.url) {
            (Act::SaveVisit(i), icons::BOOKMARK, p.accent)
        } else {
            (Act::SaveVisit(i), icons::STAR, p.sub)
        };
        for (n, (action, path, col)) in [
            (cmd, glyph, col),
            (Act::CopyLink(page, i), icons::LINK, p.sub),
            (Act::Del(page, i), icons::TRASH, p.sub),
        ]
        .into_iter()
        .enumerate()
        {
            icon(
                s,
                a,
                p,
                [x + w - 118 + 36 * n as i32, cy - 16, 32, 32],
                action,
                path,
                col,
            );
        }
    }
    s.end_list(a, view)
}
fn transfers(s: &mut Scene, a: &App, p: &Ink, [x, y, w, h]: R) {
    use downloads::{Command::*, State};
    let clear = a.downloads.iter().any(|e| !e.active());
    button(
        s,
        a,
        p,
        [x + w - 153, y, 108, 36],
        Act::Do(14),
        icons::FOLDER,
        "Папка",
        true,
    );
    if clear {
        icon(
            s,
            a,
            p,
            [x + w - 196, y, 36, 36],
            Act::Transfer(0, Clear),
            icons::TRASH,
            p.sub,
        );
    }
    search(s, a, p, [x, y + 54, w - 160, 40]);
    button(
        s,
        a,
        p,
        [x + w - 150, y + 54, 150, 40],
        Act::TransferFilter,
        icons::SLIDERS,
        downloads::FILTERS[a.transfer_filter],
        false,
    );
    let mut entries: Vec<_> = a
        .downloads
        .iter()
        .filter(|e| e.matches(a.transfer_filter, &a.filter))
        .collect();
    entries.sort_by_key(|e| !e.active());
    let range = [x, y + 108, w, h - 126];
    if entries.is_empty() {
        let filtered = a.transfer_filter != 0 || !a.filter.is_empty();
        empty(
            s,
            p,
            range,
            icons::DOWNLOAD,
            if filtered {
                "Файлы не найдены"
            } else {
                "Пока нет загрузок"
            },
            if filtered {
                "Измените фильтр или запрос"
            } else if a.private {
                "Список исчезнет при закрытии окна"
            } else {
                "Здесь появятся ваши файлы и ход загрузки"
            },
        );
        return;
    }
    let view = s.begin_list(a, range, entries.len(), 96);
    for (j, e) in entries.iter().skip(view.start).take(view.count).enumerate() {
        let y = view.y + j as i32 * 96 + a.motion.row_offset(j);
        let (main, extra) = e.actions();
        let col = match e.state {
            State::Running => p.accent,
            State::Done => {
                if a.prefs.v[5] == 1 {
                    0x137057
                } else {
                    0x86dfb8
                }
            }
            State::Error(_) => {
                if a.prefs.v[5] == 1 {
                    0xa52e47
                } else {
                    0xff9caf
                }
            }
            _ => p.sub,
        };
        let copy = Act::CopyPath(e.id);
        card(s, p, [x, y, w, 88], a.motion.heat(copy));
        s.rect([x + 14, y + 20, 44, 44], 14, mix(p.panel, col, 0.12));
        s.glyph(
            x + 36,
            y + 42,
            22,
            match e.state {
                State::Paused => icons::PAUSE,
                State::Done => icons::DONE,
                _ => icons::DOWNLOAD,
            },
            col,
        );
        let name = e.path.rsplit(['/', '\\']).next().unwrap_or("");
        s.text(
            [x + 70, y + 10, w - 270, 24],
            &clean(name),
            15,
            600,
            p.fg,
            false,
        );
        s.text(
            [x + 70, y + 40, w - 84, 21],
            &e.label(),
            13,
            400,
            col,
            false,
        );
        if e.active() && e.total > 0 {
            let track = w - 87;
            s.rect([x + 70, y + 68, track, 5], 2, p.line);
            let done = (track as f32
                * a.motion
                    .fraction(e.id, (e.received as f32 / e.total as f32).min(1.)))
            .round() as i32;
            if done > 0 {
                s.rect([x + 70, y + 68, done, 5], 2, col);
            }
        }
        icon(
            s,
            a,
            p,
            [x + w - 193, y + 7, 29, 29],
            copy,
            icons::COPY,
            p.sub,
        );
        if let Some(cmd) = main {
            let (label, path) = match cmd {
                Pause => ("Пауза", icons::PAUSE),
                Resume => ("Продолжить", icons::PLAY),
                _ => ("В папке", icons::FOLDER),
            };
            button(
                s,
                a,
                p,
                [x + w - 160, y + 6, 115, 31],
                Act::Transfer(e.id, cmd),
                path,
                label,
                false,
            );
        }
        icon(
            s,
            a,
            p,
            [x + w - 40, y + 6, 30, 30],
            Act::Transfer(e.id, extra),
            if e.active() {
                icons::CLOSE
            } else {
                icons::TRASH
            },
            p.sub,
        );
    }
    s.end_list(a, view);
}
