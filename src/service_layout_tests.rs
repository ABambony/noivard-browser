use super::*;

fn app() -> App {
    App::new(Prefs::default(), false, PathBuf::new())
}
fn contained([x, y, w, h]: R, [bx, by, bw, bh]: R) -> bool {
    w > 0 && h > 0 && x >= bx && y >= by && x + w <= bx + bw && y + h <= by + bh
}
#[test]
fn native_sheet_leaves_content_visible_and_targets_match_paint() {
    for (w, h) in [(660, 510), (900, 600), (1280, 790), (1920, 1080)] {
        for vertical in [0, 1] {
            for page in [
                GENERAL, SMART, BOOK, HIST, READING, SETS, RULES, TABS, SHIELD,
            ] {
                let mut a = app();
                a.prefs.v[VERTICAL] = vertical;
                a.prefs.v[service::OVERLAY_PREF] = 1;
                a.open_panel(page);
                let s = render(&a, w, h);
                let bounds = s.service_window.unwrap();
                let [x, y, sw, sh] = bounds;
                assert!(x > a.rail(w) && y > a.top() && x + sw < w && y + sh < h);
                assert!(!s.service_items.is_empty());
                assert!(s.start_search.is_none());
                if let Some((r, _, _)) = s.field {
                    assert!(contained(r, bounds), "{page}: {r:?}");
                }
                if let Some(bar) = s.bar {
                    assert!(contained(bar.track, bounds));
                }
                let r = s
                    .hits
                    .iter()
                    .find(|(r, act)| *act == Act::Dismiss && contained(*r, bounds))
                    .unwrap()
                    .0;
                assert_eq!(
                    s.hits[s.hit(r[0] + r[2] / 2, r[1] + r[3] / 2) as usize].1,
                    Act::Dismiss
                );
                assert!(!s
                    .hits
                    .iter()
                    .any(|(_, act)| matches!(act, Act::Open(ADD, _))));
                assert!(s.list[..s.service_items.start]
                    .iter()
                    .any(|i| matches!(i, Item::Backdrop(..))));
            }
        }
    }
}
#[test]
fn tab_layout_keeps_real_rail_and_site_label_intact() {
    let mut a = app();
    a.prefs.v[VERTICAL] = 1;
    a.add(Link::new("Сайт", "https://example.org"), true);
    a.open_panel(HIST);
    let s = render(&a, 1280, 790);
    assert!(s.service_window.is_none() && s.service_items.is_empty());
    assert!(a.rail(1280) > 0);
    assert!(s.hits.iter().any(|(_, action)| *action == Act::Tab(1)));
    let field = s.field.unwrap().0;
    assert!(field[0] > a.rail(1280));
    a.select(1);
    a.prefs.v[VERTICAL] = 0;
    a.prefs.v[service::OVERLAY_PREF] = 1;
    a.open_panel(HIST);
    let s = render(&a, 1280, 790);
    assert!(s.list[..s.header.0]
        .iter()
        .any(|i| matches!(i,Item::Text(_,label,..) if label=="Сайт")));
}
#[test]
fn split_owner_keeps_both_panes_and_bounds_the_sheet_at_small_sizes() {
    let mut a = app();
    a.tabs[0].live = true;
    a.tabs[0].link = Link::new("Первая", "https://example.com");
    a.add(Link::new("Вторая", "https://example.org"), true);
    a.tabs[1].live = true;
    a.split = Some([a.tabs[0].id, a.tabs[1].id]);
    a.prefs.v[service::OVERLAY_PREF] = 1;
    a.open_panel(GENERAL);
    for w in [660, 1180, 1920] {
        let s = render(&a, w, 650);
        assert_eq!(a.pair(), a.split);
        let b = s.service_window.unwrap();
        assert!(b[1] > a.top() + workspace::BAR);
        assert!(b[0] > 0 && b[0] + b[2] < w);
        if w == 1920 {
            assert!(b[0] > a.divider(w));
        }
        assert!(contained(s.field.unwrap().0, b));
    }
}
