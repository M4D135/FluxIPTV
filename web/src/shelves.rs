//! Profile editors for saved searches and ordered collections.
use super::*;

fn limit(id: &str) -> Option<u16> {
    let v = val(id);
    // Keep an invalid numeric value invalid until the user corrects it.
    if input(id).check_validity() && v.is_empty() {
        None
    } else {
        Some(v.parse().unwrap_or(0))
    }
}
impl App {
    pub fn edit_rule(&self, n: usize) {
        let Some(rule) = self.me().smart_shelves.get(n) else {
            return;
        };
        let root = dialog("Filtres de recherche");
        let codes = rule.language_codes.as_deref().unwrap_or_default();
        let languages = codes
            .iter()
            .map(|s| s.as_str())
            .chain(
                self.locales
                    .iter()
                    .enumerate()
                    .filter(|&(i, _)| self.visible(i) && kind(self.list.items[i].kind) == rule.kind)
                    .map(|(_, code)| *code),
            )
            .collect::<BTreeSet<_>>();
        let q = &rule.query;
        field(
            &root,
            "rule-name",
            "Nom du dossier intelligent",
            "text",
            &rule.name,
        );
        let line = row(&root);
        for (id, label, value) in [
            ("rule-text", "Texte", &q.text),
            ("rule-genre", "Genre", &q.genre),
            ("rule-person", "Acteur ou réalisateur", &q.person),
        ] {
            field(&line, id, label, "text", value);
        }
        let line = row(&root);
        for (id, label, value, lo, hi) in [
            ("rule-min-y", "Année minimale", q.min_year, "1800", "2199"),
            ("rule-max-y", "Année maximale", q.max_year, "1800", "2199"),
            (
                "rule-min-m",
                "Durée minimale (min)",
                q.min_minutes,
                "1",
                "1440",
            ),
            (
                "rule-max-m",
                "Durée maximale (min)",
                q.max_minutes,
                "1",
                "1440",
            ),
        ] {
            let input = field(
                &line,
                id,
                label,
                "number",
                &value.map(|n| n.to_string()).unwrap_or_default(),
            );
            attr(&input, "min", lo);
            attr(&input, "max", hi);
        }
        let line = row(&root);
        dropdown(
            &line,
            "rule-watched",
            "Visionnage",
            &[
                ("any", "Tous"),
                ("seen", "Vu"),
                ("unseen", "Non vu"),
                ("progress", "À reprendre"),
            ],
            &q.watched,
        );
        dropdown(
            &line,
            "rule-order",
            "Tri",
            &[
                ("provider", "Ordre du fournisseur"),
                ("name", "Titre A–Z"),
                ("recent", "Plus récents"),
            ],
            &rule.order,
        );
        let list = with_id(&root, "fieldset", "rule-languages", "");
        append(
            &list,
            "legend",
            &tr(if rule.kind == "live" {
                "Pays"
            } else {
                "Langues"
            }),
        );
        for code in languages {
            checkbox(
                &list,
                &format!("rule-code-{code}"),
                render::code_name(code),
                codes.iter().any(|s| s == code),
            );
        }
        with_id(&root, "p", "rule-problem", "");
        button(&root, &format!("save-rule-{n}"), "Enregistrer le dossier");
        let _ = element("rule-name").focus();
    }
    pub fn save_rule(&mut self, n: usize) {
        let mut profile = self.me().clone();
        let Some(rule) = profile.smart_shelves.get_mut(n) else {
            return;
        };
        let nodes = element("rule-languages").get_elements_by_tag_name("input");
        let codes = (0..nodes.length())
            .filter_map(|i| nodes.item(i))
            .filter_map(|el| {
                el.id()
                    .strip_prefix("rule-code-")
                    .filter(|_| checked(&el.id()))
                    .map(str::to_owned)
            })
            .collect::<Vec<_>>();
        rule.language_codes = (!codes.is_empty()).then_some(codes);
        rule.name = val("rule-name").trim().to_owned();
        rule.order = val("rule-order");
        rule.query = Query {
            text: val("rule-text"),
            genre: val("rule-genre"),
            person: val("rule-person"),
            watched: val("rule-watched"),
            min_year: limit("rule-min-y"),
            max_year: limit("rule-max-y"),
            min_minutes: limit("rule-min-m"),
            max_minutes: limit("rule-max-m"),
        };
        if !profile.validate() {
            text("rule-problem", "Vérifiez les critères et les bornes.");
            return;
        }
        self.family.edit(profile);
        self.save();
        self.filters();
        self.render_dock();
        self.library_action("manage")
    }
    pub fn edit_collection(&mut self, n: usize) {
        let Some(list) = self.me().collections.get(n) else {
            return;
        };
        self.collection_draft = Some((n, list.ids.iter().cloned().collect()));
        self.draw_collection(0);
    }
    fn draw_collection(&self, focus: usize) {
        let Some((n, ids)) = &self.collection_draft else {
            return;
        };
        let Some(list) = self.me().collections.get(*n) else {
            return;
        };
        let root = dialog(&list.name);
        let index = self
            .ids
            .iter()
            .enumerate()
            .filter(|(i, _)| self.visible(*i))
            .map(|(i, id)| (id, i))
            .collect::<HashMap<_, _>>();
        let completed = self
            .me()
            .portable_state
            .history
            .iter()
            .filter(|h| h.completed)
            .map(|h| &h.id)
            .collect::<HashSet<_>>();
        let visible = ids.iter().filter(|id| index.contains_key(id));
        let total = visible.clone().count();
        let seen = visible.clone().filter(|id| completed.contains(id)).count();
        let mut summary = tr("%@ vus sur %@")
            .replacen("%@", &seen.to_string(), 1)
            .replacen("%@", &total.to_string(), 1);
        if let Some(next) = visible.into_iter().find(|id| !completed.contains(id)) {
            summary.push_str(&format!(
                " · {} · {}",
                tr("À suivre"),
                self.title(index[next])
            ));
        }
        append(&root, "p", &summary);
        let focus = focus.min(ids.len().saturating_sub(1));
        const PAGE: usize = 48;
        let start = focus / PAGE * PAGE;
        if start > 0 {
            button(&root, &format!("order-page-{}", start - 1), "Précédente");
        }
        for (k, key) in ids.iter().enumerate().skip(start).take(PAGE) {
            let title = index
                .get(key)
                .map(|&i| self.title(i).to_owned())
                .unwrap_or_else(|| tr("Absent de cette source"));
            let line = styled(&root, "div", "personal-order", "");
            append(&line, "span", &title);
            for (op, label, enabled) in [
                ("up", "Monter", k > 0),
                ("down", "Descendre", k + 1 < ids.len()),
                ("remove", "Retirer", true),
            ] {
                let b = button(&line, &format!("order-{op}-{k}"), label);
                if !enabled {
                    attr(&b, "disabled", "");
                }
                attr(&b, "aria-label", &format!("{} · {title}", tr(label)));
            }
        }
        if start + PAGE < ids.len() {
            button(&root, &format!("order-page-{}", start + PAGE), "Suivante");
        }
        button(&root, "order-save", "Enregistrer");
        button(&root, "order-cancel", "Annuler");
        let target = if ids.is_empty() {
            "order-save".to_owned()
        } else if focus > 0 {
            format!("order-up-{focus}")
        } else if ids.len() > 1 {
            "order-down-0".to_owned()
        } else {
            "order-remove-0".to_owned()
        };
        let _ = element(&target).focus();
    }
    pub fn collection_action(&mut self, op: &str) {
        if matches!(op, "save" | "cancel") {
            if let Some((n, ids)) = self.collection_draft.take().filter(|_| op == "save") {
                let mut p = self.me().clone();
                let Some(list) = p.collections.get_mut(n) else {
                    return;
                };
                list.ids = ListItems::from_order(ids);
                if !p.validate() {
                    return;
                }
                self.family.edit(p);
                self.save();
                self.filters();
                self.render_dock();
            }
            self.library_action("manage");
            return;
        }
        let Some((_, ids)) = &mut self.collection_draft else {
            return;
        };
        let Some((action, k)) = op
            .split_once('-')
            .and_then(|(op, i)| Some((op, i.parse::<usize>().ok()?)))
        else {
            return;
        };
        if k >= ids.len() {
            return;
        }
        let focus = match action {
            "page" => k,
            "up" if k > 0 => {
                ids.swap(k, k - 1);
                k - 1
            }
            "down" if k + 1 < ids.len() => {
                ids.swap(k, k + 1);
                k + 1
            }
            "remove" => {
                ids.remove(k);
                k
            }
            _ => return,
        };
        self.draw_collection(focus);
    }
}
