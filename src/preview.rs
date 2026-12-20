pub fn preview() {
    let mut app = App::new(Prefs::default(), false, PathBuf::new());
    for mode in [0, 1, 2] {
        app.page = match mode {
            1 => Some(0),
            2 => Some(2),
            _ => None,
        };
        let mut out =
            String::from("<svg xmlns='http://www.w3.org/2000/svg' width='1280' height='790'>");
        for item in render(&app, 1280, 790).list {
            out+=&match item{
 Item::Box([x,y,w,h],r,c)=>format!("<rect x='{x}' y='{y}' width='{w}' height='{h}' rx='{r}' fill='#{c:06x}'/>"),
 Item::Text([x,y,w,h],s,z,b,c,m)=>format!("<text x='{}' y='{}' text-anchor='{}' font-family='Arial' font-weight='{b}' font-size='{z}' fill='#{c:06x}'>{}</text>",if m{x+w/2}else{x},y+h/2+z/3,if m{"middle"}else{"start"},s.replace('&',"&amp;").replace('<',"&lt;")),
 Item::Line(p,w,c)=>format!("<polyline fill='none' stroke='#{c:06x}' stroke-width='{w}' points='{}'/>",pts(p)),
 Item::Poly(p,c)=>format!("<polygon fill='#{c:06x}' points='{}'/>",pts(p))
 }
        }
        out+="<text x='164' y='54' fill='#9db3bd' font-family='Arial' font-size='13'>Поиск или адрес сайта</text>";
        if mode == 0 {
            out+="<text x='400' y='391' font-size='14' font-family='Arial' fill='#a4abbd'>Поиск в Google или адрес сайта</text>"
        }
        out += "</svg>";
        fs::write(format!("view{mode}.svg"), out).unwrap()
    }
}
fn pts(p: Vec<(i32, i32)>) -> String {
    p.into_iter().map(|(x, y)| format!("{x},{y} ")).collect()
}
