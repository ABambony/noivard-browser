//! Preview exact full-address duplicates in this window; no form inspection.
use super::*;
use std::collections::{HashMap, HashSet};

pub(crate) const MAX_ROWS: usize = 400;
#[derive(Clone, Debug)]
pub(crate) struct Candidate {
    pub(crate) id: usize,
    pub(crate) position: usize,
    pub(crate) url: String,
    pub(crate) title: String,
}
pub(crate) struct Review {
    pub(crate) context: usize,
    pub(crate) rows: Vec<Candidate>,
    pub(crate) more: bool,
}
pub(crate) struct Selection {
    pub(crate) context: usize,
    pub(crate) rows: Vec<Candidate>,
}
impl Review {
    pub(crate) fn select(self, selected: &[usize]) -> Selection {
        let indices: HashSet<_> = selected.iter().copied().collect();
        Selection {
            context: self.context,
            rows: self
                .rows
                .into_iter()
                .enumerate()
                .filter_map(|(i, row)| indices.contains(&i).then_some(row))
                .collect(),
        }
    }
}
impl App {
    fn protects_duplicate(&self, context: usize, t: &Tab, transferring: &HashSet<usize>) -> bool {
        t.id == context
            || t.id == self.tab().id
            || t.pinned
            || t.playing
            || self.split.is_some_and(|ids| ids.contains(&t.id))
            || transferring.contains(&t.id)
    }
    fn active_transfer_tabs(&self) -> HashSet<usize> {
        self.downloads
            .iter()
            .filter(|d| d.active())
            .map(|d| d.tab)
            .collect()
    }
    pub(crate) fn duplicate_review(&self, context: usize) -> Review {
        let mut r = Review {
            context,
            rows: Vec::new(),
            more: false,
        };
        let transferring = self.active_transfer_tabs();
        let protected = |t: &Tab| self.protects_duplicate(context, t, &transferring);
        let mut seen = self
            .tabs
            .iter()
            .filter(|t| protected(t))
            .map(|t| t.link.url.as_str())
            .collect::<HashSet<_>>();
        for (position, t) in self.tabs.iter().enumerate() {
            if protected(t) || !web(&t.link.url) || seen.insert(&t.link.url) {
                continue;
            }
            if r.rows.len() == MAX_ROWS {
                r.more = true;
                break;
            }
            r.rows.push(Candidate {
                id: t.id,
                position,
                url: t.link.url.clone(),
                title: t.link.label.clone(),
            });
        }
        r
    }
    pub(crate) fn checked_duplicate_indices(&self, selected: &Selection) -> Option<Vec<usize>> {
        let desired: HashMap<_, _> = selected
            .rows
            .iter()
            .map(|r| (r.id, r.url.as_str()))
            .collect();
        if desired.len() != selected.rows.len()
            || !self.tabs.iter().any(|t| t.id == selected.context)
        {
            return None;
        }
        let transferring = self.active_transfer_tabs();
        let mut remaining = HashSet::new();
        let mut indices = Vec::with_capacity(selected.rows.len());
        for (i, t) in self.tabs.iter().enumerate() {
            if let Some(url) = desired.get(&t.id) {
                if t.link.url != *url
                    || !web(url)
                    || self.protects_duplicate(selected.context, t, &transferring)
                {
                    return None;
                }
                indices.push(i);
            } else {
                remaining.insert(t.link.url.as_str());
            }
        }
        // Keep at least one still-open copy of every checked full address,
        // even if the originally retained tab was closed or navigated.
        (indices.len() == desired.len() && desired.values().all(|url| remaining.contains(url)))
            .then_some(indices)
    }
    pub(crate) fn has_duplicates(&self, context: usize) -> bool {
        let transferring = self.active_transfer_tabs();
        let protected = |t: &Tab| self.protects_duplicate(context, t, &transferring);
        let mut seen = self
            .tabs
            .iter()
            .filter(|t| protected(t))
            .map(|t| t.link.url.as_str())
            .collect::<HashSet<_>>();
        self.tabs
            .iter()
            .any(|t| !protected(t) && web(&t.link.url) && !seen.insert(&t.link.url))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app() -> App {
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        for (i, url) in [
            "https://other.test/",
            "https://same.test/#one",
            "https://same.test/#one",
            "https://same.test/#one",
            "https://same.test/#two",
            "https://same.test/#two",
            "https://same.test/#two",
            "https://same.test/",
        ]
        .into_iter()
        .enumerate()
        {
            let l = Link::new(&format!("«{i}»"), url);
            if i == 0 {
                a.tabs[0].link = l;
            } else {
                a.add(l, false);
            }
        }
        a
    }
    #[test]
    fn exact_url_keeps_active_context_and_unticked_rows_after_reorder() {
        let mut a = app();
        a.select(2);
        let context = a.tabs[1].id;
        let active = a.tab().id;
        let target = a.tabs[5].id;
        let unchecked = a.tabs[6].id;
        let review = a.duplicate_review(context);
        assert_eq!(
            review.rows.iter().map(|r| r.position).collect::<Vec<_>>(),
            [3, 5, 6]
        );
        let selected = review.select(&[1]);
        a.move_tab(5, 4);
        let indexes = a.checked_duplicate_indices(&selected).unwrap();
        assert_eq!(indexes, vec![4]);
        assert_eq!(a.tabs[indexes[0]].id, target);
        for kept in [active, context, unchecked] {
            assert!(a
                .tabs
                .iter()
                .enumerate()
                .any(|(i, t)| t.id == kept && !indexes.contains(&i)));
        }
    }
    #[test]
    fn every_protection_and_changed_address_invalidates_old_selection_without_closing() {
        for mode in 0..7 {
            let mut a = app();
            let context = a.tabs[1].id;
            let id = a.tabs[3].id;
            let r = a.duplicate_review(context);
            let index = r.rows.iter().position(|t| t.id == id).unwrap();
            let selected = r.select(&[index]);
            match mode {
                0 => a.select(3),
                1 => a.tabs[3].pinned = true,
                2 => a.tabs[3].playing = true,
                3 => a.split = Some([id, a.tabs[2].id]),
                4 => a
                    .downloads
                    .push(downloads::Entry::new(id, "working.zip".into())),
                5 => a.tabs[3].link.url.push_str("-changed"),
                _ => {
                    a.tabs.remove(3);
                }
            }
            assert!(a.checked_duplicate_indices(&selected).is_none());
        }
    }
    #[test]
    fn lost_remaining_copy_or_lost_context_fails_closed() {
        let mut a = app();
        let context = a.tab().id;
        let r = a.duplicate_review(context);
        let s = r.select(&[0, 1]);
        assert!(a.checked_duplicate_indices(&s).is_some());
        a.tabs[1].link.url.push_str("-left");
        assert!(a.checked_duplicate_indices(&s).is_none());
        let mut a = app();
        let r = a.duplicate_review(a.tabs[1].id);
        let s = r.select(&[0]);
        a.tabs.remove(1);
        assert!(a.checked_duplicate_indices(&s).is_none());
    }
    #[test]
    fn row_limit_does_not_silently_select_or_close_hidden_rows() {
        let mut a = app();
        for _ in 0..MAX_ROWS + 1 {
            a.add(Link::new("Same", "https://same.test/#one"), false);
        }
        let r = a.duplicate_review(a.tab().id);
        assert!(r.more);
        assert_eq!(r.rows.len(), MAX_ROWS);
        let chosen = r.select(&[MAX_ROWS]);
        assert!(chosen.rows.is_empty());
        assert_eq!(
            a.checked_duplicate_indices(&chosen).unwrap(),
            Vec::<usize>::new()
        );
    }
}
