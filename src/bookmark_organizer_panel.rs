// In-page folder management; use fixed controls and the existing clipped list.
fn organizer(s: &mut Scene, a: &App, p: &Ink, [x, y, w, h]: R) {
    use crate::bookmark_manager::{Cmd, Mode, Source};
    let m = a.organizer.as_ref().unwrap();
    let start = s.hits.len();
    let mut cy = y + 45;
    let path = m.shown();
    let path_label = if path.is_empty() {
        "Все закладки".to_string()
    } else {
        path.iter()
            .map(|(n, ord)| {
                if *ord > 0 {
                    format!("{n} ({})", ord + 1)
                } else {
                    n.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(" / ")
    };
    s.text([x, cy, w, 24], &path_label, 14, 600, p.fg, false);
    cy += 30;
    let mut cx = x;
    let mut control = |s: &mut Scene, cmd, label: &str, ic, width: i32, primary| {
        let width = width.min(w);
        if cx > x && cx + width > x + w {
            cx = x;
            cy += 38
        }
        button(
            s,
            a,
            p,
            [cx, cy, width, 32],
            Act::Organize(cmd),
            ic,
            label,
            primary,
        );
        cx += width + 6;
    };
    let dest = m.mode == Mode::Destination;
    if matches!(m.mode, Mode::New | Mode::Rename) {
        control(s, Cmd::SaveName, "Сохранить", icons::CHECK, 122, true);
        control(s, Cmd::Cancel, "Отмена", icons::CLOSE, 110, false);
        cy += 43;
        s.text(
            [x, cy, w, 23],
            if m.mode == Mode::New {
                "Название новой папки"
            } else {
                "Новое название папки"
            },
            14,
            500,
            p.sub,
            false,
        );
        let width = w.min(450);
        s.rect([x, cy + 31, width, 40], 14, p.accent);
        s.rect([x + 1, cy + 32, width - 2, 38], 13, p.panel);
        s.field = Some(([x + 13, cy + 39, width - 26, 22], p.panel, p.fg));
    } else {
        if !path.is_empty() {
            control(s, Cmd::Up, "Выше", icons::BACK, 86, false);
        }
        if dest {
            control(
                s,
                Cmd::ConfirmMove,
                "Переместить сюда",
                icons::CHECK,
                172,
                true,
            );
            control(s, Cmd::Cancel, "Отмена", icons::CLOSE, 104, false);
        } else {
            control(s, Cmd::New, "Новая папка", icons::PLUS, 135, false);
            if !m.dir.is_empty() {
                control(s, Cmd::Rename, "Переименовать", icons::PEN, 151, false);
            }
            if !m.selected.is_empty() {
                control(s, Cmd::Move, "Переместить…", icons::FOLDER, 147, true);
            }
            if m.undo.is_some() {
                control(s, Cmd::Undo, "Отменить перенос", icons::BACK, 169, false);
            }
            control(s, Cmd::All, "Выбрать все", icons::CHECK, 134, false);
            control(s, Cmd::Exit, "Готово", icons::CLOSE, 94, false);
        }
        cy += 39;
        let info = if dest {
            format!("Куда переместить закладки: {}", m.selected.len())
        } else if m.selected.is_empty() {
            "Отметьте закладки для переноса".into()
        } else {
            format!("Выбрано: {}", m.selected.len())
        };
        s.text([x, cy, w, 22], &info, 13, 400, p.sub, false);
        cy += 27;
        let dir_rows = bookmark_tree::children(&m.snapshot.tree, path).unwrap_or(&[]);
        let flat_n = if path.is_empty() && !dest {
            m.snapshot.flat.len()
        } else {
            0
        };
        let keys: std::collections::HashSet<_> = m
            .selected
            .iter()
            .filter_map(|src| match src {
                Source::Flat(i) if path.is_empty() => Some(*i),
                Source::Tree(d, i) if d == path => Some(flat_n + *i),
                _ => None,
            })
            .collect();
        // Count only same-named siblings for readable disambiguation.
        let mut totals = std::collections::HashMap::<&str, usize>::new();
        for e in dir_rows {
            if let Some((n, _)) = e.folder() {
                *totals.entry(n).or_default() += 1
            }
        }
        let mut seen = std::collections::HashMap::<&str, usize>::new();
        let mut rows = Vec::new();
        if flat_n > 0 {
            for (i, l) in m.snapshot.flat.iter().enumerate() {
                rows.push((
                    Cmd::Link(i),
                    std::borrow::Cow::Borrowed(l.label.as_str()),
                    l.url.as_str(),
                    keys.contains(&i),
                ))
            }
        }
        for (i, e) in dir_rows.iter().enumerate() {
            if let Some((n, _)) = e.folder() {
                let ord = seen.entry(n).or_default();
                *ord += 1;
                rows.push((
                    Cmd::Folder(i),
                    if totals[n] > 1 {
                        std::borrow::Cow::Owned(format!("{n} ({ord})"))
                    } else {
                        n.into()
                    },
                    "Папка",
                    false,
                ));
            } else if !dest {
                let l = e.link().unwrap();
                rows.push((
                    Cmd::Link(flat_n + i),
                    std::borrow::Cow::Borrowed(l.label.as_str()),
                    l.url.as_str(),
                    keys.contains(&(flat_n + i)),
                ));
            }
        }
        if rows.is_empty() {
            s.text(
                [x, cy, w, 35],
                if dest {
                    "Вложенных папок нет"
                } else {
                    "Папка пуста"
                },
                14,
                400,
                p.sub,
                false,
            );
        }
        let view = s.begin_list(a, [x, cy, w, (y + h - cy - 16).max(1)], rows.len(), 48);
        for (j, (cmd, label, detail, checked)) in
            rows.iter().skip(view.start).take(view.count).enumerate()
        {
            let ry = view.y + j as i32 * 48;
            let folder = matches!(cmd, Cmd::Folder(_));
            let r = [x, ry, w, 44];
            s.hits.push((r, Act::Organize(*cmd)));
            if *checked || Some(*cmd) == m.key {
                s.rect(r, 12, mix(p.panel, p.accent, 0.17));
            }
            if folder {
                s.glyph(x + 18, ry + 22, 20, icons::FOLDER, p.accent);
            } else {
                s.rect(
                    [x + 7, ry + 11, 22, 22],
                    6,
                    if *checked { p.accent } else { p.sub },
                );
                if *checked {
                    s.glyph(x + 18, ry + 22, 17, icons::CHECK, p.on)
                } else {
                    s.rect([x + 9, ry + 13, 18, 18], 4, p.panel)
                }
            }
            s.text([x + 39, ry + 1, w - 68, 23], label, 14, 500, p.fg, false);
            s.text([x + 39, ry + 22, w - 68, 20], detail, 12, 400, p.sub, false);
            if folder {
                s.glyph(x + w - 13, ry + 22, 14, icons::CHEVRON, p.sub);
            }
        }
        s.end_list(a, view);
    }
    if let Some(cmd) = m.key {
        if let Some((r, _)) = s.hits[start..]
            .iter()
            .find(|(_, act)| *act == Act::Organize(cmd))
        {
            let [x, y, w, h] = *r;
            if h > 3 {
                s.rect([x + 7, y + h - 3, (w - 14).max(1), 2], 1, p.accent);
            }
        }
    }
}
