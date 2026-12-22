use super::*;

impl Frame {
    pub(super) unsafe fn library_action(&mut self, a: &mut App, act: Act) {
        let result = match act {
            Act::SaveArticle => {
                let Some(l) = a.page_source().map(|t| t.link.clone()) else {
                    a.note("Откройте список с нужного сайта");
                    return;
                };
                a.library.add(l).map(|_| {
                    if a.page == Some(READING) {
                        a.filter.clear();
                        set(self.ed[1], "");
                        a.scroll = 0
                    }
                    a.note("Страница в списке чтения")
                })
            }
            Act::Mark(id, read) => a.library.mark(id, read),
            Act::RemoveArticle(id) => a.library.remove(id),
            Act::Article(id) => {
                if let Some(article) = a.library.reading.iter().find(|e| e.id == id) {
                    let url = article.link.url.clone();
                    if let Some(i) = a.tabs.iter().position(|t| t.link.url == url) {
                        a.select(i);
                        self.wake(a)
                    } else {
                        signal(Event::Open(url, true, a.tab().id))
                    }
                }
                return;
            }
            Act::SaveSet => {
                let name = if a.page == Some(SETS) {
                    text(self.ed[1])
                } else {
                    String::new()
                };
                let source = a.source_index().unwrap_or(a.at);
                a.library
                    .save_set(&name, &a.tabs, source, a.split.map(|ids| (ids, a.ratio)))
                    .map(|_| {
                        if a.page == Some(SETS) {
                            set(self.ed[1], "");
                            a.scroll = 0
                        }
                        a.note("Набор вкладок сохранён")
                    })
            }
            Act::RemoveSet(id) => {
                if !confirm(
                    self.h,
                    "Удалить сохранённый набор? Открытые страницы останутся на месте.",
                ) {
                    return;
                }
                a.library.remove_set(id)
            }
            Act::RestoreSetWindow(id) => {
                if a.private {
                    return;
                }
                a.library.refresh().and_then(|_| {
                    if !a.library.sets.iter().any(|set| set.id == id) {
                        return Err("Набор уже удалён в другом окне");
                    }
                    self.launch_workspace_window(id)?;
                    a.note("Запрошено отдельное окно с набором");
                    Ok(())
                })
            }
            Act::RestoreSet(id) => library::restore(a, id).map(|_| {
                self.wake_layout(a);
            }),
            _ => return,
        };
        if let Err(msg) = result {
            a.note(msg)
        }
    }
    pub(super) unsafe fn protection(&mut self, a: &mut App, act: Act) {
        match act {
            Act::PauseShield | Act::ToggleShield => {
                let Some((id, site)) = a
                    .page_source()
                    .and_then(|t| privacy::site(&t.link.url).map(|site| (t.id, site)))
                else {
                    a.note("Откройте щит со вкладки сайта");
                    return;
                };
                if act == Act::PauseShield {
                    if a.prefs.v[15] == 0 || a.prefs.exceptions.contains(&site) {
                        a.note("Сначала включите защиту сайта");
                        return;
                    }
                    match self.web.toggle_pause(id, &site) {
                        Some(true) => a.note("Пауза на 10 минут или до ухода с сайта"),
                        Some(false) => a.note("Защита возобновлена"),
                        None => a.note("Сайт уже изменился. Откройте щит заново"),
                    }
                } else {
                    if !a.prefs.exceptions.remove(&site) {
                        if a.prefs.exceptions.len() >= privacy::MAX_RULES {
                            a.note("Достигнут предел исключений");
                            return;
                        }
                        a.prefs.exceptions.insert(site);
                        a.note(if a.private {
                            "Сайт разрешён в этом приватном окне"
                        } else {
                            "Сайт добавлен в постоянные исключения"
                        });
                    } else {
                        a.note("Сайт удалён из исключений");
                    }
                    self.web.clear_pause(id);
                    self.web.apply(a);
                }
            }
            Act::UpdateShield => {
                if a.private {
                    a.note("Обновите списки в обычном окне");
                } else if !shield_updates::request(&a.dir) {
                    let state = shield_updates::status();
                    a.note(if state.busy {
                        "Обновление уже идёт"
                    } else {
                        &state.summary
                    });
                }
            }
            Act::AddRule => {
                let Some(name) = privacy::domain_rule(&text(self.ed[1])) else {
                    a.note("Введите домен или адрес сайта");
                    return;
                };
                if a.prefs.blocked_domains.len() >= privacy::MAX_RULES {
                    a.note("В фильтре уже 1000 доменов");
                    return;
                }
                if !a.prefs.blocked_domains.insert(name.clone()) {
                    a.note("Такой домен уже добавлен");
                    return;
                }
                a.scroll = a
                    .prefs
                    .blocked_domains
                    .iter()
                    .position(|h| h == &name)
                    .unwrap_or(0)
                    * 68;
                set(self.ed[1], "");
                self.web.apply(a);
                a.note(if a.prefs.v[15] == 0 {
                    "Домен добавлен. Фильтр выключен"
                } else {
                    "Домен добавлен в фильтр"
                })
            }
            Act::RemoveRule(index) => {
                if let Some(name) = a.prefs.blocked_domains.iter().nth(index).cloned() {
                    a.prefs.blocked_domains.remove(&name);
                    self.web.apply(a);
                    a.note("Правило удалено")
                }
            }
            Act::CopyClean | Act::CopyAddress => {
                let original = &a.tab().link.url;
                let Some(mut url) = clean_link::clean_url(original) else {
                    a.note("Сначала откройте страницу");
                    return;
                };
                if act == Act::CopyAddress {
                    url = original.clone()
                }
                if !clean_link::copy(self.h, &url) {
                    a.note("Буфер обмена недоступен");
                    return;
                }
                if act == Act::CopyAddress {
                    a.motion.copied = Some(a.motion.now);
                    return;
                }
                let msg = if &url == original {
                    "Ссылка скопирована"
                } else {
                    "Ссылка скопирована без рекламных меток"
                };
                a.note(msg)
            }
            _ => (),
        }
    }
    pub(super) unsafe fn split_pages(&mut self, a: &mut App, target: Option<usize>) {
        a.reset_surface();
        if a.pair().is_some() && target.is_none() {
            a.split = None;
            return;
        }
        let primary = a.tab().id;
        if !a.tab().live || !web(&a.tab().link.url) {
            a.note("Сначала откройте страницу");
            return;
        }
        if target.is_some_and(|i| a.tabs.get(i).is_some_and(|t| t.group != a.active_group())) {
            a.note("Выберите вкладку из активной группы");
            return;
        }
        let candidate = target.filter(|i| *i != a.at).or_else(|| {
            a.visible_tabs().map(|i| (i, &a.tabs[i]))
                .filter(|(_, t)| t.id != primary && web(&t.link.url) && !t.crashed && !t.stopped_initial_load)
                .max_by_key(|(_, t)| t.last)
                .map(|(i, _)| i)
        });
        let secondary = if let Some(i) = candidate {
            let Some(t) = a.tabs.get(i) else { return };
            if !web(&t.link.url) || t.crashed {
                a.note("Выберите вкладку с открытым сайтом");
                return;
            }
            if t.stopped_initial_load {
                a.note("Сначала нажмите F5 на остановленной вкладке");
                return;
            }
            let other = t.id;
            if !t.live {
                let link = t.link.url.clone();
                if !self.web.create(other, a) || !self.web.navigate(other, &link) {
                    a.note("Не удалось открыть вторую страницу");
                    return;
                }
                a.tabs[i].start_web_load(&link);
            }
            other
        } else {
            let link = a.tab().link.clone();
            a.open_child(primary, link, true);
            self.wake(a);
            if !a.tab().live {
                return;
            }
            a.tab().id
        };
        a.split = Some([primary, secondary]);
        a.ratio = 50;
        a.rail_anchor = 0
    }
}
