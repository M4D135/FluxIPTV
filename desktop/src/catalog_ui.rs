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
            if ui
                .button(desk::translated(self.desk.home.english, "Ouvrir"))
                .clicked()
            {
                clicked = true;
                ui.close_menu()
            }
            if ui
                .button(desk::translated(self.desk.home.english, "Fiche et guide"))
                .clicked()
            {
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
            if ui
                .button(desk::translated(
                    self.desk.home.english,
                    "Listes et options",
                ))
                .clicked()
            {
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
                        .hint_text(desk::translated(
                            self.desk.home.english,
                            "Rechercher un titre…",
                        )),
                )
                .changed();
            if ui
                .button(desk::translated(self.desk.home.english, "Effacer"))
                .clicked()
            {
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
                    let english = self.desk.home.english;
                    let location = |s: &str| {
                        if s == "unclassified" {
                            desk::translated(english, "Non classé").into()
                        } else if s.is_empty() {
                            if self.tab == 1 {
                                desk::translated(english, "Tous les pays").into()
                            } else {
                                desk::translated(english, "Toutes les langues").into()
                            }
                        } else if self.tab == 1 {
                            dock_core::country_name(s).to_string()
                        } else {
                            dock_core::language_name(s).to_string()
                        }
                    };
                    let selected = self.desk.locale.first().map_or("", String::as_str);
                    let mut text = location(selected);
                    if self.desk.locale.len() > 1 {
                        text.push_str(&format!(" +{}", self.desk.locale.len() - 1));
                    }
                    let button = ui.add_sized([190., 28.], egui::Button::new(text));
                    if chrome::locale_picker::show(ui, &button, &mut self.desk.locale, &self.desk.totals, location) {
                        self.group.clear();
                        changed = true;
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut self.desk.search_group).hint_text(
                            desk::translated(self.desk.home.english, "Filtrer les catégories"),
                        ),
                    );
                    changed |= ui
                        .selectable_value(&mut self.group, String::new(), "Toutes les catégories")
                        .changed();
                    let query = self.desk.search_group.to_lowercase();
                    let groups: Vec<_> = self
                        .desk
                        .filtered_groups
                        .iter()
                        .filter(|r| r.matches(&query))
                        .collect();
                    egui::ScrollArea::vertical().id_salt("groups").show_rows(
                        ui,
                        29.,
                        groups.len(),
                        |ui, range| {
                            for n in range {
                                let group = groups[n];
                                let (g, total) = (&group.label, group.count);
                                let r = ui
                                    .add_sized(
                                        [194., 29.],
                                        egui::Button::new(format!("{g} · {total}"))
                                            .truncate()
                                            .selected(group.key == self.group),
                                    )
                                    .on_hover_text(g);
                                if r.clicked() {
                                    self.group.clone_from(&group.key);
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
                    ui.label(desk::translated(
                        self.desk.home.english,
                        "Aucun résultat pour cette sélection.",
                    ));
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
            if self.selected == Some(i) && it.kind == Kind::Movie && self.movie.is_none() {
                self.trailer.choices(
                    ui,
                    it,
                    self.metadata.as_ref(),
                    &self.desk.home,
                    self.desk.person.child,
                );
            }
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
                    && ui
                        .button(desk::translated(
                            self.desk.home.english,
                            "Effacer la progression",
                        ))
                        .clicked()
                {
                    history::forget(&mut self.lib, &id);
                    self.desk.person.last_episode.remove(&id);
                    update = true;
                }
            });
            ui.separator();
            ui.label(desk::translated(
                self.desk.home.english,
                "Listes et dossiers",
            ));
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
                        .hint_text(desk::translated(
                            self.desk.home.english,
                            "Nouvelle collection",
                        )),
                );
                if ui
                    .button(desk::translated(self.desk.home.english, "Créer et ajouter"))
                    .clicked()
                {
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
                ui.label(desk::translated(
                    self.desk.home.english,
                    "Autoriser pour les enfants",
                ));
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
                    if ui
                        .button(desk::translated(self.desk.home.english, "Renommer"))
                        .clicked()
                    {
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
                    if ui
                        .button(desk::translated(self.desk.home.english, "Masquer ce titre"))
                        .clicked()
                    {
                        self.desk.person.hidden.insert(id.clone());
                        close = true;
                        update = true;
                    }
                    if !group.is_empty()
                        && ui
                            .button(desk::translated(
                                self.desk.home.english,
                                "Masquer la catégorie",
                            ))
                            .clicked()
                    {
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
            close |= ui
                .button(desk::translated(self.desk.home.english, "Terminé"))
                .clicked()
                || ctx.input(|k| k.key_pressed(Key::Escape));
        });
        if update {
            self.epg.permissions_changed(&self.catalog);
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

pub(super) fn wall_offset(
    cursor: usize,
    span: usize,
    visible: usize,
    stacks: usize,
    pitch: f32,
) -> f32 {
    (cursor / span)
        .saturating_sub((visible - 1) / 2)
        .min(stacks.saturating_sub(visible)) as f32
        * pitch
}

#[test]
fn keyboard_keeps_the_whole_selection_inside_the_viewport_on_both_axes() {
    for count in [1_usize, 5, 14, 15, 58_093] {
        for (span, visible) in [(7, 2), (2, 7), (4, 1), (3, 3)] {
            let stacks = count.div_ceil(span);
            for cursor in 0..count {
                let first = wall_offset(cursor, span, visible, stacks, 81.5) / 81.5;
                assert_eq!(first.fract(), 0.);
                assert!((first as usize..first as usize + visible).contains(&(cursor / span)));
                assert!(first as usize <= stacks.saturating_sub(visible));
            }
        }
    }
}

// CatalogCells from the original client. Count full rows before mounting the
// visible items. Captions consume vertical space even if their text is short.
pub(super) struct Grid {
    pub columns: usize,
    pub gap: f32,
    pub row_gap: f32,
    pub height: f32,
    pub width: f32,
    pub caption: f32,
}

impl Grid {
    // On a short window let the banner give up its spare lines before
    // shrinking the sleeves beyond ten columns. Do not vary with hover.
    pub fn banner_height(size: Vec2, u: f32, home: &personal::Home) -> f32 {
        let usual = if home.display == 2 && home.grid {
            // At 16:10 the two landscape rows are shorter than the sleeves.
            // Retain the three-column layout on small windows.
            let grid = Self::media(size, u, home);
            (size.y - 2. * grid.height - grid.row_gap - 1.).clamp(145. * u, 338. * u)
        } else {
            269. * u
        };
        if !home.grid || home.display == 1 {
            return usual;
        }
        let grid = Self::media(size, u, home);
        let width = ((size.x + grid.gap) / 10. - grid.gap).max(1.);
        let two = 2. * (width * grid.height / grid.width + grid.caption) + grid.row_gap;
        // Leave a point for pixel rounding between the banner and the grid.
        (size.y - two - 1.).clamp(145. * u, usual)
    }

    pub fn media(size: Vec2, u: f32, home: &personal::Home) -> Self {
        let list = !home.grid;
        let wide = !list && home.display == 2;
        let large = !list && home.display == 1;
        let caption = if !list && !wide && home.show_titles {
            70. * u
        } else {
            0.
        };
        let (x, y) = match (list || wide, home.spacing) {
            (true, 1) => (24., 24.),
            (true, 2) => (44., 40.),
            (true, _) => (14., 14.),
            (_, 1) => (18., 22.),
            (_, 2) => (42., 44.),
            _ => (2., 6.),
        };
        let gap = (x + 2.) * u;
        let row_gap = (y + 4.) * u;
        let ratio = if wide { 9. / 16. } else { 1.5 };
        let aim = match (list, wide, large, home.compact) {
            (true, _, _, compact) => {
                if compact {
                    450.
                } else {
                    620.
                }
            }
            (_, true, _, compact) => {
                if compact {
                    345.
                } else {
                    440.
                }
            }
            (_, _, true, compact) => {
                if compact {
                    300.
                } else {
                    340.
                }
            }
            (_, _, _, true) => 210.,
            _ => 240.,
        } * u;
        // CatalogCells caps the initial estimate, not the number of columns
        // needed to fit the minimum whole rows under a permanent Dock.
        let estimate = ((size.x + gap) / (aim + gap) + 0.02).floor().min(10.);
        let rows = if large { 1. } else { 2. };
        let max_width = ((size.y - row_gap * (rows - 1.)) / rows - caption) / ratio;
        let needed = ((size.x + gap) / (max_width.max(60. * u) + gap)).ceil();
        let columns = if list {
            estimate.max(1.)
        } else {
            estimate.max(needed).max(2.)
        };
        let columns = columns as usize;
        let width = ((size.x + gap) / columns as f32 - gap).max(1.);
        let height = if list {
            (if home.compact { 88. } else { 108. }) * u
        } else {
            width * ratio
        };
        Self {
            columns,
            gap,
            row_gap,
            width,
            height,
            caption,
        }
    }
}

#[test]
fn short_windows_use_whole_rows_even_when_swift_needs_more_than_ten_columns() {
    let mut home = personal::Home {
        grid: true,
        ..Default::default()
    };
    for titles in [false, true] {
        home.show_titles = titles;
        for spacing in 0..3 {
            home.spacing = spacing;
            for room in [egui::vec2(1510., 690.), egui::vec2(1820., 640.)] {
                let banner = Grid::banner_height(room, 1., &home);
                let grid = Grid::media(room - egui::vec2(0., banner), 1., &home);
                let height = 2. * (grid.height + grid.caption) + grid.row_gap;
                assert!(height + banner <= room.y + 0.01);
            }
        }
    }
}

#[test]
fn media_grid_keeps_whole_rows_and_restores_the_saved_look() {
    let mut pref = personal::Home {
        grid: true,
        ..Default::default()
    };
    let room = egui::vec2(1127., 486.);
    let regular = Grid::media(room, 0.75, &pref);
    assert_eq!(regular.columns, 7);
    for display in 0..3 {
        for spacing in 0..3 {
            for titles in [false, true] {
                pref.display = display;
                pref.spacing = spacing;
                pref.show_titles = titles;
                let saved = serde_json::to_vec(&pref).unwrap();
                let restored: personal::Home = serde_json::from_slice(&saved).unwrap();
                assert_eq!(
                    (restored.display, restored.spacing, restored.show_titles),
                    (display, spacing, titles)
                );
                let g = Grid::media(room, 0.75, &restored);
                let n = g.columns as f32;
                assert!((n * g.width + (n - 1.) * g.gap - room.x).abs() < 0.01);
                let rows = if display == 1 { 1. } else { 2. };
                assert!(rows * (g.height + g.caption) + (rows - 1.) * g.row_gap <= room.y + 0.01);
                assert_eq!(g.caption > 0., titles && display != 2);
            }
        }
    }
    pref.grid = false;
    let list = Grid::media(room, 0.75, &pref);
    assert_eq!(list.height, 81.);
    assert_eq!(list.caption, 0.);
}

impl Dock {
    // The title card has the same actions, profile restrictions and keyboard
    // target as the sleeve, even in a two-column list.
    pub(super) fn title_card(&mut self, ui: &Ui, i: usize, r: Rect, active: bool, wide: bool) {
        let u = chrome::unit(ui.ctx().screen_rect().size());
        let p = ui.painter_at(r);
        let margin = 8. * u;
        let inner = r.shrink(margin);
        let item = &self.catalog.items[i];
        let h = &self.desk.home;
        let tint = Color::WHITE.gamma_multiply(0.74);
        let mut facts = Vec::new();
        if let Some(year) = release_year(item) {
            facts.push(year.to_string());
        }
        if let Some(ms) = home::duration(item, &self.lib) {
            facts.push(chrome::title_duration(&(ms / 60_000).to_string()));
        }
        if let Some(rating) = item.rating_milli.filter(|n| *n > 0) {
            let label = if h.english { "Rating" } else { "Note" };
            facts.push(format!("{label} {:.1}", f32::from(rating) / 1000.));
        }
        if let Some(genre)=item.genre.as_deref().filter(|s|!s.trim().is_empty()){
            facts.push(genre.into());
        } else if facts.is_empty() {
            facts.push(item.group.clone());
        }
        let title = self.desk.person.caption(item);
        let progress = self.lib.history.get(&item.id);
        let seen = progress.is_some() && self.lib.resume(&item.id) == 0;
        let star = self.lib.favorites.contains(&item.id);
        p.rect_filled(
            r,
            12. * u,
            Color::from_black_alpha(if active { 158 } else { 117 }),
        );
        let scene = if wide && !h.hide_artwork && !self.desk.person.contrast {
            item.logo
                .strip_prefix("demo-film-")
                .and_then(|s| s.parse::<usize>().ok())
                .filter(|n| *n < 4)
                .and_then(|n| {
                    self.desk
                        .art
                        .get(ui.ctx(), &format!("demo-landscape-{}", n % 3))
                })
        } else {
            None
        };
        let text = if let Some(texture) = scene {
            art::paint(&p, r, texture, true);
            chrome::shade(&p, r, false, &[(0.30, 0), (1., 224)]);
            r.shrink2(egui::vec2(14., if progress.is_some() { 18. } else { 12. }) * u)
        } else {
            let paper = Rect::from_min_size(
                inner.min,
                egui::vec2(
                    (inner.height() / 1.5).min(inner.width() * 0.44),
                    inner.height(),
                ),
            );
            if let Some(texture) = (!h.hide_artwork)
                .then(|| self.desk.art.get(ui.ctx(), &item.logo))
                .flatten()
            {
                p.rect_filled(paper, 2, Color::BLACK);
                art::paint(&p, paper.shrink(1.), texture, false);
            } else {
                sleeve_print(&mut self.desk.art, &p, paper, title, item);
            }
            Rect::from_min_max(
                paper.right_top() + egui::vec2(14. * u, 0.),
                inner.max - egui::vec2(if wide { 0. } else { 44. * u }, 0.),
            )
        };
        if text.is_positive() {
            let layout = |s: &str, font: FontId, color: Color, lines| {
                let mut job =
                    egui::text::LayoutJob::simple(s.to_owned(), font, color, text.width());
                job.wrap.max_rows = lines;
                p.layout_job(job)
            };
            let name = layout(
                title,
                chrome::bold(20. * u),
                Color::WHITE,
                if wide && scene.is_none() { 3 } else { 2 },
            );
            let info = layout(&facts.join(" · "), FontId::proportional(17. * u), tint, 1);
            let mut lines = vec![name, info];
            let gap = if scene.is_some() {
                3.
            } else if wide {
                7.
            } else {
                4.
            } * u;
            let mut height = lines[0].size().y + lines[1].size().y + gap;
            if wide && scene.is_none() && !self.desk.person.spoiler && !item.description.is_empty()
            {
                let room = ((text.height() - height - gap) / (21. * u)).floor() as usize;
                if room > 0 {
                    let story = layout(
                        &item.description,
                        FontId::proportional(17. * u),
                        tint,
                        room.min(4),
                    );
                    height += gap + story.size().y;
                    lines.push(story);
                }
            }
            let mut at = if scene.is_some() {
                text.left_bottom() - egui::vec2(0., height)
            } else {
                text.left_center() - egui::vec2(0., height * 0.5)
            };
            at.y = at.y.max(text.top());
            let labels = p.with_clip_rect(p.clip_rect().intersect(text));
            for line in lines {
                let step = line.size().y + gap;
                labels.galley(at, line, Color::WHITE);
                at.y += step;
            }
        }
        if star {
            p.text(
                inner.right_top(),
                Align2::RIGHT_TOP,
                "★",
                chrome::bold(21. * u),
                Color::GOLD,
            );
        }
        if seen {
            let at = inner.min + Vec2::splat(13. * u);
            p.circle_filled(at, 12. * u, Color::from_rgb(45, 163, 76));
            p.text(
                at,
                Align2::CENTER_CENTER,
                "✓",
                chrome::bold(18. * u),
                Color::WHITE,
            );
        } else if let Some(pos) = progress.filter(|b| b.length > 0) {
            let at = inner.left_bottom();
            let end = at
                + egui::vec2(
                    inner.width() * pos.at.min(pos.length) as f32 / pos.length as f32,
                    0.,
                );
            p.line_segment([at, end], Stroke::new(4. * u, self.desk.accent()));
        }
        let stroke = if active {
            Stroke::new(3. * u, chrome::selection(h.selection))
        } else {
            Stroke::new(1., Color::WHITE.gamma_multiply(0.10))
        };
        p.rect_stroke(r, 12. * u, stroke, StrokeKind::Inside);
    }
}

// CatalogSleeveArtwork / TitleFacts.printed: the provider's language prefix
// and final year are separate from the title used for the printer's ink.
pub(super) fn printed_name(name: &str) -> (&str, Option<&str>) {
    let mut name = name.trim();
    if let Some(prefix) = dock_core::title_label(name) {
        let marker = Item {
            group: prefix.to_owned(),
            ..Default::default()
        };
        if dock_core::language(&marker) != "unclassified" {
            let tail = name[prefix.len()..]
                .trim_start()
                .trim_start_matches(['-', '|', ':', '–', '—'])
                .trim();
            if !tail.is_empty() {
                name = tail;
            }
        }
    }
    if let Some((title, year)) = name.strip_suffix(')').and_then(|s| s.rsplit_once('(')) {
        if year.len() == 4
            && year
                .parse::<u16>()
                .is_ok_and(|n| (1880..=2100).contains(&n))
            && !title.trim().is_empty()
        {
            return (title.trim_end(), Some(year));
        }
    }
    (name, None)
}

// Keep the provider's date when a profile has renamed a title. The original
// name still carries the release year on playlists without a separate field.
pub(super) fn release_year(item: &Item) -> Option<u16> {
    item.year
        .filter(|n| (1800..2200).contains(n))
        .or_else(|| printed_name(&item.title).1?.parse().ok())
}

#[test]
fn sleeve_year_survives_rename_and_missing_provider_data() {
    let mut film = Item {
        title: "Film (2005)".into(),
        year: Some(1999),
        ..Default::default()
    };
    assert_eq!(release_year(&film), Some(1999));
    film.year = Some(0);
    assert_eq!(release_year(&film), Some(2005));
    film.title = "1984".into();
    assert_eq!(release_year(&film), None);
}

fn ink(title: &str) -> usize {
    title
        .to_lowercase()
        .chars()
        .fold(2_166_136_261_u32, |hash, c| {
            (hash ^ c as u32).wrapping_mul(16_777_619)
        }) as usize
        % 8
}
pub(super) fn sleeve_print(
    art: &mut art::Art,
    p: &egui::Painter,
    rect: Rect,
    name: &str,
    item: &Item,
) {
    const INKS: [(Color, Color); 8] = [
        (Color::from_rgb(41, 107, 120), Color::from_rgb(13, 41, 51)),
        (Color::from_rgb(77, 69, 143), Color::from_rgb(26, 20, 61)),
        (Color::from_rgb(133, 61, 102), Color::from_rgb(51, 18, 41)),
        (Color::from_rgb(153, 84, 48), Color::from_rgb(59, 26, 15)),
        (Color::from_rgb(97, 112, 56), Color::from_rgb(31, 41, 18)),
        (Color::from_rgb(61, 92, 143), Color::from_rgb(18, 31, 61)),
        (Color::from_rgb(140, 51, 56), Color::from_rgb(54, 15, 20)),
        (Color::from_rgb(84, 92, 107), Color::from_rgb(26, 28, 36)),
    ];
    let (title, _) = printed_name(name);
    let year = release_year(item);
    let series = item.kind == Kind::Series;
    let (a, b) = INKS[ink(title)];
    let p = p.with_clip_rect(rect.intersect(p.clip_rect()));
    let w = rect.width();
    chrome::gradient(&p, rect, a, b, false);
    if let Some((id, _)) = art.symbol(p.ctx(), if series { 3 } else { 2 }) {
        p.image(
            id,
            Rect::from_center_size(
                rect.center_top() + egui::vec2(0., w * 0.33),
                egui::vec2(0.34, 0.27) * w,
            ),
            Rect::from_min_size(egui::Pos2::ZERO, Vec2::splat(1.)),
            Color::WHITE.gamma_multiply(0.16),
        );
    }
    let mut job = egui::text::LayoutJob::simple(
        title.into(),
        chrome::bold((w * 0.105).max(11.)),
        Color::WHITE,
        w * 0.82,
    );
    job.wrap.max_rows = 4;
    let label = p.layout_job(job);
    let foot = rect.left_bottom() + egui::vec2(w * 0.09, -w * 0.09);
    let year = year.map(|s| {
        p.layout_no_wrap(
            s.to_string(),
            FontId::proportional((w * 0.075).max(9.)),
            Color::WHITE.gamma_multiply(0.74),
        )
    });
    let name_pos = foot
        - egui::vec2(
            0.,
            label.size().y + year.as_ref().map_or(0., |y| y.size().y + w * 0.025),
        );
    let shade = Rect::from_min_max(egui::pos2(rect.left(), name_pos.y - w * 0.20), rect.max);
    chrome::gradient(
        &p,
        shade,
        Color::TRANSPARENT,
        Color::from_black_alpha(128),
        false,
    );
    p.galley(name_pos, label, Color::WHITE);
    if let Some(g) = year {
        p.galley(foot - egui::vec2(0., g.size().y), g, Color::WHITE);
    }
}
pub(super) fn count(n: usize) -> String {
    let raw = n.to_string();
    let mut result = String::new();
    for (i, c) in raw.chars().enumerate() {
        if i > 0 && (raw.len() - i).is_multiple_of(3) {
            result.push(' ')
        }
        result.push(c);
    }
    result
}

pub(super) fn section(ui: &mut Ui, title: &str, tint: Color, u: f32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 23. * u), Sense::hover());
    let p = ui.painter_at(r);
    let mut job =
        egui::text::LayoutJob::simple_singleline(title.to_uppercase(), chrome::bold(16. * u), tint);
    job.sections[0].format.extra_letter_spacing = 2. * u;
    let g = p.layout_job(job);
    let at = r.left_center() + egui::vec2(12. * u, 0.);
    let start = at.x + g.size().x + 12. * u;
    p.galley(at - egui::vec2(0., g.size().y / 2.), g, tint);
    if start < r.max.x - 12. * u {
        p.hline(
            start..=r.max.x - 12. * u,
            at.y,
            Stroke::new(1., tint.gamma_multiply(0.27)),
        );
    }
}

pub(super) fn search(
    ui: &mut Ui,
    art: &mut art::Art,
    query: &mut String,
    (hint, english): (&str, bool),
    request: bool,
    color: Color,
    u: f32,
) -> bool {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(egui::vec2(w, 46. * u), Sense::hover());
    let r = r.shrink2(egui::vec2(12. * u, 0.));
    let icon = Rect::from_center_size(
        r.left_center() + egui::vec2(10. * u, 0.),
        Vec2::splat(20. * u),
    );
    let search = ui.interact(icon, ui.id().with("magnifier"), Sense::click());
    if let Some(t) = art.symbol(ui.ctx(), 4) {
        ui.painter().image(
            t.0,
            icon,
            Rect::from_min_size(egui::Pos2::ZERO, Vec2::splat(1.)),
            color,
        );
    }
    let mut edit = r;
    edit.min.x += 28. * u;
    let mut changed = false;
    if !query.is_empty() {
        edit.max.x -= 28. * u;
        let clear = Rect::from_center_size(
            r.right_center() - egui::vec2(10. * u, 0.),
            Vec2::splat(24. * u),
        );
        let c = ui.interact(clear, ui.id().with("clear"), Sense::click());
        ui.painter().text(
            clear.center(),
            Align2::CENTER_CENTER,
            "×",
            chrome::bold(24. * u),
            color,
        );
        if c.on_hover_text(desk::translated(english, "Effacer"))
            .clicked()
        {
            query.clear();
            changed = true;
        }
    }
    let field = ui.put(
        edit,
        egui::TextEdit::singleline(query)
            .font(FontId::proportional(20. * u))
            .hint_text(
                RichText::new(desk::translated(english, hint)).color(color.gamma_multiply(0.85)),
            )
            .vertical_align(egui::Align::Center)
            .frame(false),
    );
    if request || search.clicked() {
        field.request_focus();
    }
    field.changed() || changed
}

#[cfg(test)]
mod catalog_tests {
    use super::*;
    #[test]
    fn catalog_switches_axis_without_losing_a_deep_selection() {
        let ctx = Context::default();
        let mut d = Dock::default();
        d.catalog.items = (0..4_096)
            .map(|id| Item {
                id: id.to_string(),
                title: format!("FR - Film {id} (1999)"),
                kind: Kind::Movie,
                ..Default::default()
            })
            .collect();
        d.desk.index(&d.catalog);
        d.desk.space = 2;
        d.tab = 2;
        d.desk.home.grid = true;
        d.filter();
        d.desk.cursor = 3011;
        for across in [false, true] {
            d.desk.home.horizontal = across;
            d.desk.jump = true;
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1440., 900.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| d.catalog_screen(ui));
                },
            );
            assert!(out.shapes.len() < 2000);
            assert_eq!(d.desk.cursor, 3011);
            let span = d.desk.columns;
            assert!(span > 1);
            let key = if across {
                Key::ArrowRight
            } else {
                Key::ArrowDown
            };
            let _ = ctx.run(
                egui::RawInput {
                    events: vec![egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Default::default(),
                    }],
                    ..Default::default()
                },
                |ctx| d.shortcuts(ctx),
            );
            assert_eq!(d.desk.cursor, 3011 + span);
            d.desk.cursor = 3011;
        }
    }

    #[test]
    fn printed_sleeves_keep_words_and_extract_year() {
        for (src, n) in [
            ("FR - La dernière séance 2 (2002)", 2),
            ("FR - Au-delà des dunes 2 (2003)", 4),
        ] {
            let (title, year) = printed_name(src);
            assert!(year.is_some() && !title.starts_with("FR"));
            assert_eq!(ink(title), n);
        }
        assert_eq!(
            printed_name("Une histoire (Partie 2)"),
            ("Une histoire (Partie 2)", None)
        );
        assert_eq!(printed_name("Le film (1879)"), ("Le film (1879)", None));
        assert_eq!(count(58093), "58 093");
    }
}
