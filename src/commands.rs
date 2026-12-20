use super::*;

impl Frame {
    pub(super) unsafe fn library_action(&mut self, a: &mut App, act: Act) {
        let result = match act {
            Act::SaveArticle => {
                let l = a.tab().link.clone();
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
                        signal(Event::Open(url, true))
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
                a.library
                    .save_set(&name, &a.tabs, a.at, a.split.map(|ids| (ids, a.ratio)))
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
            Act::RestoreSet(id) => library::restore(a, id).map(|_| {
                self.wake(a);
                if let Some(ids) = a.split.filter(|pair| pair.contains(&a.tab().id)) {
                    let other = if ids[0] == a.tab().id { ids[1] } else { ids[0] };
                    if let Some(i) = a.tabs.iter().position(|t| t.id == other) {
                        let url = a.tabs[i].link.url.clone();
                        if self.web.create(other, a) && self.web.navigate(other, &url) {
                            a.tabs[i].live = true;
                            a.tabs[i].busy = true;
                        } else {
                            a.split = None;
                            a.note("Вторую страницу можно открыть из вкладок")
                        }
                    }
                }
            }),
            _ => return,
        };
        if let Err(msg) = result {
            a.note(msg)
        }
    }
    pub(super) unsafe fn protection(&mut self, a: &mut App, act: Act) {
        match act {
            Act::ToggleShield => {
                let id = a.tab().id;
                if let Some(site) = privacy::site(&a.tab().link.url) {
                    if a.prefs.v[15] == 0 || a.prefs.exceptions.contains(&site) {
                        a.prefs.v[15] = 1;
                        a.prefs.exceptions.remove(&site);
                    } else {
                        a.prefs.exceptions.insert(site);
                    }
                    self.web.apply(a);
                    if confirm(self.h, "Перезагрузить страницу для применения фильтра?")
                    {
                        a.page = None;
                        self.web.action(id, 31);
                    }
                } else {
                    a.prefs.v[15] = 1 - a.prefs.v[15];
                    self.web.apply(a)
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
                    .unwrap_or(0);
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
                let msg = if !clean_link::copy(self.h, &url) {
                    "Буфер обмена недоступен"
                } else if &url == original {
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
        a.page = None;
        if a.pair().is_some() && target.is_none() {
            a.split = None;
            return;
        }
        let primary = a.tab().id;
        if !a.tab().live || !web(&a.tab().link.url) {
            a.note("Сначала откройте страницу");
            return;
        }
        let candidate = target.filter(|i| *i != a.at).or_else(|| {
            a.tabs
                .iter()
                .enumerate()
                .filter(|(_, t)| t.id != primary && web(&t.link.url) && !t.crashed)
                .max_by_key(|(_, t)| t.last)
                .map(|(i, _)| i)
        });
        let secondary = if let Some(i) = candidate {
            let Some(t) = a.tabs.get(i) else { return };
            if !web(&t.link.url) || t.crashed {
                a.note("Выберите вкладку с открытым сайтом");
                return;
            }
            let other = t.id;
            if !t.live {
                let link = t.link.url.clone();
                if !self.web.create(other, a) || !self.web.navigate(other, &link) {
                    a.note("Не удалось открыть вторую страницу");
                    return;
                }
                a.tabs[i].live = true;
                a.tabs[i].busy = true;
            }
            other
        } else {
            let link = a.tab().link.clone();
            a.add(link, true);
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
