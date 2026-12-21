// Site activity is a transient per-navigation view. The update action is global;
// it never accepts a site, URL, referrer, rule text or any WebView data.
use super::*;

// A status can include both an error and a reassurance about rollback. Give all
// of it a line, including in small overlay windows. Inputs here are our UI copy.
fn wrap(text: &str, chars: usize) -> Vec<String> {
    let mut rows = vec![String::new()];
    let mut len = 0;
    for word in text.split_whitespace() {
        let n = word.chars().count();
        if len != 0 && len + n + 1 > chars {
            rows.push(String::new());
            len = 0;
        }
        let row = rows.last_mut().unwrap();
        if len != 0 {
            row.push(' ');
            len += 1;
        }
        row.push_str(word);
        len += n;
    }
    rows
}

pub(super) fn render(s: &mut Scene, a: &App, [x, y, w, h]: R, p: &Ink) {
    let theme = crate::studio_theme::for_app(a);
    let host = a.page_source().and_then(|t| privacy::site(&t.link.url));
    let allowed = host
        .as_ref()
        .is_some_and(|n| a.prefs.exceptions.contains(n));
    let global = a.prefs.v[15] != 0;
    let site = host.is_some();
    let on = site && global && !allowed && !a.shield_paused;
    let tone = if on { theme.success } else { p.sub };
    let compact = w < 430;
    let header_h = if compact { 100 } else { 74 };
    let controls_h = if compact { 80 } else { 38 };
    let maintenance_top = header_h + controls_h + 23;
    let row_h = 54;
    let n = a.report.len();
    // All controls remain reachable at small window sizes/large OS text scale.
    // Keep the refresh control reachable before even a long activity report.
    let rows_height = (n.max(1) as i32) * row_h;
    let summary = wrap(&a.shield_summary, ((w - 32).max(70) / 8) as usize);
    let versions = wrap(&a.shield_versions, ((w - 32).max(70) / 7) as usize);
    let extra_summary = 20 * (summary.len() as i32 - 1);
    let extra = extra_summary + 19 * (versions.len() as i32 - 1);
    let maintenance_h = if w < 520 { 145 } else { 109 } + extra;
    let activity_top = maintenance_top + maintenance_h + 16;
    let height = activity_top + 38 + rows_height + 56;
    let view = s.begin_list(a, [x, y, w, (h - 12).max(1)], height as usize, 1);
    let top = y - view.start as i32;
    let fg = p.fg;
    let space = p.panel;
    let button_fill = mix(
        p.panel,
        p.accent,
        if a.prefs.v[5] == 1 { 0.13 } else { 0.20 },
    );

    s.rect([x, top, w, header_h], 16, space);
    s.glyph(x + 28, top + 34, 27, icons::SHIELD, tone);
    if on {
        s.glyph(x + 28, top + 34, 27, icons::CHECK, tone);
    }
    let info_w = if compact { w - 58 } else { w - 162 };
    s.text(
        [x + 52, top + 8, info_w, 26],
        host.as_deref().unwrap_or("Нет открытого сайта"),
        17,
        600,
        fg,
        false,
    );
    s.text(
        [x + 52, top + 35, info_w, 23],
        if !site {
            "Откройте щит со страницы сайта"
        } else if !global {
            "Фильтр выключен в настройках"
        } else if allowed {
            "Сайт в исключениях"
        } else if a.shield_paused {
            "Пауза в этой вкладке"
        } else {
            "Защита включена"
        },
        13,
        500,
        tone,
        false,
    );
    if compact {
        s.text(
            [x + 16, top + 64, w - 32, 25],
            &format!("Заблокировано: {}", a.tab_blocked),
            14,
            600,
            fg,
            false,
        );
    } else {
        s.text(
            [x + w - 111, top + 7, 99, 32],
            &a.tab_blocked.to_string(),
            24,
            600,
            tone,
            true,
        );
        s.text(
            [x + w - 116, top + 39, 109, 22],
            "заблокировано",
            12,
            400,
            p.sub,
            true,
        );
    }
    let cy = top + header_h + 8;
    let bw = if compact { w } else { (w - 8) / 2 };
    let button = |s: &mut Scene, r: R, label: &str, act: Option<Act>, fill, color| {
        s.rect(r, 12, fill);
        if let Some(act) = act {
            s.hitbox(r, act, a);
        }
        s.text(
            r,
            label,
            13,
            600,
            if act.is_some() { color } else { p.sub },
            true,
        );
    };
    let pause_op = if !site || allowed {
        None
    } else if !global {
        Some(Act::Panel(PRIV))
    } else {
        Some(Act::PauseShield)
    };
    button(
        s,
        [x, cy, bw, 35],
        if !global {
            "Настройки защиты"
        } else if a.shield_paused {
            "Возобновить защиту"
        } else {
            "Пауза на 10 минут"
        },
        pause_op,
        button_fill,
        fg,
    );
    let second = if compact {
        [x, cy + 41, bw, 35]
    } else {
        [x + bw + 8, cy, w - bw - 8, 35]
    };
    button(
        s,
        second,
        if allowed {
            "Убрать из исключений"
        } else if a.private {
            "Разрешить в этом окне"
        } else {
            "Разрешать всегда"
        },
        site.then_some(Act::ToggleShield),
        space,
        fg,
    );

    let ay = top + activity_top;
    s.text(
        [x + 2, ay, w - 4, 27],
        "Что заблокировано",
        17,
        600,
        fg,
        false,
    );
    let ry = ay + 38;
    if n == 0 {
        s.text(
            [x + 3, ry, w - 6, 45],
            if site {
                "На этой странице пока нет блокировок"
            } else {
                "Отчёт появится после открытия сайта"
            },
            14,
            400,
            p.sub,
            false,
        );
    }
    for (idx, blocked) in a.report.iter().enumerate() {
        let yy = ry + row_h * idx as i32;
        if yy + row_h <= y || yy > y + h {
            continue;
        }
        s.rect([x, yy, w, row_h - 4], 11, space);
        s.text(
            [x + 13, yy + 4, w - 75, 22],
            &blocked.host,
            14,
            600,
            fg,
            false,
        );
        let kinds = blocked
            .kinds
            .iter()
            .map(|(k, n)| format!("{k}: {n}"))
            .collect::<Vec<_>>()
            .join("  ·  ");
        s.text([x + 13, yy + 25, w - 30, 20], &kinds, 12, 400, p.sub, false);
        s.text(
            [x + w - 58, yy + 4, 48, 22],
            &blocked.count.to_string(),
            14,
            600,
            tone,
            true,
        );
    }
    let my = top + maintenance_top;
    s.rect([x, my, w, maintenance_h], 15, space);
    let narrow = w < 520;
    let text_w = w - 32;
    s.text(
        [
            x + 16,
            my + 8,
            if narrow { text_w } else { text_w - 125 },
            24,
        ],
        "EasyList и EasyPrivacy",
        16,
        600,
        fg,
        false,
    );
    for (i, text) in summary.iter().enumerate() {
        s.text(
            [x + 16, my + 39 + i as i32 * 20, text_w, 21],
            text,
            13,
            500,
            fg,
            false,
        );
    }
    for (i, text) in versions.iter().enumerate() {
        s.text(
            [x + 16, my + 66 + extra_summary + i as i32 * 19, text_w, 20],
            text,
            12,
            400,
            p.sub,
            false,
        );
    }
    let r = if narrow {
        [x + 12, my + 99 + extra, w - 24, 34]
    } else {
        [x + w - 133, my + 8, 121, 31]
    };
    if a.private {
        if narrow {
            s.text(
                r,
                "Обновление доступно в обычном окне",
                12,
                400,
                p.sub,
                true,
            );
        } else {
            s.text(
                [x + 16, my + 86 + extra, text_w, 21],
                "Обновление доступно в обычном окне",
                12,
                400,
                p.sub,
                false,
            );
        }
    } else {
        button(
            s,
            r,
            if a.shield_busy {
                "Обновление…"
            } else {
                "Обновить"
            },
            (!a.shield_busy).then_some(Act::UpdateShield),
            button_fill,
            fg,
        );
    }
    let fy = ry + rows_height + 8;
    let b = (w - 12) / 3;
    for (i, (label, act)) in [
        ("Свои правила", Act::Panel(RULES)),
        ("Настройки", Act::Panel(PRIV)),
        ("Без меток", Act::CopyClean),
    ]
    .into_iter()
    .enumerate()
    {
        button(
            s,
            [x + i as i32 * (b + 6), fy, b, 34],
            label,
            (act != Act::CopyClean || site).then_some(act),
            space,
            fg,
        );
    }
    s.end_list(a, view);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app(private: bool, overlay: bool) -> App {
        let mut a = App::new(Prefs::default(), private, PathBuf::new());
        a.tabs[0].link = Link::new("News", "https://news.example/story?q=not-for-the-report");
        a.prefs.v[service::OVERLAY_PREF] = usize::from(overlay);
        a.open_panel(SHIELD);
        a.report = vec![privacy::BlockedHost {
            host: "ads.example".into(),
            count: 7,
            kinds: vec![("Скрипты", 7)],
        }];
        a.tab_blocked = 7;
        a
    }
    fn clickable(scene: &Scene, expected: Act) -> bool {
        scene.hits.iter().enumerate().any(|(i, (r, act))| {
            *act == expected
                && r[2] > 0
                && r[3] > 0
                && scene.hit(r[0] + r[2] / 2, r[1] + r[3] / 2) == i as i32
        })
    }
    fn has_text(scene: &Scene, needle: &str) -> bool {
        scene
            .list
            .iter()
            .any(|item| matches!(item, Item::Text(_, s, ..) if s.contains(needle)))
    }
    #[test]
    fn one_click_surface_offers_distinct_actions_and_site_activity() {
        for overlay in [false, true] {
            let mut a = app(false, overlay);
            let draw = |a: &App| super::super::render(a, 1190, 770);
            let s = draw(&a);
            assert!(clickable(&s, Act::PauseShield));
            assert!(clickable(&s, Act::ToggleShield));
            assert!(clickable(&s, Act::UpdateShield));
            for label in [
                "news.example",
                "ads.example",
                "Скрипты: 7",
                "Пауза на 10 минут",
                "Разрешать всегда",
            ] {
                assert!(has_text(&s, label), "{label}");
            }
            a.shield_paused = true;
            assert!(has_text(&draw(&a), "Возобновить защиту"));
            a.prefs.exceptions.insert("news.example".into());
            let exempt = draw(&a);
            assert!(!clickable(&exempt, Act::PauseShield));
            assert!(clickable(&exempt, Act::ToggleShield));
            assert!(has_text(&exempt, "Убрать из исключений"));
        }
    }
    #[test]
    fn private_and_busy_states_cannot_start_a_fetch() {
        let private = super::super::render(&app(true, false), 1024, 768);
        assert!(!clickable(&private, Act::UpdateShield));
        assert!(has_text(&private, "обычном окне"));
        let mut a = app(false, false);
        a.shield_busy = true;
        let s = super::super::render(&a, 1024, 768);
        assert!(!clickable(&s, Act::UpdateShield));
        assert!(has_text(&s, "Обновление…"));
    }
    #[test]
    fn large_reports_do_not_bury_update_button_and_can_scroll() {
        let mut a = app(false, false);
        a.report = (0..64)
            .map(|i| privacy::BlockedHost {
                host: format!("ad{i}.example"),
                count: 1,
                kinds: vec![("Скрипты", 1)],
            })
            .collect();
        let s = super::super::render(&a, 1024, 700);
        assert!(clickable(&s, Act::UpdateShield));
        assert!(s.maxscroll > 1000);
        a.scroll = s.maxscroll;
        let s = super::super::render(&a, 1024, 700);
        assert!(has_text(&s, "ad63.example"));
        assert!(!clickable(&s, Act::UpdateShield));
    }
}
