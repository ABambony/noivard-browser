//! Shared controls for settings, saved links and transfers.
use super::*;
#[path = "download_screen.rs"]
mod download_screen;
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
        return download_screen::render(s, a, [x,y,w,h], p);
    }
    let book = page == BOOK;
    if book && a.organizer.is_some() {
        return organizer(s,a,p,[x,y,w,h]);
    }
    // One ordered stream preserves neighboring links and folders. Sorting
    // links is a view preference only; it never changes HTML export order.
    enum Row<'a> {
        Link(usize, &'a Link, String),
        Folder(usize, &'a str, String),
    }
    let rows: Vec<_> = if book {
        let q = a.filter.trim();
        let mut visible: Vec<_> = a
            .prefs
            .stars
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                (a.bookmark_dir.is_empty() && q.is_empty())
                    || (!q.is_empty()
                        && (l.label.to_lowercase().contains(q) || l.url.to_lowercase().contains(q)))
            })
            .map(|(i, l)| Row::Link(i, l, String::new()))
            .collect();
        visible.extend(a.bookmark_rows().into_iter().filter_map(|(i, e, l, p)| {
            if let Some(l) = l {
                Some(Row::Link(i, l, p))
            } else {
                e.folder().map(|(name, _)| Row::Folder(i, name, p))
            }
        }));
        match a.link_sort[0] {
            1 => visible.sort_by_cached_key(|r| match r {
                Row::Link(_, l, _) => l.label.to_lowercase(),
                Row::Folder(_, n, _) => n.to_lowercase(),
            }),
            2 => visible.sort_by_cached_key(|r| match r {
                Row::Link(_, l, _) => (
                    true,
                    host(&l.url)
                        .unwrap_or("")
                        .trim_start_matches("www.")
                        .to_lowercase(),
                ),
                Row::Folder(_, n, _) => (false, n.to_lowercase()),
            }),
            _ => {}
        }
        visible
    } else {
        a.listed_links(page)
            .into_iter()
            .map(|(i, l)| Row::Link(i, l, String::new()))
            .collect()
    };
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
        [
            if book {
                "Порядок папки"
            } else {
                "Сначала новые"
            },
            "По названию",
            "По сайту",
        ][a.link_sort[page - BOOK]],
        false,
    );
    let warning = book && a.prefs.bookmark_tree_unavailable;
    if warning {
        s.text(
            [x, y + 103, w, 29],
            "Не удалось прочитать папки. Файл не изменён.",
            13,
            500,
            p.sub,
            false,
        );
    }
    let organize = book && !a.private && !warning;
    if organize {
        button(s,a,p,[x,y+103,170.min(w),32],Act::Organize(bookmark_manager::Cmd::Open),icons::FOLDER,"Управление папками",false);
    }
    let bread_y = if organize { 38 } else { 0 };
    let breadcrumb = book && !a.bookmark_dir.is_empty();
    if breadcrumb {
        button(
            s,
            a,
            p,
            [x, y + 105 + bread_y, 94, 32],
            Act::BookmarkParent,
            icons::BACK,
            "Назад",
            false,
        );
        let title = a
            .bookmark_dir
            .iter()
            .map(|(n, _)| n.as_str())
            .collect::<Vec<_>>()
            .join(" / ");
        s.text(
            [x + 107, y + 106 + bread_y, w - 107, 30],
            &title,
            13,
            500,
            p.sub,
            false,
        );
    }
    let extra = bread_y + if breadcrumb || warning { 39 } else { 0 };
    let range = [x, y + 110 + extra, w, h - 128 - extra];
    if rows.is_empty() {
        let (title, desc) = if !a.filter.is_empty() {
            ("Нет совпадений", "Попробуйте другое название или адрес")
        } else if book && breadcrumb {
            ("Папка пуста", "Сюда можно добавить закладку")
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
        if book && !breadcrumb && !a.private && a.filter.is_empty() && range[3] >= 235 {
            button(
                s,
                a,
                p,
                [
                    x + w / 2 - 94,
                    range[1] + (range[3] / 2).min(138) + 72,
                    188,
                    36,
                ],
                Act::Do(16),
                icons::DOWNLOAD,
                "Импорт из файла",
                false,
            );
        }
        return;
    }
    let first_result_hit = s.hits.len();
    let view = s.begin_list(a, range, rows.len(), 74);
    for (j, row) in rows.iter().skip(view.start).take(view.count).enumerate() {
        let y = view.y + j as i32 * 74 + a.motion.row_offset(j);
        let (i, l, path) = match row {
            Row::Link(i, l, path) => (*i, *l, path),
            Row::Folder(i, label, path) => {
                let r = [x, y, w, 66];
                let act = Act::BookmarkFolder(*i);
                s.hits.push((r, act));
                card(s, p, r, a.motion.heat(act));
                s.rect([x + 14, y + 14, 38, 38], 13, p.well);
                s.glyph(x + 33, y + 33, 20, icons::FOLDER, p.accent);
                s.text([x + 64, y + 8, w - 109, 25], label, 15, 600, p.fg, false);
                s.text(
                    [x + 64, y + 34, w - 109, 21],
                    if path.is_empty() { "Папка" } else { path },
                    13,
                    400,
                    p.sub,
                    false,
                );
                s.glyph(x + w - 25, y + 33, 14, icons::CHEVRON, p.sub);
                continue;
            }
        };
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
        let detail = if path.is_empty() {
            l.url.clone()
        } else {
            format!("{} · {}", path, l.url)
        };
        s.text([dest, y + 34, width, 21], &detail, 13, 400, p.sub, false);
        let (cmd, glyph, col) = if book {
            (Act::Bookmark(Some(i)), icons::PEN, p.sub)
        } else if a.prefs.is_star(&l.url) {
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
    if book && !a.filter.trim().is_empty() {
        // Use the displayed row order (including folders and the current
        // scroll position). Exclude header and per-row action buttons.
        let top = range[1];
        let bottom = top + range[3];
        s.bookmark_search_target = s.hits[first_result_hit..].iter().find_map(|(r, act)| {
            ((r[1] + r[3]).min(bottom) > r[1].max(top)
                && matches!(act, Act::BookmarkFolder(_) | Act::Open(BOOK, _)))
            .then_some(*act)
        });
    }
    s.end_list(a, view)
}
include!("bookmark_organizer_panel.rs");
