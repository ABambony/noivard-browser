pub fn preview() {
    let mut app = App::new(Prefs::default(), false, PathBuf::new());
    for mode in 0..=48 {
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
            app.report = vec![privacy::BlockedHost {
                host: "metrics.example".into(),
                count: 13,
                kinds: vec![("Скрипты", 9), ("Изображения", 4)],
            }];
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
            app.report = vec![
                privacy::BlockedHost { host: "metrics.example".into(), count: 9, kinds: vec![("Запросы", 9)] },
                privacy::BlockedHost { host: "ads.example".into(), count: 4, kinds: vec![("Изображения", 3), ("Скрипты", 1)] },
            ];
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
        let mut out = format!("<svg xmlns='http://www.w3.org/2000/svg' width='{width}' height='{height}'>");
        let scene = render(&app, width, height);
        for (seq, item) in scene.list.into_iter().enumerate() {
            let settings_text = matches!(item, Item::SettingsText(..));
            out+=&match item{
 Item::Clip([x,y,w,h])=>format!("<defs><clipPath id='rows{seq}'><rect x='{x}' y='{y}' width='{w}' height='{h}'/></clipPath></defs><g clip-path='url(#rows{seq})'>"),
 Item::EndClip=>"</g>".into(),
 Item::Backdrop([x,y,w,h],theme,light,..)=>format!("<rect x='{x}' y='{y}' width='{w}' height='{h}' fill='{}'/>", format!("#{:06x}",crate::studio_theme::for_mode(light,theme,app.private).bg)),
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
        let address = if mode == 44 || mode == 45 {
            "графика"
        } else if app.tab().link.url.is_empty() {
            "Поиск или адрес сайта"
        } else {
            &app.tab().link.url
        };
        let ([ax, ay, aw, ah], _, address_ink) = scene.input.unwrap();
        out+=&format!("<defs><clipPath id='nativeaddress'><rect x='{ax}' y='{ay}' width='{aw}' height='{ah}'/></clipPath></defs><text clip-path='url(#nativeaddress)' x='{ax}' y='{}' fill='#{address_ink:06x}' font-family='Segoe UI Variable Text, Segoe UI, sans-serif' font-size='14'>{address}</text>",ay+ah/2+4);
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
        out += "</svg>";
        fs::write(format!("view{mode}.svg"), out).unwrap()
    }
}
