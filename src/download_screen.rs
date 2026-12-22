//! The downloads tab is a file tool, not another settings pane.
use super::*;

fn folder(s: &mut Scene, a: &App, p: &Ink, b: R, label: bool) {
    if label {
        hub::button(
            s,
            a,
            p,
            b,
            Act::Do(14),
            icons::FOLDER,
            "Папка загрузок",
            false,
        );
    } else {
        hub::icon(s, a, p, b, Act::Do(14), icons::FOLDER, p.fg);
    }
}

pub(super) fn render(s: &mut Scene, a: &App, [left, top, deck_w, h]: R, p: &Ink) {
    use downloads::{Command::*, State};
    let margin = (deck_w / 18).clamp(14, 48);
    let w = (deck_w - 2 * margin).max(1).min(1080);
    let x = left + (deck_w - w) / 2;
    let short = h < 365;
    let y = top + if short { 7 } else if h < 500 { 12 } else { 28 };
    let light = a.prefs.v[5] == 1;
    let t = crate::studio_theme::for_app(a);
    let canvas = p.well;
    let panel = Ink {
        fg: p.fg,
        sub: mix(p.sub, p.fg, 0.2),
        line: mix(canvas, p.sub, 0.19),
        panel: if light {
            mix(canvas, 0xffffff, 0.5)
        } else {
            mix(canvas, 0xf1e5d7, 0.032)
        },
        well: t.well,
        accent: p.accent,
        on: p.on,
    };
    let p = &panel;
    if !short {
        s.text([x, y, w, 22], "Библиотека", 13, 500, p.sub, false);
    }
    let heading = y + if short { 0 } else { 25 };
    s.text([x, heading, (w - 66).max(1), if short { 38 } else { 42 }],
        "Загрузки", if short { 26 } else { 32 }, 600, p.fg, false);
    let wide = w >= 690;
    let compact = w < 470;
    let clear = a.downloads.iter().any(|e| !e.active());
    let folder_w = if compact { 38 } else { 158 };
    folder(s, a, p, [x + w - folder_w, heading + if short { 0 } else { 3 }, folder_w, 38], !compact);
    if clear {
        hub::icon(
            s,
            a,
            p,
            [x + w - folder_w - 45, heading + if short { 0 } else { 3 }, 38, 38],
            Act::Transfer(0, Clear),
            icons::TRASH,
            p.sub,
        );
    }
    let qy = y + if short { 46 } else { 80 };
    let sw = if wide { (w / 3).min(295) } else { w };
    hub::search(s, a, p, [x + w - sw, qy, sw, 38]);
    let fy = if wide { qy } else { qy + if short { 43 } else { 48 } };
    let caps = [
        ("Все", 64),
        ("Активные", 98),
        ("Сохранённые", 118),
        ("Прерванные", 112),
    ];
    let mut pos = x;
    for (i, (label, width)) in caps.into_iter().enumerate() {
        let width = if compact {
            ((w - 18) * width / 392).max(1)
        } else {
            width
        };
        let r = [pos, fy, width, 38];
        let act = Act::SelectTransferFilter(i);
        let active = a.transfer_filter == i;
        let k = a.motion.heat(act);
        if active || k > 0. {
            s.rect(
                r,
                10,
                mix(p.panel, p.accent, if active { 0.15 } else { 0.08 * k }),
            );
        }
        if active {
            s.rect([pos + width / 2 - 9, fy + 33, 18, 2], 1, p.accent);
        }
        s.text(
            r,
            label,
            if compact { 12 } else { 14 },
            if active { 600 } else { 400 },
            p.fg,
            true,
        );
        s.hits.push((r, act));
        pos += width + 6;
    }
    let mut entries: Vec<_> = a
        .downloads
        .iter()
        .filter(|e| e.matches(a.transfer_filter, &a.filter))
        .collect();
    // Active/paused files remain at the top; newest saved file is first.
    entries.sort_by_key(|e| (!e.active(), std::cmp::Reverse(e.id)));
    let header = fy + if short { 46 } else { 52 };
    let rw = w - 24; // scroll rail remains in the outer right gutter
    let action_right = x + rw - 12;
    let table = w >= 700;
    let action_width = if table { 192 } else { 102 };
    let status = if table { x + rw * 51 / 100 } else { x + 63 };
    const STEP: usize = 66;
    let wanted = if entries.is_empty() {
        144
    } else {
        34 + entries
            .len()
            .saturating_mul(STEP)
            .min(i32::MAX as usize - 39) as i32
            + 5
    };
    s.rect(
        [x, header, w, (top + h - header - 14).clamp(0, wanted)],
        14,
        p.panel,
    );
    if entries.is_empty() {
        let filtered = a.transfer_filter != 0 || !a.filter.is_empty();
        let mid = x + rw / 2;
        let tight = top + h - header - 14 < 122;
        s.glyph(mid, header + if tight { 22 } else { 43 }, 22, icons::DOWNLOAD, p.accent);
        s.text(
            [x + 14, header + if tight { 37 } else { 63 }, rw - 28, 31],
            if filtered {
                "Файлы не найдены"
            } else {
                "Пока нет загрузок"
            },
            18,
            600,
            p.fg,
            true,
        );
        s.text(
            [x + 14, header + if tight { 68 } else { 96 }, rw - 28, 24],
            if filtered {
                "Измените фильтр или запрос"
            } else if a.private {
                "Список исчезнет при закрытии окна"
            } else {
                "Здесь появятся сохранённые файлы и ход загрузок"
            },
            13,
            400,
            p.sub,
            true,
        );
        return;
    }
    let row_start = header + 34;
    let viewport_h = (top + h - row_start - 19).max(1);
    s.text(
        [x + 16, header + 4, rw - 180, 26],
        "Файл",
        12,
        600,
        p.sub,
        false,
    );
    if table {
        s.text(
            [status, header + 4, 150, 26],
            "Состояние",
            12,
            600,
            p.sub,
            false,
        );
    }
    s.text(
        [action_right - 62, header + 4, 61, 26],
        "Действия",
        12,
        600,
        p.sub,
        true,
    );
    s.rect([x + 14, row_start - 1, rw - 28, 1], 0, p.line);
    let view = s.begin_list(a, [x, row_start, rw, viewport_h], entries.len(), STEP);
    for (j, e) in entries.iter().skip(view.start).take(view.count).enumerate() {
        let yy = view.y + j as i32 * STEP as i32;
        let enable_progress = e.active() && e.total > 0;
        let (main, extra) = e.actions();
        let action_x = action_right - action_width;
        let label_w = (if table { status - 14 } else { action_x - 6 }) - x - 62;
        let d = Act::CopyPath(e.id);
        let k = a
            .motion
            .heat(d)
            .max(a.motion.heat(Act::Transfer(e.id, extra)));
        if k > 0. {
            s.rect(
                [x + 5, yy + 2, rw - 10, STEP as i32 - 4],
                8,
                mix(p.panel, p.accent, 0.075 * k),
            );
        }
        let col = match e.state {
            State::Running => p.accent,
            State::Error(_) => t.danger,
            State::Done => t.success,
            _ => p.sub,
        };
        let name = e.path.rsplit(['/', '\\']).next().unwrap_or("");
        let file = match name
            .rsplit('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "zip" | "rar" | "7z" | "gz" | "tar" => icons::FOLDER,
            "mp4" | "mkv" | "webm" | "mp3" | "wav" => icons::PLAY,
            _ => icons::DOCUMENT,
        };
        s.rect([x + 16, yy + 15, 34, 34], 10, mix(p.panel, p.accent, 0.105));
        s.glyph(x + 33, yy + 32, 18, file, p.accent);
        s.text(
            [x + 62, yy + if table { 18 } else { 8 }, label_w.max(1), 25],
            &clean(name),
            15,
            600,
            p.fg,
            false,
        );
        let state_width = (action_x - status - 8).max(1);
        let sy = yy
            + if table {
                if enable_progress {
                    11
                } else {
                    18
                }
            } else {
                33
            };
        s.text(
            [status, sy, state_width, 21],
            &e.label(),
            13,
            400,
            col,
            false,
        );
        if enable_progress {
            let track = state_width.min(208);
            let ty = yy + if table { 40 } else { 55 };
            let ratio = a
                .motion
                .fraction(e.id, (e.received as f32 / e.total as f32).min(1.));
            s.rect([status, ty, track, 3], 2, p.line);
            let done = (track as f32 * ratio).round() as i32;
            if done > 0 {
                s.rect([status, ty, done, 3], 2, col);
            }
        }
        hub::icon(s, a, p, [action_x, yy + 16, 32, 34], d, icons::COPY, p.sub);
        if let Some(cmd) = main {
            let (path, label) = match cmd {
                Pause => (icons::PAUSE, "Пауза"),
                Resume => (icons::PLAY, "Продолжить"),
                _ => (icons::FOLDER, "В папке"),
            };
            if table {
                hub::button(
                    s,
                    a,
                    p,
                    [action_x + 35, yy + 16, 122, 34],
                    Act::Transfer(e.id, cmd),
                    path,
                    label,
                    false,
                );
            } else {
                hub::icon(
                    s,
                    a,
                    p,
                    [action_right - 68, yy + 16, 32, 34],
                    Act::Transfer(e.id, cmd),
                    path,
                    p.fg,
                );
            }
        }
        hub::icon(
            s,
            a,
            p,
            [action_right - 34, yy + 16, 32, 34],
            Act::Transfer(e.id, extra),
            if e.active() {
                icons::CLOSE
            } else {
                icons::TRASH
            },
            p.sub,
        );
        s.rect([x + 14, yy + STEP as i32 - 1, rw - 28, 1], 0, p.line);
    }
    s.end_list(a, view);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn download_tab_replaces_settings_and_has_responsive_controls() {
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        a.open_panel(DOWNLOADS);
        let mut row = downloads::Entry::new(0, "C:/Иллюстрации/Монтаж поездки.mp4".into());
        row.update(downloads::State::Running, false, 17000, 30000);
        let id = row.id;
        a.downloads.push(row);
        for w in [560, 640, 769, 1024, 1920] {
            a.sync_motion(w, 660, false);
            let mut s = super::super::render(&a, w, 660);
            s.list.clear();
            s.hits.clear();
            let top = a.top();
            render(&mut s, &a, [0, top, w, 660 - top], &super::super::ink(&a));
            let backdrop = s.list.iter().any(|i| matches!(i, Item::Backdrop(..)));
            assert!(!backdrop, "downloads must not borrow wallpaper");
            let targets: Vec<_> = s
                .hits
                .iter()
                .filter(|(_, act)| {
                    matches!(act, Act::SelectTransferFilter(_))
                        || matches!(act,Act::Transfer(i,_) if *i!=0)
                })
                .collect();
            assert!(targets
                .iter()
                .any(|(_, act)| *act == Act::Transfer(id, downloads::Command::Pause)));
            assert_eq!(
                targets
                    .iter()
                    .filter(|(_, act)| matches!(act, Act::SelectTransferFilter(_)))
                    .count(),
                4
            );
            for ([x, y, rw, rh], act) in targets {
                assert!(
                    *x >= 0 && *x + *rw <= w && *y >= a.top() && *y + *rh <= 660,
                    "{w}: {act:?}"
                );
            }
            assert!(s.field.unwrap().0[2] >= 80);
            assert!(!s.hits.iter().any(|(_, act)| *act == Act::Panel(EXTENSIONS)));
        }
    }
}
