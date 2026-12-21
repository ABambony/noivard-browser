use super::*;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Field {
    #[default]
    Address,
    Start,
}
impl Field {
    pub fn available(self, a: &App) -> bool {
        !a.full
            && match self {
                Self::Address => a.page.is_none(),
                Self::Start => a.home() && !a.customize && !a.tab().crashed,
            }
    }
}

// Prefer a full list below the field; otherwise use the side that fits more
// complete rows. Keep the edit itself outside the suggestion popup.
pub fn fit_rows(below: i32, above: i32, count: usize, chrome: i32, row: i32) -> (usize, bool) {
    let fit = |space: i32| (((space - chrome).max(0) / row) as usize).min(count);
    let (down, up) = (fit(below), fit(above));
    if up > down {
        (up, true)
    } else {
        (down, false)
    }
}
pub struct Suggestion {
    pub link: Link,
    pub tab: Option<usize>,
    pub source: &'static str,
}
#[derive(Default)]
pub struct Suggestions {
    pub field: Field,
    pub list: Vec<Suggestion>,
    pub selected: Option<usize>,
}
impl Suggestions {
    pub fn height(&self) -> i32 {
        if cfg!(windows) || self.list.is_empty() {
            0
        } else {
            12 + self.list.len() as i32 * 46
        }
    }
    pub fn from(&self, field: Field) -> bool {
        !self.list.is_empty() && self.field == field
    }
    pub fn step(&mut self, dir: i32) {
        // Include the unmodified address in the keyboard cycle.
        let n = self.list.len() as i32;
        let next = (self.selected.map_or(n, |i| i as i32) + dir).rem_euclid(n + 1);
        self.selected = (next < n).then_some(next as usize);
    }
}
impl App {
    pub fn suggest(&mut self, field: Field, input: &str) {
        self.suggestions = Suggestions {
            field,
            ..Default::default()
        };
        if !field.available(self) {
            return;
        }
        let query = input.trim().to_lowercase();
        if query.is_empty() || query.len() > 512 {
            return;
        }
        let tabs = self
            .tabs
            .iter()
            .filter(|t| t.id != self.tab().id)
            .map(|t| (&t.link, Some(t.id), "Вкладка"));
        let stars = self.prefs.stars.iter().map(|l| (l, None, "Закладка"));
        let pins = self.prefs.pins.iter().map(|l| (l, None, "Ярлык"));
        let history = self
            .prefs
            .history
            .iter()
            .filter(|_| !self.private && self.prefs.v[14] != 0)
            .map(|l| (l, None, "История"));
        let mut found = Vec::new();
        for (l, tab, source) in tabs.chain(stars).chain(pins).chain(history) {
            let Some(domain) = host(&l.url) else { continue };
            let prefix = domain
                .to_lowercase()
                .trim_start_matches("www.")
                .starts_with(&query);
            if !prefix
                && !l.label.to_lowercase().contains(&query)
                && !l.url.to_lowercase().contains(&query)
            {
                continue;
            }
            found.push((!prefix, l, tab, source));
        }
        found.sort_by_key(|r| r.0);
        for (_, l, tab, source) in found {
            if self.suggestions.list.iter().any(|s| s.link.url == l.url) {
                continue;
            }
            self.suggestions.list.push(Suggestion {
                link: l.clone(),
                tab,
                source,
            });
            if self.suggestions.list.len() == 5 {
                break;
            }
        }
    }
}
