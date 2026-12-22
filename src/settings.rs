//! A single settings document in both a tab and the native sheet.
use super::*;
const NAMES: [&str; 7] = [
    "Основные",
    "Оформление",
    "Быстродействие",
    "Приватность",
    "Сайты",
    "Файлы и данные",
    "О браузере",
];
const INTRO: [&str; 7] = [
    "Запуск, вкладки и поиск из адресной строки.",
    "Цвет, панель браузера и новая вкладка.",
    "Фоновые вкладки, память и кэш.",
    "История, защита от слежки и данные сайтов.",
    "Масштаб страниц и разрешения для сайтов.",
    "Сохранение файлов и закладок.",
    "Версия браузера и сведения о компонентах.",
];
const GROUPS: [&[&str]; 7] = [
    &["Поиск и запуск", "Вкладки", "Браузер", "Переезд в NOIVARD"],
    &["Цвет и размер", "Панель браузера", "Новая вкладка"],
    &["Фоновые вкладки", "Память и кэш"],
    &["История и формы", "Защита", "Очистка данных"],
    &["Отображение", "Разрешения", "Перевод"],
    &["Загрузки", "Закладки", "Сброс"],
    &["Версия", "Компоненты и файлы"],
];
fn group(i: usize) -> usize {
    match i {
        2 | 3 | 27 | 49 | 10 | 31..=38 | 48 | 15 | 16 | 30 | 22..=25 | SHOW_RAIL_BUTTON | ADDRESS_SHORTCUTS | LIBRARY_BUTTON | UTILITY_RAIL | DOMAIN_ROOT_CLICK => 1,
        8 | 9 | 40..=47 | translate::PREF => 2,
        _ => 0,
    }
}
struct Row {
    section: usize,
    group: usize,
    name: String,
    hint: String,
    value: String,
    act: Act,
    choices: &'static [&'static str],
}
const GAME: Act = Act::Do(43);
const GAME_TITLE: &str = "Режим для игр";

fn rows(a: &App, page: usize, query: &str) -> Vec<Row> {
    let mut out = Vec::new();
    if page == SMART || !query.is_empty() {
        let available = a.game_mode_available();
        let active = a.game_mode_active();
        let hint = if !available {
            "Доступен только в обычном окне.".into()
        } else if active {
            let (accepted, supported, live) = a.game_memory_status;
            if live > 0 && supported == 0 {
                "Этот WebView2 не поддерживает запрос снижения памяти.".into()
            } else if accepted > 0 {
                format!("Запрос снижения памяти принят. Фоновых вкладок: {accepted}.")
            } else {
                "Действует в этом окне. Пока нет вкладок в режиме экономии.".into()
            }
        } else {
            "Только в этом окне. Запрашивает у WebView2 снижение расхода памяти в фоне.".into()
        };
        out.push(Row {
            section: SMART,
            group: 0,
            name: GAME_TITLE.into(),
            hint,
            value: if !available {
                "Недоступен"
            } else if active {
                "Включён"
            } else {
                "Выключен"
            }.into(),
            act: if available { GAME } else { Act::Do(99) },
            choices: &[],
        });
    }
    for (i, &(name, section, choices, _)) in OPTS.iter().enumerate() {
        if (query.is_empty() && section != page) || (cfg!(feature = "preview") && i == 29) {
            continue;
        }
        let unavailable = a.private && i == DOMAIN_ROOT_CLICK;
        let value = if unavailable { "Недоступно" }
        else if i == 6 {
            crate::studio_theme::theme_name(a.prefs.v[5] == 1, a.prefs.v[i])
        } else {
            choices
                .get(a.prefs.v[i])
                .copied()
                .unwrap_or(if a.prefs.v[i] == 0 {
                    "Выключено"
                } else {
                    "Включено"
                })
        };
        out.push(Row {
            section,
            group: group(i),
            name: name.into(),
            hint: if unavailable { "Доступно только в обычном окне." }
            else if a.game_mode_active() && matches!(i, 11 | 12) {
                "Применяется после выключения режима для игр."
            } else {
                setting_hint(i)
            }.into(),
            value: value.into(),
            act: if unavailable { Act::Do(99) } else { Act::Set(i) },
            choices,
        });
    }
    let mut cmd = |section: usize, group: usize, name: &str, value: &str, hint: &str, act: Act| {
        if section == page || !query.is_empty() {
            out.push(Row {
                section,
                group,
                name: name.into(),
                hint: hint.into(),
                value: value.into(),
                act,
                choices: &[],
            })
        }
    };
    cmd(
        GENERAL,
        0,
        "Адрес домашнего сайта",
        &a.prefs.home,
        "Адрес для кнопки «Домой»",
        Act::Do(8),
    );
    if !a.private && a.prefs.v[14] != 0 {
        cmd(
            GENERAL,
            1,
            "Вернуть предыдущую сессию",
            "В новом окне",
            "Текущие вкладки останутся открытыми",
            Act::Do(38),
        );
    }
    let import_hint = if a.private {
        "Для импорта откройте обычное окно"
    } else {
        "Выберите HTML-экспорт или файл Bookmarks"
    };
    let import_action = if a.private { Act::Do(99) } else { Act::Do(16) };
    cmd(
        GENERAL,
        3,
        "Импорт закладок",
        if a.private { "Недоступно" } else { "HTML / Bookmarks" },
        import_hint,
        import_action,
    );
    for kind in migration_ui::Kind::ALL {
        let disabled = kind.disabled(a.private, a.prefs.v[14] != 0);
        cmd(
            GENERAL,
            3,
            kind.name(),
            if disabled.is_some() { "Недоступно" } else { kind.format_label() },
            disabled.unwrap_or(kind.setting_hint()),
            disabled.map_or(Act::Do(kind.command()), |_| Act::Do(99)),
        );
    }
    cmd(
        GENERAL,
        3,
        "Пароли, куки и входы",
        "Не переносятся",
        "Войдите на сайты заново. Этот раздел не читает файлы паролей и куки.",
        Act::Do(99),
    );
    cmd(
        GENERAL,
        3,
        "Браузер по умолчанию",
        "Выбрать в Windows",
        if cfg!(feature = "preview") {
            "Откроется выбор Windows. Тестовая сборка не регистрируется."
        } else {
            "Выберите NOIVARD Browser для ссылок HTTP и HTTPS"
        },
        Act::Do(28),
    );
    if let Some(route) = service::service_page("noivard://extensions") {
        cmd(
            GENERAL,
            2,
            "Расширения",
            "",
            "Управление расширениями браузера",
            Act::Panel(route),
        );
    }
    cmd(
        PRIV,
        1,
        "Свой фильтр",
        &format!("Доменов: {}", a.prefs.blocked_domains.len()),
        "Правила блокировки запросов",
        Act::Do(32),
    );
    cmd(
        PRIV,
        1,
        "Исключения фильтра",
        &format!("Сайтов: {}", a.prefs.exceptions.len()),
        "Сайты, на которых фильтр отключён",
        Act::Do(27),
    );
    cmd(
        PRIV, 1, "Списки EasyList и EasyPrivacy", &a.shield_versions,
        &a.shield_summary, Act::Do(99),
    );
    cmd(
        PRIV, 1, "Обновить списки фильтра", "",
        if a.private { "Доступно в обычном окне" } else if a.shield_busy { "Обновление…" } else { "Загрузить актуальные версии" },
        if a.private || a.shield_busy { Act::Do(99) } else { Act::UpdateShield },
    );
    cmd(
        PRIV,
        2,
        "Удалить cookies и данные сайтов",
        "",
        "Потребуется снова войти на сайты",
        Act::Do(9),
    );
    cmd(
        PRIV,
        2,
        "Очистить кэш",
        &a.cache_info,
        "Удалить временные файлы",
        Act::Do(10),
    );
    cmd(
        PRIV,
        2,
        "Очистить историю",
        "",
        "Удалить записи о посещениях",
        Act::Do(11),
    );
    cmd(
        SMART,
        1,
        "Очистить кэш сайтов",
        &a.cache_info,
        "Удалить временные файлы",
        Act::Do(10),
    );
    cmd(
        SMART,
        0,
        "Выгрузить фоновые вкладки",
        if a.game_mode_active() { "Недоступно" } else { "Сейчас" },
        if a.game_mode_active() {
            "Сначала выключите режим для игр."
        } else {
            "Освободить память без закрытия вкладок"
        },
        if a.game_mode_active() { Act::Do(99) } else { Act::Do(12) },
    );
    cmd(
        SMART,
        1,
        "Вкладок в памяти",
        &format!(
            "{} из {}",
            a.tabs.iter().filter(|t| t.live).count(),
            a.tabs.len()
        ),
        "",
        Act::Do(99),
    );
    cmd(
        SITES,
        1,
        "Заблокировано за сеанс",
        &a.blocked.to_string(),
        "Запросы, остановленные фильтром",
        Act::Do(99),
    );
    cmd(
        FILES,
        0,
        "Последние загрузки",
        "Ctrl+J",
        "Открыть список загрузок",
        Act::Do(6),
    );
    cmd(
        FILES,
        0,
        "Папка загрузок",
        if a.prefs.folder.is_empty() {
            "Системная"
        } else {
            &a.prefs.folder
        },
        "Изменить место сохранения",
        Act::Do(13),
    );
    cmd(
        FILES,
        0,
        "Открыть папку загрузок",
        "",
        "Показать папку в Проводнике",
        Act::Do(14),
    );
    if !a.prefs.folder.is_empty() {
        cmd(
            FILES,
            0,
            "Вернуть системную папку",
            "Загрузки Windows",
            "",
            Act::Do(31),
        )
    }
    cmd(
        FILES,
        1,
        "Экспорт закладок",
        "HTML",
        if a.private {
            "Для экспорта откройте обычное окно"
        } else {
            "Сохранить закладки и папки в файл"
        },
        if a.private { Act::Do(99) } else { Act::Do(15) },
    );
    // Keep the old Files shortcut without duplicating global search results.
    if query.is_empty() {
        cmd(
            FILES,
            1,
            "Импорт закладок",
            "Из файла",
            import_hint,
            import_action,
        );
    }
    cmd(
        FILES,
        2,
        "Сбросить настройки",
        "",
        "Вернуть значения по умолчанию",
        Act::Do(17),
    );
    cmd(
        ABOUT,
        0,
        "NOIVARD Browser",
        concat!(env!("CARGO_PKG_VERSION"), " · Windows x64"),
        "",
        Act::Do(99),
    );
    if cfg!(feature = "preview") {
        cmd(
            ABOUT,
            0,
            "Тестовая сборка",
            "Без автообновлений",
            "Отдельный профиль",
            Act::Do(99),
        );
    } else {
        cmd(
            ABOUT,
            0,
            if a.updating {
                "Отменить обновление"
            } else {
                "Проверить обновления"
            },
            &a.status,
            "",
            Act::Do(20),
        );
        cmd(
            ABOUT,
            0,
            "Скачать вручную",
            "GitHub",
            "Открыть последний релиз",
            Act::Do(33),
        );
    }
    cmd(
        ABOUT,
        1,
        "NOIVARD Studio",
        "GitHub",
        "Репозиторий браузера",
        Act::Do(22),
    );
    cmd(ABOUT, 1, "Интерфейс", "Rust + Win32", "", Act::Do(99));
    cmd(
        ABOUT,
        1,
        "От запуска кода до отрисовки",
        &a.timing,
        "",
        Act::Do(99),
    );
    cmd(
        ABOUT,
        1,
        "Веб-движок",
        "Microsoft WebView2",
        "",
        Act::Do(99),
    );
    cmd(
        ABOUT,
        1,
        "Лицензии компонентов",
        "",
        "Просмотреть лицензии",
        Act::Do(30),
    );
    cmd(
        ABOUT,
        1,
        "Открыть папку профиля",
        "",
        "Показать файлы профиля в Проводнике",
        Act::Do(18),
    );
    if !query.is_empty() {
        let q = query.to_lowercase();
        let words: Vec<_> = q.split_whitespace().collect();
        out.retain(|r| {
            let alias = if r.section == SMART && r.name == GAME_TITLE {
                "игровой игры game mode"
            } else {
                ""
            };
            let text = format!(
                "{} {} {} {} {} {} {alias}",
                r.name,
                r.hint,
                r.value,
                r.choices.join(" "),
                NAMES[r.section],
                GROUPS[r.section][r.group]
            )
            .to_lowercase();
            words.iter().all(|w| text.contains(w))
        });
    }
    // General opens on everyday startup/search settings. Transfer tools
    // still live together in their own card and retain their search order.
    out.sort_by_key(|r| (r.section, r.group));
    out
}

// Show what changes before choosing. Sample the actual active/private and
// light/dark theme, rather than using four illustrative fixed swatches.
fn palette_columns(w: i32) -> i32 {
    if w >= 600 { crate::studio_theme::THEME_COUNT as i32 }
    else if w >= 470 { 3 } else { 2 }
}
fn palette_height(w: i32) -> i32 {
    let columns = palette_columns(w);
    59 + ((crate::studio_theme::THEME_COUNT as i32 + columns - 1) / columns) * 69
}
fn palette_picker(s: &mut Scene, a: &App, p: &Ink, [x, y, w, h]: R) {
    let cols = palette_columns(w);
    s.settings_text(
        [x + 7, y + 2, w - 30, 27],
        "Палитра браузера",
        15,
        400,
        p.fg,
        false,
    );
    s.settings_text(
        [x + 7, y + 29, w - 20, 18],
        if a.prefs.wallpaper.is_empty() {
            "Вкладки, панели и фон новой вкладки"
        } else {
            "При выборе палитры своё изображение будет заменено"
        },
        13,
        400,
        p.sub,
        false,
    );
    s.hits.push(([x, y, w, 48], Act::Set(6)));
    s.glyph(x + w - 15, y + 16, 12, icons::CHEVRON, p.sub);
    for i in 0..crate::studio_theme::THEME_COUNT as i32 {
        let col = i % cols;
        let row = i / cols;
        let l = x + 4 + (w - 8) * col / cols;
        let rr = x + 4 + (w - 8) * (col + 1) / cols;
        let cy = y + 53 + row * 69;
        let bw = (rr - l - 6).max(8);
        let chosen = a.prefs.v[6] == i as usize && a.prefs.wallpaper.is_empty();
        let colors = crate::studio_theme::for_mode(a.prefs.v[5] == 1, i as usize, a.private);
        let b = [l, cy, bw, 61];
        let act = Act::Style(6, i as usize);
        s.rect(
            b,
            9,
            if chosen {
                p.accent
            } else {
                mix(p.line, p.accent, a.motion.heat(act) * 0.65)
            },
        );
        s.rect([l + 1, cy + 1, bw - 2, 59], 8, colors.bg);
        let sx = l + 9;
        let sw = bw - 18;
        if sw >= 34 {
            // A compact two-tab strip and address well, with the real accent mark.
            s.rect([sx, cy + 9, sw, 22], 5, colors.panel);
            s.rect(
                [sx + 4, cy + 12, (sw * 45 / 100).max(9), 6],
                3,
                colors.active,
            );
            s.rect([sx + 8, cy + 13, (sw / 7).max(4), 1], 0, colors.mark);
            s.rect([sx + 5, cy + 22, sw - 10, 5], 2, colors.well);
        }
        s.settings_text(
            [
                l + 9,
                cy + 34,
                (bw - if chosen { 35 } else { 14 }).max(8),
                23,
            ],
            crate::studio_theme::theme_name(a.prefs.v[5] == 1, i as usize),
            13,
            400,
            colors.text,
            false,
        );
        if chosen {
            s.glyph(l + bw - 14, cy + 46, 14, icons::CHECK, colors.accent);
        }
        s.hits.push((b, act));
    }
    s.rect([x + 1, y + h - 1, w - 2, 1], 0, mix(p.well, p.line, 0.63));
}
fn reference_appearance_order(act: Act) -> (usize, usize) {
    match act {
        Act::Set(6) => (0, 0),
        Act::Set(5) => (0, 1),
        Act::Set(i @ (8 | 9 | 43 | 44)) => (1, i),
        Act::Set(i @ (40..=42 | 45..=47)) => (2, i),
        Act::Set(i) => (3, i),
        _ => (3, usize::MAX),
    }
}
fn gallery_columns(w: i32) -> i32 {
    (w / 116).clamp(2, crate::studio_theme::THEME_COUNT as i32)
}

// The miniature shows live NOIVARD color roles, not imitation theme images.
fn gallery(s: &mut Scene, a: &App, p: &Ink, [x, y, w, _]: R) {
    let cols = gallery_columns(w);
    let step = (w / cols).min(116);
    hub::icon(s, a, p, [x + w - 31, y - 34, 26, 26], Act::Set(6), icons::CHEVRON, p.sub);
    for i in 0..crate::studio_theme::THEME_COUNT as i32 {
        let l = x + (i % cols) * step + 7;
        let top = y + i / cols * 112 + 4;
        let act = Act::Style(6, i as usize);
        let colors = crate::studio_theme::for_mode(a.prefs.v[5] == 1, i as usize, a.private);
        let selected = a.prefs.v[6] == i as usize && a.prefs.wallpaper.is_empty();
        if selected {
            s.rect([l - 4, top - 4, 88, 88], 19, p.fg);
            s.rect([l - 2, top - 2, 84, 84], 17, p.panel);
        }
        s.rect([l, top, 80, 80], 15, mix(colors.line, p.accent, a.motion.heat(act) * 0.8));
        s.rect([l + 1, top + 1, 78, 78], 14, colors.bg);
        s.rect([l + 9, top + 22, 62, 48], 6, colors.panel);
        s.rect([l + 9, top + 13, 32, 19], 5, colors.active);
        s.rect([l + 13, top + 15, 13, 1], 0, colors.mark);
        s.glyph(l + 62, top + 19, 12, icons::PLUS, colors.soft);
        s.rect([l + 13, top + 31, 55, 9], 4, colors.well);
        s.rect([l + 16, top + 49, 49, 15], 3, colors.active);
        s.settings_text([l - 9, top + 84, 98, 23], crate::studio_theme::theme_name(a.prefs.v[5] == 1, i as usize), 14, if selected { 600 } else { 400 }, p.fg, true);
        s.hits.push(([l - 4, top - 4, 88, 110], act));
    }
}
// Controls should sit near their label even at 1920 DIP. Dividers and click
// regions can span the panel, but the choice popup must follow the control.
fn reading_width(w: i32) -> i32 {
    w.min(780)
}
fn choice_width(w: i32) -> i32 {
    (w * 32 / 100).clamp(128, 244)
}
pub(crate) fn choose_anchor([x, y, w, h]: R) -> [i32; 2] {
    if w < 500 {
        [x + 3, y + h - 3]
    } else {
        [
            x + reading_width(w) - choice_width(reading_width(w)) - 7,
            y + h / 2 + 16,
        ]
    }
}
fn rh(r: &Row, w: i32) -> i32 {
    if w < 500 && r.act != GAME && !matches!(r.act,Act::Set(i) if OPTS[i].2.is_empty()) && !r.value.is_empty() {
        59
    } else if w < 500 {
        46
    } else if !r.hint.is_empty() {
        54
    } else {
        46
    }
}
/// Geometry is in layout pixels (DIP). The native search EDIT receives the same
/// final translation as the paint and hit rectangles in service_layout::place.
struct Frame {
    body: R,
    search: R,
    nav: R,
    strip: Option<R>,
    close: R,
    compact: bool,
    sheet: bool,
    reference: bool,
}
impl Frame {
    fn new(w: i32, h: i32, sheet: bool) -> Self {
        let compact = w < if sheet { 710 } else { 735 };
        let width = if sheet {
            (w - 24).clamp(1, 850)
        } else if compact {
            (w - 24).clamp(1, 740)
        } else {
            (w * 81 / 100).clamp(645, 1176).min(w - 36)
        };
        let x = (w - width) / 2;
        let reference = !sheet && !compact && h >= 470;
        let strip = (!sheet && width >= 420).then_some([x, 15, width, 38]);
        let top = if strip.is_some() { 74 } else { 12 };
        let bottom = h - if sheet { 12 } else { 14 };
        if compact {
            let search = [x + 14, top + 13, (width - 66).max(50), 37];
            let nav = [x + 12, top + 58, width - 24, 60];
            let body_top = top + 128;
            Self {
                body: [x, body_top, width, (bottom - body_top).max(1)],
                search, nav, strip,
                close: [x + width - 41, top + 16, 30, 30],
                compact, sheet, reference,
            }
        } else {
            let rail = (width / 4).clamp(204, 246);
            let gap = 9;
            let bx = x + rail + gap;
            let cw = width - rail - gap;
            let close = match strip {
                Some([sx, sy, sw, sh]) => [
                    sx + sw - TOP_CONTROL_HEIGHT, sy + (sh - TOP_CONTROL_HEIGHT) / 2,
                    TOP_CONTROL_HEIGHT, TOP_CONTROL_HEIGHT,
                ],
                None => [bx + cw - 38, top + 10, 30, 30],
            };
            Self {
                body: [bx, top, cw, (bottom - top).max(1)],
                search: [x + 15, top + 15, rail - 30, 38],
                nav: [x, top, rail, (bottom - top).max(1)],
                strip, close, compact, sheet, reference,
            }
        }
    }
}

const TOP_CONTROL_HEIGHT: i32 = 32;
const SERVICE_LINKS: [(usize, &str, i32, &str, i32); 5] = [
    (BOOK, "Закладки", 82, "Закладки", 66),
    (DOWNLOADS, "Загрузки", 82, "Загрузки", 67),
    (HIST, "История", 74, "История", 60),
    (EXTENSIONS, "Расширения", 106, "Расшир.", 64),
    (GENERAL, "Настройки", 92, "Настройки", 78),
];

fn service_links([x, y, w, h]: R, compact: bool) -> [(usize, &'static str, R); 5] {
    let budget = w - if compact { 0 } else { 76 };
    let gaps = SERVICE_LINKS.len() as i32 - 1;
    let full: i32 = SERVICE_LINKS.iter().map(|link| link.2).sum();
    let reduced = budget < full + 3 * gaps;
    let total: i32 = SERVICE_LINKS.iter().map(|&(_, _, wide, _, short)| {
        if reduced { short } else { wide }
    }).sum();
    let gap = ((budget - total) / gaps).clamp(3, 8);
    let whole = total + gap * gaps;
    let mut left = x + (w - whole) / 2;
    let top = y + (h - TOP_CONTROL_HEIGHT) / 2;
    SERVICE_LINKS.map(|(target, label, wide, short_label, short)| {
        let (label, width) = if reduced { (short_label, short) } else { (label, wide) };
        let b = [left, top, width, TOP_CONTROL_HEIGHT];
        left += width + gap;
        (target, label, b)
    })
}

fn selector_destination(page: usize) -> usize {
    if matches!(page, GENERAL..=ABOUT | RULES) { GENERAL } else { page }
}

pub(super) fn service_workspace(s: &mut Scene, a: &App, p: &Ink, w: i32, h: i32, page: usize) -> (i32, i32, i32) {
    let f = Frame::new(w, h, false);
    let x = f.nav[0].min(f.body[0]);
    let right = f.body[0] + f.body[2];
    if let Some(strip) = f.strip {
        service_strip(s, a, p, strip, &f, page);
    }
    let top = if f.strip.is_some() { 74 } else { 14 };
    s.rect([x, top, right - x, (h - top - 14).max(1)], 13, p.panel);
    let inset = if right - x < 580 { 17 } else { 27 };
    (x + inset, (right - x - 2 * inset - 8).max(1), top + 12)
}

fn service_strip(s: &mut Scene, a: &App, p: &Ink, strip: R, f: &Frame, page: usize) {
    for (target, label, b) in service_links(strip, f.compact) {
        let active = target == selector_destination(page);
        let act = Act::Panel(target);
        let heat = a.motion.heat(act);
        if active || heat > 0. {
            let pill = [b[0] + 2, b[1] + 3, b[2] - 4, 26];
            let fill = if active && a.prefs.v[5] == 1 {
                mix(p.panel, 0xffffff, 0.84)
            } else {
                mix(p.panel, p.line, if active { 0.28 } else { 0.19 * heat })
            };
            s.rect(pill, 13, fill);
        }
        let color = if active { p.fg } else { mix(p.sub, p.fg, heat) };
        s.settings_text(b, label, 13, 400, color, true);
        if !active {
            s.hits.push((b, act));
        }
    }
}
fn section_nav(s: &mut Scene, a: &App, p: &Ink, f: &Frame, page: usize, lit: C) {
    let [x, y, w, h] = f.nav;
    if f.compact {
        s.rect([x - 12, y - 58, w + 24, 121], 13, p.panel);
        const SHORT: [&str; 7] = [
            "Общие", "Вид", "Скорость", "Защита", "Сайты", "Файлы", "О браузере",
        ];
        for (i, name) in SHORT.iter().enumerate() {
            let row = i as i32 / 4;
            let col = i as i32 % 4;
            let l = x + w * col / 4;
            let b = [l, y + row * 29, x + w * (col + 1) / 4 - l - 3, 27];
            let act = Act::Panel(i);
            if i == page || a.motion.heat(act) > 0. {
                s.rect(b, 8, if i == page { lit } else { p.well });
            }
            s.settings_text(b, name, 13, if i == page { 600 } else { 400 },
                if i == page { p.fg } else { p.sub }, true);
            s.hits.push((b, act));
        }
    } else {
        s.rect(f.nav, 13, p.panel);
        s.rect([x + 15, y + 66, w - 30, 1], 0, mix(p.panel, p.line, 0.64));
        let start = y + 78;
        let step = ((h - 89) / 7).clamp(25, 37);
        let item_h = step - 3;
        let pos = |i: usize| (i <= ABOUT).then_some(start + i as i32 * step);
        let mark = a.motion.nav_y(pos(page).unwrap(), pos);
        s.rect([x + 15, mark, w - 30, item_h], 9, lit);
        for (i, name) in NAMES.iter().enumerate() {
            let yy = start + i as i32 * step;
            let b = [x + 15, yy, w - 30, item_h];
            let act = Act::Panel(i);
            let k = a.motion.heat(act);
            if i != page && k > 0. {
                s.rect(b, 9, mix(p.panel, lit, k * 0.68));
            }
            s.settings_text([x + 29, yy, w - 48, item_h], name, 15,
                if i == page { 600 } else { 400 }, p.fg, false);
            s.hits.push((b, act));
        }
    }
}
fn settings_search(s: &mut Scene, a: &App, p: &Ink, b: R) {
    let [x, y, w, h] = b;
    let k = a
        .motion
        .search_focus()
        .max(a.motion.heat(Act::FocusFilter) * 0.5);
    let bg = p.well;
    s.rect(b, 11, mix(mix(bg, p.line, 0.56), p.accent, k));
    s.rect([x + 1, y + 1, w - 2, h - 2], 10, bg);
    s.glyph(
        x + 17,
        y + h / 2,
        16,
        icons::SEARCH,
        mix(p.sub, p.accent, k),
    );
    s.hits.push((b, Act::FocusFilter));
    let clear = !a.filter.is_empty();
    s.field = Some((
        [
            x + 31,
            y + (h - 24) / 2,
            w - if clear { 63 } else { 39 },
            24,
        ],
        bg,
        p.fg,
    ));
    if clear {
        hub::icon(
            s,
            a,
            p,
            [x + w - 29, y + (h - 26) / 2, 26, 26],
            Act::ClearFilter,
            icons::CLOSE,
            p.sub,
        );
    }
}
pub(super) fn render(s: &mut Scene, a: &App, p: &Ink, w: i32, h: i32, page: usize, sheet: bool) {
    let f = Frame::new(w, h, sheet);
    let theme = crate::studio_theme::for_app(a);
    let bg = p.panel;
    let canvas = service_layout::canvas(a);
    let lit = mix(bg, p.accent, if a.prefs.v[5] == 1 { 0.10 } else { 0.13 });
    s.list.push(Item::Clip([0, 0, w, h]));
    s.rect(
        [0, 0, w, h],
        if sheet { 13 } else { 0 },
        if sheet { p.line } else { canvas },
    );
    if sheet {
        s.rect([1, 1, w - 2, h - 2], 12, canvas);
    }
    if let Some(b) = f.strip {
        service_strip(s, a, p, b, &f, page);
    }
    section_nav(s, a, p, &f, page, lit);
    settings_search(s, a, p, f.search);
    let [cx, cy, cw, ch] = f.body;
    s.rect(f.body, 13, bg);
    hub::icon(s, a, p, f.close, Act::Dismiss, icons::CLOSE, p.sub);
    let inset = if f.compact { 24 } else if cw >= 575 { 35 } else { 26 };
    let bx = cx + inset;
    // The list's 22 DIP-wide native scrollbar zone fits in the right inset.
    let bw = (cw - inset * 2).max(48);
    let title_width = bw - if f.sheet && !f.compact { 26 } else { 0 };
    let q = !a.filter.trim().is_empty();
    let mut vs = rows(a, page, a.filter.trim());
    let gallery_tab = f.reference && page == LOOK && !q;
    if gallery_tab { vs.sort_by_key(|r| reference_appearance_order(r.act)); }
    let hint = if q {
        format!("Совпадений: {}", vs.len())
    } else {
        INTRO[page].into()
    };
    let title_h = 30;
    let title_y = cy + if f.compact { 10 } else { 17 };
    s.settings_text(
        [bx, title_y, title_width, title_h],
        if q { "Результаты поиска" } else { NAMES[page] },
        if f.compact { 20 } else { 23 }, 600, p.fg, false,
    );
    let tail = title_y + title_h;
    let have_hint = q || !f.compact;
    if have_hint {
        s.settings_text([bx, tail + 1, title_width, 21], &hint, 13, 400, p.sub, false);
        if q && !vs.is_empty() && title_width >= 400 {
            s.settings_text([bx + 154, tail + 1, title_width - 155, 21],
                "↑ ↓ выбрать  ·  Enter открыть", 12, 400, p.sub, false);
        }
    }
    let y = tail + if have_hint { 31 } else { 11 };
    s.rect([bx, y - 1, bw, 1], 0, mix(bg, p.line, 0.62));
    let bottom = (cy + ch - 12).max(y + 1);
    if vs.is_empty() {
        let room = bottom - y;
        s.settings_text([bx, y + 7, bw, 25], "Совпадений нет", 18, 600, p.fg, false);
        let b = if room >= 105 {
            s.settings_text([bx, y + 34, bw, 21], "Попробуйте название настройки или действия.",
                13, 400, p.sub, false);
            [bx, y + 64, bw.min(173), 34]
        } else {
            [bx, (y + 37).min(bottom - 32).max(y + 28), bw.min(173), 32]
        };
        // On the smallest owner sheet the search field's clear icon still
        // works; do not leave a partially clipped secondary hit target.
        if b[1] + b[3] <= bottom {
            s.rect(b, 9, lit);
            s.settings_text(b, "Очистить поиск", 13, 600, p.fg, true);
            s.hits.push((b, Act::ClearFilter));
        }
        s.list.push(Item::EndClip);
        return;
    }
    let mut entries = Vec::with_capacity(vs.len() * 2);
    let mut total = 0;
    let mut last = None;
    let mut ends = Vec::new();
    for r in &vs {
        let g = if q {
            NAMES[r.section]
        } else if gallery_tab {
            ["Цветовая схема", "Вид новой вкладки", "Ярлыки и фон", "Панель браузера"][reference_appearance_order(r.act).0]
        } else {
            GROUPS[r.section][r.group]
        };
        if last != Some(g) {
            if last.is_some() {
                ends.push(total);
                total += if f.compact { 7 } else { 14 };
            }
            let heading = if f.compact { 36 } else { 39 };
            entries.push((total, heading, Some(g), r));
            total += heading;
            last = Some(g);
        }
        let ht = if gallery_tab && r.act == Act::Set(6) {
            let cols = gallery_columns(bw);
            ((crate::studio_theme::THEME_COUNT as i32 + cols - 1) / cols) * 112 + 11
        } else if !q && r.act == Act::Set(6) {
            palette_height(bw)
        } else {
            rh(r, bw) + if f.compact { 0 } else { 2 }
        };
        entries.push((total, ht, None, r));
        total += ht;
    }
    ends.push(total);
    let view = s.begin_list(a, [bx, y, bw, bottom - y], (total + 8) as usize, 1);
    if q {
        s.setting_view = (bottom - y) as usize;
        for &(start, height, group, row) in &entries {
            if group.is_none() && row.act != Act::Do(99) {
                s.setting_keys
                    .push((row.act, start as usize, (start + height) as usize));
            }
        }
    }
    let off = a.scroll.min(s.maxscroll) as i32;
    for (st, ht, g, r) in entries {
        let yy = y + st - off;
        if yy + ht <= y || yy >= bottom {
            continue;
        }
        if let Some(name) = g {
            s.settings_text(
                [bx, yy + 4, bw, ht - 8],
                name,
                17,
                600,
                p.fg,
                false,
            );
            continue;
        }
        if !q && r.act == Act::Set(6) {
            if gallery_tab { gallery(s, a, p, [bx, yy, bw, ht]); }
            else { palette_picker(s, a, p, [bx, yy, bw, ht]); }
            continue;
        }
        let act = r.act;
        let selected = q
            && a.setting_pick
                .and_then(|n| s.setting_keys.get(n))
                .is_some_and(|(_, top, _)| *top == st as usize);
        let k = a.motion.heat(act);
        if selected {
            s.rect([bx, yy + 2, bw, ht - 4], 8, lit);
            s.rect([bx, yy + ht / 2 - 9, 3, 18], 1, p.accent);
        }
        let live = act != Act::Do(99);
        if live {
            if !selected && k > 0. {
                s.rect([bx, yy + 2, bw, ht - 4], 9, mix(bg, theme.hover, k));
            }
            s.hits.push(([bx, yy, bw, ht], act));
        }
        if !selected && !ends.contains(&(st + ht)) {
            s.rect([bx + 7, yy + ht - 1, bw - 14, 1], 0, mix(bg, p.line, 0.45));
        }
        // Settings that are already binary stay binary; draw them like a
        // document preference, beside the label instead of in its own box.
        if let Act::Set(i) = act {
            if OPTS[i].2.is_empty() {
                let t = a.motion.toggle(i, a.prefs.v[i] != 0);
                let mid = yy + ht / 2;
                let checked = mix(p.line, p.accent, t);
                s.rect([bx + 1, mid - 9, 18, 18], 4, checked);
                s.rect([bx + 2, mid - 8, 16, 16], 3, mix(bg, p.accent, t));
                if t > 0. {
                    s.glyph(bx + 10, mid, 15, icons::CHECK, mix(p.accent, p.on, t));
                }
                if !q && !r.hint.is_empty() && bw >= 460 {
                    s.settings_text([bx + 30, mid - 22, bw - 37, 24], &r.name, 15, 400, p.fg, false);
                    s.settings_text([bx + 30, mid + 3, bw - 37, 18], &r.hint, 13, 400, p.sub, false);
                } else {
                    s.settings_text([bx + 30, yy, bw - 37, ht], &r.name, 15, 400, p.fg, false);
                }
                continue;
            }
        }
        let compact = bw < 500;
        let game = act == GAME;
        let select = matches!(act, Act::Set(_));
        let stack = compact && !game && !r.value.is_empty();
        let cw = if game {
            105
        } else if select || !r.value.is_empty() {
            choice_width(reading_width(bw))
        } else if live {
            28
        } else {
            0
        };
        let x = bx + 1;
        let cy = yy + ht / 2;
        let avail = if stack {
            bw - 36
        } else {
            (reading_width(bw) - cw - 18).max(24)
        };
        if stack {
            s.settings_text([x, yy + 4, avail, 26], &r.name, 15, 400, p.fg, false);
            s.settings_text([x, yy + 31, bw - 35, 21], &r.value, 14, 400, p.sub, false);
        } else if compact {
            if let Some((one, two)) = service_layout::split_label(&r.name, avail) {
                s.settings_text([x, cy - 21, avail, 20], one, 14, 400, p.fg, false);
                s.settings_text([x, cy - 1, avail, 22], two, 14, 400, p.fg, false)
            } else {
                s.settings_text([x, cy - 14, avail, 28], &r.name, 14, 400, p.fg, false)
            }
        } else if !q && !r.hint.is_empty() {
            s.settings_text([x, yy + 4, avail, 25], &r.name, 15, 400, p.fg, false);
            s.settings_text([x, yy + 29, avail, 20], &r.hint, 13, 400, p.sub, false)
        } else {
            s.settings_text([x, cy - 15, avail, 30], &r.name, 15, 400, p.fg, false)
        }
        let right = bx + reading_width(bw) - 7;
        if game {
            let t = if a.game_mode_active() { 1. } else { 0. };
            let bx = right - 40;
            s.rect([bx, cy - 11, 40, 22], 11, mix(p.line, p.accent, t));
            s.rect([bx + 1, cy - 10, 38, 20], 10, mix(bg, p.accent, t));
            s.rect(
                [bx + 4 + (18. * t).round() as i32, cy - 7, 14, 14],
                7,
                mix(p.sub, p.on, t),
            );
            s.settings_text([bx - 61, cy - 12, 54, 24], &r.value, 12, 400,
                mix(p.sub, p.accent, t), false);
        } else if select {
            if !stack {
                let c = [right - cw, cy - 16, cw, 32];
                s.rect(c, 9, mix(bg, p.line, 0.85));
                s.rect([c[0] + 1, c[1] + 1, cw - 2, 30], 8, p.well);
                s.settings_text(
                    [c[0] + 12, c[1], cw - 40, 32],
                    &r.value,
                    14,
                    400,
                    p.fg,
                    false,
                );
                s.glyph(right - 15, cy, 13, icons::CHEVRON, p.sub)
            } else {
                s.glyph(right - 8, yy + 41, 13, icons::CHEVRON, p.sub)
            }
        } else {
            if !stack && !r.value.is_empty() {
                s.settings_text(
                    [right - cw, yy, cw - if live { 20 } else { 0 }, ht],
                    &r.value,
                    13,
                    400,
                    p.sub,
                    false,
                )
            }
            if live {
                s.glyph(
                    right - 6,
                    if stack { yy + 41 } else { cy },
                    13,
                    icons::FORWARD,
                    p.sub,
                )
            }
        }
    }
    s.end_list(a, view);
    s.list.push(Item::EndClip);
}

impl Scene {
    /// The search EDIT keeps text focus. Merely typing a query never arms a destructive command.
    pub(crate) fn step_setting(
        &self,
        old: Option<usize>,
        down: bool,
        scroll: usize,
    ) -> Option<(usize, usize)> {
        let last = self.setting_keys.len().checked_sub(1)?;
        let next = match old {
            None if down => 0,
            None => last,
            Some(i) if down => i.saturating_add(1).min(last),
            Some(i) => i.min(last).saturating_sub(1),
        };
        let (_, top, end) = self.setting_keys[next];
        let y = if top < scroll {
            top
        } else {
            scroll.max(end.saturating_sub(self.setting_view))
        };
        Some((next, y.min(self.maxscroll)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app() -> App {
        App::new(Prefs::default(), false, PathBuf::new())
    }

    #[test]
    fn centered_workspace_keeps_search_and_sidebar_stationary() {
        for w in [800, 1024, 1176, 1280, 1600, 1920] {
            let mut a = app();
            a.open_panel(GENERAL);
            let left = a.rail(w);
            let deck = w - left;
            let f = Frame::new(deck, 900 - a.top(), false);
            let [nx, ny, nw, nh] = f.nav;
            let [cx, cy, cw, ch] = f.body;
            assert!(!f.compact);
            assert_eq!((ny, nh, cx - nx - nw), (cy, ch, 9));
            let ratio = ((cx + cw - nx) * 100) / deck;
            if (900..=1400).contains(&deck) { assert!((78..=83).contains(&ratio)); }
            assert!((nx - (deck - cx - cw)).abs() <= 1);
            assert!(cx + cw - nx <= 1176 && cx + cw < w);
            let nx = nx + left;
            let first = super::super::render(&a, w, 900);
            let (field, _, _) = first.field.unwrap();
            assert!(field[0] >= nx && field[0] + field[2] <= nx + nw);
            assert_eq!(field[1], f.search[1] + a.top() + 7);
            a.scroll = first.maxscroll;
            let last = super::super::render(&a, w, 900);
            assert_eq!(first.field, last.field);
            assert_eq!(first.bar.map(|s| s.track), last.bar.map(|s| s.track));
            for p in 0..=ABOUT {
                let rail_button = |s: &Scene| {
                    s.hits.iter().find_map(|(r, act)| {
                        (*act == Act::Panel(p) && r[0] >= nx && r[0] + r[2] <= nx + nw)
                            .then_some(*r)
                    })
                };
                let target = rail_button(&first).unwrap();
                assert!(field[1] + field[3] < target[1]);
                assert_eq!(Some(target), rail_button(&last));
            }
        }
    }
    #[test]
    fn desktop_reference_preserves_native_targets_in_graphite_and_sage() {
        let (w, h) = (1920,1080);
        let mut a = app();
        a.open_panel(LOOK);
        for light in [0, 1] {
            a.prefs.v[5] = light;
            let f = Frame::new(w - a.rail(w), h - a.top(), false);
            assert!(f.reference);
            assert_eq!((f.nav[2], f.body[0] - f.nav[0], f.body[2]), (246, 255, 921));
            assert_eq!((f.search[0], f.search[2], f.search[3]), (f.nav[0] + 15, 216, 38));
            let s = super::super::render(&a,w,h);
            assert!(s.service_window.is_none());
            for i in 0..crate::studio_theme::THEME_COUNT {
                let act = Act::Style(6,i);
                let (r,_) = s.hits.iter().find(|(_, candidate)| *candidate == act).unwrap();
                assert_eq!(r[2],88);
                assert_eq!(s.hits[s.hit(r[0]+r[2]/2,r[1]+r[3]/2) as usize].1,act);
            }
            for key in [8,9,43,44] {
                let (r, _) = s.hits.iter().find(|(_,v)| *v == Act::Set(key)).unwrap();
                assert!(r[3] >= 46);
            }
            assert!(s.list.iter().any(|i| matches!(i, Item::SettingsText(_, label,..) if label == if light == 0 { "Графит" } else { "Шалфей" })));
        }
        let mut overlay = app();
        overlay.prefs.v[service::OVERLAY_PREF] = 1;
        overlay.open_panel(LOOK);
        assert!(super::super::render(&overlay,w,h).service_window.is_some());
    }
    #[test]
    fn service_links_and_close_share_a_single_painted_row() {
        let mut a = app();
        a.open_panel(LOOK);
        for (width, height) in [(660, 520), (800, 700), (1920, 1080)] {
            let left = a.rail(width);
            let f = Frame::new(width - left, height - a.top(), false);
            let scene = super::super::render(&a, width, height);
            let Some([sx, sy, sw, sh]) = f.strip else {
                assert!(scene.hits.iter().any(|(r, act)| *act == Act::Dismiss && r[0] > left));
                continue;
            };
            let sx = sx + left;
            let mid = sy + a.top() + sh / 2;
            let close = scene.hits.iter()
                .find(|(r, act)| *act == Act::Dismiss && r[1] == f.close[1] + a.top())
                .unwrap().0;
            assert_eq!(close, [left + f.close[0], a.top() + f.close[1], f.close[2], f.close[3]]);
            if f.compact {
                assert!(close[1] >= sy + a.top() + sh);
            } else {
                assert_eq!(close[0] + close[2], sx + sw);
                assert_eq!(close[2], TOP_CONTROL_HEIGHT);
                assert_eq!(close[3], TOP_CONTROL_HEIGHT);
            }
            assert!(scene.list.iter().any(|item| matches!(item, Item::Glyph(r, ..)
                if r[0] + r[2] / 2 == close[0] + close[2] / 2 && r[1] + r[3] / 2 == close[1] + close[3] / 2)));
            let geometry = service_links([sx, sy + a.top(), sw, sh], f.compact);
            assert_eq!(geometry.map(|v| v.0), [BOOK, DOWNLOADS, HIST, EXTENSIONS, GENERAL]);
            let mut nav_slot = None;
            let links: Vec<_> = geometry.iter().map(|&(target, label, box_)| {
                let (r, size, weight) = scene.list.iter().find_map(|item| match item {
                    Item::SettingsText(r, t, size, weight, _, true) if t == label && *r == box_ =>
                        Some((*r, *size, *weight)),
                    _ => None,
                }).unwrap();
                assert_eq!(r[1] + r[3] / 2, mid);
                assert_eq!(r[3], TOP_CONTROL_HEIGHT);
                assert_eq!(size, 13);
                assert_eq!(weight, 400);
                let hit = scene.hit(r[0] + r[2] / 2, mid);
                if target != GENERAL {
                    assert_eq!(scene.hits[hit as usize].1, Act::Panel(target));
                } else {
                    assert!(hit < 0);
                    nav_slot = Some([r[0] + 2, r[1] + 3, r[2] - 4, 26]);
                }
                assert!(sx <= r[0] && r[0] + r[2] <= sx + sw);
                r
            }).collect();
            let active_pills = scene.list.iter().filter(|item| matches!(item,
                Item::Box(r, 13, _) if r[3] == 26 && r[1] >= sy + a.top() && r[1] + r[3] <= sy + a.top() + sh
                    && r[0] >= sx && r[0] + r[2] <= sx + sw)).count();
            assert_eq!(active_pills, 1);
            assert!(scene.list.iter().any(|item| matches!(item,
                Item::Box(r, 13, _) if Some(*r) == nav_slot)));
            assert!(links.windows(2).all(|pair| pair[0][0] + pair[0][2] < pair[1][0]));
            let right = links.last().unwrap()[0] + links.last().unwrap()[2];
            if !f.compact { assert!(right < close[0]); }
            assert!((links[0][0] + right - (2 * sx + sw)).abs() <= 1);
        }
    }

    #[test]
    fn preference_picker_anchor_remains_next_to_the_painted_value_on_wide_displays() {
        for w in [1100, 1920] {
            let mut a = app();
            a.open_panel(GENERAL);
            a.filter = "поисковая система".into();
            let scene = super::super::render(&a, w, 750);
            let row = scene
                .hits
                .iter()
                .find(|(_, a)| *a == Act::Set(0))
                .unwrap()
                .0;
            let [anchor, y] = choose_anchor(row);
            let label = scene
                .list
                .iter()
                .find_map(|item| match item {
                    Item::SettingsText(r, t, ..) if t == "Google" && r[1] > a.top() => Some(*r),
                    _ => None,
                })
                .unwrap();
            assert_eq!(label[0], anchor + 12);
            assert_eq!(label[1] + label[3], y);
        }
    }

    #[test]
    fn new_theme_swatch_has_a_reachable_nonoverlapping_target_at_supported_widths() {
        for (w, h) in [(660, 510), (1176, 766), (1920, 1080)] {
            let mut a = App::new(Prefs::default(), false, PathBuf::new());
            a.open_panel(LOOK);
            let theme = Act::Style(6, crate::studio_theme::TRICOLOR);
            let found = (0..520).step_by(18).any(|scroll| {
                a.scroll = scroll;
                let s = super::super::render(&a, w, h);
                s.hits.iter().find(|(_, act)| *act == theme).is_some_and(|(r, _)| {
                    let i = s.hit(r[0] + r[2] / 2, r[1] + r[3] / 2);
                    i >= 0 && s.hits[i as usize].1 == theme
                })
            });
            assert!(found, "{w}×{h}");
        }
    }
    #[test]
    fn palette_choices_sample_all_four_real_themes_and_match_hit_geometry() {
        for (w, h) in [(660, 510), (1280, 790)] {
            for light in [0, 1] {
                for private in [false, true] {
                    let mut a = App::new(Prefs::default(), private, PathBuf::new());
                    a.prefs.v[5] = light;
                    a.open_panel(LOOK);
                    a.scroll = 76;
                    let sc = super::super::render(&a, w, h);
                    for i in 0..4 {
                        let act = Act::Style(6, i);
                        let (r, _) = sc.hits.iter().find(|(_, k)| *k == act).unwrap();
                        assert_eq!(
                            sc.hits[sc.hit(r[0] + r[2] / 2, r[1] + r[3] / 2) as usize].1,
                            act
                        );
                        let palette = crate::studio_theme::for_mode(light == 1, i, private);
                        assert!(sc
                            .list
                            .iter()
                            .any(|it| matches!(it,Item::Box(_,_,col) if *col==palette.mark)));
                    }
                }
            }
        }
    }
    #[test]
    fn game_mode_is_the_same_mouse_and_keyboard_action_in_a_tab_or_sheet() {
        for (w, h) in [(660, 510), (1180, 750)] {
            for sheet in [false, true] {
                let mut a = app();
                a.prefs.v[service::OVERLAY_PREF] = usize::from(sheet);
                a.open_panel(SMART);
                let other = app();
                let live = |a: &App, expected: &str| {
                    let sc = super::super::render(a, w, h);
                    let [x, y, width, height] = sc.hits.iter()
                        .find_map(|(r, act)| (*act == GAME).then_some(*r))
                        .expect("game toggle is a visible result");
                    let hit = sc.hit(x + width / 2, y + height / 2);
                    assert_eq!(sc.hits[hit as usize].1, GAME);
                    assert_eq!(sc.setting_keys[sc.step_setting(None, true, 0).unwrap().0].0, GAME);
                    assert!(sc.list.iter().any(|item| matches!(item, Item::SettingsText(_, label, ..) if label == expected)));
                    assert_eq!(a.service_overlay(), sheet);
                };
                assert_eq!(rows(&a, SMART, "игровой режим")[0].act, GAME);
                a.filter = "режим для игр".into();
                live(&a, "Выключен");
                assert!(a.toggle_game_mode());
                live(&a, "Включён");
                assert!(!other.game_mode_active());
                assert!(!a.toggle_game_mode());
                live(&a, "Выключен");
            }
        }
    }

    #[test]
    fn game_mode_hint_distinguishes_a_request_from_unsupported_runtime() {
        let mut a = app();
        assert!(a.toggle_game_mode());
        let hint = |a: &App| rows(a, SMART, "режим для игр").remove(0).hint;
        a.game_memory_status = (0, 0, 0);
        assert!(hint(&a).contains("Пока нет"));
        a.game_memory_status = (0, 0, 2);
        assert!(hint(&a).contains("не поддерживает"));
        a.game_memory_status = (2, 3, 3);
        assert!(hint(&a).contains("Запрос снижения памяти принят"));
        assert_eq!(rows(&a, SMART, "выгрузить фоновые")[0].act, Act::Do(99));
        assert!(!a.toggle_game_mode());
        assert_eq!(rows(&a, SMART, "выгрузить фоновые")[0].act, Act::Do(12));
        assert!(a.toggle_game_mode());
        a.private = true;
        assert!(!hint(&a).contains('2'));
    }

    #[test]
    fn game_mode_is_visible_but_not_actionable_in_private_or_recovery() {
        for private in [false, true] {
            let mut a = app();
            a.private = private;
            a.recovery_copy = !private;
            a.open_panel(SMART);
            a.filter = "режим для игр".into();
            let row = rows(&a, SMART, &a.filter).into_iter().next().unwrap();
            assert_eq!(row.value, "Недоступен");
            let scene = super::super::render(&a, 660, 510);
            assert!(!scene.hits.iter().any(|(_, act)| *act == GAME));
            assert!(!scene.setting_keys.iter().any(|(act, _, _)| *act == GAME));
        }
    }

    #[test]
    fn translation_provider_is_a_real_settings_choice_in_tab_and_sheet() {
        for sheet in [false, true] {
            let mut a = app();
            a.prefs.v[service::OVERLAY_PREF] = usize::from(sheet);
            a.open_panel(SITES);
            a.filter = "сервис перевода".into();
            let target = Act::Set(translate::PREF);
            for (i, &service) in translate::PROVIDERS.iter().enumerate() {
                a.prefs.v[translate::PREF] = i;
                let model = rows(&a, SITES, &a.filter);
                assert_eq!(model.len(), 1);
                assert_eq!(model[0].act, target);
                assert_eq!(model[0].value, service);
                assert_eq!(model[0].choices, translate::PROVIDERS);
                let scene = super::super::render(&a, 940, 660);
                let hit = scene.hits.iter().find(|(_, act)| *act == target).unwrap().0;
                let i = scene.hit(hit[0] + hit[2] / 2, hit[1] + hit[3] / 2);
                assert_eq!(scene.hits[i as usize].1, target);
                assert_eq!(scene.setting_keys[scene.step_setting(None, true, 0).unwrap().0].0, target);
            }
        }
    }

    #[test]
    fn actions_are_searchable_across_sections_and_info_is_not_clickable() {
        let a = app();
        assert!(rows(&a, GENERAL, "кэш очистить")
            .iter()
            .any(|r| r.act == Act::Do(10)));
        assert!(rows(&a, LOOK, "импорт html")
            .iter()
            .any(|r| r.act == Act::Do(16)));
        assert!(rows(&a, SMART, "WebView2")
            .iter()
            .any(|r| r.act == Act::Do(99)));
        assert!(rows(&a, LOOK, "нетсовпадения123").is_empty());
    }
    #[test]
    fn migration_search_is_unique_and_private_picker_is_disabled() {
        let mut a = app();
        let r = rows(&a, LOOK, "переезд");
        assert_eq!(r.iter().filter(|r| r.act == Act::Do(16)).count(), 1);
        assert!(r
            .iter()
            .any(|r| r.name == "Браузер по умолчанию" && r.act == Act::Do(28)));
        assert!(rows(&a, FILES, "").iter().any(|r| r.act == Act::Do(16)));
        a.private = true;
        assert!(rows(&a, GENERAL, "импорт")
            .iter()
            .all(|r| r.act == Act::Do(99)));
    }
    #[test]
    fn opt_in_mouse_and_keyboard_share_the_same_result() {
        for (w, h) in [(660, 510), (920, 680), (1280, 790)] {
            for sheet in [false, true] {
                let mut a = app();
                a.prefs.v[service::OVERLAY_PREF] = usize::from(sheet);
                a.open_panel(GENERAL);
                a.filter = OPTS[service::OVERLAY_PREF].0.to_lowercase();
                let sc = super::super::render(&a, w, h);
                let target = sc
                    .hits
                    .iter()
                    .find(|(_, act)| *act == Act::Set(service::OVERLAY_PREF))
                    .unwrap()
                    .0;
                let idx = sc.hit(target[0] + target[2] / 2, target[1] + target[3] / 2);
                assert!(idx >= 0);
                assert_eq!(sc.hits[idx as usize].1, Act::Set(service::OVERLAY_PREF));
                assert_eq!(sc.step_setting(None, true, 0), Some((0, 0)));
                assert_eq!(sc.setting_keys[0].0, Act::Set(service::OVERLAY_PREF));
                a.filter = "нетсовпадения123".into();
                let empty = super::super::render(&a, w, h);
                assert!(empty.setting_keys.is_empty());
                assert!(empty.hits.iter().any(|(_, a)| *a == Act::ClearFilter));
            }
        }
    }
    #[test]
    fn section_index_and_filter_are_reachable_when_sheet_is_narrow() {
        let mut a = app();
        a.prefs.v[VERTICAL] = 1;
        a.prefs.v[service::OVERLAY_PREF] = 1;
        a.open_panel(LOOK);
        let sc = super::super::render(&a, 660, 510);
        let b = sc.service_window.unwrap();
        for i in 0..=ABOUT {
            let (r, _) = sc
                .hits
                .iter()
                .find(|(r, act)| *act == Act::Panel(i) && inside(b, r[0], r[1]))
                .unwrap();
            assert_eq!(
                sc.hits[sc.hit(r[0] + r[2] / 2, r[1] + r[3] / 2) as usize].1,
                Act::Panel(i)
            );
        }
        assert!(sc.field.unwrap().0[2] >= 60);
    }
    #[test]
    fn keyboard_results_scroll_to_the_actual_row_and_skip_read_only_values() {
        let mut a = app();
        a.open_panel(LOOK);
        a.filter = NAMES[LOOK].to_lowercase();
        let mut sc = super::super::render(&a, 660, 510);
        let count = sc.setting_keys.len();
        assert!(count > 10);
        for i in 0..count {
            let (step, y) = sc.step_setting(i.checked_sub(1), true, a.scroll).unwrap();
            assert_eq!(i, step);
            a.scroll = y;
            a.setting_pick = Some(i);
            sc = super::super::render(&a, 660, 510);
            let act = sc.setting_keys[i].0;
            assert!(sc.hits.iter().any(|(_, v)| *v == act));
        }
        assert!(a.scroll > 0);
        a.open_panel(ABOUT);
        assert_eq!(a.setting_pick, None);
        a.filter = "веб-движок".to_owned();
        let sc = super::super::render(&a, 660, 510);
        assert!(sc.setting_keys.is_empty());
    }
}
