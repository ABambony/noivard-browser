pub fn preview() {
    let mut app = App::new(Prefs::default(), false, PathBuf::new());
    for mode in [0, 1, 2, 3, 4, 5, 6] {
        if mode==5{
            use downloads::State::*;
            for (i,(name,state)) in [("NOIVARD-Setup.exe",Running),("Архив фотографий.zip",Paused),("Отчёт.pdf",Done),("Обои.jpg",Error(14))].into_iter().enumerate(){
                let mut e=downloads::Entry::new(0,name.into());
                e.update(state,i==1,5242880,12582912);
                app.downloads.push(e);
            }
        }
        if mode==6{app.suggest("g")}
        app.prefs.v[6]=match mode{3=>0,4=>1,_=>2};
        app.page = match mode {
            1 => Some(0),
            2 => Some(2),
            5=>Some(DOWNLOADS),
            _ => None,
        };
        let mut out =
            String::from("<svg xmlns='http://www.w3.org/2000/svg' width='1280' height='790'>");
        for item in render(&app, 1280, 790).list {
            out+=&match item{
 Item::Image([x,y,w,h],name)=>format!("<image x='{x}' y='{y}' width='{w}' height='{h}' preserveAspectRatio='none' href='assets/{name}.png'/>"),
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
        out+="<text x='184' y='64' fill='#9797a1' font-family='Arial' font-size='13'>Поиск или адрес сайта</text>";
        if app.home() {
            out+="<text x='375' y='406' font-size='16' font-family='Arial' fill='#a4abbd'>Найти в Google или ввести адрес</text>"
        }
        out += "</svg>";
        fs::write(format!("view{mode}.svg"), out).unwrap()
    }
}
