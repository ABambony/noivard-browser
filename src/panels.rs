use super::*;
pub(super) fn render(
    s: &mut Scene,
    a: &App,
    [x, y, w, h]: R,
    page: usize,
    [ink, dim, base, field, accent, active, _]: [C; 7],
) {
    let right = x + w;
    let light = a.prefs.v[5] == 1;
    let theme = crate::studio_theme::for_app(a);
    let focus = theme.accent;
    let count = match page {
        READING => a.library.reading.iter().filter(|e| !e.read).count(),
        SETS => a.library.sets.len(),
        RULES => a.prefs.blocked_domains.len(),
        _ => 0,
    };
    let status = match page {
        READING => format!("Непрочитанных материалов   {count}"),
        SETS => format!("Сохранено наборов   {count}"),
        RULES => format!("Доменов в фильтре   {count}"),
        _ => String::new(),
    };
    let mut rows = Vec::new();
    let row_y = y + 89;
    {
        let (title, action, icon) = match page {
            READING => ("Читать позже", Act::SaveArticle, icons::READING),
            SETS => ("Сохранить", Act::SaveSet, icons::STACK),
            _ => ("Добавить", Act::AddRule, icons::PLUS),
        };
        let b = [right - 152, y, 152, 40];
        s.rect(b, 10, accent);
        let hovered = s.hits.len() as i32 == a.hover;
        s.hitbox(b, action, a);
        if hovered {
            s.rect(b, 10, focus)
        }
        let fg = if light { 0xffffff } else { 0x17171b };
        s.glyph(b[0] + 23, y + 20, 19, icon, fg);
        s.text([b[0] + 40, y, 110, 40], title, 14, 600, fg, false);
        s.rect([x, y, w - 162, 40], 10, base);
        s.glyph(
            x + 21,
            y + 20,
            18,
            match page {
                READING => icons::SEARCH,
                SETS => icons::STACK,
                _ => icons::SHIELD,
            },
            dim,
        );
        s.field = Some(([x + 41, y + 9, w - 216, 22], base, ink));
        match page {
            READING => {
                for article in &a.library.reading {
                    let l = &article.link;
                    if !a.filter.is_empty()
                        && !l.label.to_lowercase().contains(&a.filter)
                        && !l.url.to_lowercase().contains(&a.filter)
                    {
                        continue;
                    }
                    rows.push((
                        l.label.as_str(),
                        host(&l.url).unwrap_or("").to_string(),
                        Some(Act::Article(article.id)),
                        Some(Act::Mark(article.id, !article.read)),
                        Some(Act::RemoveArticle(article.id)),
                        String::new(),
                    ))
                }
            }
            SETS => {
                for set in &a.library.sets {
                    let sites = set
                        .tabs
                        .iter()
                        .take(4)
                        .filter_map(|t| host(&t.link.url))
                        .collect::<Vec<_>>()
                        .join("   ·   ");
                    rows.push((
                        set.name.as_str(),
                        format!(
                            "Вкладок {}{}   ·   {sites}",
                            set.tabs.len(),
                            if set.split.is_some() {
                                "   ·   Две рядом"
                            } else {
                                ""
                            }
                        ),
                        Some(Act::RestoreSet(set.id)),
                        (!a.private).then_some(Act::RestoreSetWindow(set.id)),
                        Some(Act::RemoveSet(set.id)),
                        String::new(),
                    ))
                }
            }
            _ => {
                for (i, name) in a.prefs.blocked_domains.iter().enumerate() {
                    rows.push((
                        name.as_str(),
                        "Сторонние запросы и поддомены".into(),
                        None,
                        None,
                        Some(Act::RemoveRule(i)),
                        String::new(),
                    ))
                }
            }
        }
    }
    s.text([x, row_y - 36, w - 8, 30], &status, 13, 500, dim, false);
    if rows.is_empty() {
        let (title, hint, icon) = match page {
            READING if !a.filter.is_empty() => (
                "Ничего не найдено",
                "Попробуйте другое название",
                icons::SEARCH,
            ),
            READING => (
                "Пока нечего читать",
                "На странице нажмите Ctrl+Shift+L",
                icons::READING,
            ),
            SETS => (
                "Сохраните открытые вкладки",
                "Дайте набору имя или нажмите Ctrl+Shift+D",
                icons::STACK,
            ),
            RULES => (
                "Добавьте домен",
                "Например, tracker.example или его URL",
                icons::SHIELD,
            ),
            _ => ("", "", icons::SHIELD),
        };
        let mid = (row_y + y + h - 37) / 2;
        s.glyph(x + w / 2, mid - 32, 32, icon, focus);
        s.text([x, mid - 8, w, 25], title, 17, 600, ink, true);
        s.text([x, mid + 20, w, 21], hint, 13, 400, dim, true);
    }
    let view = s.begin_list(a, [x, row_y, w, y + h - row_y - 48], rows.len(), 68);
    let (start, cap) = (view.start, view.count);
    for (j, (title, subtitle, open, mark, del, badge)) in
        rows.iter().skip(start).take(cap).enumerate()
    {
        let y = view.y + 68 * j as i32;
        let b = [x, y, w, 61];
        s.rect(b, 11, base);
        if let Some(act) = open {
            s.hitbox(b, *act, a)
        }
        s.rect([x + 12, y + 12, 37, 37], 9, field);
        let image = match open {
            Some(Act::Article(id)) => a
                .library
                .reading
                .iter()
                .find(|v| v.id == *id)
                .and_then(|article| s.site_image(a, &article.link.url, [x + 20, y + 20, 20, 20])),
            _ => None,
        };
        if let Some(item) = image {
            s.list.push(item)
        } else {
            s.glyph(
                x + 30,
                y + 30,
                20,
                match page {
                    READING => icons::READING,
                    SETS => icons::STACK,
                    _ => icons::SHIELD,
                },
                focus,
            );
        }
        if let Some(Act::Mark(_, false)) = mark {
            s.rect([x + 36, y + 35, 16, 16], 8, base);
            s.glyph(x + 44, y + 43, 15, icons::DONE, theme.success)
        }
        let action_width = if w >= 495 { 116 } else { 32 };
        let limit = (w - match mark {
            Some(Act::RestoreSetWindow(_)) => action_width + 112,
            Some(_) => 208,
            None => 130,
        }).max(1);
        s.text([x + 61, y + 7, limit, 24], title, 14, 600, ink, false);
        s.text([x + 61, y + 30, limit, 23], subtitle, 12, 400, dim, false);
        if let Some(act @ Act::Mark(_, unread)) = mark {
            let b = [right - 145, y + 15, 100, 31];
            s.rect(b, 8, active);
            s.hitbox(b, *act, a);
            s.text(
                b,
                if *unread {
                    "В прочитанные"
                } else {
                    "Прочитано"
                },
                12,
                500,
                ink,
                true,
            )
        }
        if let Some(act @ Act::RestoreSetWindow(_)) = mark {
            let b = [right - 47 - action_width, y + 15, action_width, 31];
            let tint = mix(base, theme.accent, 0.08 + 0.11 * a.motion.heat(*act));
            s.rect(b, 8, tint);
            s.hitbox(b, *act, a);
            s.glyph(b[0] + 16, y + 30, 15, icons::RESTORE, focus);
            if action_width > 32 {
                s.text([b[0] + 28, b[1], action_width - 34, b[3]], "В новом окне", 12, 500, ink, false);
            }
        }
        if let Some(act) = del {
            let b = [right - 39, y + 15, 30, 31];
            s.hitbox(b, *act, a);
            s.glyph(right - 24, y + 30, 16, icons::CLOSE, dim)
        } else {
            s.text([right - 67, y, 60, 61], badge, 16, 600, theme.success, true)
        }
    }
    s.end_list(a, view);
    let bottom = y + h - 41;
    let foot = if a.private && matches!(page, READING | SETS) {
        "Только в этом приватном окне".to_string()
    } else if page == RULES {
        "Изменения применятся после обновления сайта".into()
    } else if rows.is_empty() {
        String::new()
    } else {
        format!(
            "{}–{}  /  {}",
            start + 1,
            (start + cap).min(rows.len()),
            rows.len()
        )
    };
    s.text([x, bottom, w - 105, 28], &foot, 12, 400, dim, false);
}
