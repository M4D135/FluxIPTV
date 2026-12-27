use super::*;
use egui::{Align2, FontId, Rect, Sense, Stroke, StrokeKind};
impl Dock {
    pub fn card(&mut self, ui: &mut Ui, i: usize, w: f32, h: f32, focus: bool) -> (bool, bool) {
        let it = &self.catalog.items[i];
        let (r, response) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
        if !ui.is_rect_visible(r) {
            return (false, false);
        }
        let color = self.desk.accent();
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        p.rect_filled(r, 9, TILE);
        let grid = h > 100.;
        let left = r.left_top() + Vec2::splat(6.);
        let image = Rect::from_min_size(
            left,
            if grid {
                egui::vec2(w - 12., h - 63.)
            } else {
                egui::vec2(80., h - 12.)
            },
        );
        if let Some(t) = self.desk.art.get(ui.ctx(), &it.logo) {
            art::paint(&p, image, t, it.kind != Kind::Live)
        } else {
            p.rect_filled(image, 6, Color::from_rgb(35, 51, 70));
            p.text(
                image.center(),
                Align2::CENTER_CENTER,
                self.desk.person.caption(it).chars().next().unwrap_or('·'),
                FontId::proportional(27.),
                color,
            );
        }
        let text = if grid {
            r.left_bottom() + egui::vec2(9., -49.)
        } else {
            image.right_top() + egui::vec2(13., 6.)
        };
        let guide = self
            .guide
            .as_ref()
            .and_then(|g| g.current(it, now() as i64));
        let fav = self.lib.favorites.contains(&it.id);
        let desc = if self.desk.person.fresh.contains(&it.id) {
            "Nouveaux épisodes"
        } else {
            guide.map_or(&*it.group, |g| &g.title)
        };
        let title = self.desk.person.caption(it);
        let text_p = p.with_clip_rect(p.clip_rect().shrink(5.));
        text_p.text(
            text,
            Align2::LEFT_TOP,
            title,
            FontId::proportional(16.),
            Color::WHITE,
        );
        text_p.text(
            text + egui::vec2(0., 22.),
            Align2::LEFT_TOP,
            desc,
            FontId::proportional(13.),
            MUTED,
        );
        if fav {
            p.text(
                image.right_top() - egui::vec2(3., 0.),
                Align2::RIGHT_TOP,
                "★",
                FontId::proportional(17.),
                Color::GOLD,
            );
        }
        if let Some(b) = self.lib.history.get(&it.id) {
            let ratio = (b.at as f32 / b.length.max(1) as f32).min(1.);
            p.rect_filled(
                Rect::from_min_size(
                    r.left_bottom() - egui::vec2(0., 4.),
                    egui::vec2(w * ratio, 4.),
                ),
                2,
                color,
            );
        }
        if focus || response.hovered() {
            p.rect_stroke(r, 9, Stroke::new(2., color), StrokeKind::Inside);
        }
        let mut clicked = response.clicked();
        let mut more = response.secondary_clicked() || response.long_touched();
        let mut star = false;
        let mut details = false;
        response.clone().on_hover_text(title);
        response.context_menu(|ui| {
            more = false;
            if ui.button("Ouvrir").clicked() {
                clicked = true;
                ui.close_menu()
            }
            if ui.button("Fiche et guide").clicked() {
                details = true;
                ui.close_menu()
            }
            if ui
                .button(if fav {
                    "Retirer des favoris"
                } else {
                    "Ajouter aux favoris"
                })
                .clicked()
            {
                star = true;
                ui.close_menu()
            }
            if ui.button("Listes et options").clicked() {
                more = true;
                ui.close_menu()
            }
        });
        if more {
            self.desk.manage = Some(i);
            self.desk.edit_title = title.into()
        }
        if star {
            self.lib.favorite(&it.id);
            self.desk.changed = true;
            self.desk.rescue = true;
        }
        if details {
            self.select(ui.ctx(), i)
        }
        (clicked, more)
    }
    pub fn browse(&mut self, ui: &mut Ui) {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            if matches!(self.desk.space, 4 | 5 | 8 | 9) {
                for (n, (label, _)) in
                    KINDS
                        .iter()
                        .enumerate()
                        .take(if self.desk.space == 4 { 6 } else { 0 })
                {
                    if ui.selectable_label(self.tab == n, *label).clicked() {
                        self.tab = n;
                        self.desk.locale.clear();
                        self.group.clear();
                        changed = true
                    }
                }
            }
            changed |= ui
                .add(
                    egui::TextEdit::singleline(&mut self.query)
                        .desired_width(214.)
                        .hint_text("Rechercher un titre…"),
                )
                .changed();
            if ui.button("Effacer").clicked() {
                self.query.clear();
                self.group.clear();
                self.desk.locale.clear();
                self.desk.guide_search.clear();
                changed = true;
            }
            changed |= ui.checkbox(&mut self.sort, "A → Z").changed();
            if ui
                .button(if self.desk.home.grid {
                    "Liste"
                } else {
                    "Grille"
                })
                .clicked()
            {
                self.desk.home.grid = !self.desk.home.grid;
                self.desk.changed = true;
                self.desk.jump = true;
            }
            ui.colored_label(self.desk.accent(), format!("{} titres", self.results.len()));
        });
        if self.desk.space == 7 {
            ui.horizontal_wrapped(|ui| {
                for n in -2..=3 {
                    if ui
                        .selectable_label(
                            self.desk.day == n,
                            match n {
                                0 => "Aujourd’hui".into(),
                                -1 => "Hier".into(),
                                1 => "Demain".into(),
                                n => format!("J{n:+}"),
                            },
                        )
                        .clicked()
                    {
                        self.desk.day = n;
                    }
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.desk.guide_search)
                        .desired_width(165.)
                        .hint_text("Programme…"),
                );
                if self.schedule.is_some() {
                    ui.spinner();
                }
            });
        }
        if changed {
            self.filter()
        }
        let mut action = None;
        let mut selection = None;
        let height = ui.available_height().max(110.);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(196., height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(196.);
                    if self.desk.space == 5 {
                        egui::ScrollArea::vertical()
                            .id_salt("shelves")
                            .max_height(height * 0.36)
                            .show(ui, |ui| {
                                if ui
                                    .selectable_label(
                                        self.desk.shelf.is_none(),
                                        "★ Tous les favoris",
                                    )
                                    .clicked()
                                {
                                    selection = Some(None)
                                }
                                for (n, s) in self.desk.person.shelves.iter().enumerate() {
                                    if !s.available(&self.desk.person.active_source) {
                                        continue;
                                    }
                                    let name = if s.parent.is_empty() {
                                        s.title.clone()
                                    } else {
                                        format!("{} › {}", s.parent, s.title)
                                    };
                                    if ui
                                        .selectable_label(self.desk.shelf == Some(n), name)
                                        .clicked()
                                    {
                                        selection = Some(Some(n))
                                    }
                                }
                            });
                        ui.separator();
                    }
                    let location = |s: &str| {
                        if s == "unclassified" {
                            "Non classé".into()
                        } else if s.is_empty() {
                            if self.tab == 1 {
                                "Tous les pays".into()
                            } else {
                                "Toutes les langues".into()
                            }
                        } else if self.tab == 1 {
                            dock_core::country_name(s).to_string()
                        } else {
                            dock_core::language_name(s).to_string()
                        }
                    };
                    egui::ComboBox::from_id_salt("locale")
                        .selected_text(location(&self.desk.locale))
                        .width(190.)
                        .show_ui(ui, |ui| {
                            changed |= ui
                                .selectable_value(
                                    &mut self.desk.locale,
                                    String::new(),
                                    location(""),
                                )
                                .changed();
                            for &(code, n) in &self.desk.totals {
                                changed |= ui
                                    .selectable_value(
                                        &mut self.desk.locale,
                                        code.to_string(),
                                        format!("{}  ·  {n}", location(code)),
                                    )
                                    .changed();
                            }
                            if changed {
                                self.group.clear()
                            }
                        });
                    ui.add(
                        egui::TextEdit::singleline(&mut self.desk.search_group)
                            .hint_text("Filtrer les catégories"),
                    );
                    changed |= ui
                        .selectable_value(&mut self.group, String::new(), "Toutes les catégories")
                        .changed();
                    let query = self.desk.search_group.to_lowercase();
                    let groups: Vec<_> = self
                        .desk
                        .filtered_groups
                        .iter()
                        .filter(|(k, _)| query.is_empty() || k.to_lowercase().contains(&query))
                        .collect();
                    egui::ScrollArea::vertical().id_salt("groups").show_rows(
                        ui,
                        29.,
                        groups.len(),
                        |ui, range| {
                            for n in range {
                                let (g, total) = groups[n];
                                let r = ui
                                    .add_sized(
                                        [194., 29.],
                                        egui::Button::new(format!("{g} · {total}"))
                                            .truncate()
                                            .selected(g == &self.group),
                                    )
                                    .on_hover_text(g);
                                if r.clicked() {
                                    self.group.clone_from(g);
                                    changed = true
                                }
                            }
                        },
                    );
                },
            );
            ui.separator();
            if let Some(n) = selection {
                self.desk.shelf = n;
                self.group.clear();
                self.desk.locale.clear();
                changed = true;
            }
            if changed {
                self.filter()
            }
            ui.vertical(|ui| {
                if self.results.is_empty() {
                    ui.label("Aucun résultat pour cette sélection.");
                    return;
                }
                if self.desk.space == 7 {
                    self.timeline(ui);
                    return;
                }
                let grid = self.desk.home.grid;
                let width = ui.available_width();
                let cols = if grid {
                    (width / 166.).floor().max(1.) as usize
                } else {
                    1
                };
                let item_w = (width / cols as f32 - 12.).max(60.);
                let h = if grid { 183. } else { 67. };
                let jump = self.desk.jump;
                self.desk.jump = false;
                let mut scroll =
                    egui::ScrollArea::vertical().id_salt(("titles", self.desk.space, self.year));
                if jump {
                    scroll = scroll.vertical_scroll_offset(
                        ((self.desk.cursor / cols) as f32 * (h + ui.spacing().item_spacing.y)
                            - height * 0.3)
                            .max(0.),
                    );
                }
                scroll.show_rows(ui, h, self.results.len().div_ceil(cols), |ui, range| {
                    for y in range {
                        ui.horizontal(|ui| {
                            for j in y * cols..((y + 1) * cols).min(self.results.len()) {
                                let i = self.results[j];
                                if self
                                    .card(ui, i, item_w, h, !self.desk.bar && j == self.desk.cursor)
                                    .0
                                {
                                    action = Some(i);
                                    self.desk.cursor = j;
                                    self.desk.bar = false;
                                }
                            }
                        });
                    }
                });
            });
        });
        if let Some(i) = action {
            self.show_title(ui.ctx(), i)
        }
        if self.desk.rescue {
            self.desk.rescue = false;
            self.filter()
        }
    }
    fn timeline(&mut self, ui: &mut Ui) {
        let now = now() as i64;
        let start = chrono::Local::now()
            .date_naive()
            .and_hms_opt(0, 0, 0)
            .and_then(|d| d.and_local_timezone(chrono::Local).earliest())
            .map_or(now, |t| t.timestamp())
            + i64::from(self.desk.day) * 86400;
        let needle = self.desk.guide_search.to_lowercase();
        let list: Vec<_> = self
            .results
            .iter()
            .copied()
            .filter(|&i| {
                needle.is_empty()
                    || self.guide.as_ref().is_some_and(|g| {
                        g.schedule(&self.catalog.items[i]).iter().any(|p| {
                            p.end > start
                                && p.start < start + 86400
                                && p.title.to_lowercase().contains(&needle)
                        })
                    })
            })
            .collect();
        let mut show = None;
        let mut watch = None;
        egui::ScrollArea::vertical()
            .id_salt("epg")
            .show_rows(ui, 65., list.len(), |ui, range| {
                for n in range {
                    let i = list[n];
                    let it = &self.catalog.items[i];
                    ui.horizontal(|ui| {
                        if ui
                            .add_sized([144., 61.], egui::Button::new(&it.title).truncate())
                            .clicked()
                        {
                            show = Some(i);
                        }
                        if ui.button("Lire").clicked() {
                            watch = Some(i)
                        }
                        egui::ScrollArea::horizontal()
                            .id_salt(("channel", i))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    if let Some(g) = self.guide.as_ref() {
                                        for p in g.schedule(it).iter().filter(|p| {
                                            p.end > start
                                                && p.start < start + 86400
                                                && p.title.to_lowercase().contains(&needle)
                                        }) {
                                            if ui
                                                .add_sized(
                                                    [162., 58.],
                                                    egui::Button::new(format!(
                                                        "{}\n{}",
                                                        stamp(p.start),
                                                        p.title
                                                    ))
                                                    .selected(p.start <= now && p.end > now)
                                                    .truncate(),
                                                )
                                                .on_hover_text(&p.description)
                                                .clicked()
                                            {
                                                show = Some(i)
                                            }
                                        }
                                    } else if ui.button("Consulter la programmation").clicked() {
                                        show = Some(i)
                                    }
                                });
                            });
                    });
                }
            });
        if let Some(i) = show {
            self.select(ui.ctx(), i)
        }
        if let Some(i) = watch {
            self.show_title(ui.ctx(), i)
        }
    }
    pub fn manage(&mut self, ctx: &Context, i: usize) {
        let Some(it) = self.catalog.items.get(i) else {
            self.desk.manage = None;
            return;
        };
        let id = it.id.clone();
        let group = it.group.clone();
        let default = it.title.clone();
        let mut close = false;
        let mut update = false;
        egui::Modal::new(egui::Id::new("organise")).show(ctx, |ui| {
            ui.set_width(445.);
            ui.heading(&default);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(self.lib.favorites.contains(&id), "★ Favori")
                    .clicked()
                {
                    self.lib.favorite(&id);
                    update = true;
                }
                let pins = &mut self.desk.person.pinned;
                if ui
                    .selectable_label(pins.contains(&id), "Épingler au dock")
                    .clicked()
                {
                    toggle(pins, &id);
                    update = true
                }
                if history::History::from(&self.lib).has(&id)
                    && ui.button("Effacer la progression").clicked()
                {
                    history::forget(&mut self.lib, &id);
                    self.desk.person.last_episode.remove(&id);
                    update = true;
                }
            });
            ui.separator();
            ui.label("Listes et dossiers");
            egui::ScrollArea::vertical()
                .max_height(136.)
                .show(ui, |ui| {
                    for sh in &mut self.desk.person.shelves {
                        if (!sh.kind.is_empty() && sh.kind != personal::media(it.kind))
                            || sh.smart()
                            || sh.disabled
                        {
                            continue;
                        }
                        if ui
                            .selectable_label(sh.items.contains(&id), &sh.title)
                            .clicked()
                        {
                            sh.toggle(&id);
                            update = true;
                        }
                    }
                });
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.desk.new_list)
                        .char_limit(60)
                        .hint_text("Nouvelle collection"),
                );
                if ui.button("Créer et ajouter").clicked() {
                    let name = std::mem::take(&mut self.desk.new_list);
                    match self.desk.new_shelf(&name, false, "", String::new()) {
                        Ok(n) => {
                            self.desk.person.shelves[n].toggle(&id);
                            update = true;
                        }
                        Err(e) => self.notice = e,
                    }
                }
            });
            if !self.desk.person.child {
                ui.separator();
                ui.label("Autoriser pour les enfants");
                for (name, p) in self.desk.home.people.iter_mut().filter(|(_, p)| p.child) {
                    if ui
                        .selectable_label(p.allowed.contains(&id), name.as_str())
                        .clicked()
                    {
                        flip(&mut p.allowed, &id);
                        update = true;
                    }
                }
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut self.desk.edit_title);
                    if ui.button("Renommer").clicked() {
                        if self.desk.edit_title.trim().is_empty() || self.desk.edit_title == default
                        {
                            self.desk.person.credits.remove(&id);
                        } else {
                            self.desk
                                .person
                                .credits
                                .insert(id.clone(), self.desk.edit_title.trim().into());
                        }
                        update = true;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Masquer ce titre").clicked() {
                        self.desk.person.hidden.insert(id.clone());
                        close = true;
                        update = true;
                    }
                    if !group.is_empty() && ui.button("Masquer la catégorie").clicked() {
                        self.desk
                            .person
                            .groups_by_source
                            .entry(self.desk.person.active_source.clone())
                            .or_default()
                            .insert(group.clone());
                        close = true;
                        update = true;
                    }
                });
            }
            close |= ui.button("Terminé").clicked() || ctx.input(|k| k.key_pressed(Key::Escape));
        });
        if update {
            self.desk.home_index(&self.catalog);
            self.filter();
            self.save_library()
        }
        if close {
            self.desk.manage = None;
            if !self.desk.person.permits(&self.catalog.items[i]) {
                self.dismiss_details()
            }
        }
    }
}
pub fn flip(list: &mut BTreeSet<String>, id: &str) {
    if !list.remove(id) {
        list.insert(id.to_owned());
    }
}
fn toggle(list: &mut Vec<String>, id: &str) {
    if list.contains(&id.to_owned()) {
        list.retain(|v| v != id)
    } else {
        list.push(id.into())
    }
}
