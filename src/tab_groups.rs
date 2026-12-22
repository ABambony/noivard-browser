//! Groups own metadata, not WebViews, URLs or tab positions.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

pub type Id = u32;
pub const MAX_GROUPS: usize = 24;
pub const MAX_NAME: usize = 28;
const MAX_MEMBERS: usize = 16384;
const MISSING: &str = "Группа или вкладка больше недоступна";

fn name(text: &str) -> Option<String> {
    let cleaned = clean(text);
    let n = cleaned.trim();
    (!n.is_empty() && n.chars().count() <= MAX_NAME).then(|| n.to_owned())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    names: BTreeMap<Id, String>,
    pub(crate) tabs: BTreeMap<usize, Id>,
}
impl Snapshot {
    pub fn encode(&self, out: &mut String) {
        for (id, n) in &self.names { out.push_str(&format!("G\t{id}\t{n}\n")); }
        for (i, id) in &self.tabs { out.push_str(&format!("M\t{i}\t{id}\n")); }
    }
    pub fn read_row(&mut self, kind: &str, key: &str, value: &str) {
        if kind == "G" && self.names.len() < MAX_GROUPS {
            if let (Ok(id), Some(n)) = (key.parse::<Id>(), name(value)) {
                if id != 0 { self.names.entry(id).or_insert(n); }
            }
        } else if kind == "M" && self.tabs.len() < MAX_MEMBERS {
            if let (Ok(i), Ok(id)) = (key.parse::<usize>(), value.parse::<Id>()) {
                if i < MAX_MEMBERS && id != 0 { self.tabs.entry(i).or_insert(id); }
            }
        }
    }
    pub fn validate(&mut self, len: usize) {
        self.tabs.retain(|i, id| *i < len && self.names.contains_key(id));
        let active: BTreeSet<Id> = self.tabs.values().copied().collect();
        self.names.retain(|id, _| active.contains(id));
    }
}

#[derive(Default)]
pub struct Groups {
    names: BTreeMap<Id, String>,
    next: Id,
    last: BTreeMap<Option<Id>, usize>,
}
impl Groups {
    pub fn contains(&self, id: Id) -> bool { self.names.contains_key(&id) }
    fn check_name(&self, raw: &str, current: Option<Id>) -> Result<String, &'static str> {
        let n = name(raw).ok_or("Введите название от 1 до 28 символов")?;
        let lower = n.to_lowercase();
        if self.names.iter().any(|(id, s)| Some(*id) != current && s.to_lowercase() == lower) {
            return Err("Группа с таким названием уже есть");
        }
        Ok(n)
    }
}

impl App {
    pub fn restore_groups(&mut self) {
        if self.private { return; }
        self.groups.names = self.prefs.tab_groups.names.clone();
        self.groups.next = self.groups.names.keys().last().copied().unwrap_or(0);
        for (&i, &id) in &self.prefs.tab_groups.tabs {
            if let Some(tab) = self.tabs.get_mut(i) {
                tab.group = self.groups.contains(id).then_some(id);
            }
        }
    }
    pub fn capture_group(&self, snapshot: &mut Snapshot, i: usize, tab: &Tab) {
        if i >= MAX_MEMBERS { return; }
        if let Some((id, n)) = tab.group.and_then(|id| self.groups.names.get(&id).map(|n| (id, n))) {
            snapshot.names.entry(id).or_insert_with(|| n.clone());
            snapshot.tabs.insert(i, id);
        }
    }
    pub fn group_name(&self, id: Id) -> Option<&str> {
        self.groups.names.get(&id).map(String::as_str)
    }
    pub fn group_rows(&self) -> Vec<(Id, &str, usize)> {
        let mut counts: BTreeMap<Id, usize> = BTreeMap::new();
        for id in self.tabs.iter().filter_map(|t| t.group) { *counts.entry(id).or_default() += 1; }
        // Retain a named, manageable target while Ctrl+Shift+T can restore
        // its members, even if the current open count is zero.
        for id in self.closed.iter().filter_map(|(_, t)| t.group) { counts.entry(id).or_default(); }
        self.groups.names.iter().filter_map(|(&id, n)| {
            counts.get(&id).map(|&count| (id, n.as_str(), count))
        }).collect()
    }
    pub fn has_groups(&self) -> bool {
        !self.groups.names.is_empty() && (self.tabs.iter().any(|t| t.group.is_some())
            || self.closed.iter().any(|(_, t)| t.group.is_some()))
    }
    // A group's view is derived from the real selected tab. Existing session,
    // recovery and all-window journals already save that tab and every member.
    pub fn active_group(&self) -> Option<Id> { self.tabs.get(self.at).and_then(|tab| tab.group) }
    pub fn group_indices(&self, group: Option<Id>) -> impl DoubleEndedIterator<Item = usize> + '_ {
        self.tabs.iter().enumerate().filter_map(move |(i, tab)| (tab.group == group).then_some(i))
    }
    pub fn visible_tabs(&self) -> impl DoubleEndedIterator<Item = usize> + '_ { self.group_indices(self.active_group()) }
    pub fn visible_tab(&self, key: usize) -> Option<usize> {
        let visible: Vec<_> = self.visible_tabs().collect();
        let at = visible.iter().position(|i| *i == self.at)?;
        let n = visible.len();
        let selected = match key {
            usize::MAX => (at + 1) % n,
            k if k == usize::MAX - 1 => (at + n - 1) % n,
            k if k == usize::MAX - 2 => n - 1,
            k => k.min(n - 1),
        };
        Some(visible[selected])
    }
    pub fn visible_neighbor(&self, i: usize, step: i32) -> Option<usize> {
        let group = self.tabs.get(i)?.group;
        if step < 0 { self.group_indices(group).rev().find(|&j| j < i) }
        else if step > 0 { self.group_indices(group).find(|&j| j > i) }
        else { None }
    }
    pub fn remember_group_tab(&mut self, index: usize) {
        if let Some(t) = self.tabs.get(index) { self.groups.last.insert(t.group, t.id); }
    }
    pub fn switch_group(&mut self, group: Option<Id>) -> bool {
        if group == self.active_group() { return false; }
        let remembered = self.groups.last.get(&group).copied();
        let index = self.group_indices(group).find(|&i| Some(self.tabs[i].id) == remembered)
            .or_else(|| self.group_indices(group).next());
        if let Some(i) = index {
            self.select(i);
            return true;
        }
        if group.is_none() {
            self.add(Link::new("Новая вкладка", ""), true);
            return true;
        }
        false
    }
    pub fn compatible_split(&self) -> Option<[usize; 2]> {
        let ids = self.split?;
        let group = self.active_group();
        ids.iter().all(|id| self.tabs.iter().any(|t| t.id == *id && t.group == group)).then_some(ids)
    }
    pub fn group_default_name(&self) -> String {
        (1..=MAX_GROUPS + 1).map(|i| format!("Группа {i}"))
            .find(|n| self.groups.check_name(n, None).is_ok()).unwrap_or_default()
    }
    fn prune_groups(&mut self) {
        let used: BTreeSet<Id> = self.tabs.iter().filter_map(|tab| tab.group)
            .chain(self.closed.iter().filter_map(|(_, t)| t.group)).collect();
        self.groups.names.retain(|id, _| used.contains(id));
        self.groups.last.retain(|id, _| id.is_none_or(|id| used.contains(&id)));
    }
    pub fn create_group(&mut self, tab_id: usize, raw: &str) -> Result<Id, &'static str> {
        let index = self.tabs.iter().position(|t| t.id == tab_id).ok_or(MISSING)?;
        self.prune_groups();
        let n = self.groups.check_name(raw, None)?;
        if self.groups.names.len() >= MAX_GROUPS {
            // If the earliest inactive group survives only in the reopen stack,
            // let its recently closed tabs reopen ungrouped rather than block creation.
            let dormant = self.groups.names.keys().copied()
                .find(|id| !self.tabs.iter().any(|t| t.group == Some(*id)));
            if let Some(dormant) = dormant {
                self.disband_group(dormant);
            } else {
                return Err("Лимит групп 24; сначала разгруппируйте лишнюю группу");
            }
        }
        let id = self.groups.next.checked_add(1).ok_or("Не удалось выделить номер группы")?;
        self.groups.next = id;
        self.groups.names.insert(id, n);
        self.tabs[index].group = Some(id);
        if index == self.at { self.reset_group_scrollers(); self.remember_group_tab(index); }
        self.prune_groups();
        Ok(id)
    }
    pub fn move_to_group(&mut self, tab_id: usize, group: Option<Id>) -> Result<(), &'static str> {
        if group.is_some_and(|id| !self.groups.contains(id)) { return Err(MISSING); }
        let active = self.tab().id == tab_id;
        let tab = self.tabs.iter_mut().find(|t| t.id == tab_id).ok_or(MISSING)?;
        let removed = tab.group.is_some() && group.is_none();
        tab.group = group;
        if active { self.reset_group_scrollers(); self.remember_group_tab(self.at); }
        if removed { self.mark_ungrouped_start(); }
        self.prune_groups();
        Ok(())
    }
    pub fn rename_group(&mut self, id: Id, raw: &str) -> Result<(), &'static str> {
        if !self.groups.contains(id) { return Err(MISSING); }
        let n = self.groups.check_name(raw, Some(id))?;
        self.groups.names.insert(id, n);
        Ok(())
    }
    pub fn disband_group(&mut self, id: Id) -> bool {
        if self.groups.names.remove(&id).is_none() { return false; }
        if self.tab().group == Some(id) { self.mark_ungrouped_start(); self.reset_group_scrollers(); }
        for tab in &mut self.tabs {
            if tab.group == Some(id) { tab.group = None; }
        }
        for (_, tab) in &mut self.closed {
            if tab.group == Some(id) { tab.group = None; }
        }
        self.groups.last.remove(&Some(id));
        self.remember_group_tab(self.at);
        true
    }
    fn mark_ungrouped_start(&mut self) {
        if !self.private && self.tabs.len() == 1 && self.tab().link.url.is_empty() {
            self.recovery_ungroup_pending = true;
        }
    }
    #[cfg(test)]
    pub fn next_group_tab(&self, id: Id) -> Option<usize> {
        let attached = self.tab().group == Some(id);
        let mut items = self.tabs.iter().enumerate().filter(|(_, t)| t.group == Some(id));
        let first = items.next()?.0;
        if !attached || first > self.at { return Some(first); }
        Some(items.find(|(i, _)| *i > self.at).map_or(first, |(i, _)| i))
    }
}

pub(crate) fn chooser(a: &App) -> Vec<browser_menu::Row> {
    use browser_menu::Row;
    use icons::*;
    use ui::Act;
    let groups = a.group_rows();
    let mut rows = vec![
        Row::header(&format!("ГРУППЫ · {}", groups.len() + 1)),
        Row::command(&format!("Домашняя · {}", a.group_indices(None).count()), "", HOME, Act::GroupView(None))
            .checked(a.active_group().is_none()),
    ];
    let mut manage = Vec::new();
    for (id, name, count) in groups {
        rows.push(Row::command(&format!("{name} · {count}"), "", STACK, Act::GroupView(Some(id)))
            .checked(a.active_group() == Some(id)).enabled(count != 0));
        manage.push(Row::command(&format!("Переименовать: {name}"), "", PEN, Act::GroupRename(id)));
        manage.push(Row::command(&format!("Разгруппировать: {name}"), "", MIN, Act::GroupDisband(id)));
    }
    rows.push(Row::command("Создать группу из текущей вкладки…", "", PLUS, Act::GroupCreate(a.tab().id)));
    if !manage.is_empty() { rows.push(Row::branch("Управление группами", SLIDERS, manage)); }
    rows
}

pub fn swatch(id: Id, light: bool) -> u32 {
    const LIGHT: [u32; 6] = [0x477551, 0x356886, 0x9c5656, 0x7c5497, 0x8a622e, 0x357775];
    const DARK: [u32; 6] = [0x95c4a0, 0x87b5d7, 0xe4a395, 0xc4a1e0, 0xe2b983, 0x8bc8c5];
    (if light { LIGHT } else { DARK })[(id.saturating_sub(1) as usize) % LIGHT.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(label: &str, path: &str) -> Link {
        Link::new(label, &format!("https://fixture.test/{path}"))
    }

    #[test]
    fn membership_follows_tab_ids_without_reordering_reloading_or_touching_split() {
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        a.add(fixture("First", "same"), true);
        a.add(fixture("Second", "same"), false);
        let (first, second) = (a.tabs[1].id, a.tabs[2].id);
        a.tabs[1].live = true;
        a.tabs[2].live = true;
        a.split = Some([first, second]);
        a.ratio = 63;
        let x = a.create_group(first, "Работа").unwrap();
        let y = a.create_group(second, "Чтение").unwrap();
        assert_ne!(x, y);
        let live = |a: &App| a.tabs.iter().filter(|t| t.live).map(|t| (t.id, t.group)).collect::<Vec<_>>();
        assert_eq!(live(&a), [(first, Some(x)), (second, Some(y))]);
        a.rename_group(x, "Проект").unwrap();
        assert!(a.rename_group(x, " чтение ").is_err());
        a.move_to_group(second, Some(x)).unwrap();
        assert_eq!(a.next_group_tab(x), Some(2));
        a.move_tab(2, 1);
        assert_eq!(live(&a), [(second, Some(x)), (first, Some(x))]);
        assert_eq!(a.split, Some([first, second]));
        assert_eq!(a.ratio, 63);
        assert_eq!(a.tab().id, first);
        assert_eq!(a.next_group_tab(x), Some(1));
        assert!(a.disband_group(x));
        assert_eq!(live(&a), [(second, None), (first, None)]);
        assert_eq!(a.split, Some([first, second]));
    }

    #[test]
    fn closed_tab_returns_to_existing_group_in_this_window_but_not_a_recycled_group() {
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        a.add(fixture("One", "a"), true);
        let prior = a.tab().id;
        let g = a.create_group(prior, "Work").unwrap();
        let t = a.remove_for_close(1);
        a.remember_closed(1, t);
        assert!(a.has_groups());
        assert_eq!(a.group_rows(), [(g, "Work", 0)]);
        assert_eq!(a.next_group_tab(g), None);
        assert!(a.reopen());
        assert_ne!(a.tab().id, prior);
        assert_eq!(a.tab().group, Some(g));
        a.add(fixture("Other", "b"), false);
        let t = a.remove_for_close(0);
        a.remember_closed(0, t);
        // Disband isn't supposed to close open tabs or resurrect on reopen.
        assert!(a.disband_group(g));
        let fresh = a.create_group(a.tab().id, "Work").unwrap();
        assert_ne!(g, fresh);
        assert!(a.reopen());
        assert_eq!(a.tab().group, None);
        assert_eq!(a.group_rows(), [(fresh, "Work", 1)]);
    }

    #[test]
    fn ordinary_restart_remaps_filtered_order_and_keeps_layout_without_loading_pages() {
        let dir = crate::tests::test_dir("groups-session");
        let mut a = App::new(Prefs::default(), false, dir.clone());
        a.tabs[0].link = Link::new("not-restorable", "file:///excluded");
        a.add(fixture("Docs", "one"), false);
        a.add(fixture("Tasks", "two"), true);
        let (docs, tasks) = (a.tabs[1].id, a.tabs[2].id);
        let group = a.create_group(docs, "Проект").unwrap();
        a.move_to_group(tasks, Some(group)).unwrap();
        a.tabs[2].pinned = true;
        a.tabs[2].muted = true;
        a.tabs[2].zoom = 125;
        a.split = Some([docs, tasks]);
        a.ratio = 60;
        a.checkpoint().unwrap();
        let mut p = Prefs::load(&dir).unwrap();
        recovery::ordinary_start(&dir, &mut p).unwrap();
        let previous = recovery::previous(&dir).unwrap();
        assert_eq!(p.tab_groups, previous.tab_groups);
        let b = App::new(p.clone(), false, dir.clone());
        assert_eq!(b.group_rows(), [(group, "Проект", 2)]);
        assert_eq!(b.tabs.len(), 2);
        assert_eq!(b.tab().link.label, "Tasks");
        assert!(b.tab().pinned && b.tab().muted);
        assert_eq!(b.tab().zoom, 125);
        assert_eq!(b.split, Some([b.tabs[0].id, b.tabs[1].id]));
        assert_eq!(b.ratio, 60);
        assert!(b.tabs.iter().all(|t| !t.live));
        let mut private = App::new(p, true, dir.clone());
        assert!(private.group_rows().is_empty());
        let private_id = private.tab().id;
        private.create_group(private_id, "Не записывать").unwrap();
        let original = fs::read(dir.join("profile.txt")).unwrap();
        private.checkpoint_on_exit(false).unwrap();
        assert_eq!(fs::read(dir.join("profile.txt")).unwrap(), original);
        let mut prefs = Prefs::default();
        private.capture_tabs(&mut prefs, false);
        assert!(prefs.tab_groups.tabs.is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn ungrouping_the_last_blank_does_not_resurrect_the_group_on_cold_launch() {
        let dir = crate::tests::test_dir("ungroup-last-blank");
        let mut a = App::new(Prefs::default(), false, dir.clone());
        let tab_id = a.tab().id;
        let group = a.create_group(tab_id, "Работа").unwrap();
        a.checkpoint().unwrap();
        let mut existing = Prefs::load(&dir).unwrap();
        recovery::ordinary_start(&dir, &mut existing).unwrap();
        assert_eq!(existing.tab_groups.tabs.get(&0), Some(&group));
        // A fresh, unrelated Start has no user intent to remove that group.
        let mut unrelated = App::new(Prefs::default(), false, dir.clone());
        unrelated.checkpoint().unwrap();
        let mut retained = Prefs::load(&dir).unwrap();
        recovery::ordinary_start(&dir, &mut retained).unwrap();
        assert_eq!(retained.tab_groups.tabs.get(&0), Some(&group));
        assert!(a.disband_group(group));
        a.checkpoint().unwrap();
        let mut current = Prefs::load(&dir).unwrap();
        recovery::ordinary_start(&dir, &mut current).unwrap();
        assert!(current.tab_groups.tabs.is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn invalid_group_rows_cannot_hijack_tabs_or_break_legacy_profile() {
        let p = Prefs::decode("NOIVARD4\nS\t1\nT\tOne\thttps://fixture.test/\nG\t4\tValid\nG\t0\tInvalid\nM\t0\t4\nM\t0\t999\nM\t1\t4\nM\t500000\t4\n");
        assert_eq!(p.session.len(), 1);
        assert_eq!(p.tab_groups.tabs, BTreeMap::from([(0, 4)]));
        let legacy = Prefs::decode("NOIVARD4\nS\t1\nT\tA\thttps://fixture.test/\n");
        assert!(legacy.tab_groups.tabs.is_empty());
        assert_eq!(legacy.session.len(), 1);
    }

    #[test]
    fn home_switch_and_keyboard_keep_real_tabs_webviews_and_hidden_groups() {
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        let home = a.tab().id;
        a.add(fixture("Work", "work"), true);
        let work = a.tab().id;
        let project = a.create_group(work, "Работа").unwrap();
        a.tabs[1].live = true;
        assert!(a.open_child(work, fixture("Background", "next"), false));
        let child = a.tabs[2].id;
        assert_eq!(a.tabs[2].group, Some(project));
        assert!(a.switch_group(None));
        assert_eq!(a.tab().id, home);
        assert_eq!(a.visible_tab(usize::MAX), Some(0));
        assert!(a.switch_group(Some(project)));
        assert_eq!(a.tab().id, work); // The background child wasn't selected.
        assert_eq!(a.visible_tab(usize::MAX - 2), Some(2));
        assert_eq!(a.bulk_close_targets(1, false), [2]);
        assert_eq!(a.tabs[2].id, child);
        assert!(a.tabs[1].live);
        a.select(2);
        a.remove_for_close(2);
        assert_eq!(a.tab().id, work);
    }

    #[test]
    fn restore_derives_projection_while_switching_preserves_inactive_pair_in_memory() {
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        a.add(fixture("Left", "left"), true);
        let left = a.tab().id;
        let project = a.create_group(left, "Работа").unwrap();
        a.open_child(left, fixture("Right", "right"), true);
        let right = a.tab().id;
        a.tabs[1].live = true;
        a.tabs[2].live = true;
        a.split = Some([left, right]);
        assert!(a.pair().is_some());
        assert!(a.switch_group(None));
        assert!(a.pair().is_none());
        assert_eq!(a.split, Some([left, right]));
        let mut snapshot = Prefs::default();
        a.capture_tabs(&mut snapshot, false);
        let mut restored = App::new(Prefs::decode(&snapshot.encode()), false, PathBuf::new());
        assert_eq!(restored.active_group(), None);
        assert_eq!(restored.tabs.len(), 3);
        assert!(restored.split.is_none()); // v13-compatible journal while outside split.
        assert!(restored.switch_group(Some(project)));
        assert_eq!(restored.visible_tabs().collect::<Vec<_>>(), [1, 2]);
        assert!(a.switch_group(Some(project)));
        assert!(a.pair().is_some());
        a.capture_tabs(&mut snapshot, false);
        let restored = App::new(Prefs::decode(&snapshot.encode()), false, PathBuf::new());
        assert_eq!(restored.active_group(), Some(project));
        assert!(restored.split.is_some());
    }

    #[test]
    fn named_labels_and_switcher_are_visible_in_both_tab_layouts() {
        let mut a = App::new(Prefs::default(), false, PathBuf::new());
        a.add(fixture("Console", "chrome"), true);
        let id = a.tab().id;
        a.create_group(id, "Студия").unwrap();
        for compact in [0, 1] {
            a.prefs.v[7] = compact;
            for vertical in [0, 1] {
                a.prefs.v[VERTICAL] = vertical;
                a.sync_motion(1100, 660, false);
                let scene = ui::render(&a, 1100, 660);
                assert!(scene.list.iter().any(|it| matches!(it, ui::Item::Text(_, label, ..) if label == "Студия")));
                assert!(scene.hits.iter().any(|(_, act)| *act == ui::Act::Tab(1)));
                assert!(!scene.hits.iter().any(|(_, act)| *act == ui::Act::Tab(0)));
                let (r, _) = scene.hits.iter().find(|(_, act)| *act == ui::Act::GroupsMenu).unwrap();
                assert_eq!(scene.hits[scene.hit(r[0] + 1, r[1] + 1) as usize].1, ui::Act::GroupsMenu);
            }
        }
    }
}
