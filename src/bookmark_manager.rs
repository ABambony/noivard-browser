//! Explicit organizer actions. All source and destination positions belong to a
//! particular snapshot; never reinterpret them against another window's data.
use super::{
    bookmark_import::key,
    bookmark_tree::{self as tree, Dir, Entry},
    App, Link, Prefs,
};
use std::collections::{HashMap, HashSet};
type Result<T> = std::result::Result<T, &'static str>;
pub(crate) const STALE: &str = "Закладки изменились в другом окне. Выберите их снова.";
pub(crate) const SAVE: &str = "Не удалось записать закладки. Проверьте папку профиля.";
pub(crate) const PRIVATE: &str = "Управление папками доступно в обычном окне";
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cmd {
    Open,
    Exit,
    New,
    Rename,
    SaveName,
    Cancel,
    Up,
    Folder(usize),
    Link(usize),
    All,
    Move,
    ConfirmMove,
    Undo,
}
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Snapshot {
    pub flat: Vec<Link>,
    pub tree: Vec<Entry>,
}
impl Snapshot {
    pub fn from(p: &Prefs) -> Self {
        Self {
            flat: p.stars.clone(),
            tree: p.bookmark_tree.clone(),
        }
    }
    pub fn matches(&self, p: &Prefs) -> bool {
        self.flat == p.stars && self.tree == p.bookmark_tree && !p.bookmark_tree_unavailable
    }
    fn rows(&self, d: &Dir) -> Result<&[Entry]> {
        tree::children(&self.tree, d).ok_or(STALE)
    }
    fn folder_at(&self, d: &Dir, i: usize) -> Result<Dir> {
        let rows = self.rows(d)?;
        let name = rows.get(i).and_then(Entry::folder).ok_or(STALE)?.0;
        let n = rows[..i]
            .iter()
            .filter(|r| r.folder().is_some_and(|(s, _)| s == name))
            .count();
        let mut path = d.clone();
        path.push((name.to_string(), n));
        Ok(path)
    }
    fn changed_name(&self, dir: &Dir, rename: bool, raw: &str) -> Result<(Self, Dir)> {
        let clean = crate::clean(raw);
        let val = clean.trim();
        if val.is_empty() || val.chars().count() > 120 {
            return Err("Введите название от 1 до 120 символов");
        }
        let mut out = self.clone();
        let mut parent = dir.clone();
        let mut result = dir.clone();
        if rename {
            let (old, n) = parent.pop().ok_or("Корень нельзя переименовать")?;
            if old == val {
                return Ok((out, dir.clone()));
            }
            let rows = tree::children_mut(&mut out.tree, &parent).ok_or(STALE)?;
            if rows
                .iter()
                .any(|e| e.folder().is_some_and(|(s, _)| s == val))
            {
                return Err("Папка с таким названием уже есть");
            }
            let target = rows
                .iter_mut()
                .filter_map(|e| match e {
                    Entry::Folder { name, .. } if name == &old => Some(name),
                    _ => None,
                })
                .nth(n)
                .ok_or(STALE)?;
            *target = val.to_string();
            result = parent;
            result.push((val.to_string(), 0));
        } else {
            if dir.len() >= tree::MAX_DEPTH {
                return Err("Достигнута максимальная глубина папок");
            }
            if tree::count(&out.tree).saturating_add(out.flat.len()) >= tree::MAX_NODES {
                return Err("Достигнут лимит закладок");
            }
            let rows = tree::children_mut(&mut out.tree, dir).ok_or(STALE)?;
            if rows
                .iter()
                .any(|e| e.folder().is_some_and(|(s, _)| s == val))
            {
                return Err("Папка с таким названием уже есть");
            }
            rows.push(Entry::Folder {
                name: val.to_string(),
                children: vec![],
            });
        }
        Ok((out, result))
    }
}
#[derive(Debug, Clone, Hash, PartialEq, Eq)]
pub enum Source {
    Flat(usize),
    Tree(Dir, usize),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Browse,
    New,
    Rename,
    Destination,
}
pub struct Organizer {
    pub snapshot: Snapshot,
    pub dir: Dir,
    pub selected: Vec<Source>,
    pub mode: Mode,
    pub dest: Dir,
    pub undo: Option<Snapshot>,
    pub key: Option<Cmd>,
}
impl Organizer {
    pub fn new(snapshot: Snapshot, dir: Dir) -> Self {
        let dir = if tree::children(&snapshot.tree, &dir).is_some() {
            dir
        } else {
            vec![]
        };
        Self {
            snapshot,
            dir,
            selected: vec![],
            mode: Mode::Browse,
            dest: vec![],
            undo: None,
            key: None,
        }
    }
    pub fn shown(&self) -> &Dir {
        if self.mode == Mode::Destination {
            &self.dest
        } else {
            &self.dir
        }
    }
    pub fn src_at(&self, i: usize) -> Result<Source> {
        if self.dir.is_empty() && i < self.snapshot.flat.len() {
            return Ok(Source::Flat(i));
        }
        let pos = i
            .checked_sub(if self.dir.is_empty() {
                self.snapshot.flat.len()
            } else {
                0
            })
            .ok_or(STALE)?;
        self.snapshot
            .rows(&self.dir)?
            .get(pos)
            .and_then(Entry::link)
            .ok_or(STALE)?;
        Ok(Source::Tree(self.dir.clone(), pos))
    }
    fn toggled_all(&mut self) -> Result<()> {
        let rows = self.snapshot.rows(&self.dir)?;
        let mut sources = Vec::new();
        if self.dir.is_empty() {
            sources.extend((0..self.snapshot.flat.len()).map(Source::Flat))
        }
        sources.extend(
            rows.iter()
                .enumerate()
                .filter(|(_, r)| r.link().is_some())
                .map(|(i, _)| Source::Tree(self.dir.clone(), i)),
        );
        let existing: HashSet<_> = self.selected.iter().cloned().collect();
        if sources.iter().all(|s| existing.contains(s)) {
            let remove: HashSet<_> = sources.into_iter().collect();
            self.selected.retain(|s| !remove.contains(s));
        } else {
            self.selected
                .extend(sources.into_iter().filter(|s| !existing.contains(s)))
        }
        Ok(())
    }
    fn moved(&self) -> Result<Snapshot> {
        if self.selected.is_empty() {
            return Err("Сначала выберите закладки");
        }
        let mut out = self.snapshot.clone();
        let rows = out.rows(&self.dest)?;
        let mut urls: HashSet<String> = rows
            .iter()
            .filter_map(Entry::link)
            .chain(out.flat.iter().filter(|_| self.dest.is_empty()))
            .filter_map(|l| key(&l.url))
            .collect();
        let mut removals: HashMap<Dir, Vec<usize>> = HashMap::new();
        let mut flats = Vec::new();
        let mut append = Vec::new();
        // Selected links append in their existing library order, independent of click order.
        let selected: HashSet<_> = self.selected.iter().cloned().collect();
        let mut ordered = Vec::new();
        for (i, l) in out.flat.iter().enumerate() {
            let s = Source::Flat(i);
            if selected.contains(&s) {
                ordered.push((s, l.clone()))
            }
        }
        tree::visit(&out.tree, &mut vec![], &mut |d, i, e, _| {
            if let Some(l) = e.link() {
                let s = Source::Tree(d.clone(), i);
                if selected.contains(&s) {
                    ordered.push((s, l.clone()))
                }
            }
        });
        if ordered.len() != selected.len() {
            return Err(STALE);
        }
        for (src, l) in ordered {
            match &src {
                Source::Flat(_) if self.dest.is_empty() => continue,
                Source::Tree(d, _) if d == &self.dest => continue,
                _ => {}
            }
            if !urls.insert(key(&l.url).ok_or("Недопустимый адрес")?) {
                return Err("В папке будет повтор адреса. Ничего не перемещено.");
            }
            match src {
                Source::Flat(i) => flats.push(i),
                Source::Tree(d, i) => removals.entry(d).or_default().push(i),
            }
            append.push(Entry::Bookmark(l));
        }
        if append.is_empty() {
            return Err("Выбранные закладки уже в этой папке");
        }
        for i in flats.into_iter().rev() {
            out.flat.remove(i);
        }
        for (d, positions) in removals {
            let rows = tree::children_mut(&mut out.tree, &d).ok_or(STALE)?;
            for i in positions.into_iter().rev() {
                rows.remove(i);
            }
        }
        tree::children_mut(&mut out.tree, &self.dest)
            .ok_or(STALE)?
            .extend(append);
        Ok(out)
    }
}
impl App {
    pub fn organizer_cmd(&mut self, c: Cmd, input: &str) -> Result<()> {
        if self.private || self.dir.as_os_str().is_empty() {
            return Err(PRIVATE);
        }
        if c == Cmd::Exit {
            self.organizer = None;
            self.scroll = 0;
            return Ok(());
        }
        if c == Cmd::Open {
            if self.prefs.bookmark_tree_unavailable {
                return Err("Файл папок недоступен");
            }
            self.persist().map_err(|_| SAVE)?;
            if self.prefs.bookmark_tree_unavailable {
                return Err("Файл папок недоступен");
            }
            self.organizer = Some(Organizer::new(
                Snapshot::from(&self.prefs),
                self.bookmark_dir.clone(),
            ));
            self.scroll = 0;
            return Ok(());
        }
        let mut m = self
            .organizer
            .take()
            .ok_or("Сначала откройте управление закладками")?;
        let r = (|| {
            match c {
                Cmd::New | Cmd::Rename if m.mode == Mode::Browse => {
                    if c == Cmd::Rename && m.dir.is_empty() {
                        return Err("Выберите папку");
                    }
                    m.mode = if c == Cmd::New {
                        Mode::New
                    } else {
                        Mode::Rename
                    };
                }
                Cmd::Cancel => m.mode = Mode::Browse,
                Cmd::Folder(pos) => {
                    let path = m.snapshot.folder_at(m.shown(), pos)?;
                    if m.mode == Mode::Destination {
                        m.dest = path
                    } else {
                        m.dir = path
                    }
                }
                Cmd::Up => {
                    if m.mode == Mode::Destination {
                        m.dest.pop();
                    } else {
                        m.dir.pop();
                    }
                }
                Cmd::Link(i) if m.mode == Mode::Browse => {
                    let src = m.src_at(i)?;
                    if let Some(i) = m.selected.iter().position(|s| s == &src) {
                        m.selected.remove(i);
                    } else {
                        m.selected.push(src);
                    }
                    return Ok(());
                }
                Cmd::All if m.mode == Mode::Browse => {
                    m.toggled_all()?;
                    return Ok(());
                }
                Cmd::Move if m.mode == Mode::Browse && !m.selected.is_empty() => {
                    m.dest = vec![];
                    m.mode = Mode::Destination;
                }
                Cmd::SaveName if matches!(m.mode, Mode::New | Mode::Rename) => {
                    let (out, dir) =
                        m.snapshot
                            .changed_name(&m.dir, m.mode == Mode::Rename, input)?;
                    self.commit_organizer(&m.snapshot, &out)?;
                    if m.mode == Mode::Rename {
                        m.selected.clear();
                    }
                    m.snapshot = out;
                    m.dir = dir;
                    m.mode = Mode::Browse;
                    m.undo = None;
                }
                Cmd::ConfirmMove if m.mode == Mode::Destination => {
                    let out = m.moved()?;
                    self.commit_organizer(&m.snapshot, &out)?;
                    m.undo = Some(std::mem::replace(&mut m.snapshot, out));
                    m.dir = m.dest.clone();
                    m.mode = Mode::Browse;
                    m.selected.clear();
                    self.note("Закладки перемещены");
                }
                Cmd::Undo if m.mode == Mode::Browse => {
                    let before = m.undo.as_ref().ok_or("Нечего отменять")?;
                    self.commit_organizer(&m.snapshot, before)?;
                    m.snapshot = m.undo.take().unwrap();
                    m.selected.clear();
                    self.note("Перемещение отменено");
                }
                _ => return Err("Команда недоступна"),
            }
            m.key = None;
            self.scroll = 0;
            Ok(())
        })();
        if let Err(STALE) = r {
            m = Organizer::new(Snapshot::from(&self.prefs), m.dir);
        }
        self.bookmark_dir = m.dir.clone();
        self.organizer = Some(m);
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ui::{self, Act},
        BOOK,
    };
    use std::fs;
    fn l(n: usize) -> Link {
        Link::new(&format!("Ссылка {n}"), &format!("https://example.test/{n}"))
    }
    fn folder(n: &str, children: Vec<Entry>) -> Entry {
        Entry::Folder {
            name: n.into(),
            children,
        }
    }
    fn setup(name: &str) -> App {
        let d = crate::tests::test_dir(name);
        let mut a = App::new(Prefs::default(), false, d);
        a.prefs.stars = (0..4).map(l).collect();
        a.prefs.bookmark_tree = vec![
            folder("Источник", (4..12).map(|n| Entry::Bookmark(l(n))).collect()),
            folder("Куда", vec![]),
            folder("Куда", vec![]),
        ];
        a.persist().unwrap();
        a.open_panel(BOOK);
        a.organizer_cmd(Cmd::Open, "").unwrap();
        a
    }
    fn go(a: &mut App, c: Cmd) {
        a.organizer_cmd(c, "").unwrap();
    }
    #[test]
    fn twelve_mixed_links_move_in_original_order_and_undo_restores_both_stores() {
        let mut a = setup("organizer-batch");
        let expected = Snapshot::from(&a.prefs);
        go(&mut a, Cmd::Folder(0));
        go(&mut a, Cmd::All);
        go(&mut a, Cmd::Up);
        for i in (0..4).rev() {
            go(&mut a, Cmd::Link(i));
        }
        go(&mut a, Cmd::Move);
        go(&mut a, Cmd::Folder(2));
        go(&mut a, Cmd::ConfirmMove);
        let from_disk = Prefs::load(&a.dir).unwrap();
        let children = from_disk.bookmark_tree[2].folder().unwrap().1;
        assert_eq!(
            children
                .iter()
                .filter_map(Entry::link)
                .cloned()
                .collect::<Vec<_>>(),
            (0..12).map(l).collect::<Vec<_>>()
        );
        assert!(from_disk.stars.is_empty());
        assert!(from_disk.bookmark_tree[1].folder().unwrap().1.is_empty());
        let html = tree::export(&from_disk.stars, &from_disk.bookmark_tree);
        assert_eq!(
            crate::bookmark_import::plan(html.as_bytes(), &[], &[])
                .unwrap()
                .entries,
            from_disk.bookmark_tree
        );
        go(&mut a, Cmd::Undo);
        assert_eq!(Snapshot::from(&Prefs::load(&a.dir).unwrap()), expected);
        fs::remove_dir_all(a.dir).unwrap();
    }
    #[test]
    fn folder_create_and_rename_are_visible_after_restart_and_export() {
        let mut a = setup("organizer-names");
        go(&mut a, Cmd::Folder(2));
        go(&mut a, Cmd::New);
        assert!(a.organizer_cmd(Cmd::SaveName, " ").is_err());
        a.organizer_cmd(Cmd::SaveName, " Чтение ").unwrap();
        go(&mut a, Cmd::Folder(0));
        go(&mut a, Cmd::Rename);
        a.organizer_cmd(Cmd::SaveName, "Разное & фото").unwrap();
        go(&mut a, Cmd::Up);
        go(&mut a, Cmd::Rename);
        a.organizer_cmd(Cmd::SaveName, "Работа").unwrap();
        let p = Prefs::load(&a.dir).unwrap();
        assert_eq!(p.bookmark_tree[1].folder().unwrap().0, "Куда");
        let (name, ch) = p.bookmark_tree[2].folder().unwrap();
        assert_eq!(name, "Работа");
        assert_eq!(ch[0].folder().unwrap().0, "Разное & фото");
        let html = tree::export(&p.stars, &p.bookmark_tree);
        assert!(html.contains("Разное &amp; фото"));
        fs::remove_dir_all(a.dir).unwrap();
    }
    #[test]
    fn newer_bookmark_from_another_window_blocks_destructive_undo() {
        let mut a = setup("organizer-stale");
        go(&mut a, Cmd::Link(0));
        go(&mut a, Cmd::Move);
        go(&mut a, Cmd::Folder(1));
        go(&mut a, Cmd::ConfirmMove);
        let mut b = App::new(Prefs::load(&a.dir).unwrap(), false, a.dir.clone());
        b.toggle_root_bookmark(l(67));
        b.persist().unwrap();
        let saved = Snapshot::from(&Prefs::load(&a.dir).unwrap());
        assert_eq!(a.organizer_cmd(Cmd::Undo, ""), Err(STALE));
        assert_eq!(Snapshot::from(&Prefs::load(&a.dir).unwrap()), saved);
        assert_eq!(Snapshot::from(&a.prefs), saved);
        fs::remove_dir_all(a.dir).unwrap();
    }
    #[test]
    fn conflicting_destination_and_stale_same_named_paths_do_not_lose_links() {
        let mut a = setup("organizer-conflict");
        go(&mut a, Cmd::Link(0));
        go(&mut a, Cmd::Move);
        go(&mut a, Cmd::Folder(1));
        let mut b = App::new(Prefs::load(&a.dir).unwrap(), false, a.dir.clone());
        if let Entry::Folder { children, .. } = &mut b.prefs.bookmark_tree[1] {
            children.push(Entry::Bookmark(l(0)));
        }
        b.persist().unwrap();
        assert_eq!(a.organizer_cmd(Cmd::ConfirmMove, ""), Err(STALE));
        let before = Snapshot::from(&a.prefs);
        go(&mut a, Cmd::Link(0));
        go(&mut a, Cmd::Move);
        go(&mut a, Cmd::Folder(1));
        assert!(a.organizer_cmd(Cmd::ConfirmMove, "").is_err());
        assert_eq!(Snapshot::from(&Prefs::load(&a.dir).unwrap()), before);
        fs::remove_dir_all(a.dir).unwrap();
    }
    #[test]
    fn failed_flat_write_rolls_back_the_new_tree_and_keeps_the_source() {
        let mut a = setup("organizer-fail-second");
        let before = Snapshot::from(&a.prefs);
        go(&mut a, Cmd::Link(0));
        go(&mut a, Cmd::Move);
        go(&mut a, Cmd::Folder(2));
        let blocker = a
            .dir
            .join("profile.txt")
            .with_extension(format!("{}.tmp", std::process::id()));
        fs::create_dir(&blocker).unwrap();
        assert_eq!(a.organizer_cmd(Cmd::ConfirmMove, ""), Err(SAVE));
        assert_eq!(Snapshot::from(&a.prefs), before);
        assert_eq!(Snapshot::from(&Prefs::load(&a.dir).unwrap()), before);
        fs::remove_dir_all(a.dir).unwrap();
    }
    #[test]
    fn organizer_refuses_private_and_unreadable_folder_data() {
        let mut a = setup("organizer-fail");
        go(&mut a, Cmd::New);
        let path = a.dir.join(tree::FILE);
        fs::write(&path, "broken").unwrap();
        assert!(a.organizer_cmd(Cmd::SaveName, "Новая").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"broken");
        a.private = true;
        assert_eq!(a.organizer_cmd(Cmd::Open, ""), Err(PRIVATE));
        assert_eq!(fs::read(&path).unwrap(), b"broken");
        fs::remove_dir_all(a.dir).unwrap();
    }
    #[test]
    fn stale_legacy_edit_never_modifies_wrong_same_named_sibling_after_rename() {
        let baseline = vec![
            folder("Одинаковые", vec![Entry::Bookmark(l(0))]),
            folder("Одинаковые", vec![Entry::Bookmark(l(1))]),
        ];
        let mut local = baseline.clone();
        if let Entry::Folder { children, .. } = &mut local[0] {
            children.push(Entry::Bookmark(l(77)));
        }
        let mut disk = baseline.clone();
        if let Entry::Folder { name, .. } = &mut disk[0] {
            *name = "Другое".into();
        }
        tree::merge_edits(&mut local, &baseline, disk.clone());
        assert_eq!(local, disk);
    }
    #[test]
    fn rename_and_reimport_same_name_and_url_never_retargets_legacy_editor_or_deletion() {
        let mut owner = setup("organizer-replace-old-path");
        let open_stale = || App::new(Prefs::load(&owner.dir).unwrap(), false, owner.dir.clone());
        let mut deletion = open_stale();
        let mut editing = open_stale();
        let mut form = open_stale();
        let loc = tree::Location {
            dir: vec![("Источник".into(), 0)],
            position: 0,
        };
        editing.bookmark_edit = Some(l(4));
        editing.bookmark_target = Some(loc.clone());
        editing
            .store_bookmark(Link::new("stale rename", &l(4).url))
            .unwrap();
        form.open_panel(crate::ADD);
        form.from = Some(crate::BOOK);
        form.bookmark_edit = Some(l(4));
        form.bookmark_target = Some(loc);
        deletion.delete_folder_bookmark(4);
        let original = owner.prefs.bookmark_tree[0].clone();
        go(&mut owner, Cmd::Folder(0));
        go(&mut owner, Cmd::Rename);
        owner.organizer_cmd(Cmd::SaveName, "Новое имя").unwrap();
        let html = tree::export(&[], &[original]);
        let plan = crate::bookmark_import::plan(
            html.as_bytes(),
            &owner.prefs.stars,
            &owner.prefs.bookmark_tree,
        )
        .unwrap();
        owner.save_confirmed_import(plan).unwrap();
        let expected = Snapshot::from(&Prefs::load(&owner.dir).unwrap());
        assert_eq!(
            expected.tree.last().unwrap().folder().unwrap().0,
            "Источник"
        );
        deletion.persist().unwrap();
        editing.persist().unwrap();
        assert!(deletion.notice.contains("другом окне"));
        assert!(editing.notice.contains("другом окне"));
        assert_eq!(Snapshot::from(&Prefs::load(&owner.dir).unwrap()), expected);
        form.persist().unwrap();
        assert!(form
            .store_bookmark(Link::new("stale late", &l(4).url))
            .is_err());
        assert_eq!(Snapshot::from(&Prefs::load(&owner.dir).unwrap()), expected);
        fs::remove_dir_all(owner.dir).unwrap();
    }
    #[test]
    fn native_scene_exposes_management_entry_folder_and_non_overlapping_batch_actions() {
        let mut a = setup("organizer-scene");
        go(&mut a, Cmd::Exit);
        let entry = ui::render(&a, 1000, 760);
        assert!(entry
            .hits
            .iter()
            .any(|(_, v)| *v == Act::Organize(Cmd::Open)));
        go(&mut a, Cmd::Open);
        go(&mut a, Cmd::Link(1));
        for &(width, height) in &[(1040, 800), (720, 640)] {
            let sc = ui::render(&a, width, height);
            for c in [Cmd::New, Cmd::Move, Cmd::All, Cmd::Exit, Cmd::Link(1)] {
                let act = Act::Organize(c);
                let (r, _) = sc.hits.iter().find(|(_, x)| *x == act).unwrap();
                assert_eq!(
                    sc.hits[sc.hit(r[0] + r[2] / 2, r[1] + r[3] / 2) as usize].1,
                    act
                );
            }
        }
        go(&mut a, Cmd::Move);
        let sc = ui::render(&a, 1000, 760);
        assert!(!sc
            .hits
            .iter()
            .any(|(_, v)| matches!(v, Act::Organize(Cmd::Link(_)))));
        go(&mut a, Cmd::Cancel);
        go(&mut a, Cmd::New);
        assert!(ui::render(&a, 1000, 760).field.is_some());
        fs::remove_dir_all(a.dir).unwrap();
    }
}
