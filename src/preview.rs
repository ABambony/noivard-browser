pub fn preview() {
    let mut app = App::new(Prefs::default(), false, PathBuf::new());
    for mode in 0..=98 {
        if mode == 5 {
            use downloads::State::*;
            for (i, (name, state)) in [
                ("NOIVARD-Setup.exe", Running),
                ("Архив фотографий.zip", Paused),
                ("Отчёт.pdf", Done),
                ("Обои.jpg", Error(14)),
            ]
            .into_iter()
            .enumerate()
            {
                let mut e = downloads::Entry::new(0, name.into());
                e.update(state, i == 1, 5242880, 12582912);
                app.downloads.push(e);
            }
        }
        if mode == 7 {
            app.suggestions = Default::default();
            app.downloads.clear();
            app.prefs.v[VERTICAL] = 1;
            for l in app.prefs.pins.clone() {
                app.library.add(l.clone()).unwrap();
                app.add(l, false);
            }
        }
        if mode == 8 {
            app.prefs.v[VERTICAL] = 0;
            app.select(1);
            app.library
                .save_set("Материалы для проекта", &app.tabs, app.at, None)
                .unwrap();
            app.tab_blocked = 13;
        }
        app.prefs.v[6] = match mode {
            3 => 0,
            4 => 1,
            _ => 2,
        };
        app.page = match mode {
            1 => Some(0),
            2 => Some(2),
            5 => Some(DOWNLOADS),
            8 => Some(READING),
            9 => Some(SETS),
            10 => Some(SHIELD),
            11 => Some(RULES),
            _ => None,
        };
        if (12..=13).contains(&mode) {
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.add(
                Link::new("Документация", "https://example.org/guide"),
                false,
            );
            app.prefs.v[service::OVERLAY_PREF] = usize::from(mode == 12);
            app.open_panel(GENERAL);
            app.sync_motion(1280, 790, false);
        }
        if mode == 10 {
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.prefs.v[5] = 1;
            app.prefs.v[6] = 2;
            app.tabs[0].link = Link::new("Новости", "https://news.example/articles/guide");
            app.open_panel(SHIELD);
            app.tab_blocked = 13;
            app.shield_versions = shield_updates::status().versions;
        }
        if mode == 6 {
            app.suggest(suggestions::Field::Address, "g");
        }
        // Identical fixture for the four appearances, light/dark and private.
        // Export from the same Scene and hit geometry used by native chrome.
        if (14..30).contains(&mode) {
            let v=mode-14;
            app=App::new(Prefs::default(),v/8!=0,PathBuf::new());
            app.prefs.v[5]=(v/4)%2;
            app.prefs.v[6]=v%4;
            app.tabs[0].link=Link::new("Почта","https://mail.example/");
            app.add(Link::new("Документация","https://studio.example/docs"),true);
            app.add(Link::new("Музыка","https://audio.example/"),false);
            app.select(1);
            app.sync_motion(1280,790,false);
        }
        if mode == 30 {
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.prefs.v[5] = 1;
            app.prefs.v[6] = 2;
            app.open_panel(GENERAL);
            app.filter = "переезд".into();
            app.sync_motion(1280, 790, false);
        }
        // Export the actual native scene at its real layout width. Never feed the
        // exporter a user's profile, screenshot or service-page contents.
        let (width,height) = match mode {
            31 | 32 => (1600,900),
            55..=63 | 65..=69 | 72..=78 | 82..=89 | 91..=92 | 94..=98 => (1176,766),
            79..=81 | 90 | 93 => (660,510),
            70 => (660,510),
            71 => (1866,766),
            64 => (660,510),
            33 | 34 | 43 | 45 | 47 => (628,710),
            _ => (1280,790),
        };
        if (31..=36).contains(&mode) {
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.prefs.v[5] = usize::from(matches!(mode,32 | 34 | 35));
            app.prefs.v[6] = 2;
            app.prefs.v[service::OVERLAY_PREF] = usize::from(mode == 36);
            if mode == 36 {
                // Use the native start page behind the sheet, without personal tiles.
                app.prefs.pins.clear();
            }
            app.open_panel(if mode == 34 { LOOK } else { GENERAL });
            if mode == 35 {app.filter = "закладок".into();}
            app.sync_motion(width,height,false);
        }
        if matches!(mode, 37 | 39) {
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.prefs.v[5] = 1;
            app.prefs.v[6] = 2;
            app.prefs.bookmark_tree = bookmark_import::plan(
                include_bytes!("../tests/fixtures/continuity/nested-bookmarks.html"),
                &[],
                &[],
            )
            .expect("synthetic bookmark export")
            .entries;
            app.open_panel(BOOK);
            if mode == 37 {
                app.bookmark_dir = vec![("Инженерия & дизайн".into(), 0)];
            }
            app.sync_motion(width, height, false);
        }
        if mode == 38 {
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.prefs.v[5] = 1;
            app.prefs.v[6] = 2;
            app.open_panel(GENERAL);
            app.filter = "предыдущую сессию".into();
            app.sync_motion(width, height, false);
        }
        // Use the same App and Scene as Windows and only synthetic local data.
        if mode == 40 || mode == 41 {
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.prefs.v[5] = 1;
            app.prefs.v[6] = 2;
            app.tabs[0].link = Link::new("Документация", "https://docs.example/");
            if mode == 40 {
                use bookmark_tree::Entry::{Bookmark, Folder};
                app.prefs.bookmark_tree = vec![
                    Folder { name: "Работа".into(), children: vec![] },
                    Folder { name: "Личное".into(), children: vec![] },
                    Bookmark(Link::new("Справочник", "https://docs.example/reference")),
                    Bookmark(Link::new("Цвет и контраст", "https://design.example/contrast")),
                    Bookmark(Link::new("Идеи для чтения", "https://reading.example/week")),
                ];
                app.open_panel(BOOK);
                let mut model = bookmark_manager::Organizer::new(
                    bookmark_manager::Snapshot::from(&app.prefs), vec![]);
                model.selected = vec![
                    bookmark_manager::Source::Tree(vec![], 2),
                    bookmark_manager::Source::Tree(vec![], 3),
                ];
                app.organizer = Some(model);
            } else {
                for (label, url, muted) in [
                    ("Радио студии", "https://radio.example/live", false),
                    ("Обзор недели", "https://video.example/watch", true),
                ] {
                    app.add(Link::new(label, url), false);
                    let t = app.tabs.last_mut().unwrap();
                    t.live = true; t.playing = true; t.muted = muted;
                }
                app.open_panel(TABS); app.finder_toggle();
            }
            app.sync_motion(width, height, false);
        }
        if mode == 42 || mode == 43 {
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.prefs.v[5] = usize::from(mode == 42);
            app.prefs.v[6] = 2;
            app.open_panel(GENERAL);
            app.filter = "переезд".into();
            app.sync_motion(width, height, false);
        }
        if mode == 44 || mode == 45 {
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.prefs.v[5] = usize::from(mode == 44);
            app.prefs.v[6] = 2;
            app.prefs.history = vec![Link::new("Графика: галерея", "https://archive.example/graphics")];
            app.prefs.bookmark_tree = vec![bookmark_tree::Entry::Folder {
                name: "Ссылки студии".into(),
                children: vec![bookmark_tree::Entry::Bookmark(Link::new("Графика и цвет", "https://design.example/color"))],
            }];
            app.prefs.pins = vec![Link::new("Графика: инструменты", "https://tools.example/shape")];
            app.library.add(Link::new("Печатная графика", "https://reading.example/contrast")).unwrap();
            let mut saved = Tab::new(1000, 100);
            saved.link = Link::new("Доска проекта", "https://work.example/board");
            app.library.save_set("Графика для проекта", &[saved], 0, None).unwrap();
            app.add(Link::new("Графика: справочник", "https://docs.example/reference"), false);
            app.suggest(suggestions::Field::Address, "графика");
            app.suggestions.selected = Some(0);
            app.sync_motion(width, height, false);
        }
        if mode == 46 || mode == 47 {
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.prefs.v[5] = usize::from(mode == 46);
            app.prefs.v[6] = 2;
            app.open_panel(SMART);
            if mode == 46 {
                assert!(app.toggle_game_mode());
            } else {
                app.filter = "режим для игр".into();
            }
            app.sync_motion(width, height, false);
        }
        if mode == 48 {
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.prefs.v[5] = 1;
            app.prefs.v[6] = 2;
            app.prefs.v[translate::PREF] = 1;
            app.open_panel(SITES);
            app.filter = "сервис перевода".into();
            app.sync_motion(width, height, false);
        }
        if mode == 49 || mode == 50 {
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.prefs.v[5] = usize::from(mode == 50);
            app.tabs[0].link = Link::new("Проект студии", "https://studio.example/project");
            app.prefs.pins = vec![
                Link::new("Доска проекта", "https://board.example/work"),
                Link::new("Справочник", "https://docs.example/index"),
                Link::new("Почта студии", "https://mail.example/"),
                Link::new("Портфолио", "https://studio.example/work"),
            ];
            app.address_focus = true;
            app.address_shortcuts("https://studio.example/project");
            app.suggestions.selected = Some(0);
            app.sync_motion(width, height, false);
        }
        if mode == 51 || mode == 52 {
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.prefs.v[5] = usize::from(mode == 52);
            app.prefs.v[7] = 1;
            app.add(Link::new("Документация", "https://docs.example/guide"), true);
            app.add(Link::new("Материалы", "https://design.example/assets"), false);
            app.library.save_set("Проект студии", &app.tabs, app.at, None).unwrap();
            app.open_panel(SETS);
            app.sync_motion(width, height, false);
        }
        if mode == 53 || mode == 54 {
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.prefs.v[5] = usize::from(mode == 54);
            app.prefs.v[7] = 1;
            app.prefs.v[VERTICAL] = usize::from(mode == 54);
            app.tabs[0].link = Link::new("Доска", "https://board.example/");
            app.add(Link::new("Документация", "https://docs.example/guide"), true);
            app.add(Link::new("Видеотека", "https://video.example/"), false);
            let a = app.create_group(app.tabs[0].id, "Студия").unwrap();
            app.move_to_group(app.tabs[1].id, Some(a)).unwrap();
            app.create_group(app.tabs[2].id, "Обучение").unwrap();
            app.sync_motion(width, height, false);
        }
        if (55..=57).contains(&mode) {
            let light = mode == 56;
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.prefs.v[5] = usize::from(light);
            app.prefs.v[6] = if light { 2 } else { 3 };
            app.prefs.v[7] = usize::from(light);
            app.prefs.v[40] = if light { 2 } else { 0 };
            app.add(service::service_link(SHIELD).unwrap(), false);
            app.add(service::service_link(SETS).unwrap(), false);
            app.add(service::service_link(ABOUT).unwrap(), false);
            app.add(Link::new("Новая вкладка", ""), true);
            if mode == 57 {
                app.tabs[4].link = Link::new("Материалы", "https://studio.example/work");
                app.address_focus = true;
            } else {
                app.finder_focus = true;
            }
            app.sync_motion(width, height, false);
        }
        if (58..=66).contains(&mode) {
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.prefs.v[5] = usize::from(matches!(mode, 59 | 61 | 63 | 65 | 66));
            app.prefs.v[6] = 3;
            app.add(Link::new("Материалы", "https://studio.example/"), true);
            match mode {
                58 | 59 | 64 => app.open_panel(GENERAL),
                60 | 61 => app.open_panel(LOOK),
                66 => app.open_panel(SITES),
                65 => {
                    app.open_panel(GENERAL);
                    app.filter = "закладки".into();
                    app.setting_pick = Some(0);
                    app.finder_focus = true;
                }
                _ => { app.add(Link::new("Новая вкладка", ""), true); }
            }
            app.sync_motion(width, height, false);
        }
        if (67..=71).contains(&mode) {
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.prefs.v[5] = usize::from(mode == 68);
            app.prefs.v[6] = 3;
            app.prefs.v[7] = usize::from(mode == 70);
            let url = "https://github.com/ABambony/noivard-browser/releases/tag/v0.8.9";
            let title = "Release NOIVARD Browser 0.8.9 · Windows x64 · ABambony/noivard-browser";
            let t = &mut app.tabs[0];
            t.link = Link::new(title, url);
            t.live = true;
            app.address_title = Some((t.id, t.link.clone()));
            app.address_focus = mode == 69;
            app.sync_motion(width, height, false);
        }
        if (72..=78).contains(&mode) {
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.prefs.v[5] = usize::from(matches!(mode, 72 | 75 | 78));
            app.prefs.v[6] = 3;
            app.tabs[0].link = Link::new("Страница примера", "https://news.example/articles");
            app.tabs[0].live = true;
            app.address_title = Some((app.tab().id, app.tab().link.clone()));
            if matches!(mode, 73 | 74 | 77 | 78) { app.tab_blocked = 12; }
            app.address_focus = mode == 77;
            if mode == 72 { app.open_panel(EXTENSIONS); }
            app.sync_motion(width, height, false);
        }
        if (79..=84).contains(&mode) {
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.prefs.v[5] = usize::from(matches!(mode, 79 | 83));
            app.prefs.v[6] = 3;
            app.prefs.v[10] = usize::from((79..=81).contains(&mode));
            app.set_utility_mode(match mode { 79 => 1, 82 => 0, _ => 2 });
            app.utility_revealed = mode == 81;
            if mode == 83 {
                app.open_panel(LOOK);
                app.filter = "Боковая панель инструментов".into();
            }
            app.sync_motion(width, height, false);
        }
        if (85..=87).contains(&mode) {
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.prefs.v[5] = usize::from(mode == 86);
            app.prefs.v[6] = 3;
            app.add(Link::new("Документация", "https://developer.example/guide"), true);
            let work = app.tab().id;
            app.create_group(work, "Проект").unwrap();
            app.open_child(work, Link::new("Задачи", "https://work.example/board"), false);
            app.add(Link::new("Книги", "https://reading.example"), false);
            let reading = app.tabs[3].id;
            app.create_group(reading, "Чтение").unwrap();
            if mode == 86 { app.switch_group(None); }
            if mode == 87 { app.tabs[app.at].live = true; app.tabs[app.at].can_back = true; }
            app.fit_tabs(width, height);
            app.sync_motion(width, height, false);
        }
        if (88..=90).contains(&mode) {
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.prefs.v[5] = usize::from(mode == 89);
            app.prefs.v[6] = 3;
            app.prefs.v[7] = usize::from(mode == 90);
            app.prefs.v[DOMAIN_ROOT_CLICK] = 1;
            let url = "https://developer.example:8443/guides/smartbox";
            app.tabs[0].link = Link::new("Настройка адресной строки", url);
            app.tabs[0].live = true;
            app.address_title = Some((app.tab().id, app.tab().link.clone()));
            app.address_focus = mode == 90;
            if mode == 89 {
                app.open_panel(LOOK);
                app.filter = "нажатию на домен".into();
            }
            app.fit_tabs(width, height);
            app.sync_motion(width, height, false);
        }
        if (91..=95).contains(&mode) {
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.prefs.v[5] = usize::from(mode == 92);
            app.prefs.v[6] = 3;
            app.prefs.v[7] = usize::from(mode == 93);
            app.tabs[0].link = Link::new("Панель сайта", "https://app.example:8443/account");
            app.tabs[0].live = true;
            app.tab_blocked = 6;
            app.address_title = Some((app.tab().id, app.tab().link.clone()));
            app.fit_tabs(width, height);
            app.sync_motion(width, height, false);
        }
        if mode >= 96 {
            app = App::new(Prefs::default(), false, PathBuf::new());
            app.prefs.v[5] = usize::from(mode == 97);
            app.prefs.v[6] = studio_theme::TRICOLOR;
            if mode == 98 {
                app.open_panel(LOOK);
            }
            app.fit_tabs(width, height);
            app.sync_motion(width, height, false);
        }
        let mut out = format!("<svg xmlns='http://www.w3.org/2000/svg' width='{width}' height='{height}'>");
        let scene = render(&app, width, height);
        append_scene_items(&mut out, scene.list, &app, 0);
        let address = if mode == 44 || mode == 45 {
            "графика"
        } else if app.tab().link.url.is_empty() {
            "Поиск или адрес сайта"
        } else {
            &app.tab().link.url
        };
        if scene.address_readout.is_none() {
        let ([ax, ay, aw, ah], _, address_ink) = scene.input.unwrap();
        out+=&format!("<defs><clipPath id='nativeaddress'><rect x='{ax}' y='{ay}' width='{aw}' height='{ah}'/></clipPath></defs><text clip-path='url(#nativeaddress)' x='{ax}' y='{}' fill='#{address_ink:06x}' font-family='Segoe UI Variable Text, Segoe UI, sans-serif' font-size='14'>{address}</text>",ay+ah/2+4);
        }
        if let Some(([x, y, w, h], _, _)) = scene.field {
            let cue = if !app.filter.is_empty() {
                &app.filter
            } else { match app.page {
                Some(GENERAL..=ABOUT) => "Найти настройку",
                Some(READING) => "Поиск по списку",
                Some(SETS) => "Название набора",
                Some(RULES) => "Домен или URL",
                None => "Найти в Google или ввести адрес",
                _ => "Поиск",
            }};
            let ink = if app.filter.is_empty() {crate::studio_theme::for_app(&app).soft} else {crate::studio_theme::for_app(&app).text};
            out+=&format!("<defs><clipPath id='nativefield'><rect x='{x}' y='{y}' width='{w}' height='{h}'/></clipPath></defs><text clip-path='url(#nativefield)' x='{x}' y='{}' font-size='14' font-family='Segoe UI Variable Text, Segoe UI, sans-serif' fill='#{ink:06x}'>{cue}</text>",y+h/2+5)
        }
        if matches!(mode, 62 | 63 | 73..=78 | 84 | 86..=88 | 91..=95) {
            // Native menu data, row sizes and painted states; sample local
            // browsing state, not a screenshot of a live Windows WebView.
            let (menu, trigger) = if mode >= 91 {
                let scope = site_controls::Scope::current(&app).unwrap();
                let view = shield_peek::view(&app, false, 6).unwrap();
                let native_permissions = mode != 93;
                let mut root = shield_peek::rows(&app, Some(&view), &[], Some((&scope, native_permissions)));
                let rows = match mode {
                    91 | 93 => root,
                    92 => root.pop().unwrap().children,
                    _ => {
                        let mut practice = site_controls::PermissionStates::new();
                        practice.insert(site_controls::Permission::Camera as i32, 2).unwrap();
                        let rows = practice.rows(&app, &scope);
                        if mode == 95 { rows.into_iter().find(|r| r.label == "Камера").unwrap().children } else { rows }
                    }
                };
                (rows, Act::Do(26))
            } else if matches!(mode, 73 | 74 | 77 | 78) {
                let view = shield_peek::view(&app, false, 12).unwrap();
                let report = [privacy::BlockedHost {
                    host: "metrics.example".into(), count: 12, kinds: vec![("Скрипты", 12)],
                }];
                let mut rows = shield_peek::rows(&app, Some(&view), &report, None);
                if mode == 74 {
                    rows = rows.pop().unwrap().children;
                }
                (rows, Act::Do(26))
            } else if matches!(mode, 75 | 88) {
                (page_menu::rows(&app, true), Act::Do(46))
            } else if mode == 86 {
                (tab_groups::chooser(&app), Act::GroupsMenu)
            } else if mode == 87 {
                let target = tab_history::Target::current(&app, tab_history::Direction::Back).unwrap();
                let response = serde_json::json!({"currentIndex":2,"entries":[
                    {"id":15,"title":"Обзор проекта","url":"https://work.example/overview"},
                    {"id":19,"title":"Материалы команды","url":"https://portal.example/materials"},
                    {"id":20,"title":"Документация","url":"https://developer.example/guide"}
                ]}).to_string();
                (tab_history::Snapshot::parse(&response, &target).unwrap().menu(target.direction), Act::Back)
            } else if mode == 84 {
                let branch = crate::browser_menu::rows(&app).into_iter()
                    .find(|r| r.label == "Боковая панель").unwrap();
                (std::iter::once(crate::browser_menu::Row::back()).chain(branch.children).collect(), Act::Do(21))
            } else {
                (crate::browser_menu::rows(&app), Act::Do(21))
            };
            let [x, y, w, h] = scene.hits.iter().find(|(_, action)| *action == trigger).unwrap().0;
            let mw = if menu.first().is_some_and(|r|r.is_site_header()) { crate::browser_menu::SITE_WIDTH }
                else { crate::browser_menu::WIDTH };
            let (pad, edge) = (crate::browser_menu::PAD, crate::browser_menu::EDGE);
            let left = if matches!(trigger, Act::Do(26) | Act::GroupsMenu | Act::Back | Act::Forward) {
                crate::browser_menu::centered_anchor(x, x + w, mw).clamp(0, (width - mw).max(0))
            } else { x + w - mw + pad };
            let top = y + h + crate::browser_menu::GAP - pad;
            let mh = crate::browser_menu::total(&menu);
            let mut deck = Vec::new();
            let p = crate::studio_theme::for_app(&app);
            crate::browser_menu::frame(&mut deck, [left + pad, top + pad, mw - 2 * pad, mh - 2 * pad], p);
            let mut y = top + edge;
            for row in &menu {
                crate::browser_menu::paint_row(&mut deck, [left + edge, y, mw - 2 * edge, row.height()], row, p, 0.);
                y += row.height();
            }
            append_scene_items(&mut out, deck, &app, 10_000);
        }
        out += "</svg>";
        fs::write(format!("view{mode}.svg"), out).unwrap()
    }
}

fn append_scene_items(out: &mut String, items: Vec<Item>, app: &App, offset: usize) {
    for (seq, item) in items.into_iter().enumerate() {
            let seq = seq + offset;
            let settings_text = matches!(item, Item::SettingsText(..));
            *out+=&match item{
 Item::Clip([x,y,w,h])=>format!("<defs><clipPath id='rows{seq}'><rect x='{x}' y='{y}' width='{w}' height='{h}'/></clipPath></defs><g clip-path='url(#rows{seq})'>"),
 Item::EndClip=>"</g>".into(),
 Item::Backdrop([x,y,w,h],theme,light,style,path,_) => if style == 0 && path.is_empty() {
    let [top, mid, bottom] = crate::studio_theme::start_stops(light, theme);
    let mut fabric = format!("<defs><linearGradient id='fabric{seq}' x1='0' y1='0' x2='0' y2='1' gradientUnits='objectBoundingBox'><stop offset='0%' stop-color='#{top:06x}'/><stop offset='50%' stop-color='#{mid:06x}'/><stop offset='100%' stop-color='#{bottom:06x}'/></linearGradient></defs><rect x='{x}' y='{y}' width='{w}' height='{h}' fill='url(#fabric{seq})'/>");
    for (i, pool) in crate::studio_theme::start_pools(light, theme).into_iter().enumerate() {
        use std::fmt::Write;
        let _ = write!(fabric, "<defs><radialGradient id='pool{seq}-{i}' cx='{}' cy='{}' r='{}'><stop offset='0' stop-color='#{:06x}' stop-opacity='{}'/><stop offset='1' stop-color='#{:06x}' stop-opacity='0'/></radialGradient></defs><rect x='{x}' y='{y}' width='{w}' height='{h}' fill='url(#pool{seq}-{i})'/>",pool.x,pool.y,pool.radius,pool.color,pool.strength,pool.color);
    }
    fabric
 } else {
    format!("<rect x='{x}' y='{y}' width='{w}' height='{h}' fill='#{:06x}'/>", crate::studio_theme::for_mode(light,theme,app.private).bg)
 },
 Item::Image([x,y,w,h],name)=>format!("<image x='{x}' y='{y}' width='{w}' height='{h}' preserveAspectRatio='none' href='assets/{name}.png'/>"),
 Item::Box([x,y,w,h],r,c)=>format!("<rect x='{x}' y='{y}' width='{w}' height='{h}' rx='{r}' fill='#{c:06x}'/>"),
 Item::Text([x,y,w,h],s,z,b,c,m)|Item::SettingsText([x,y,w,h],s,z,b,c,m)=>format!("<defs><clipPath id='label{seq}'><rect x='{x}' y='{y}' width='{w}' height='{h}'/></clipPath></defs><text clip-path='url(#label{seq})' x='{}' y='{}' text-anchor='{}' font-family='{face}, Segoe UI, sans-serif' font-weight='{b}' font-size='{z}' fill='#{c:06x}'>{}</text>",if m{x+w/2}else{x},y+h/2+z/3,if m{"middle"}else{"start"},s.replace('&',"&amp;").replace('<',"&lt;"),face=if settings_text { crate::typography::CLASSIC } else { crate::typography::Cut::for_dip(z).preferred() }),
 Item::Glyph([x,y,w,h],icon,c)=>{
    use icons::Segment::*;
    let mut path=String::new();
    for &seg in icon {path+=&match seg {
        M(a,b)=>format!("M{a} {b}"),L(a,b)=>format!("L{a} {b}"),
        C(a,b,c,d,e,f)=>format!("C{a} {b} {c} {d} {e} {f}"), Z=>"Z".into()
    }}
    format!("<svg x='{x}' y='{y}' width='{w}' height='{h}' viewBox='0 0 24 24'><path d='{path}' fill='none' stroke='#{c:06x}' stroke-width='1.9' stroke-linecap='round' stroke-linejoin='round'/></svg>")
 }
 }
        }
}
