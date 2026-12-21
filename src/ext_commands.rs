use super::*;
use crate::extensions::{self, Cmd};
impl Frame {
    pub(super) unsafe fn extension_command(&mut self, a: &mut App, cmd: Cmd) {
        if a.private || a.page != Some(EXTENSIONS) {
            return;
        }
        a.extensions.loaded = true;
        let operation: Result<(), String> = match cmd {
            Cmd::Refresh => {
                self.web.ext_retry_idle();
                Ok(())
            }
            Cmd::Add => {
                if !a.extensions.available {
                    return;
                }
                match web::choose_extension_folder(self.h) {
                    Err(e) => Err(e.to_string()),
                    Ok(None) => return,
                    Ok(Some(path)) => match extensions::inspect(&path) {
                        Err(e) => Err(e.to_string()),
                        Ok(review) => {
                            if !confirm(self.h, &review.prompt(&path)) {
                                return;
                            }
                            if !review.still_matches(&path) {
                                Err("После подтверждения manifest.json изменился. Выберите папку заново.".into())
                            } else {
                                self.web.ext_add(a, &path)
                            }
                        }
                    },
                }
            }
            Cmd::Set(id, on) => self.web.ext_change(a, id, Some(on)),
            Cmd::Remove(id) => {
                let Some(row) = a.extensions.rows.iter().find(|e| e.id == id) else {
                    return;
                };
                if !confirm(
                    self.h,
                    &format!(
                        "Удалить «{}» из этого профиля? Папка на диске останется.",
                        row.name
                    ),
                ) {
                    return;
                }
                self.web.ext_change(a, id, None)
            }
        };
        if operation
            .as_ref()
            .is_err_and(|e| e == web::EXTENSION_TIMEOUT)
        {
            a.extensions.rows.clear();
            a.extensions.available = false;
            a.extensions.message = web::EXTENSION_TIMEOUT.into();
            return;
        }
        let message = match (cmd, &operation) {
            (_, Err(e)) => e.clone(),
            (Cmd::Add, _) => "Расширение добавлено.".into(),
            (Cmd::Remove(_), _) => "Расширение удалено.".into(),
            (Cmd::Set(_, true), _) => "Расширение включено.".into(),
            (Cmd::Set(_, false), _) => "Расширение выключено.".into(),
            _ => String::new(),
        };
        match self.web.ext_list(a) {
            Ok(rows) => {
                a.extensions.rows = rows;
                a.extensions.available = true;
                a.extensions.message = message
            }
            Err(e) => {
                a.extensions.rows.clear();
                a.extensions.available = false;
                a.extensions.message = if message.is_empty() {
                    e
                } else {
                    format!("{message} {e}")
                }
            }
        }
    }
}
