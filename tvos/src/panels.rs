use super::*;
impl Tv {
    pub fn connection(&mut self) {
        let c = self.canvas;
        label(c, rect(96., 95., 410., 76.), "Dock Player", 51., 0.6, INK);
        if matches!(self.desk.screen, Panel::Pin | Panel::Authorize) {
            let setting = self.desk.screen == Panel::Pin;
            label(
                c,
                rect(506., 258., 1250., 89.),
                if setting {
                    "Créer un code parental"
                } else {
                    "Code parental"
                },
                54.,
                0.57,
                INK,
            );
            self.input(
                0,
                rect(510., 424., 815., 84.),
                "4 à 8 chiffres",
                "",
                true,
                291,
            );
            v!(self.fields[0],"setKeyboardType:",isize=>4);
            self.card(rect(510., 580., 395., 81.), "Valider", 281, true);
            self.card(rect(930., 580., 395., 81.), "Annuler", 40, false);
            return;
        }
        if self.library.child {
            self.card(
                rect(490., 415., 850., 84.),
                "Choisir un profil adulte",
                24,
                true,
            );
            return;
        }
        let existing = self
            .desk
            .source_edit
            .and_then(|i| self.sources.entries.get(i))
            .cloned();
        let mut values: [String; 5] = Default::default();
        if let Some(record) = existing.as_ref() {
            values[3] = record.name.clone();
            values[4] = record.guide.clone().unwrap_or_default();
            match &record.source {
                Source::Playlist(url) => values[0] = url.clone(),
                Source::Xtream {
                    server,
                    username,
                    password,
                } => {
                    values[0] = server.clone();
                    values[1] = username.clone();
                    values[2] = password.clone();
                }
            }
        }
        if let Some(draft) = self.desk.draft.as_ref() {
            values = draft.clone();
        } else if let Some(source) = existing.as_ref() {
            self.desk.playlist = matches!(source.source, Source::Playlist(_));
            self.desk.custom_guide = source.guide.is_some();
        }
        self.source_form(values, existing.is_some());
    }
    pub fn synopsis_text(&self) -> String {
        let i = self.item();
        if i.kind == Kind::Live {
            if let Some(p) = self
                .schedule()
                .iter()
                .find(|p| (p.start..p.end).contains(&now()))
            {
                return format!("En direct   ·   {}   —   {}", p.title, p.description);
            }
        }
        let Some(m) = self
            .metadata
            .as_ref()
            .filter(|_| self.replay.is_none() && i.kind == Kind::Movie)
        else {
            return i.description.clone();
        };
        let mut lines = vec![if m.description.is_empty() {
            i.description.clone()
        } else {
            m.description.clone()
        }];
        for (name, value) in [
            ("Réalisation", &m.director),
            ("Distribution", &m.cast),
            ("Titre original", &m.original_title),
        ] {
            if !value.is_empty() {
                lines.push(format!("{name} · {value}"))
            }
        }
        lines.join("\n\n")
    }
    pub fn synopsis(&mut self) {
        let pages = pages(&self.synopsis_text(), 780);
        let n = self.desk.extra_page.min(pages.len().saturating_sub(1));
        panel(
            self.canvas,
            rect(115., 202., 1690., 611.),
            0x0b1628,
            0.87,
            32.,
        );
        lines(
            self.canvas,
            rect(181., 225., 1550., 548.),
            pages.get(n).map_or("", String::as_str),
            33.,
            0.08,
            INK,
            13,
        );
        if n > 0 {
            self.card(rect(127., 851., 448., 78.), "Précédent", 350, false);
        }
        self.card(
            rect(749., 851., 419., 78.),
            &format!("Fermer   ·   {}/{}", n + 1, pages.len()),
            40,
            false,
        );
        if n + 1 < pages.len() {
            self.card(rect(1340., 851., 447., 78.), "Suivant", 351, false);
        }
    }
    pub fn programme_detail(&mut self) {
        let Some(p) = self.schedule().get(self.program).cloned() else {
            return;
        };
        let c = self.canvas;
        let item = &self.catalog.items[self.selection];
        let t = now();
        lines(
            c,
            rect(133., 232., 1630., 74.),
            &format!(
                "{}    ·    {} – {}    ·    {}",
                item.title,
                local_time(p.start),
                local_time(p.end),
                p.category
            ),
            33.,
            0.29,
            self.theme().2,
            1,
        );
        literal_lines(
            c,
            rect(131., 326., 1630., 146.),
            &p.title,
            53.,
            0.56,
            INK,
            2,
        );
        lines(
            c,
            rect(135., 501., 1630., 238.),
            &p.description,
            30.,
            0.08,
            MUTE,
            6,
        );
        let replay = self
            .source
            .as_ref()
            .and_then(|s| dock_core::replay_url(s, item, &p, t));
        self.card(rect(137., 832., 493., 82.), "Regarder la chaîne", 355, true);
        if replay.is_some() {
            self.card(rect(713., 832., 493., 82.), "Revoir en replay", 356, false);
        }
        self.card(rect(1289., 832., 493., 82.), "Retour au guide", 40, false);
    }
    pub fn children(&self) -> Vec<usize> {
        self.library
            .lists
            .iter()
            .enumerate()
            .filter(|(_, l)| match self.desk.folder {
                None => l.pinned,
                Some(i) => l.parent == Some(i),
            })
            .map(|(i, _)| i)
            .collect()
    }
    fn row_name(&self, idx: usize) -> String {
        match self.desk.screen {
            Panel::Groups => {
                let (name, count) = &self.desk.groups[self.desk.group_keys[idx]];
                let key = format!("{}-{}", self.source_id, self.desk.tab);
                let star = if self
                    .library
                    .group_order
                    .get(&key)
                    .is_some_and(|o| o.pinned(name))
                {
                    "★  "
                } else {
                    ""
                };
                format!("{star}{name}  ·  {count}")
            }
            Panel::Versions => self.catalog.items[self.desk.versions[idx]].title.clone(),
            Panel::Guide => {
                let p = &self.schedule()[idx];
                let clock = now();
                let when = if (p.start..p.end).contains(&clock) {
                    "● En direct".to_owned()
                } else {
                    local_time(p.start)
                };
                format!("{when}   ·   {}", p.title)
            }
            Panel::Sources => {
                let v = &self.sources.entries[idx];
                format!(
                    "{}   ·   {}",
                    v.name,
                    if matches!(v.source, Source::Xtream { .. }) {
                        "Xtream"
                    } else {
                        "M3U"
                    }
                )
            }
            Panel::ChildPermissions | Panel::Profiles => {
                let (name, p) = self.library.others.iter().nth(idx).unwrap();
                let badge = if self.desk.screen == Panel::ChildPermissions {
                    if !p.child {
                        "Adulte"
                    } else if p.allowed.contains(&self.catalog_key()) {
                        "Autorisé ✓"
                    } else {
                        "Masqué"
                    }
                } else if p.child {
                    "Enfant"
                } else {
                    "Adulte"
                };
                format!("{name}  ·  {badge}")
            }
            Panel::Hidden => self.desk.hidden_groups[idx].clone(),
            Panel::Shortcuts => self.catalog.items[self.desk.quick[idx]].title.clone(),
            _ => {
                let n = if self.desk.screen == Panel::Folders {
                    self.children()[idx]
                } else {
                    idx
                };
                let l = &self.library.lists[n];
                let marker = if self.desk.screen == Panel::Assign {
                    if self.desk.assign.get(n) == Some(&true) {
                        "✓  "
                    } else {
                        "○  "
                    }
                } else if l.pinned {
                    "◆  "
                } else {
                    ""
                };
                format!("{marker}{}   ·   {}", l.name, l.ids.len())
            }
        }
    }
    pub fn collection_page(&mut self) {
        let c = self.canvas;
        match self.desk.screen {
            Panel::Sort => {
                let mut y = 210.;
                for order in CatalogOrder::ALL {
                    if order.available(&self.catalog, &self.matches) {
                        self.card(
                            rect(490., y, 940., 78.),
                            order.title(),
                            340 + order as isize,
                            self.library.settings.ordering() == order,
                        );
                        y += 100.;
                    }
                }
                return;
            }
            Panel::Groups => {
                self.input(
                    0,
                    rect(90., 190., 583., 72.),
                    "Filtrer les catégories",
                    &self.desk.group_query.clone(),
                    false,
                    29,
                );
                self.card(rect(698., 190., 230., 72.), "Filtrer", 361, false);
                self.card(rect(951., 190., 272., 72.), "Tout afficher", 32, false);
                self.card(rect(1246., 190., 272., 72.), "Organiser", 476, false);
                if !self.library.child {
                    self.card(rect(1541., 190., 281., 72.), "Masquer…", 362, false);
                }
            }
            Panel::Versions => {
                let auto = !self
                    .desk
                    .versions
                    .iter()
                    .any(|id| self.library.film_choices.contains(&self.index.keys[*id]));
                self.card(rect(90., 190., 480., 70.), "Automatique", 374, auto);
                lines(
                    c,
                    rect(613., 190., 1175., 70.),
                    &self.item().title,
                    31.,
                    0.46,
                    INK,
                    1,
                );
            }
            Panel::Guide => {
                let i = &self.catalog.items[self.selection];
                let day = local_day(self.schedule().get(self.program).map_or(now(), |p| p.start));
                lines(
                    c,
                    rect(89., 176., 1700., 53.),
                    &format!("{}   ·   {day}", i.title),
                    31.,
                    0.25,
                    MINT,
                    1,
                );
                for (n, (s, tag)) in [
                    ("‹ Chaîne", 357),
                    ("Jour précédent", 353),
                    ("Maintenant", 352),
                    ("Jour suivant", 354),
                    ("Chaîne ›", 358),
                ]
                .into_iter()
                .enumerate()
                {
                    self.card(rect(89. + n as f64 * 351., 243., 328., 65.), s, tag, false);
                }
            }
            Panel::Sources => {
                self.card(rect(90., 190., 386., 70.), "Ajouter", 290, true);
                self.card(
                    rect(510., 190., 386., 70.),
                    "Modifier…",
                    296,
                    self.desk.editing == 1,
                );
                self.card(
                    rect(930., 190., 386., 70.),
                    "Supprimer…",
                    297,
                    self.desk.editing == 2,
                );
                self.card(rect(1350., 190., 468., 70.), "Démonstration", 3, false);
            }
            Panel::Profiles => {
                if !self.library.child {
                    self.input(
                        0,
                        rect(92., 190., 528., 70.),
                        "Nom du profil",
                        "",
                        false,
                        29,
                    );
                    self.card(rect(647., 190., 320., 70.), "Créer adulte", 270, false);
                    self.card(rect(995., 190., 320., 70.), "Créer enfant", 271, false);
                    self.card(
                        rect(1344., 190., 474., 70.),
                        if vault::pin_set() {
                            "Modifier le code"
                        } else {
                            "Code parental"
                        },
                        272,
                        false,
                    );
                    self.card(rect(90., 915., 342., 60.), "Sauvegarder", 273, false);
                    self.card(rect(466., 915., 342., 60.), "Restaurer", 274, false);
                    self.card(
                        rect(840., 915., 403., 60.),
                        "Sauvegarde portable v1",
                        282,
                        false,
                    );
                    self.card(
                        rect(1275., 915., 445., 60.),
                        "Restaurer la copie v1",
                        283,
                        false,
                    );
                } else {
                    lines(
                        c,
                        rect(92., 190., 1600., 70.),
                        "Un code parental est nécessaire pour changer de profil.",
                        30.,
                        0.1,
                        MUTE,
                        1,
                    );
                }
            }
            Panel::ChildPermissions => {
                lines(
                    c,
                    rect(92., 182., 1600., 82.),
                    "Choisissez les profils enfants autorisés à lire ce titre et ses épisodes.",
                    31.,
                    0.18,
                    MUTE,
                    1,
                );
            }
            Panel::Lists => {
                self.input(
                    0,
                    rect(90., 190., 538., 70.),
                    "Nouvelle liste",
                    "",
                    false,
                    29,
                );
                self.card(rect(652., 190., 357., 70.), "Créer une liste", 365, true);
                self.card(rect(1031., 190., 369., 70.), "Nouveau dossier", 366, false);
                self.card(
                    rect(1429., 190., 387., 70.),
                    "Modifier…",
                    367,
                    self.desk.editing == 1,
                );
            }
            Panel::Assign => {
                self.card(
                    rect(91., 189., 360., 71.),
                    "Favori",
                    370,
                    self.desk.assign_fav,
                );
                self.card(
                    rect(474., 189., 395., 71.),
                    "Épingler au dock",
                    371,
                    self.desk.assign_dock,
                );
                self.card(rect(892., 189., 430., 71.), "Enregistrer", 372, true);
                self.card(rect(1345., 189., 463., 71.), "Annuler", 40, false);
                self.input(
                    0,
                    rect(91., 918., 573., 64.),
                    "Nom de la nouvelle liste",
                    "",
                    false,
                    29,
                );
                self.card(rect(688., 918., 307., 64.), "Créer et cocher", 365, false);
                if self.item().kind != Kind::Live {
                    self.card(
                        rect(1398., 918., 183., 64.),
                        "Déjà vu",
                        59,
                        self.library.watched.contains(&self.catalog_key()),
                    );
                }
                if !self.library.child && self.library.others.values().any(|p| p.child) {
                    self.card(rect(1598., 918., 226., 64.), "Accès enfants", 280, false);
                }
                if self.desk.versions.len() > 1 {
                    self.card(rect(1020., 918., 357., 64.), "Version à lire", 373, false);
                }
            }
            Panel::ChangeParent => {
                self.card(rect(91., 189., 490., 71.), "À la racine du dock", 375, true);
            }
            Panel::Folders => {
                self.card(
                    rect(91., 189., 423., 71.),
                    "Revenir d’un niveau",
                    376,
                    false,
                );
                if let Some(folder) = self.desk.folder {
                    self.card(
                        rect(545., 189., 600., 71.),
                        &format!("Ouvrir {}", self.library.lists[folder].name),
                        377,
                        true,
                    );
                }
            }
            Panel::Shortcuts => {
                self.card(rect(91., 189., 487., 71.), "Dossiers du dock", 378, true);
            }
            Panel::Hidden => {
                self.card(rect(91., 189., 490., 71.), "Tout réafficher", 379, true);
            }
            Panel::ListSettings => {
                let l = self.library.lists[self.desk.editing].clone();
                self.input(0, rect(102., 233., 806., 79.), "Nom", &l.name, false, 29);
                for (n, (title, tag)) in [
                    ("Renommer", 380),
                    (
                        if l.pinned {
                            "Retirer du Dock"
                        } else {
                            "Épingler au dock"
                        },
                        381,
                    ),
                    ("Déplacer dans…", 382),
                    ("Changer d’icône", 383),
                    ("Supprimer", 384),
                    ("Ouvrir", 385),
                ]
                .into_iter()
                .enumerate()
                {
                    self.card(
                        rect(
                            103. + (n % 2) as f64 * 850.,
                            375. + (n / 2) as f64 * 133.,
                            790.,
                            85.,
                        ),
                        title,
                        tag,
                        tag == 381 && l.pinned,
                    );
                }
                image(
                    c,
                    rect(1021., 220., 93., 93.),
                    symbol(presentation::FOLDER_ICONS[l.icon % 26], MINT),
                    true,
                );
                return;
            }
            Panel::Delete | Panel::ConfirmRestore => {
                let (caption,action)=match self.desk.confirm {
                    283=>("Remplacer tous les profils par leur copie portable v1 ? Les réglages propres à cette Apple TV seront réinitialisés.","Restaurer"),
                    274=>("Restaurer la sauvegarde locale de tous les profils ?","Restaurer"),
                    384=>("Supprimer cette liste ? Les titres restent dans le catalogue.","Supprimer"),
                    61=>("Oublier cette source sur l’Apple TV ?","Oublier"),
                    _=>("Effacer les reprises et l’historique de ce profil ?","Effacer"),
                };
                lines(c, rect(264., 313., 1410., 190.), caption, 48., 0.43, INK, 3);
                self.card(rect(265., 560., 570., 83.), "Annuler", 40, false);
                self.card(rect(890., 560., 570., 83.), action, 399, true);
                return;
            }
            _ => {}
        }
        let len = self.rows();
        let page = self.desk.extra_page.min(len.saturating_sub(1) / PAGE);
        self.desk.extra_page = page;
        let top = if self.desk.screen == Panel::Guide {
            343.
        } else {
            304.
        };
        if len == 0 {
            lines(
                c,
                rect(94., 415., 1530., 114.),
                "Aucun élément disponible dans cette sélection.",
                36.,
                0.23,
                MUTE,
                2,
            );
        }
        for n in 0..PAGE.min(len.saturating_sub(PAGE * page)) {
            let idx = page * PAGE + n;
            let name = self.row_name(idx);
            let active = match self.desk.screen {
                Panel::Guide => self.program == idx,
                Panel::Sources => {
                    self.sources.selected == idx
                        && !self.source_id.is_empty()
                        && self.source_id != "demo"
                }
                Panel::Assign => self.desk.assign.get(idx) == Some(&true),
                Panel::Versions => self
                    .library
                    .film_choices
                    .contains(&self.index.keys[self.desk.versions[idx]]),
                Panel::Groups => {
                    self.desk.group.as_ref() == Some(&self.desk.groups[self.desk.group_keys[idx]].0)
                }
                Panel::Hidden => self.library.hidden.contains(&digest(&format!(
                    "{}/{}",
                    self.source_id, self.desk.hidden_groups[idx]
                ))),
                _ => false,
            };
            let b = self.card(
                rect(
                    91. + (n % 2) as f64 * 878.,
                    top + (n / 2) as f64 * 101.,
                    848.,
                    75.,
                ),
                &name,
                100 + n as isize,
                active,
            );
            if self.desk.screen == Panel::Folders {
                let idx = self.children()[idx];
                let im = symbol(
                    presentation::FOLDER_ICONS[self.library.lists[idx].icon % 26],
                    MINT,
                );
                image(b, rect(18., 12., 44., 44.), im, true);
            }
        }
        self.pagination(
            page,
            len,
            90.,
            if self.desk.screen == Panel::Guide {
                876.
            } else {
                824.
            },
            1730.,
        );
    }
}
