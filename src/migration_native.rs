// Only native Settings invokes these migrations. The selected file is read on
// a worker; review and commit stay with the owning regular browser window.
use super::*;
use crate::migration_ui::Kind;
use std::sync::mpsc::{self, TryRecvError};

pub(super) struct Job {
    kind: Kind,
    scope: (usize, usize, bool),
    rx: mpsc::Receiver<Result<Plan, &'static str>>,
}
pub(super) enum Plan {
    History(history_migration::ImportPlan),
    Tabs(tab_migration::Plan),
    Prefs(prefs_migration::ImportPlan),
}

impl Frame {
    pub(super) unsafe fn start_migration(&mut self, a: &mut App, kind: Kind) {
        if let Some(disabled) = kind.disabled(a.private, a.prefs.v[14] != 0) {
            a.note(disabled);
            return;
        }
        let Some(scope) = migration_scope(a) else {
            return;
        };
        if a.dir.as_os_str().is_empty() {
            return;
        }
        if self.migration_job.is_some() || self.bookmark_job.is_some() {
            a.note("Сначала завершите открытый импорт");
            return;
        }
        let caption = format!("{} — выберите файл", kind.name());
        let Some(path) = choose_file_with(
            self.h,
            false,
            "",
            "",
            false,
            Some((kind.file_filter(), &caption)),
        ) else {
            return;
        };
        let prefs = a.prefs.clone();
        let (tx, rx) = mpsc::channel();
        match std::thread::Builder::new()
            .name("profile-import".into())
            .spawn(move || {
                let path = Path::new(&path);
                let result = if let Some(path) = local_file(path) {
                    match kind {
                        Kind::History => {
                            history_migration::plan(&path, &prefs.history).map(Plan::History)
                        }
                        Kind::Tabs => tab_migration::read_selected(&path).map(Plan::Tabs),
                        Kind::Prefs => {
                            prefs_migration::read_selected(&path, &prefs).map(Plan::Prefs)
                        }
                    }
                } else {
                    Err("Выберите обычный файл на локальном диске")
                };
                let _ = tx.send(result);
            }) {
            Ok(_) => {
                self.migration_job = Some(Job { kind, scope, rx });
                a.note("Читаем выбранный файл…");
            }
            Err(_) => a.note("Не удалось начать импорт"),
        }
    }

    pub(super) fn cancel_migration_if_left(&mut self, a: &mut App) -> bool {
        let changed = self
            .migration_job
            .as_ref()
            .is_some_and(|job| migration_scope(a) != Some(job.scope));
        if changed {
            // Dropping the receiver discards work still in flight. Reopening
            // the same Settings view cannot resurrect a pending confirmation.
            self.migration_job = None;
            a.note("Импорт отменён");
        }
        changed
    }

    pub(super) unsafe fn poll_migration(&mut self, a: &mut App) -> bool {
        if self.cancel_migration_if_left(a) {
            return true;
        }
        let Some(job) = self.migration_job.as_ref() else {
            return false;
        };
        // A different window/app in front must not get this confirmation.
        if IsIconic(self.h) != 0 || GetForegroundWindow() != self.h {
            return false;
        }
        let kind = job.kind;
        let result = match job.rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err("Чтение файла прервано"),
        };
        self.migration_job = None;
        let mut plan = match result {
            Ok(plan) => plan,
            Err(msg) => {
                a.note(msg);
                return true;
            }
        };
        if let Some(msg) = kind.disabled(a.private, a.prefs.v[14] != 0) {
            a.note(msg);
            return true;
        }
        if let Plan::History(p) = &mut plan {
            if let Err(msg) = a.refresh_history_import(p) {
                a.note(msg);
                return true;
            }
        }
        let (count, summary, prompt) = match &plan {
            Plan::History(p) => {
                let c = p.counts;
                let mut s = format!(
                    "Будет добавлено: {}. Повторы: {}. Пропущено: {}. Не поместилось: {}.\n\nПереносятся ссылки, без времени посещения. Лимит истории — 500 ссылок; существующие записи не удаляются.",
                    c.added, c.duplicates, c.invalid, c.over_limit
                );
                if c.scan_limited { s.push_str("\nПроверены только последние 5 000 записей источника."); }
                (c.added, s, "Добавить ссылки в историю NOIVARD?")
            }
            Plan::Tabs(p) => (
                p.links.len(),
                format!("{}\n\nНабор: «{}». При совпадении имени будет добавлен номер. Страницы не откроются. Используйте список, сохранённый из обычного окна.", p.summary(), p.suggested_name),
                "Сохранить список в «Наборы вкладок»?"
            ),
            Plan::Prefs(p) => (p.count(), p.summary(), "Применить только перечисленные настройки?"),
        };
        if count == 0 {
            MessageBoxW(
                self.h,
                wide(&summary).as_ptr(),
                wide(kind.name()).as_ptr(),
                0x40,
            );
            return true;
        }
        if !confirm(self.h, &format!("{summary}\n\n{prompt}")) {
            a.note("Импорт отменён");
            return true;
        }
        match plan {
            Plan::History(p) => match a.save_history_import(p) {
                Ok(n) => a.note(&format!("Добавлено записей истории: {n}")),
                Err(msg) => a.note(msg),
            },
            Plan::Tabs(p) => match a.save_imported_tabs(p) {
                Ok(n) => a.note(&format!("Сохранено вкладок в набор: {n}")),
                Err(msg) => a.note(msg),
            },
            Plan::Prefs(p) => match a.save_imported_prefs(&p) {
                Ok(n) => {
                    self.web.apply(a);
                    a.note(&format!("Обновлено настроек: {n}"));
                }
                Err(msg) => a.note(msg),
            },
        }
        true
    }
}

fn migration_scope(a: &App) -> Option<(usize, usize, bool)> {
    let page = a.page?;
    (!a.private && page <= ABOUT).then(|| (a.tab().id, page, a.service_overlay()))
}

pub(super) fn local_file(p: &Path) -> Option<PathBuf> {
    use std::{
        os::windows::fs::MetadataExt,
        path::{Component, Prefix},
    };
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDriveTypeW(root: W) -> u32;
    }
    let on_drive = |p: &Path| {
        if let Some(Component::Prefix(root)) = p.components().next() {
            if let Prefix::Disk(drive) | Prefix::VerbatimDisk(drive) = root.kind() {
                if p.is_absolute() {
                    return matches!(
                        unsafe {
                            GetDriveTypeW(wide(&format!("{}:\\", char::from(drive))).as_ptr())
                        },
                        2 | 3 | 5 | 6
                    );
                }
            }
        }
        false
    };
    if !on_drive(p) {
        return None;
    }
    let mut prefix = PathBuf::new();
    for part in p.components() {
        match part {
            Component::Prefix(_) | Component::RootDir => prefix.push(part.as_os_str()),
            Component::Normal(name) => {
                prefix.push(name);
                // Do not follow symlinks/junctions or hydrate cloud placeholders.
                // Reject any reparse point before examining the next component.
                if fs::symlink_metadata(&prefix).ok()?.file_attributes() & 0x400 != 0 {
                    return None;
                }
            }
            _ => return None,
        }
    }
    let full = p.canonicalize().ok()?;
    (on_drive(&full) && full.is_file()).then_some(full)
}
