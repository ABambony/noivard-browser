use super::*;
pub(super) fn render(s: &mut Scene, a: &App, [x, y, w, h]: R, p: &Ink) {
    fn button(
        s: &mut Scene,
        a: &App,
        p: &Ink,
        r: R,
        title: &str,
        cmd: extensions::Cmd,
        primary: bool,
    ) {
        s.rect(r, 10, if primary { p.accent } else { p.panel });
        s.hitbox(r, Act::Extension(cmd), a);
        if a.extensions.focus.is_some_and(|f| f.same_control(cmd)) {
            s.rect(r, 10, if primary { p.on } else { p.accent });
            s.rect(
                [r[0] + 2, r[1] + 2, r[2] - 4, r[3] - 4],
                8,
                if primary { p.accent } else { p.panel },
            );
        }
        s.text(r, title, 13, 600, if primary { p.on } else { p.fg }, true)
    }
    if a.private {
        s.text(
            [x, y, w, 40],
            "В приватном окне расширения отключены",
            17,
            600,
            p.fg,
            false,
        );
        s.text(
            [x, y + 42, w, 30],
            "Управляйте ими в обычном окне.",
            14,
            400,
            p.sub,
            false,
        );
        return;
    }
    s.text(
        [x, y, w, 27],
        "Установленные в этом профиле",
        17,
        600,
        p.fg,
        false,
    );
    s.text(
        [x, y + 28, w, 25],
        "Из локальной папки с manifest.json. Установка из магазина не поддерживается.",
        13,
        400,
        p.sub,
        false,
    );
    if a.extensions.available {
        s.extension_keys.push((extensions::Cmd::Add, None));
        button(
            s,
            a,
            p,
            [x, y + 60, 148, 37],
            "Добавить из папки",
            extensions::Cmd::Add,
            true,
        );
    }
    s.extension_keys.push((extensions::Cmd::Refresh, None));
    let rx = x + if a.extensions.available { 158 } else { 0 };
    button(
        s,
        a,
        p,
        [rx, y + 60, 96, 37],
        "Обновить",
        extensions::Cmd::Refresh,
        false,
    );
    if !a.extensions.message.is_empty() {
        s.text(
            [x, y + 103, w, 42],
            &a.extensions.message,
            13,
            500,
            p.fg,
            false,
        );
    }
    if a.extensions.rows.is_empty() {
        if a.extensions.available {
            s.text(
                [x, y + 154, w, 35],
                "Пока нет расширений",
                16,
                600,
                p.fg,
                false,
            );
        }
        return;
    }
    let start = y + 151;
    let rows = &a.extensions.rows;
    let vw = (w - 16).max(1);
    let compact = vw < 455;
    let step = if compact { 97 } else { 64 };
    s.extension_view = (h - (start - y)).max(1) as usize;
    if s.extension_view >= 32 {
        for (i, e) in rows.iter().enumerate() {
            let top = i * step + if compact { 47 } else { 10 };
            let rect = Some((top, top + 32));
            s.extension_keys
                .push((extensions::Cmd::Set(e.id, !e.enabled), rect));
            s.extension_keys.push((extensions::Cmd::Remove(e.id), rect));
        }
    }
    let v = s.begin_list(
        a,
        [x, start, vw, (h - (start - y)).max(1)],
        rows.len(),
        step,
    );
    for (k, e) in rows.iter().skip(v.start).take(v.count).enumerate() {
        let ty = v.y + k as i32 * step as i32;
        let tx = if compact { x } else { x + vw - 201 };
        let by = if compact { ty + 47 } else { ty + 10 };
        let namew = if compact { vw } else { vw - 215 };
        s.text([x + 3, ty + 2, namew, 25], &e.name, 15, 600, p.fg, false);
        s.text(
            [x + 3, ty + 26, namew, 21],
            if e.enabled {
                "Включено"
            } else {
                "Выключено"
            },
            12,
            400,
            p.sub,
            false,
        );
        button(
            s,
            a,
            p,
            [tx, by, 110, 32],
            if e.enabled {
                "Выключить"
            } else {
                "Включить"
            },
            extensions::Cmd::Set(e.id, !e.enabled),
            false,
        );
        button(
            s,
            a,
            p,
            [tx + 118, by, 82, 32],
            "Удалить",
            extensions::Cmd::Remove(e.id),
            false,
        );
        s.rect([x, ty + step as i32 - 1, vw, 1], 0, p.line);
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
