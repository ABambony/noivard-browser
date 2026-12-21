// Exercise actual App input + suggestion model + render hit-map without a
// browser session or an external search provider on the Linux test host.
use super::*;
use crate::suggestions::{Field, Target};
#[cfg(not(windows))]
use crate::ui::{render, Act};

#[test]
fn omnibox_layers_suggest_without_loading_and_deduplicate_an_open_bookmark() {
    let mut a = App::new(Prefs::default(), false, PathBuf::new());
    a.prefs.stars = vec![Link::new(
        "Контур: документ",
        "https://example.org:443/guide",
    )];
    a.add(
        Link::new("Контур: документ", "https://example.org/guide"),
        false,
    );
    let existing = a.tabs[1].id;
    a.library
        .add(Link::new(
            "Контур: чтение",
            "https://reading.example/article",
        ))
        .unwrap();
    let mut stored = Tab::new(1000, 100);
    stored.link = Link::new("Холст", "https://canvas.example/");
    a.library
        .save_set("Контур: проект", &[stored], 0, None)
        .unwrap();
    let reading = a.library.reading[0].id;
    let set = a.library.sets[0].id;
    let selected = a.tab().id;
    let before = a.tabs.iter().map(|t| t.id).collect::<Vec<_>>();
    for field in [Field::Address, Field::Start] {
        a.suggest(field, "контур");
        let l = &a.suggestions.list;
        assert_eq!(
            l.iter()
                .filter(|s| s.link.url.contains("example.org"))
                .count(),
            1
        );
        assert!(l.iter().any(|s| s.target == Target::Tab(existing)));
        assert!(l.iter().any(|s| s.target == Target::Reading(reading)));
        assert!(l.iter().any(|s| s.target == Target::Set(set)));
        assert!(matches!(l.last().map(|s| s.target), Some(Target::Search)));
        assert_eq!(a.tabs.iter().map(|t| t.id).collect::<Vec<_>>(), before);
        assert_eq!(a.tab().id, selected);
        assert!(a.tabs.iter().all(|t| !t.live));
        #[cfg(not(windows))]
        for [w, h] in [[640, 450], [1280, 790]] {
            let s = render(&a, w, h);
            let (r, act) = s
                .hits
                .iter()
                .find(|(_, k)| matches!(k, Act::Suggest(_)))
                .unwrap();
            let [x, y, wr, hr] = *r;
            assert_eq!(s.hits[s.hit(x + wr / 2, y + hr / 2) as usize].1, *act);
        }
    }
}
