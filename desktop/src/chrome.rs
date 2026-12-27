use super::*;
use egui::{Align2, FontId, Rect, Stroke, StrokeKind};
pub fn unit(size: Vec2) -> f32 {
    (((size.x / 1920.).min(size.y / 1080.) * 100.).round() / 100.).clamp(0.5, 1.8)
}
pub fn bold(size: f32) -> FontId {
    if cfg!(target_os = "macos") && !cfg!(test) {
        FontId::new(size, egui::FontFamily::Name("heavy".into()))
    } else {
        FontId::proportional(size)
    }
}
pub fn color(dest: usize) -> Color {
    match dest {
        1 => Color::from_rgb(74, 203, 244),
        2 => Color::from_rgb(255, 136, 44),
        3 => Color::from_rgb(188, 82, 220),
        4 => Color::from_rgb(77, 219, 184),
        5 => Color::from_rgb(255, 216, 20),
        _ => Color::from_rgb(158, 174, 204),
    }
}
pub fn gradient(p: &egui::Painter, r: Rect, a: Color, b: Color, horizontal: bool) {
    let mut m = egui::Mesh::default();
    for (pt, c) in [
        (r.left_top(), a),
        (r.right_top(), if horizontal { b } else { a }),
        (r.left_bottom(), if horizontal { a } else { b }),
        (r.right_bottom(), b),
    ] {
        m.colored_vertex(pt, c)
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(1, 2, 3);
    p.add(m);
}
pub fn shade(p: &egui::Painter, r: Rect, horizontal: bool, stops: &[(f32, u8)]) {
    for pair in stops.windows(2) {
        let [(a, alpha), (b, beta)] = [pair[0], pair[1]];
        let mut region = r;
        let axis = usize::from(!horizontal);
        region.min[axis] += a * r.size()[axis];
        region.max[axis] = r.min[axis] + b * r.size()[axis];
        gradient(
            p,
            region,
            Color::from_black_alpha(alpha),
            Color::from_black_alpha(beta),
            horizontal,
        );
    }
}
pub fn glass(p: &egui::Painter, r: Rect, radius: f32, theme: usize) {
    if theme == 4 {
        return;
    }
    let radius = if (10..=14).contains(&theme) {
        0
    } else {
        radius as u8
    };
    let base = match theme {
        2 | 3 => Color::from_rgba_unmultiplied(10, 11, 19, 216),
        5 => Color::from_rgba_unmultiplied(96, 103, 116, 214),
        7 => Color::from_rgba_unmultiplied(157, 181, 201, 175),
        8 | 9 => Color::from_rgb(53, 76, 111),
        10 => Color::from_gray(191),
        11 => Color::from_gray(171),
        12 => Color::from_rgb(0, 84, 171),
        13 => Color::from_rgb(0, 148, 0),
        14 => Color::BLACK,
        17 => Color::from_rgb(25, 27, 34),
        18 => Color::from_rgb(60, 39, 13),
        19 => Color::from_rgb(198, 196, 186),
        _ => Color::from_rgba_unmultiplied(55, 58, 66, 201),
    };
    p.rect_filled(
        r.translate(egui::vec2(0., 3.)),
        radius,
        Color::from_black_alpha(42),
    );
    p.rect_filled(r, radius, base);
    p.rect_stroke(
        r,
        radius,
        Stroke::new(
            1.1,
            if theme == 3 {
                MINT
            } else {
                Color::from_white_alpha(60)
            },
        ),
        StrokeKind::Inside,
    );
}
// Keep the antialiased edge from egui and interpolate the two SwiftUI stops
// across it. Each tile needs a single mesh, without rows of scissor rectangles.
pub fn tile_gradient(
    p: &egui::Painter,
    r: Rect,
    radius: u8,
    fill: Option<(Color, Color)>,
    rim: (Color, Color),
) {
    use egui::epaint::{RectShape, Tessellator};
    let mut t = Tessellator::new(
        p.ctx().pixels_per_point(),
        Default::default(),
        [1, 1],
        Vec::new(),
    );
    let mut mesh = egui::Mesh::default();
    let mut draw = |shape, a: Color, b: Color| {
        let start = mesh.vertices.len();
        t.tessellate_rect(&shape, &mut mesh);
        for v in &mut mesh.vertices[start..] {
            let y = ((v.pos.y - r.top()) / r.height()).clamp(0., 1.);
            v.color = a
                .lerp_to_gamma(b, y)
                .gamma_multiply(v.color.a() as f32 / 255.);
        }
    };
    if let Some((a, b)) = fill {
        draw(RectShape::filled(r, radius, Color::WHITE), a, b);
    }
    draw(
        RectShape::stroke(r, radius, Stroke::new(1., Color::WHITE), StrokeKind::Inside),
        rim.0,
        rim.1,
    );
    p.add(mesh);
}
pub fn tile(p: &egui::Painter, r: Rect, round: u8, col: Color, focus: bool, theme: usize) {
    let (a, b) = match theme {
        1 => (0.95, 0.61),
        3 => (0.10, 0.10),
        _ if focus => (0.74, 0.36),
        _ => (0.52, 0.18),
    };
    tile_gradient(
        p,
        r,
        round,
        (theme != 4).then(|| (col.gamma_multiply(a), col.gamma_multiply(b))),
        (
            Color::WHITE.gamma_multiply(if focus { 0.66 } else { 0.46 }),
            col.gamma_multiply(0.28),
        ),
    );
    if focus && theme != 0 {
        p.rect_stroke(
            r.expand(1.),
            round,
            Stroke::new(2., Color::WHITE),
            StrokeKind::Inside,
        );
    }
}
pub fn clock(p: &egui::Painter, r: Rect, u: f32, english: bool) {
    use chrono::Datelike;
    let t = chrono::Local::now();
    let date = if english {
        t.format("%A %d %B").to_string()
    } else {
        format!(
            "{} {} {}",
            ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"]
                [t.weekday().num_days_from_monday() as usize],
            t.day(),
            [
                "janvier",
                "février",
                "mars",
                "avril",
                "mai",
                "juin",
                "juillet",
                "août",
                "septembre",
                "octobre",
                "novembre",
                "décembre"
            ][t.month0() as usize]
        )
    };
    let end = r.right_top() + egui::vec2(-42., 24.) * u;
    p.text(
        end,
        Align2::RIGHT_TOP,
        t.format("%H:%M").to_string(),
        bold(22. * u),
        Color::WHITE,
    );
    p.text(
        end - egui::vec2(77. * u, 0.),
        Align2::RIGHT_TOP,
        date,
        FontId::proportional(22. * u),
        Color::from_white_alpha(204),
    );
}
impl Dock {
    pub fn source_label(&self) -> String {
        let Some(src) = &self.source else {
            return String::new();
        };
        if matches!(src,Source::Playlist(v) if v=="demo") {
            return "Catalogue local de démonstration".into();
        }
        let id = src.id();
        self.desk
            .home
            .sources
            .iter()
            .find(|s| s.id == id)
            .map_or_else(|| "Ma bibliothèque".into(), |s| s.name.clone())
    }
    pub fn home_page(&mut self, ui: &mut Ui) {
        let r = ui.ctx().screen_rect();
        let u = unit(r.size());
        let p = ui.painter().clone();
        let dest = self
            .desk
            .home
            .order
            .get(self.desk.focus)
            .copied()
            .unwrap_or(1);
        let x = 72. * u;
        let y = 58. * u;
        let pos = |x: f32, y: f32| r.left_top() + egui::vec2(x, y);
        clock(
            &p,
            r.shrink2(egui::vec2(30. * u, 20. * u)),
            u,
            self.desk.home.english,
        );
        ui.ctx().request_repaint_after(Duration::from_secs(8));
        let mut wordmark = egui::text::LayoutJob::simple_singleline(
            "DOCK IPTV".into(),
            bold(23. * u),
            Color::WHITE,
        );
        wordmark.sections[0].format.extra_letter_spacing = 2.4 * u;
        let title = p.layout_job(wordmark);
        let header = Rect::from_min_size(pos(x, y + 2. * u - title.size().y * 0.5), title.size());
        p.galley(header.min, title, Color::WHITE);
        p.rect_filled(
            Rect::from_center_size(pos(header.max.x + 16. * u, y), egui::vec2(1., 16. * u)),
            0,
            Color::from_white_alpha(99),
        );
        let label = p.text(
            pos(header.max.x + 33. * u, y + 2. * u),
            Align2::LEFT_CENTER,
            self.source_label(),
            FontId::proportional(22. * u),
            Color::from_white_alpha(223),
        );
        if ui
            .interact(
                header.union(label),
                egui::Id::new("source-name"),
                egui::Sense::click(),
            )
            .on_hover_text("Sources et profils")
            .clicked()
        {
            self.desk.settings = 4;
            self.go(6);
            return;
        }
        if self.catalog.items.is_empty() {
            ui.add_space(137. * u);
            self.first_run(ui);
            return;
        }
        let count = self.desk.counts.get(dest).copied().unwrap_or_default();
        let sub = match dest {
            1 => format!(
                "{count} chaîne{} en direct",
                if count > 1 { "s" } else { "" }
            ),
            2 => format!("{count} film{}", if count > 1 { "s" } else { "" }),
            3 => format!("{count} série{}", if count > 1 { "s" } else { "" }),
            4 => "Trouver un titre".into(),
            5 => format!(
                "{} listes · {} titres",
                self.desk.person.shelves.len() + 3,
                self.lib.favorites.len()
            ),
            _ => "Sources, interface, dock et lecture".into(),
        };
        let row = self.desk.featured.get(dest).cloned().unwrap_or_default();
        let title = self.desk.t(desk::NAMES[dest]);
        let current = self
            .desk
            .home_focus
            .and_then(|i| self.catalog.items.get(i))
            .filter(|it| self.desk.person.permits(it));
        if row.is_empty() {
            p.text(
                r.center() - egui::vec2(0., 175. * u),
                Align2::CENTER_CENTER,
                title,
                bold(74. * u),
                Color::WHITE,
            );
            p.text(
                r.center() - egui::vec2(0., 108. * u),
                Align2::CENTER_CENTER,
                &sub,
                FontId::proportional(26. * u),
                Color::from_white_alpha(223),
            );
            return;
        }
        let cover = (r.height() - 765. * u).clamp(190. * u, 430. * u);
        let top = (if self.desk.rail.visible.is_empty() {
            196.
        } else {
            226.
        }) * u
            + ((r.height() - 1195. * u) * 0.4).max(0.);
        p.text(
            pos(x, top - 4. * u),
            Align2::LEFT_TOP,
            current.map_or(title, |it| self.desk.person.caption(it)),
            bold(if current.is_some() { 46. * u } else { 56. * u }),
            Color::WHITE,
        );
        p.text(
            pos(x, top + 72. * u),
            Align2::LEFT_TOP,
            current.map_or(sub.as_str(), |it| &it.group),
            FontId::proportional(23. * u),
            Color::from_white_alpha(223),
        );
        let headings = self.desk.featured_groups[dest].clone();
        let two = dest == 1 && (cover - 26. * u) * 0.5 - 50. * u >= 250. * u * 9. / 16.;
        self.desk.channel_lines = if two { 2 } else { 1 };
        let h = if two {
            (cover - 26. * u) * 0.5
        } else if dest == 1 {
            cover.min(284. * u)
        } else {
            cover
        };
        let w = if dest == 1 {
            (h - (if two { 50. } else { 65. }) * u) * 16. / 9.
        } else {
            h * 2. / 3.
        };
        let rows = if two { 2 } else { 1 };

        let mut open = None;
        let mut highlight = None;
        let shelf = Rect::from_min_max(pos(x, top + 127. * u), r.right_bottom());
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(shelf)
                .layout(egui::Layout::top_down(egui::Align::Min)),
            |ui| {
                ui.set_clip_rect(shelf);
                egui::ScrollArea::horizontal()
                    .id_salt(("featured", dest))
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(54. * u);
                        ui.horizontal_top(|ui| {
                            for (g, (start, heading)) in headings.iter().enumerate() {
                                let end = headings.get(g + 1).map_or(row.len(), |group| group.0);
                                let items = &row[*start..end];
                                let cols = items.len().div_ceil(rows);
                                if cols == 0 {
                                    continue;
                                }
                                ui.vertical(|ui| {
                                    ui.set_width(cols as f32 * (w + 26. * u) - 26. * u);
                                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                                    let r = ui.allocate_space(egui::vec2(w, 52. * u)).1;
                                    ui.painter().text(
                                        r.left_top() + egui::vec2(0., 2. * u),
                                        Align2::LEFT_TOP,
                                        self.desk.t(heading),
                                        bold(21. * u),
                                        Color::from_white_alpha(235),
                                    );
                                    ui.spacing_mut().item_spacing = Vec2::splat(26. * u);
                                    for y in 0..rows {
                                        ui.horizontal(|ui| {
                                            for &i in items.iter().skip(y * cols).take(cols) {
                                                let (rect, resp) = ui.allocate_exact_size(
                                                    egui::vec2(w, h),
                                                    egui::Sense::click(),
                                                );
                                                if !self.desk.bar && self.desk.home_focus == Some(i)
                                                {
                                                    ui.scroll_to_rect(rect, None);
                                                }
                                                if !ui.is_rect_visible(rect) {
                                                    continue;
                                                }
                                                let active = resp.hovered()
                                                    || !self.desk.bar
                                                        && self.desk.home_focus == Some(i);
                                                self.sleeve(ui, i, rect, active, None);
                                                if resp.hovered() {
                                                    highlight = Some(i)
                                                }
                                                if resp.clicked() {
                                                    open = Some(i)
                                                }
                                                if resp.secondary_clicked() {
                                                    self.organise(i)
                                                }
                                            }
                                        });
                                    }
                                });
                            }
                        });
                    });
            },
        );
        if self.desk.bar {
            self.desk.home_focus = highlight
        }
        if let Some(i) = open {
            self.show_title(ui.ctx(), i)
        }
    }
    pub fn organise(&mut self, i: usize) {
        self.desk.manage = Some(i);
        self.desk.edit_title = self.desk.person.caption(&self.catalog.items[i]).into();
    }
    pub fn sleeve(&mut self, ui: &Ui, i: usize, r: Rect, active: bool, num: Option<usize>) {
        let item = &self.catalog.items[i];
        let live = item.kind == Kind::Live;
        let p = ui.painter().clone();
        let u = unit(ui.ctx().screen_rect().size());
        let image = if live {
            Rect::from_min_size(r.min, egui::vec2(r.width(), r.width() * 9. / 16.))
        } else {
            r
        };
        let radius = if live { 10. * u } else { 4. * u };
        p.rect_filled(image, radius as u8, Color::from_rgb(15, 18, 24));
        if live {
            let inner = image.shrink(1.);
            gradient(
                &p,
                inner,
                Color::from_rgb(31, 35, 46),
                Color::from_rgb(11, 14, 20),
                false,
            );
        }
        let title = self.desk.person.caption(item);
        if let Some(t) = self.desk.art.get(ui.ctx(), &item.logo) {
            let logo = if live {
                Rect::from_center_size(
                    image.center(),
                    image.size() * if self.desk.space == 0 { 0.56 } else { 0.50 },
                )
            } else {
                image.shrink(1.)
            };
            art::paint(&p, logo, t, !live);
        } else {
            let text = p.layout(
                title.to_string(),
                bold(21. * u),
                Color::WHITE,
                image.width() - 14.,
            );
            p.with_clip_rect(image.intersect(p.clip_rect())).galley(
                image.center() - text.size() * 0.5,
                text,
                Color::WHITE,
            );
        }
        if live
            && num.is_some()
            && self.desk.space == 1
            && self.results.get(self.desk.cursor) == Some(&i)
            && ui.is_rect_visible(image)
        {
            self.preview.visible = Some(i);
            if let Some(tex) = self
                .preview
                .active
                .as_ref()
                .filter(|s| s.item.id == item.id && s.item.url == item.url)
                .and_then(|s| s.texture.as_ref())
            {
                p.rect_filled(image, 4, Color::BLACK);
                art::paint(&p, image, (tex.id(), tex.size_vec2()), false);
                let label = Rect::from_min_size(
                    image.left_bottom() + egui::vec2(8., -32.) * u,
                    egui::vec2(100., 24.) * u,
                );
                p.rect_filled(label, 3, Color::from_rgb(185, 19, 29));
                p.text(
                    label.center(),
                    Align2::CENTER_CENTER,
                    "EN DIRECT",
                    bold(15. * u),
                    Color::WHITE,
                );
            }
        }
        if active {
            p.rect_stroke(
                image,
                radius as u8,
                Stroke::new(
                    3. * u,
                    [
                        Color::RED,
                        Color::from_rgb(255, 152, 22),
                        Color::YELLOW,
                        Color::GREEN,
                        Color::LIGHT_BLUE,
                        Color::from_rgb(194, 124, 249),
                        Color::from_rgb(255, 93, 168),
                        Color::WHITE,
                    ][self.desk.home.selection.min(7)],
                ),
                StrokeKind::Inside,
            );
        } else {
            p.rect_stroke(
                image,
                radius as u8,
                Stroke::new(1., Color::from_white_alpha(if live { 5 } else { 24 })),
                StrokeKind::Inside,
            );
        }
        if let Some(n) = num {
            let center = image.left_top() + egui::vec2(20., 20.) * u;
            p.circle_filled(center, 12. * u, Color::from_black_alpha(173));
            p.text(
                center,
                Align2::CENTER_CENTER,
                n.to_string(),
                bold(12. * u),
                Color::WHITE,
            );
        }
        if self.lib.favorites.contains(&item.id) {
            let at = image.right_top() + egui::vec2(-27., 27.) * u;
            p.circle_filled(at, 17. * u, Color::from_black_alpha(185));
            p.text(
                at,
                Align2::CENTER_CENTER,
                "★",
                FontId::proportional(21. * u),
                Color::GOLD,
            );
        }
        if let Some(b) = self.lib.history.get(&item.id) {
            p.rect_filled(
                Rect::from_min_size(
                    image.left_bottom() - egui::vec2(0., 4.),
                    egui::vec2(image.width() * b.at as f32 / b.length.max(1) as f32, 4.),
                ),
                2,
                MINT,
            );
        }
        if live {
            let start =
                image.left_bottom() + egui::vec2(if num.is_some() { 17. } else { 4. }, 6.) * u;
            let p = p.with_clip_rect(p.clip_rect().intersect(r));
            p.text(start, Align2::LEFT_TOP, title, bold(18.5 * u), Color::WHITE);
            let line = self
                .guide
                .as_ref()
                .and_then(|g| g.current(item, now() as i64))
                .map_or(&item.group, |g| &g.title);
            p.text(
                start + egui::vec2(0., 23. * u),
                Align2::LEFT_TOP,
                line,
                FontId::proportional(15. * u),
                Color::from_white_alpha(209),
            );
        }
    }
}

impl Dock {
    pub fn nav_icon(&mut self, ui: &mut Ui, n: usize, label: &str, size: f32) -> bool {
        let (r, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());
        let p = ui.painter();
        p.circle_filled(
            r.center(),
            size * 0.49,
            Color::from_white_alpha(if resp.hovered() { 65 } else { 25 }),
        );
        if let Some(t) = self.desk.art.symbol(ui.ctx(), n) {
            art::paint(p, r.shrink(size * 0.215), t, false)
        } else {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                match n {
                    0 => "⌂",
                    7 => "‹",
                    8 => "↻",
                    15 => "▤",
                    _ => "·",
                },
                bold(size * 0.7),
                Color::WHITE,
            );
        }
        resp.on_hover_text(label).clicked()
    }
    pub fn catalog_screen(&mut self, ui: &mut Ui) {
        let size = ui.ctx().screen_rect().size();
        let u = unit(size);
        let live = self.desk.space == 1;
        let space = self.desk.space.min(3);
        let count = self.desk.counts[space];
        let tint = Color::from_rgb(255, 195, 99);
        let text = Color::from_rgb(105, 231, 236);
        let mut changed = false;
        let original = space;
        let height = ui.available_height();
        ui.spacing_mut().item_spacing = Vec2::splat(7. * u);
        ui.horizontal_top(|ui| {
            ui.add_space(10. * u);
            if !self.desk.folded {
                ui.allocate_ui_with_layout(
                    egui::vec2(318. * u, height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(318. * u);
                        ui.spacing_mut().item_spacing = Vec2::splat(6. * u);
                        ui.add_space(17. * u);
                        ui.horizontal(|ui| {
                            if self.nav_icon(ui, 7, "Retour", 38. * u) {
                                self.back()
                            }
                            if self.nav_icon(ui, 0, "Accueil", 38. * u) {
                                self.go(0)
                            }
                            ui.label(
                                RichText::new(self.desk.t(desk::NAMES[space]).to_uppercase())
                                    .font(bold(20. * u))
                                    .color(tint)
                                    .extra_letter_spacing(1.),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if self.nav_icon(ui, 15, "Replier la colonne", 38. * u) {
                                        self.desk.folded = true;
                                    }
                                },
                            );
                        });
                        if live
                            && ui
                                .add_sized(
                                    [ui.available_width(), 49. * u],
                                    egui::Button::new(
                                        RichText::new("Guide TV").font(bold(21. * u)).color(INK),
                                    )
                                    .fill(tint)
                                    .corner_radius(25. * u),
                                )
                                .clicked()
                        {
                            self.go(7)
                        }
                        ui.horizontal(|ui| {
                            self.nav_icon(ui, 4, "Filtrer", 30. * u);
                            ui.add_sized(
                                [ui.available_width(), 50. * u],
                                egui::TextEdit::singleline(&mut self.desk.search_group)
                                    .font(FontId::proportional(20. * u))
                                    .hint_text(RichText::new("Filtrer les catégories").color(text))
                                    .frame(false),
                            );
                        });
                        if self.desk.totals.len() > 1 || live || !self.desk.locale.is_empty() {
                            let label = |code: &str| {
                                if code.is_empty() {
                                    if live {
                                        "Tous les pays".into()
                                    } else {
                                        "Toutes les langues".into()
                                    }
                                } else if code == "unclassified" {
                                    "Non classé".into()
                                } else if live {
                                    dock_core::country_name(code).to_owned()
                                } else {
                                    dock_core::language_name(code).to_owned()
                                }
                            };
                            egui::ComboBox::from_id_salt("select-code")
                                .selected_text(
                                    RichText::new(label(&self.desk.locale))
                                        .font(bold(20. * u))
                                        .color(text),
                                )
                                .width(ui.available_width())
                                .show_ui(ui, |ui| {
                                    changed |= ui
                                        .selectable_value(
                                            &mut self.desk.locale,
                                            String::new(),
                                            label(""),
                                        )
                                        .changed();
                                    for &(code, n) in &self.desk.totals {
                                        changed |= ui
                                            .selectable_value(
                                                &mut self.desk.locale,
                                                code.to_string(),
                                                format!("{}  ·  {n}", label(code)),
                                            )
                                            .changed();
                                    }
                                });
                            if changed {
                                self.group.clear()
                            }
                        }
                        ui.add_space(4. * u);
                        for (n, title) in [
                            [
                                "",
                                "Toutes les chaînes",
                                "Tous les films",
                                "Toutes les séries",
                            ][space],
                            "★  Favoris",
                            "À reprendre",
                        ]
                        .iter()
                        .enumerate()
                        {
                            if n == 2 && live {
                                continue;
                            }
                            let active = n == self.desk.scope && self.group.is_empty();
                            let (r, resp) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 50. * u),
                                egui::Sense::click(),
                            );
                            let p = ui.painter_at(r);
                            let amount = if active {
                                0.29
                            } else if resp.hovered() {
                                0.19
                            } else {
                                0.09
                            };
                            p.rect_filled(r, 13. * u, text.gamma_multiply(amount));
                            let symbol = [20, 5, 40][n];
                            let has_symbol =
                                if let Some((id, _)) = self.desk.art.symbol(ui.ctx(), symbol) {
                                    p.image(
                                        id,
                                        Rect::from_center_size(
                                            r.left_center() + egui::vec2(23. * u, 0.),
                                            Vec2::splat(18. * u),
                                        ),
                                        Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                                        if n == 1 { Color::GOLD } else { text },
                                    );
                                    true
                                } else {
                                    false
                                };
                            let label = if has_symbol {
                                title.trim_start_matches("★  ")
                            } else {
                                title
                            };
                            p.text(
                                r.left_center() + egui::vec2(43. * u, 0.),
                                Align2::LEFT_CENTER,
                                label,
                                bold(20. * u),
                                text,
                            );
                            let suffix = if active { " ✓" } else { "" };
                            p.text(
                                r.right_center() - egui::vec2(14. * u, 0.),
                                Align2::RIGHT_CENTER,
                                format!("{}{suffix}", self.desk.subset[n]),
                                FontId::proportional(17. * u),
                                text,
                            );
                            if resp.clicked() {
                                self.desk.scope = n;
                                self.group.clear();
                                changed = true;
                            }
                        }
                        ui.add_space(8. * u);
                        ui.label(
                            RichText::new("  CATÉGORIES")
                                .font(bold(15. * u))
                                .extra_letter_spacing(1.3)
                                .color(tint),
                        );
                        let query = self.desk.search_group.to_lowercase();
                        let groups: Vec<_> = self
                            .desk
                            .filtered_groups
                            .iter()
                            .enumerate()
                            .filter(|(_, r)| {
                                query.is_empty() || r.0.to_lowercase().contains(&query)
                            })
                            .collect();
                        egui::ScrollArea::vertical().id_salt("list-cats").show_rows(
                            ui,
                            47. * u,
                            groups.len(),
                            |ui, range| {
                                for n in range {
                                    let (pos, (g, count)) = groups[n];
                                    let (r, resp) = ui.allocate_exact_size(
                                        egui::vec2(ui.available_width(), 47. * u),
                                        egui::Sense::click(),
                                    );
                                    let p = ui.painter_at(r);
                                    if g == &self.group
                                        || resp.hovered()
                                        || self.desk.zone == 2 && pos + 1 == self.desk.category
                                    {
                                        p.rect_filled(r, 10, text.gamma_multiply(0.23));
                                    }
                                    if let Some((id, _)) = self.desk.art.symbol(ui.ctx(), 39) {
                                        p.image(
                                            id,
                                            Rect::from_center_size(
                                                r.left_center() + egui::vec2(23. * u, 0.),
                                                egui::vec2(20. * u, 16. * u),
                                            ),
                                            Rect::from_min_max(
                                                egui::Pos2::ZERO,
                                                egui::pos2(1., 1.),
                                            ),
                                            Color::LIGHT_GRAY,
                                        );
                                    }
                                    p.with_clip_rect(r.shrink2(egui::vec2(38. * u, 0.))).text(
                                        r.left_center() + egui::vec2(42. * u, 0.),
                                        Align2::LEFT_CENTER,
                                        g,
                                        FontId::proportional(21. * u),
                                        Color::WHITE,
                                    );
                                    p.text(
                                        r.right_center() - egui::vec2(10. * u, 0.),
                                        Align2::RIGHT_CENTER,
                                        count.to_string(),
                                        FontId::proportional(16. * u),
                                        Color::LIGHT_GRAY,
                                    );
                                    if resp.clicked() {
                                        if self.group == *g {
                                            self.group.clear();
                                            self.desk.category = 0
                                        } else {
                                            self.group.clone_from(g);
                                            self.desk.category = pos + 1;
                                        }
                                        changed = true;
                                    }
                                }
                            },
                        );
                    },
                );
                ui.add_space(18. * u);
            }
            if self.desk.space != original {
                return;
            }
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                let section = if self.desk.space == 2 {
                    "Cinéma"
                } else {
                    desk::NAMES[space]
                };
                let noun = ["", "chaînes", "films", "séries"][space];
                let line = format!("{count} {noun} · {}", self.source_label());
                ui.horizontal(|ui| {
                    if self.desk.folded && self.nav_icon(ui, 15, "Ouvrir la colonne", 38. * u) {
                        self.desk.folded = false;
                    }
                    let (r, _) =
                        ui.allocate_exact_size(egui::vec2(376. * u, 62. * u), egui::Sense::hover());
                    let p = ui.painter_at(r);
                    p.text(
                        r.left_top(),
                        Align2::LEFT_TOP,
                        self.desk.t(section),
                        bold(28. * u),
                        Color::WHITE,
                    );
                    p.text(
                        r.left_bottom(),
                        Align2::LEFT_BOTTOM,
                        line,
                        FontId::proportional(17.5 * u),
                        Color::from_white_alpha(196),
                    );
                    let placeholder = [
                        "",
                        "Rechercher une chaîne",
                        "Rechercher un film",
                        "Rechercher une série",
                    ][space];
                    let w = (ui.available_width() - 315. * u).max(87. * u);
                    if self.nav_icon(ui, 4, "Recherche", 29. * u) {
                        self.desk.search_focus = true;
                    }
                    let search = ui.add_sized(
                        [w, 43. * u],
                        egui::TextEdit::singleline(&mut self.query)
                            .id(egui::Id::new("title_search"))
                            .frame(false)
                            .font(FontId::proportional(20. * u))
                            .hint_text(placeholder),
                    );
                    if self.desk.search_focus {
                        search.request_focus();
                        self.desk.search_focus = false
                    }
                    changed |= search.changed();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.menu_button("•••", |ui| {
                            ui.label("Affichage");
                            for (n, label) in ["Classique", "Grandes jaquettes", "Large", "Liste"]
                                .iter()
                                .enumerate()
                            {
                                if ui
                                    .selectable_value(&mut self.desk.display, n, *label)
                                    .clicked()
                                {
                                    self.desk.home.grid = n != 3;
                                    self.desk.changed = true;
                                    ui.close_menu()
                                }
                            }
                            ui.checkbox(&mut self.desk.show_titles, "Titres sous les jaquettes");
                            ui.separator();
                            for dest in [7, 8, 9, 6] {
                                if ui.button(desk::NAMES[dest]).clicked() {
                                    self.go(dest);
                                    ui.close_menu()
                                }
                            }
                            self.profile_menu(ui);
                        });
                        if self.import.is_some() || self.desk.store.is_some() {
                            ui.spinner();
                        } else if !self.desk.person.child
                            && self.nav_icon(ui, 8, "Actualiser", 43. * u)
                        {
                            if let Some(src) = self.source.clone() {
                                if matches!(&src,Source::Playlist(p) if p=="demo") {
                                    self.demo(ui.ctx())
                                } else {
                                    self.desk.remember =
                                        self.desk.home.sources.iter().any(|s| s.id == src.id());
                                    self.begin(ui.ctx(), src)
                                }
                            }
                        }
                        ui.menu_button("⇅", |ui| {
                            changed |= ui.checkbox(&mut self.sort, "A → Z").changed();
                            for (n, name) in ["Ordre de la source", "Année", "Initiale"]
                                .iter()
                                .enumerate()
                            {
                                changed |= ui
                                    .selectable_value(&mut self.desk.grouping, n, *name)
                                    .changed();
                            }
                        });
                    });
                });
                if !self.notice.is_empty() {
                    ui.horizontal(|ui| {
                        ui.colored_label(tint, &self.notice);
                        if ui.small_button("×").clicked() {
                            self.notice.clear()
                        }
                    });
                }
                if changed {
                    self.filter()
                }
                if self.desk.space != original {
                    return;
                }
                if self.results.is_empty() {
                    ui.label("Aucun résultat pour cette sélection.");
                    return;
                }
                if !live {
                    let it = &self.catalog.items
                        [self.results[self.desk.cursor.min(self.results.len() - 1)]];
                    let (r, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 267. * u),
                        egui::Sense::hover(),
                    );
                    let p = ui.painter_at(r);
                    p.text(
                        r.left_top(),
                        Align2::LEFT_TOP,
                        it.group.to_uppercase(),
                        bold(19. * u),
                        Color::WHITE,
                    );
                    p.text(
                        r.left_top() + egui::vec2(0., 29. * u),
                        Align2::LEFT_TOP,
                        self.desk.person.caption(it),
                        bold(40. * u),
                        Color::WHITE,
                    );
                    let mut y = 81.;
                    if let Some(n) = it
                        .id
                        .strip_prefix("demo-movie-")
                        .and_then(|v| v.parse::<usize>().ok())
                    {
                        p.text(
                            r.left_top() + egui::vec2(0., y * u),
                            Align2::LEFT_TOP,
                            format!(
                                "{}  ·  1 h 48  ·  Aventure, Drame",
                                if n % 4 == 1 { "1994" } else { "2011" }
                            ),
                            FontId::proportional(22. * u),
                            Color::WHITE,
                        );
                        y += 33.;
                    }
                    if !self.desk.person.spoiler {
                        let info = p.layout(
                            it.description.clone(),
                            FontId::proportional(22. * u),
                            Color::WHITE,
                            r.width().min(949. * u),
                        );
                        p.galley(r.left_top() + egui::vec2(0., y * u), info, Color::WHITE);
                    }
                } else {
                    ui.add_space(14. * u);
                }
                self.wall(ui, live, u)
            });
        });
    }
    fn wall(&mut self, ui: &mut Ui, live: bool, u: f32) {
        let width = ui.available_width() - (if live { 19. } else { 10. }) * u;
        let list = self.desk.display == 3 || !self.desk.home.grid;
        let cols = if list {
            1
        } else if self.desk.display == 1 {
            4
        } else if live || self.desk.display == 2 {
            5
        } else {
            7
        };
        self.desk.columns = cols;
        let gap = if live { 6. * u } else { 5. * u };
        let w = (width / cols as f32 - gap - 0.8 * u).max(58.);
        let h = if list {
            71.
        } else if live {
            w * 9. / 16. + 51. * u
        } else if self.desk.display == 2 {
            w * 0.67
        } else {
            w * 1.5
        };
        let names = !live && !list && self.desk.show_titles;
        let full_h = h + if names { 30. * u } else { 5. * u };
        let jump = self.desk.jump;
        self.desk.jump = false;
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt(("wall", self.desk.space, self.year))
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
        let height = ui.available_height();
        if jump {
            scroll = scroll.vertical_scroll_offset(
                ((self.desk.cursor / cols) as f32 * (full_h + gap) - height * 0.3).max(0.),
            )
        }
        let mut open = None;
        let mut info = None;
        ui.spacing_mut().item_spacing = Vec2::splat(gap);
        scroll.show_rows(
            ui,
            full_h,
            self.results.len().div_ceil(cols),
            |ui, range| {
                for row in range {
                    ui.horizontal(|ui| {
                        if !list {
                            ui.add_space(if live { 10. * u } else { 3. * u });
                        }
                        for n in row * cols..((row + 1) * cols).min(self.results.len()) {
                            let i = self.results[n];
                            let active = self.desk.cursor == n
                                && !self.desk.bar
                                && self.desk.zone == 0
                                && self.desk.keys;
                            if list {
                                if self.card(ui, i, w, h, active).0 {
                                    open = Some(i)
                                }
                                continue;
                            }
                            let (r, resp) =
                                ui.allocate_exact_size(egui::vec2(w, full_h), egui::Sense::click());
                            if resp.hovered() && ui.input(|s| s.pointer.delta() != Vec2::ZERO) {
                                self.desk.cursor = n;
                                self.desk.zone = 0;
                                self.desk.bar = false;
                            }
                            self.sleeve(
                                ui,
                                i,
                                Rect::from_min_size(r.min, egui::vec2(w, h)),
                                active,
                                live.then_some(n + 1),
                            );
                            if names {
                                ui.painter_at(r).text(
                                    r.center_bottom(),
                                    Align2::CENTER_BOTTOM,
                                    self.desk.person.caption(&self.catalog.items[i]),
                                    bold(18. * u),
                                    Color::WHITE,
                                );
                            }
                            if resp.clicked() {
                                self.desk.cursor = n;
                                open = Some(i);
                            }
                            resp.context_menu(|ui| {
                                if ui.button("Gérer le titre").clicked() {
                                    self.organise(i);
                                    ui.close_menu()
                                }
                                if ui.button("Fiche et guide").clicked() {
                                    info = Some(i);
                                    ui.close_menu()
                                }
                                if ui.button("★ Favori").clicked() {
                                    self.lib.favorite(&self.catalog.items[i].id);
                                    self.desk.changed = true;
                                    ui.close_menu()
                                }
                            });
                        }
                    });
                }
            },
        );
        if let Some(i) = open {
            self.show_title(ui.ctx(), i)
        }
        if let Some(i) = info {
            self.select(ui.ctx(), i)
        }
    }
}

pub fn action(
    art: &mut art::Art,
    ui: &mut Ui,
    n: usize,
    label: &str,
    size: f32,
    selected: bool,
) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());
    let p = ui.painter();
    let hover = resp.hovered() || resp.has_focus();
    p.circle_filled(
        r.center(),
        size * 0.49,
        if hover {
            Color::WHITE
        } else {
            Color::from_rgba_unmultiplied(44, 43, 47, 188)
        },
    );
    p.circle_stroke(
        r.center(),
        size * 0.49,
        Stroke::new(1., Color::from_white_alpha(66)),
    );
    if let Some((id, sz)) = art.symbol(ui.ctx(), n) {
        let max = sz.x.max(sz.y).max(1.);
        let tint = if selected {
            Color::GOLD
        } else if hover {
            INK
        } else {
            Color::WHITE
        };
        p.image(
            id,
            Rect::from_center_size(r.center(), sz * (size * 0.49 / max)),
            Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            tint,
        );
    } else {
        let text = match n {
            31 => "−15",
            32 => "+15",
            11 => "▶",
            12 => "Ⅱ",
            7 => "‹",
            35 | 5 => "★",
            33 => "CC",
            6 => "⚙",
            34 => "↗",
            37 => "›",
            38 => "‹",
            9 => "☰",
            69 => "×",
            10 => "›",
            70 => "▣",
            71 => "□",
            _ => "♪",
        };
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            text,
            bold(size * 0.36),
            if hover { INK } else { Color::WHITE },
        );
    }
    resp.on_hover_text(label).clicked()
}

pub fn playback_overlay(
    ctx: &Context,
    title: &str,
    info: &str,
    logo: Option<&str>,
    mini: bool,
    art: &mut art::Art,
) -> (bool, bool, bool) {
    let u = unit(ctx.screen_rect().size());
    let mut close = false;
    let mut full = false;
    let mut toggle = false;
    egui::Area::new(egui::Id::new("title"))
        .order(egui::Order::Foreground)
        .anchor(Align2::LEFT_TOP, egui::vec2(60. * u, 55. * u))
        .show(ctx, |ui| {
            ui.set_width(ctx.screen_rect().width() - 120. * u);
            ui.horizontal(|ui| {
                close = action(art, ui, 7, "Retour", 54. * u, false);
                if let Some(key) = logo.filter(|_| !mini) {
                    let (r, _) =
                        ui.allocate_exact_size(egui::vec2(71., 50.) * u, egui::Sense::hover());
                    if let Some(t) = art.get(ctx, key) {
                        art::paint(ui.painter(), r, t, false)
                    }
                }
                ui.vertical(|ui| {
                    ui.set_width(
                        (ui.available_width() - 108. * u - 3. * ui.spacing().item_spacing.x)
                            .max(44.),
                    );
                    ui.spacing_mut().item_spacing = Vec2::splat(1.);
                    ui.add(egui::Label::new(RichText::new(title).font(bold(29. * u))).truncate());
                    ui.add(egui::Label::new(RichText::new(info).size(19. * u)).truncate());
                });
                toggle = action(
                    art,
                    ui,
                    if mini { 71 } else { 70 },
                    if mini {
                        "Rétablir la fenêtre"
                    } else {
                        "Mini-lecteur"
                    },
                    54. * u,
                    false,
                );
                full = action(art, ui, 34, "Plein écran", 54. * u, false);
            });
        });
    (close, full, toggle)
}

impl Dock {
    pub fn stars(&mut self, ui: &mut Ui) {
        let u = unit(ui.ctx().screen_rect().size());
        let h = ui.available_height();
        let kind = self.desk.favorite_kind.min(3);
        let mut next = None;
        let mut changed = false;
        let tint = Color::from_rgb(255, 195, 99);
        let text = Color::from_rgb(105, 231, 236);
        let categories = ["Collections", "Chaînes TV", "Films", "Séries"];
        let media = ["", "live", "movie", "series"];
        let names = ["titre", "chaîne", "film", "série"];
        let mut counts = [0usize; 4];
        for id in &self.lib.favorites {
            if let Some(item) = self
                .desk
                .by_id
                .get(id)
                .and_then(|&i| self.catalog.items.get(i))
                .filter(|it| self.desk.person.permits(it))
            {
                counts[match item.kind {
                    Kind::Live => 1,
                    Kind::Movie => 2,
                    _ => 3,
                }] += 1
            }
        }
        let mut create = None;
        ui.spacing_mut().item_spacing = Vec2::splat(7. * u);
        ui.horizontal_top(|ui|{
            ui.add_space(10.*u);
            ui.allocate_ui_with_layout(egui::vec2(318.*u,h),egui::Layout::top_down(egui::Align::Min),|ui|{
                ui.set_width(318.*u);
                ui.add_space(17.*u);
                ui.horizontal(|ui|{
                    if self.nav_icon(ui,7,"Retour",38.*u){self.back()}
                    if self.nav_icon(ui,0,"Accueil",38.*u){self.go(0)}
                    ui.label(RichText::new("FAVORIS").font(bold(20.*u)).color(tint).extra_letter_spacing(1.));
                });
                egui::ScrollArea::vertical().id_salt("favorite-kinds").show(ui,|ui|{
                    for n in [1,2,3,0]{
                        let rows=self.desk.person.shelves.iter().enumerate().filter(|(_,r)|r.kind==media[n] && r.available(&self.desk.person.active_source));
                        if n==0&&rows.clone().next().is_none(){continue}
                        ui.add_space(9.*u);
                        ui.label(RichText::new(categories[n].to_uppercase()).font(bold(16.*u)).extra_letter_spacing(1.3).color(tint));
                        let mut button=|ui:&mut Ui,name:&str,id:Option<usize>|{
                            let active=id==self.desk.shelf&&n==kind;
                            let b=egui::Button::new(RichText::new(name).color(Color::WHITE).font(bold(20.*u))).corner_radius(10.).fill(text.gamma_multiply(if active{0.25}else{0.03})).truncate();
                            if ui.add_sized([ui.available_width(),49.*u],b).clicked(){next=Some((n,id))}
                        };
                        if n!=0{button(ui,&format!("★  Favoris                       {}",counts[n]),None);}
                        for (id,row) in rows{button(ui,&row.title,Some(id));}
                        if n>0&&ui.add_sized([ui.available_width(),49.*u],egui::Button::new(RichText::new("+  Nouvelle liste").color(text).size(20.*u)).corner_radius(10.).fill(text.gamma_multiply(0.1))).clicked(){
                            self.desk.make_favorite=Some(n);self.desk.new_list.clear();
                        }
                        if self.desk.make_favorite==Some(n){
                            let r=ui.add(egui::TextEdit::singleline(&mut self.desk.new_list).char_limit(60).hint_text("Nom de la liste"));
                            r.request_focus();
                            if ui.button("Créer").clicked()||r.lost_focus()&&ui.input(|i|i.key_pressed(Key::Enter)){create=Some(n)}
                            if ui.button("Annuler").clicked(){self.desk.make_favorite=None;}
                        }
                    }
                });
            });
            if self.desk.space!=5{return}
            ui.add_space(18.*u);
            if let Some(n)=create{
                let name=std::mem::take(&mut self.desk.new_list);
                match self.desk.new_shelf(&name,false,"",String::new()){
                    Ok(i)=>{self.desk.person.shelves[i].kind=media[n].into();self.desk.changed=true;next=Some((n,Some(i)));self.desk.make_favorite=None;}
                    Err(e)=>self.notice=e
                }
            }
            if let Some((n,id))=next{self.desk.favorite_kind=n;self.desk.shelf=id;self.query.clear();self.group.clear();self.desk.locale.clear();self.filter()}
            ui.vertical(|ui|{
                let title=self.desk.shelf.and_then(|i|self.desk.person.shelves.get(i)).map_or("Favoris",|s|&s.title);
                let heading=format!("{title} · {}",categories[kind]);
                let count=self.results.len();let plural=if count>1{"s"}else{""};
                let line=format!("{count} {}{plural} · {}",names[kind],self.source_label());
                ui.horizontal(|ui|{
                    let (r,_)=ui.allocate_exact_size(egui::vec2(376.*u,62.*u),egui::Sense::hover());
                    let p=ui.painter_at(r);
                    p.text(r.left_top(),Align2::LEFT_TOP,heading,bold(27.*u),Color::WHITE);
                    p.text(r.left_bottom(),Align2::LEFT_BOTTOM,line,FontId::proportional(17.5*u),Color::LIGHT_GRAY);
                    if self.nav_icon(ui,4,"Recherche",29.*u){self.desk.search_focus=true;}
                    let resp=ui.add_sized([(ui.available_width()-250.*u).max(85.),43.*u],egui::TextEdit::singleline(&mut self.query).frame(false).font(FontId::proportional(20.*u)).hint_text(["Rechercher","Rechercher une chaîne","Rechercher un film","Rechercher une série"][kind]));
                    if self.desk.search_focus{resp.request_focus();self.desk.search_focus=false}
                    changed|=resp.changed();
                    if self.nav_icon(ui,9,"Liste ou grille",42.*u){self.desk.home.grid = !self.desk.home.grid;self.desk.display=if self.desk.home.grid{0}else{3};}
                    if ui.selectable_label(self.sort,"⇅").clicked(){self.sort = !self.sort;changed=true}
                    if self.nav_icon(ui,8,"Actualiser la sélection",42.*u){changed=true}
                    if ui.button("•••").on_hover_text("Gérer les listes").clicked(){self.desk.settings=3;self.go(6);}
                });
                if !self.notice.is_empty(){ui.label(&self.notice);}
                ui.add_space(15.*u);
                if changed{self.filter()}
                if self.results.is_empty(){ui.label("Cette liste est vide. Utilisez l’étoile d’une fiche ou le menu d’un titre pour l’ajouter.");}
                else if self.desk.space==5{self.wall(ui,kind==1,u)}
            });
        });
        if self.desk.rescue {
            self.desk.rescue = false;
            self.filter()
        }
    }
}

/// Artwork and key sizes shared by the controls of the film sheet.
pub fn detail_key(
    ui: &mut Ui,
    art: &mut art::Art,
    n: usize,
    label: &str,
    tint: Color,
    enabled: bool,
) -> bool {
    let u = unit(ui.ctx().screen_rect().size());
    let size = egui::vec2(if n == 11 { 63. } else { 48. }, 64.) * u;
    let (r, response) = ui.allocate_exact_size(
        size,
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    let p = ui.painter();
    let hot = enabled && (response.hovered() || response.has_focus());
    let bg = if n == 11 {
        Color::from_rgb(201, 15, 28)
    } else if hot {
        Color::from_white_alpha(42)
    } else {
        Color::from_black_alpha(65)
    };
    p.rect_filled(r, 13. * u, bg);
    p.rect_stroke(
        r,
        13. * u,
        Stroke::new(
            if hot { 2. } else { 1. },
            Color::from_white_alpha(if hot {
                240
            } else if n == 11 {
                168
            } else {
                50
            }),
        ),
        StrokeKind::Inside,
    );
    let col = if enabled {
        tint
    } else {
        tint.gamma_multiply(0.42)
    };
    if let Some((id, size)) = art.symbol(ui.ctx(), n) {
        let bounds = Rect::from_center_size(r.center(), size * (25. * u / size.max_elem()));
        p.image(
            id,
            bounds,
            Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            col,
        );
    } else {
        let text = match n {
            7 => "‹",
            11 => "▶",
            35 => "☆",
            5 => "★",
            72 => "☰",
            26 => "▷",
            _ => "▥",
        };
        p.text(r.center(), Align2::CENTER_CENTER, text, bold(24. * u), col);
    }
    response.on_hover_text(label).clicked() && enabled
}
