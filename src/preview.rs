pub fn preview() {
    let mut app = App::new(Prefs::default(), false, PathBuf::new());
    for mode in [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11] {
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
        if mode == 6 {
            app.suggest(suggestions::Field::Address, "g");
        }
        let mut out =
            String::from("<svg xmlns='http://www.w3.org/2000/svg' width='1280' height='790'>");
        let scene = render(&app, 1280, 790);
        for item in scene.list {
            out+=&match item{
 Item::Clip([x,y,w,h])=>format!("<defs><clipPath id='rows'><rect x='{x}' y='{y}' width='{w}' height='{h}'/></clipPath></defs><g clip-path='url(#rows)'>"),
 Item::EndClip=>"</g>".into(),
 Item::Backdrop([x,y,w,h],theme,light,..)=>format!("<rect x='{x}' y='{y}' width='{w}' height='{h}' fill='{}'/>", if light{"#edf0fa"}else{["#102539","#2b191a","#191b2b","#161720"][theme]}),
 Item::Image([x,y,w,h],name)=>format!("<image x='{x}' y='{y}' width='{w}' height='{h}' preserveAspectRatio='none' href='assets/{name}.png'/>"),
 Item::TabFace([x,y,w,h],c)=>format!("<rect x='{x}' y='{y}' width='{w}' height='{h}' rx='11' fill='#{c:06x}'/>"),
 Item::Box([x,y,w,h],r,c)=>format!("<rect x='{x}' y='{y}' width='{w}' height='{h}' rx='{r}' fill='#{c:06x}'/>"),
 Item::Text([x,y,w,h],s,z,b,c,m)=>format!("<text x='{}' y='{}' text-anchor='{}' font-family='Arial' font-weight='{b}' font-size='{z}' fill='#{c:06x}'>{}</text>",if m{x+w/2}else{x},y+h/2+z/3,if m{"middle"}else{"start"},s.replace('&',"&amp;").replace('<',"&lt;")),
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
        let address = if app.tab().link.url.is_empty() {
            "Поиск или адрес сайта"
        } else {
            &app.tab().link.url
        };
        let [ax,ay,_,ah]=scene.input.unwrap().0;
        out+=&format!("<text x='{ax}' y='{}' fill='#9797a1' font-family='Arial' font-size='13'>{address}</text>",ay+ah/2+4);
        if let Some(([x, y, _, _], _, _)) = scene.field {
            let cue = match app.page {
                Some(READING) => "Поиск по списку",
                Some(SETS) => "Название набора",
                Some(RULES) => "Домен или URL",
                None => "Найти в Google или ввести адрес",
                _ => "Поиск",
            };
            out+=&format!("<text x='{x}' y='{}' font-size='14' font-family='Arial' fill='#a4abbd'>{cue}</text>",y+16)
        }
        out += "</svg>";
        fs::write(format!("view{mode}.svg"), out).unwrap()
    }
}
