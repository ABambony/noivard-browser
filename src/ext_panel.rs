use super::*;

fn command(
    s: &mut Scene,
    a: &App,
    p: &Ink,
    [x, y, w, h]: R,
    label: &str,
    cmd: extensions::Cmd,
    primary: bool,
) {
    let act = Act::Extension(cmd);
    let hot = a.motion.heat(act);
    let focused = a.extensions.focus.is_some_and(|f| f.same_control(cmd));
    let warning = matches!(cmd, extensions::Cmd::Remove(_));
    let theme = crate::studio_theme::for_app(a);
    let tint = if warning { theme.danger } else { p.accent };
    let fill = if primary {
        mix(p.accent, p.fg, 0.13 * hot)
    } else {
        mix(p.panel, tint, 0.13 * hot)
    };
    let b = [x, y, w, h];
    if !warning || focused || hot > 0. {
        s.rect(
            b,
            7,
            if focused {
                p.accent
            } else if primary {
                fill
            } else {
                mix(if warning { p.well } else { p.line }, tint, hot * 0.5)
            },
        );
        s.rect([x + 1, y + 1, w - 2, h - 2], 6, fill);
    }
    s.text(
        b,
        label,
        13,
        550,
        if primary {
            p.on
        } else {
            mix(if warning { p.sub } else { p.fg }, tint, hot)
        },
        true,
    );
    s.hits.push((b, act));
}

pub(super) fn render(s: &mut Scene, a: &App, [x, y, w, h]: R, p: &Ink) {
    if a.private {
        s.text(
            [x, y + 5, w, 37],
            "В приватном окне расширения отключены",
            17,
            600,
            p.fg,
            false,
        );
        s.text(
            [x, y + 42, w, 29],
            "Управляйте ими в обычном окне.",
            14,
            400,
            p.sub,
            false,
        );
        return;
    }
    let theme = crate::studio_theme::for_app(a);
    let rows = &a.extensions.rows;
    let wide = w >= 666;
    let vw = (w.min(1048) - 16).max(1);
    let y_action = if wide { y + 6 } else { y + 57 };
    let x_action = if wide { x + vw - 264 } else { x };
    let message = &a.extensions.message;
    let desc_width = if wide { vw - 275 } else { vw };
    s.text(
        [x, y, desc_width, 25],
        "Расширения в этом профиле",
        15,
        550,
        p.fg,
        false,
    );
    s.text(
        [x, y + 27, desc_width, 21],
        "Добавление из папки с manifest.json, без магазина.",
        13,
        400,
        p.sub,
        false,
    );
    let added = if a.extensions.available {
        s.extension_keys.push((extensions::Cmd::Add, None));
        command(
            s,
            a,
            p,
            [x_action, y_action, 155, 35],
            "Добавить из папки",
            extensions::Cmd::Add,
            true,
        );
        164
    } else {
        0
    };
    s.extension_keys.push((extensions::Cmd::Refresh, None));
    command(
        s,
        a,
        p,
        [x_action + added, y_action, 100, 35],
        "Обновить",
        extensions::Cmd::Refresh,
        false,
    );
    let mut head_y = y + if wide { 64 } else { 107 };
    if !message.is_empty() {
        s.rect([x, head_y - 2, vw, 30], 5, mix(p.panel, p.accent, 0.08));
        s.text(
            [x + 10, head_y - 2, vw - 20, 30],
            message,
            13,
            500,
            p.fg,
            false,
        );
        head_y += 40;
    }
    let count = rows.len();
    let active = rows.iter().filter(|e| e.enabled).count();
    let summary = format!("Всего: {count} · Включено: {active}");
    s.text([x, head_y, vw, 23], &summary, 13, 500, p.sub, false);
    s.rect([x, head_y + 25, vw, 1], 0, mix(p.well, p.line, 0.72));
    let start = head_y + 26;
    if rows.is_empty() {
        if a.extensions.available {
            s.glyph(x + 20, start + 34, 19, icons::STACK, p.accent);
            s.text(
                [x + 39, start + 16, vw - 50, 37],
                "Пока нет расширений",
                15,
                550,
                p.fg,
                false,
            );
        }
        return;
    }

    let step = if wide { 66 } else { 91 };
    let action_top = if wide { 16 } else { 49 };
    let action_h = 34;
    let available = (h - (start - y) - 12).max(1);
    s.extension_view = available as usize;
    if available >= action_h as i32 {
        for (i, e) in rows.iter().enumerate() {
            let top = i * step + action_top;
            let range = Some((top, top + action_h));
            s.extension_keys
                .push((extensions::Cmd::Set(e.id, !e.enabled), range));
            s.extension_keys
                .push((extensions::Cmd::Remove(e.id), range));
        }
    }
    let v = s.begin_list(a, [x, start, vw, available], rows.len(), step);
    for (i, e) in rows.iter().skip(v.start).take(v.count).enumerate() {
        let ty = v.y + (i * step) as i32;
        let tx = if wide { x + vw - 198 } else { x + 42 };
        let by = ty + action_top as i32;
        let name_width = if wide { vw - 366 } else { vw - 54 };
        let status = if e.enabled {
            "Включено"
        } else {
            "Выключено"
        };
        let status_ink = if e.enabled { theme.success } else { p.sub };
        s.glyph(
            x + 21,
            ty + if wide { 32 } else { 22 },
            19,
            icons::STACK,
            p.sub,
        );
        s.text(
            [
                x + 42,
                ty + if wide { 9 } else { 2 },
                name_width.max(60),
                if wide { 47 } else { 30 },
            ],
            &e.name,
            15,
            550,
            p.fg,
            false,
        );
        let sx = if wide { x + vw - 304 } else { x + 42 };
        let sy = ty + if wide { 20 } else { 25 };
        s.rect([sx, sy + 11, 6, 6], 3, status_ink);
        s.text([sx + 14, sy, 111, 27], status, 13, 430, status_ink, false);
        command(
            s,
            a,
            p,
            [tx, by, 104, action_h as i32],
            if e.enabled {
                "Выключить"
            } else {
                "Включить"
            },
            extensions::Cmd::Set(e.id, !e.enabled),
            false,
        );
        command(
            s,
            a,
            p,
            [tx + 114, by, 83, action_h as i32],
            "Удалить",
            extensions::Cmd::Remove(e.id),
            false,
        );
        s.rect(
            [x, ty + step as i32 - 1, vw, 1],
            0,
            mix(theme.well, p.line, 0.6),
        );
    }
    s.end_list(a, v)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn route_and_instance_bound_controls() {
        let mut a = App::new(Prefs::default(), false, Default::default());
        let id = extensions::Id::parse("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap();
        a.open_panel(EXTENSIONS);
        a.extensions.available = true;
        a.extensions.rows.push(extensions::Entry {
            id,
            name: "Проверка".into(),
            enabled: true,
        });
        let sc = super::super::render(&a, 1040, 770);
        for cmd in [
            extensions::Cmd::Add,
            extensions::Cmd::Refresh,
            extensions::Cmd::Set(id, false),
            extensions::Cmd::Remove(id),
        ] {
            assert!(sc.hits.iter().any(|(_, v)| *v == Act::Extension(cmd)))
        }
        assert_eq!(service_page(&a.tab().link.url), Some(EXTENSIONS));
        assert_eq!(sc.extension_keys.len(), 4);
        a.private = true;
        let sc = super::super::render(&a, 1040, 770);
        assert!(!sc.hits.iter().any(|(_, v)| matches!(v, Act::Extension(_))));
        assert!(sc.extension_keys.is_empty());
    }
}
