mod categories;
pub(super) mod locale_picker;
mod shelf;
pub(crate) use locale_picker::locale_picker_open;

use super::*;
use crate::catalog_keys::Target;
use crate::type_line::Line;

pub(crate) fn open_locales(ctx: &Context) {
    ctx.data_mut(|d| d.insert_temp(locale_picker::popup_id().with("open"), true));
}
use egui::{Align2, FontId, Rect, Stroke, StrokeKind};
#[cfg(test)]
mod catalog_bounds;

pub fn unit(size: Vec2) -> f32 {
    (((size.x / 1920.).min(size.y / 1080.) * 100.).round() / 100.).clamp(0.5, 1.8)
}
pub fn bold(size: f32) -> FontId {
    if !cfg!(test) {
        FontId::new(size, egui::FontFamily::Name("heavy".into()))
    } else {
        FontId::proportional(size)
    }
}
/// Order and sRGB components from FluxIPTVCore.SelectionColor.frame.
pub fn selection(n: usize) -> Color {
    let rgb = Color::from_rgb;
    match n {
        1 => rgb(255, 143, 31),
        2 => rgb(255, 214, 51),
        3 => rgb(64, 224, 107),
        4 => rgb(92, 168, 255),
        5 => rgb(184, 133, 255),
        6 => rgb(255, 117, 184),
        7 => Color::WHITE,
        _ => rgb(255, 51, 56),
    }
}
pub fn color(dest: usize) -> Color {
    match dest {
        0 | 1 => Color::from_rgb(74, 203, 244),
        10=>Color::from_rgb(85,148,244),
        2 => Color::from_rgb(255, 136, 44),
        3 => Color::from_rgb(188, 82, 220),
        4 => Color::from_rgb(77, 219, 184),
        5 => Color::from_rgb(255, 216, 20),
        _ => Color::from_rgb(158, 174, 204),
    }
}
// DockFocusLook keeps the label, magnifier and pointer target in place.
// Only the face moves, away from the screen edge that holds the dock.
fn lift(edge: usize, side: f32) -> Vec2 {
    let (x, y) = match edge {
        1 => (0., 1.),
        2 => (1., 0.),
        3 => (-1., 0.),
        _ => (0., -1.),
    };
    egui::vec2(x, y) * (side * 0.1)
}

fn halo(center: egui::Pos2, side: f32, tint: Color) -> egui::Mesh {
    const N: u32 = 32;
    let mut mesh = egui::Mesh::default();
    let radius = side * 0.76;
    mesh.colored_vertex(center, tint.gamma_multiply(0.85));
    for (ring, (scale, alpha)) in [(0.52, 0.85), (0.75, 0.35), (1., 0.)]
        .into_iter()
        .enumerate()
    {
        let start = 1 + ring as u32 * N;
        for i in 0..N {
            let d = Vec2::angled(std::f32::consts::TAU * i as f32 / N as f32);
            mesh.colored_vertex(center + d * (scale * radius), tint.gamma_multiply(alpha));
        }
        for i in 0..N {
            let (a, b) = (start + i, start + (i + 1) % N);
            if ring == 0 {
                mesh.add_triangle(0, a, b);
            } else {
                mesh.add_triangle(a - N, a, b);
                mesh.add_triangle(a - N, b, b - N);
            }
        }
    }
    mesh
}

pub fn dock_focus(
    p: &egui::Painter,
    r: Rect,
    look: usize,
    edge: usize,
    tint: Color,
    radius: f32,
) -> Rect {
    match look {
        1 => {
            p.add(halo(r.center(), r.width(), tint));
        }
        2 => {
            let rise = lift(edge, r.width());
            let tile = r.translate(rise);
            p.add(
                egui::epaint::Shadow {
                    offset: [(-0.9 * rise.x).round() as i8, (-0.9 * rise.y).round() as i8],
                    blur: (0.12 * r.width()).round() as u8,
                    spread: 0,
                    color: Color::from_black_alpha(153),
                }
                .as_shape(tile, radius as u8),
            );
            return tile;
        }
        _ => {
            let stroke = (r.width() * 0.055).max(1.);
            p.rect_stroke(
                r.expand(stroke),
                radius + stroke,
                Stroke::new(stroke, Color::WHITE),
                StrokeKind::Inside,
            );
        }
    }
    r
}

#[cfg(test)]
mod focus_tests {
    use super::*;
    #[test]
    fn raised_face_moves_inward_on_all_four_edges() {
        for (i, (x, y)) in [(0., -5.), (0., 5.), (5., 0.), (-5., 0.)]
            .into_iter()
            .enumerate()
        {
            assert_eq!(lift(i, 50.), egui::vec2(x, y));
        }
    }
    #[test]
    fn halo_uses_the_dock_tint_and_fades_to_transparent() {
        let m = halo(egui::Pos2::ZERO, 100., Color::RED);
        assert!(m.is_valid());
        for (i, r, a) in [(1, 39.52, 0.85), (33, 57., 0.35), (65, 76., 0.)] {
            assert!((m.vertices[i].pos.x - r).abs() < 0.01);
            assert_eq!(m.vertices[i].color, Color::RED.gamma_multiply(a));
        }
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
    p.add(
        egui::epaint::Shadow {
            offset: [0, 3],
            blur: 18,
            spread: 0,
            color: Color::from_black_alpha(42),
        }
        .as_shape(r, radius),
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
pub fn clock(p: &egui::Painter, r: Rect, u: f32, english: bool, preview: bool) -> f32 {
    use chrono::Datelike;
    // Freeze the captured catalogue's clock across runners and time zones.
    let t = if preview {
        chrono::NaiveDate::from_ymd_opt(2026, 12, 29)
            .unwrap()
            .and_hms_opt(8, 42, 0)
            .unwrap()
    } else {
        chrono::Local::now().naive_local()
    };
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
    let end = r.right_top() + egui::vec2(-42., 40.) * u;
    let time = Line {
        size: 22. * u,
        weight: 0.4,
        tracking: 0.,
    }
    .paint(
        p,
        end,
        Align2::RIGHT_CENTER,
        &t.format("%H:%M").to_string(),
        Color::WHITE,
        85. * u,
    );
    let at = time.left_center() - egui::vec2(13. * u, 0.);
    let space = at.x - r.left() - 330. * u;
    if space >= 300. * u {
        Line {
            size: 22. * u,
            weight: 0.23,
            tracking: 0.,
        }
        .paint(
            p,
            at,
            Align2::RIGHT_CENTER,
            &date,
            Color::from_white_alpha(199),
            space.min(390. * u),
        )
        .left()
    } else {
        time.left()
    }
}
impl Dock {
    pub fn source_label(&self) -> String {
        let Some(src) = &self.source else {
            return String::new();
        };
        if matches!(src,Source::Playlist(v) if v=="demo") {
            return self.desk.t("Catalogue local de démonstration").into();
        }
        let id = src.id();
        self.desk
            .home
            .sources
            .iter()
            .find(|s| s.id == id)
            .map_or_else(|| self.desk.t("Ma bibliothèque").into(), |s| s.name.clone())
    }
    pub fn home_page(&mut self, ui: &mut Ui) {
        let r = ui.ctx().screen_rect();
        let u = unit(r.size());
        let p = ui.painter().clone();
        let dest=self.desk.slots().get(self.desk.focus).copied().unwrap_or(0);
        let x = 70. * u;
        let y = 58. * u;
        let pos = |x: f32, y: f32| r.left_top() + egui::vec2(x, y);
        let clock_left = clock(
            &p,
            r.shrink2(egui::vec2(30. * u, 20. * u)),
            u,
            self.desk.home.english,
            self.desk.preview_path.is_some(),
        );
        ui.ctx().request_repaint_after(Duration::from_secs(8));
        let header = Line {
            size: 23. * u,
            weight: 0.56,
            tracking: 2.4 * u,
        }
        .paint(
            &p,
            pos(x, y + 2. * u),
            Align2::LEFT_CENTER,
            "VIBE PLAYER",
            Color::WHITE,
            235. * u,
        );
        p.rect_filled(
            Rect::from_center_size(pos(header.max.x + 16. * u, y), egui::vec2(1., 16. * u)),
            0,
            Color::from_white_alpha(99),
        );
        let source_x = header.max.x + 33. * u;
        let label = Line {
            size: 22. * u,
            weight: 0.23,
            tracking: 0.,
        }
        .paint(
            &p,
            pos(source_x, y + 2. * u),
            Align2::LEFT_CENTER,
            &self.source_label(),
            Color::from_white_alpha(212),
            clock_left - source_x - 14. * u,
        );
        crate::vibe::welcome(
            ui, pos(36. * u, y), 19. * u,
            Rect::from_min_max(pos(label.max.x + 22. * u, y - 16. * u), pos(clock_left - 24. * u, y + 16. * u)),
            self.desk.preview_path.is_some(),
        );
        if ui
            .interact(
                header.union(label),
                egui::Id::new("source-name"),
                egui::Sense::click(),
            )
            .on_hover_text(self.desk.t("Sources et profils"))
            .clicked()
        {
            self.desk.settings = 4;
            self.go(6);
            return;
        }
        if self.desk.rail.open() {
            return;
        }
        if self.catalog.items.is_empty() {
            ui.add_space(137. * u);
            self.first_run(ui);
            return;
        }
        if matches!(dest,0|10){self.library_page(ui);return;}
        let count = self.desk.counts.get(dest).copied().unwrap_or_default();
        let sub = if self.desk.home.english {
            let suffix = if count == 1 { "" } else { "s" };
            match dest {
                1 => format!("{count} live channel{suffix}"),
                2 => format!("{count} movie{suffix}"),
                3 => format!("{count} series"),
                4 => "Find a title".into(),
                5 => format!(
                    "{} lists · {} titles",
                    self.desk.person.shelves.len() + 3,
                    self.lib.favorites.len()
                ),
                _ => "Sources, interface, dock and playback".into(),
            }
        } else {
            match dest {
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
            }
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
        let available = r.width() - 2. * x;
        Line {
            size: if current.is_some() { 46. * u } else { 58. * u },
            weight: 0.4,
            tracking: -1.1 * u,
        }
        .paint(
            &p,
            pos(x, top - 6. * u),
            Align2::LEFT_TOP,
            current.map_or(title, |it| self.desk.person.caption(it)),
            Color::WHITE,
            available,
        );
        Line {
            size: 23. * u,
            weight: 0.23,
            tracking: 0.,
        }
        .paint(
            &p,
            pos(x, top + 71. * u),
            Align2::LEFT_TOP,
            current.map_or(sub.as_str(), |it| &it.group),
            Color::from_white_alpha(224),
            available,
        );
        let headings = self.desk.featured_groups[dest].clone();
        let (w, h, rows) = shelf::tile(cover, u, dest == 1);
        self.desk.channel_lines = rows;

        let mut open = None;
        let mut highlight = None;
        let shelf = Rect::from_min_max(
            pos(x, top + (if dest == 1 { 127. } else { 125. }) * u),
            r.right_bottom(),
        );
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
                                    Line {
                                        size: 21. * u,
                                        weight: 0.3,
                                        tracking: 0.,
                                    }
                                    .paint(
                                        ui.painter(),
                                        r.left_top() + egui::vec2(0., 3.5 * u),
                                        Align2::LEFT_TOP,
                                        self.desk.t(heading),
                                        Color::from_white_alpha(235),
                                        ui.max_rect().width(),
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
        let catalog = self.desk.space != 0;
        let text = if !catalog && self.desk.channel_lines == 1 {
            shelf::LARGE
        } else {
            1.
        };
        let image = if live {
            let height = if catalog {
                (r.height() - 49. * u).max(1.).min(r.width() * 9. / 16.)
            } else {
                (r.height() - shelf::caption(u, text)).max(1.)
            };
            Rect::from_min_size(r.min, egui::vec2(r.width(), height))
        } else {
            r
        };
        let tape = !live && catalog_ui::release_year(item).is_some_and(|year| year < 2000);
        let radius = if live {
            10. * u
        } else if tape {
            6.
        } else {
            4.
        };
        if live && !catalog {
            tile_gradient(
                &p,
                image,
                radius as u8,
                Some((Color::from_rgb(31, 37, 51), Color::from_rgb(10, 13, 19))),
                (
                    Color::WHITE.gamma_multiply(0.14),
                    Color::WHITE.gamma_multiply(0.075),
                ),
            );
        } else if live {
            tile_gradient(
                &p,
                image,
                radius as u8,
                Some((Color::from_rgb(25, 29, 39), Color::from_rgb(11, 14, 20))),
                (Color::TRANSPARENT, Color::TRANSPARENT),
            );
        } else {
            if catalog {
                let shadow = egui::epaint::Shadow {
                    offset: [2, 2],
                    blur: 4,
                    spread: 0,
                    color: Color::from_black_alpha(117),
                };
                p.add(shadow.as_shape(image, radius as u8));
            }
            p.rect_filled(image, radius as u8, Color::from_rgb(19, 20, 22));
        }
        let title = self.desk.person.caption(item);
        let paper = if live {
            Rect::from_center_size(
                image.center(),
                image.size() * if catalog { 0.50 } else { 0.56 },
            )
        } else if catalog {
            let spine = (image.width() * 0.008).max(1.);
            let edge = Rect::from_min_size(image.min, egui::vec2(spine, image.height()));
            let light = Color::WHITE.gamma_multiply(0.20);
            gradient(
                &p,
                Rect::from_min_max(edge.min, edge.center_bottom()),
                Color::BLACK,
                light,
                true,
            );
            gradient(
                &p,
                Rect::from_min_max(edge.center_top(), edge.max),
                light,
                Color::from_black_alpha(235),
                true,
            );
            p.rect_filled(
                Rect::from_min_max(edge.right_top() - egui::vec2(0.7, 0.), edge.max),
                0,
                Color::WHITE.gamma_multiply(0.22),
            );
            let pad = if tape { 3. } else { 2. };
            Rect::from_min_max(
                image.min + egui::vec2(spine, pad),
                image.max - egui::vec2(2., pad),
            )
        } else {
            image.shrink(2.)
        };
        if catalog && !live {
            p.rect_filled(paper, 2, Color::from_black_alpha(184));
        }
        if let Some(t) = (live || !self.desk.home.hide_artwork)
            .then(|| self.desk.art.get(ui.ctx(), &item.logo))
            .flatten()
        {
            art::paint(&p, paper, t, !catalog && !live);
        } else if !live {
            catalog_ui::sleeve_print(&mut self.desk.art, &p, paper, title, item);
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
        if !live {
            // The two stops of CatalogSleeveArtwork leave the centre clear.
            let mut gloss = egui::Mesh::default();
            let inner = image.shrink(1.);
            for (at, span, alpha) in [(inner.min, 0.52, 0.12), (inner.max, -0.40, 0.045)] {
                let i = gloss.vertices.len() as u32;
                gloss.colored_vertex(at, Color::WHITE.gamma_multiply(alpha));
                gloss.colored_vertex(
                    at + egui::vec2(span * inner.width(), 0.),
                    Color::TRANSPARENT,
                );
                gloss.colored_vertex(
                    at + egui::vec2(0., span * inner.height()),
                    Color::TRANSPARENT,
                );
                gloss.add_triangle(i, i + 1, i + 2);
            }
            p.add(gloss);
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
                Stroke::new(3. * u, selection(self.desk.home.selection)),
                StrokeKind::Inside,
            );
        } else if !live || catalog {
            p.rect_stroke(
                image,
                radius as u8,
                Stroke::new(
                    if live { 1. } else { 0.8 },
                    Color::WHITE.gamma_multiply(if live { 0.09 } else { 0.26 }),
                ),
                StrokeKind::Inside,
            );
        }
        let favorite = self.lib.favorites.contains(&item.id);
        if let Some(n) = num {
            let n = item.channel_number.map_or(n, |v| v as usize);
            let number = if favorite {
                format!("{n} ★")
            } else {
                n.to_string()
            };
            let label = p.layout_no_wrap(number, bold(13. * u), Color::WHITE);
            let pill = Rect::from_min_size(
                image.min + Vec2::splat(7. * u),
                egui::vec2(label.size().x + 14. * u, 22. * u),
            );
            p.rect_filled(pill, 11. * u, Color::from_black_alpha(173));
            p.galley(pill.center() - label.size() * 0.5, label, Color::WHITE);
        } else if favorite {
            let (side, pad, inset) = if live {
                (15. * text, 7. * text, 9.)
            } else {
                (18., 8., 10.)
            };
            let radius = (side * 0.5 + pad) * u;
            let at = image.right_top() + egui::vec2(-1., 1.) * (inset * u + radius);
            p.circle_filled(at, radius, Color::from_black_alpha(191));
            p.text(
                at,
                Align2::CENTER_CENTER,
                "★",
                FontId::proportional(side * u),
                Color::GOLD,
            );
        }
        if !live {
            if let Some(b) = self.lib.history.get(&item.id).filter(|b| b.length > 0) {
                shelf::progress(&p, image, u, b.at as f32 / b.length as f32, catalog, false);
            }
        }
        if live {
            let start =
                image.left_bottom() + egui::vec2(if num.is_some() { 17. } else { 4. }, 5.) * u;
            let p = p.with_clip_rect(p.clip_rect().intersect(r));
            let width = r.right() - start.x - 4. * u;
            let name = if catalog {
                start - egui::vec2(0., u)
            } else {
                start + egui::vec2(0., 2. * u)
            };
            Line {
                size: if catalog { 17. * u } else { 18. * text * u },
                weight: if active { 0.3 } else { 0.23 },
                tracking: 0.,
            }
            .paint(
                &p,
                name,
                Align2::LEFT_TOP,
                title,
                Color::from_white_alpha(if active { 255 } else { 235 }),
                width,
            );
            if ui.is_rect_visible(r) {
                self.epg.request(
                    ui.ctx(),
                    self.source.as_ref(),
                    self.guide.as_ref(),
                    item,
                    &self.catalog.items,
                    &self.desk.person,
                );
                ui.ctx().request_repaint_after(Duration::from_secs(30));
            }
            let time = now() as i64;
            let programme = self.epg.current(self.guide.as_ref(), item, time);
            if !catalog {
                if let Some(g) = programme {
                    let elapsed = time.saturating_sub(g.start);
                    let duration = g.end.saturating_sub(g.start).max(1);
                    shelf::progress(&p, image, u, elapsed as f32 / duration as f32, false, true);
                }
            }
            let line = programme.map_or(&item.group, |g| &g.title);
            Line {
                size: if catalog { 14. * u } else { 15. * text * u },
                weight: 0.,
                tracking: 0.,
            }
            .paint(
                &p,
                name + egui::vec2(0., 22.5 * u * text),
                Align2::LEFT_TOP,
                line,
                Color::from_white_alpha(194),
                width,
            );
        }
    }
}

impl Dock {
    pub fn nav_icon(&mut self, ui: &mut Ui, n: usize, label: &str, size: f32) -> bool {
        let (r, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());
        let p = ui.painter();
        let focus = matches!(
            (self.desk.target, n),
            (Some(Target::Back), 7)
                | (Some(Target::Home), 0)
                | (Some(Target::Fold), 15)
                | (Some(Target::Reload), 8)
        );
        p.circle_filled(
            r.center(),
            size * 0.49,
            if focus {
                Color::from_rgb(180, 39, 39)
            } else {
                Color::WHITE.gamma_multiply(if resp.hovered() {
                    0.24
                } else if n == 8 {
                    0.04
                } else {
                    0.10
                })
            },
        );
        if focus {
            p.circle_stroke(
                r.center(),
                size * 0.49,
                Stroke::new(1.5, Color::from_rgb(255, 108, 89)),
            );
        }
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
    pub(super) fn layout_menu(ui: &mut Ui, u: f32, contents: impl FnOnce(&mut Ui)) {
        let response = egui::menu::menu_custom_button(
            ui,
            egui::Button::new("")
                .min_size(egui::vec2(142. * u, 43. * u))
                .frame(false),
            contents,
        )
        .response;
        let r = response.rect;
        let p = ui.painter_at(r);
        let color = Color::WHITE.gamma_multiply(if response.hovered() { 0.95 } else { 0.47 });
        let stroke = Stroke::new(1.6 * u, color);
        let keyboard = Rect::from_center_size(
            r.center() - egui::vec2(10. * u, 0.),
            egui::vec2(48., 27.) * u,
        );
        p.rect_stroke(keyboard, 6. * u, stroke, StrokeKind::Inside);
        for (x, y, w) in [
            (-14., -5., 10.),
            (6., -5., 24.),
            (-8., 5., 22.),
            (12., 5., 10.),
        ] {
            p.rect_filled(
                Rect::from_center_size(
                    keyboard.center() + egui::vec2(x, y) * u,
                    egui::vec2(w, 5.) * u,
                ),
                2. * u,
                color.gamma_multiply(0.7),
            );
        }
        let tab = Rect::from_center_size(
            r.center() + egui::vec2(38. * u, 0.),
            egui::vec2(29., 24.) * u,
        );
        p.rect_stroke(tab, 7. * u, stroke, StrokeKind::Inside);
        let c = tab.center();
        p.line_segment(
            [c - egui::vec2(9. * u, 0.), c + egui::vec2(3. * u, 0.)],
            stroke,
        );
        for dy in [-4., 4.] {
            p.line_segment(
                [c + egui::vec2(-1., dy) * u, c + egui::vec2(3. * u, 0.)],
                stroke,
            );
        }
        p.line_segment(
            [c + egui::vec2(6., -5.) * u, c + egui::vec2(6., 5.) * u],
            stroke,
        );
        response.on_hover_text("Affichage et commandes");
    }
    fn toggle_layout(&mut self) {
        self.desk.home.grid = !self.desk.home.grid;
        self.desk.jump = true;
        self.desk.changed = true;
    }
    fn axis_button(&mut self, ui: &mut Ui, u: f32) -> egui::Response {
        let horizontal = self.desk.home.horizontal;
        let (r, resp) = ui.allocate_exact_size(egui::vec2(54. * u, 44. * u), egui::Sense::click());
        let p = ui.painter_at(r);
        p.rect_filled(
            r,
            14. * u,
            if self.desk.target == Some(Target::Axis) {
                Color::from_rgb(191, 44, 44)
            } else if resp.hovered() {
                Color::WHITE.gamma_multiply(0.13)
            } else {
                Color::from_black_alpha(22)
            },
        );
        p.rect_stroke(
            r,
            14. * u,
            Stroke::new(1., Color::WHITE.gamma_multiply(0.10)),
            StrokeKind::Inside,
        );
        let icon = if horizontal { 96 } else { 95 };
        if let Some((id, _)) = self.desk.art.symbol(ui.ctx(), icon) {
            p.image(
                id,
                Rect::from_center_size(r.center(), Vec2::splat(23. * u)),
                Rect::from_min_size(egui::Pos2::ZERO, Vec2::splat(1.)),
                Color::BLACK,
            );
        } else {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                if horizontal { "⇆" } else { "⇅" },
                bold(23. * u),
                Color::WHITE,
            );
        }
        if resp.clicked() {
            self.toggle_axis();
        }
        resp.on_hover_text("Défilement du catalogue")
    }
    fn sort_choices(&mut self, ui: &mut Ui) -> bool {
        let mut new = if self.sort { 4 } else { self.priority };
        let before = new;
        for (i, key) in [
            "Liste fournisseur",
            "Les plus récents",
            "Année",
            "Mieux notés",
            "A → Z",
        ]
        .into_iter()
        .enumerate()
        {
            ui.selectable_value(&mut new, i, self.desk.t(key));
        }
        if new == before {
            return false;
        }
        self.sort = new == 4;
        self.priority = if self.sort { 0 } else { new };
        self.desk.home.title_order = new;
        self.desk.changed = true;
        true
    }
    fn group_choices(&mut self, ui: &mut Ui, live: bool) -> bool {
        let old = self.desk.home.grouping;
        ui.separator();
        let changed = grouping::choices(ui, &mut self.desk.home, !live, false);
        if old != self.desk.home.grouping {
            self.group.clear();
            self.desk.search_group.clear();
        }
        self.desk.changed |= changed;
        changed
    }
    fn catalog_panel(&self, parent: &mut Ui) -> Ui {
        let mut bounds = parent.available_rect_before_wrap();
        if let Some(safe) = self.desk.catalog_bounds {
            bounds = bounds.intersect(safe);
        }
        // Use the same bounds for layout, painting and pointer interaction.
        // Clipping alone would leave the last row below the scroll limit.
        let mut panel = parent.new_child(egui::UiBuilder::new().max_rect(bounds));
        panel.set_clip_rect(parent.clip_rect().intersect(bounds));
        panel
    }

    pub fn catalog_screen(&mut self, parent: &mut Ui) {
        let ui = &mut self.catalog_panel(parent);
        let size = ui.ctx().screen_rect().size();
        let u = unit(size);
        let live = matches!(self.desk.space, 1 | 7);
        let space = if live { 1 } else { self.desk.space.min(3) };
        let count = self.results.len();
        let tint = Color::from_rgb(255, 195, 99);
        let text = Color::from_rgb(105, 231, 236);
        let mut changed = false;
        let original = self.desk.space;
        let height = ui.available_height();
        ui.spacing_mut().item_spacing = Vec2::splat(7. * u);
        ui.horizontal_top(|ui| {
            ui.add_space(18. * u);
            if !self.desk.folded {
                ui.allocate_ui_with_layout(
                    egui::vec2(304. * u, height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(304. * u);
                        ui.spacing_mut().item_spacing = Vec2::splat(6. * u);
                        ui.add_space(14. * u);
                        let english = self.desk.home.english;
                        let label = |code: &str| {
                            if code.is_empty() {
                                if live {
                                    desk::translated(english, "Tous les pays").into()
                                } else {
                                    desk::translated(english, "Toutes les langues").into()
                                }
                            } else if code == "unclassified" {
                                desk::translated(english, "Non classé").into()
                            } else if live {
                                dock_core::country_name(code).to_owned()
                            } else {
                                dock_core::language_name(code).to_owned()
                            }
                        };
                        let menu = locale_picker::popup_id();
                        if ui
                            .data_mut(|d| d.remove_temp::<bool>(menu.with("open")))
                            .unwrap_or(false)
                            || (self.desk.preview_path.is_some()
                                && matches!(
                                    std::env::args().nth(4).as_deref(),
                                    Some("filters" | "languages-column")
                                ))
                        {
                            ui.memory_mut(|m| m.open_popup(menu));
                        }
                        if ui.memory(|m| m.is_popup_open(menu)) {
                            if locale_picker::column(
                                ui,
                                &mut self.desk.locale,
                                &self.desk.totals,
                                label,
                            ) {
                                self.desk.remember_locale();
                                self.group.clear();
                                changed = true;
                            }
                            return;
                        }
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
                        if live {
                            ui.add_space(3. * u);
                            let (r, button) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 49. * u),
                                egui::Sense::click(),
                            );
                            let p = ui.painter_at(r);
                            p.rect_filled(
                                r,
                                25. * u,
                                if self.desk.target == Some(Target::Guide) {
                                    Color::from_rgb(195, 40, 40)
                                } else if button.hovered() {
                                    Color::WHITE
                                } else {
                                    tint
                                },
                            );
                            if let Some((id, _)) = self.desk.art.symbol(ui.ctx(), 100) {
                                p.image(
                                    id,
                                    Rect::from_center_size(
                                        r.center() - egui::vec2(48. * u, 0.),
                                        egui::vec2(24., 20.) * u,
                                    ),
                                    Rect::from_min_size(egui::Pos2::ZERO, Vec2::splat(1.)),
                                    INK,
                                );
                            }
                            p.text(
                                r.center() + egui::vec2(19. * u, 0.),
                                Align2::CENTER_CENTER,
                                self.desk.t("Guide TV"),
                                bold(21. * u),
                                INK,
                            );
                            if original == 7 {
                                p.text(
                                    r.right_center() - egui::vec2(20. * u, 0.),
                                    Align2::RIGHT_CENTER,
                                    "✓",
                                    bold(21. * u),
                                    INK,
                                );
                            }
                            if button.clicked() {
                                if original == 7 {
                                    self.go(1);
                                } else {
                                    self.go(7);
                                }
                            }
                            ui.add_space(12. * u);
                        }
                        catalog_ui::search(
                            ui,
                            &mut self.desk.art,
                            &mut self.desk.search_group,
                            ("Filtrer les catégories", self.desk.home.english),
                            false,
                            text,
                            u,
                        );
                        if self.desk.totals.len() > 1 || live || !self.desk.locale.is_empty() {
                            ui.add_space(if live { 4. } else { 7. } * u);
                            let picker = egui::Button::new("")
                                .fill(text.gamma_multiply(0.1))
                                .corner_radius(13. * u)
                                .min_size(egui::vec2(ui.available_width(), 46. * u));
                            let selector = ui.add(picker);
                            if self.desk.target == Some(Target::Languages) {
                                ui.painter().rect_stroke(
                                    selector.rect,
                                    13. * u,
                                    Stroke::new(2., Color::LIGHT_RED),
                                    StrokeKind::Inside,
                                );
                            }
                            if selector.clicked() {
                                selector.surrender_focus();
                                ui.data_mut(|d| d.insert_temp(menu.with("open"), true));
                                ui.ctx().request_repaint();
                            }
                            let selected =
                                label(self.desk.locale.first().map_or("", String::as_str));
                            let r = selector.rect;
                            let p = ui.painter_at(r);
                            let icon = Rect::from_center_size(
                                r.left_center() + egui::vec2(25. * u, 0.),
                                Vec2::splat(21. * u),
                            );
                            if let Some((id, _)) =
                                self.desk.art.symbol(ui.ctx(), if live { 16 } else { 97 })
                            {
                                p.image(
                                    id,
                                    icon,
                                    Rect::from_min_size(egui::Pos2::ZERO, Vec2::splat(1.)),
                                    text,
                                );
                            } else {
                                p.rect_stroke(
                                    icon,
                                    3,
                                    Stroke::new(1.2 * u, text),
                                    StrokeKind::Inside,
                                );
                                p.text(
                                    icon.center(),
                                    Align2::CENTER_CENTER,
                                    "A",
                                    bold(15. * u),
                                    text,
                                );
                            }
                            let extra = self.desk.locale.len().saturating_sub(1);
                            let mut available = r.width() - 86. * u;
                            if extra > 0 {
                                available -= p
                                    .text(
                                        r.right_center() - egui::vec2(36. * u, 0.),
                                        Align2::RIGHT_CENTER,
                                        format!("+{extra}"),
                                        bold(17. * u),
                                        text,
                                    )
                                    .width()
                                    + 6. * u;
                            }
                            Line {
                                size: 20. * u,
                                weight: 0.4,
                                tracking: 0.,
                            }
                            .paint(
                                &p,
                                r.left_center() + egui::vec2(51. * u, 0.),
                                Align2::LEFT_CENTER,
                                &selected,
                                text,
                                available,
                            );
                            let arrow = r.right_center() - egui::vec2(20. * u, 0.);
                            if let Some((id, _)) = self.desk.art.symbol(ui.ctx(), 98) {
                                p.image(
                                    id,
                                    Rect::from_center_size(arrow, egui::vec2(12., 17.) * u),
                                    Rect::from_min_size(egui::Pos2::ZERO, Vec2::splat(1.)),
                                    text,
                                );
                            } else {
                                p.text(arrow, Align2::CENTER_CENTER, "↕", bold(18. * u), text);
                            }
                        }
                        ui.add_space(10. * u);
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
                            if n == 0
                                && self.desk.zone == 2
                                && self.desk.category == 0
                                && self.desk.keys
                            {
                                p.rect_stroke(
                                    r,
                                    13. * u,
                                    Stroke::new(2., Color::LIGHT_RED),
                                    StrokeKind::Inside,
                                );
                            }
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
                                if active {
                                    bold(20. * u)
                                } else {
                                    FontId::proportional(20. * u)
                                },
                                text,
                            );
                            let suffix = if active { " ✓" } else { "" };
                            p.text(
                                r.right_center() - egui::vec2(14. * u, 0.),
                                Align2::RIGHT_CENTER,
                                if n == 2 && self.desk.subset[n] == 0 {
                                    suffix.into()
                                } else {
                                    format!("{}{suffix}", catalog_ui::count(self.desk.subset[n]))
                                },
                                FontId::proportional(17. * u),
                                text,
                            );
                            if resp.clicked() {
                                self.desk.scope = n;
                                self.group.clear();
                                changed = true;
                            }
                        }
                        ui.add_space(13. * u);
                        changed |= self.categories(ui, u, tint, text);
                    },
                );
                ui.add_space(21. * u);
            } else {
                // Leave the folded rail accessible even in the programme guide.
                ui.allocate_ui_with_layout(
                    egui::vec2(57. * u, height),
                    egui::Layout::top_down(egui::Align::Center),
                    |ui| {
                        ui.set_width(57. * u);
                        ui.add_space(14. * u);
                        if self.nav_icon(ui, 7, "Retour", 38. * u) {
                            self.back();
                        }
                        if self.nav_icon(ui, 0, "Accueil", 38. * u) {
                            self.go(0);
                        }
                        if self.nav_icon(ui, 15, "Ouvrir la colonne", 38. * u) {
                            self.desk.folded = false;
                        }
                        let (r, resp) = ui.allocate_exact_size(
                            egui::vec2(44. * u, 206. * u),
                            egui::Sense::click(),
                        );
                        let label = self.desk.t(desk::NAMES[space]).to_uppercase();
                        let galley = ui.painter().layout_no_wrap(label, bold(18. * u), tint);
                        let pos = r.center() + egui::vec2(-galley.size().y, galley.size().x) * 0.5;
                        ui.painter().add(
                            egui::epaint::TextShape::new(pos, galley, tint)
                                .with_angle(-std::f32::consts::FRAC_PI_2),
                        );
                        if resp.clicked() {
                            self.desk.folded = false;
                        }
                    },
                );
            }
            if self.desk.space != original {
                return;
            }
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                if original == 7 {
                    if changed {
                        self.filter();
                        self.epg.selected = None;
                    }
                    self.timeline(ui, u);
                    return;
                }
                let section = if self.desk.scope == 2 {
                    "À reprendre"
                } else if self.desk.scope == 1 {
                    "Favoris"
                } else if !self.group.is_empty() {
                    self.desk
                        .filtered_groups
                        .iter()
                        .find(|r| r.key == self.group)
                        .map_or(&self.group, |r| &r.label)
                } else if self.desk.space == 2 {
                    "Cinéma"
                } else {
                    desk::NAMES[space]
                };
                let section = self.desk.t(section).to_owned();
                let noun = if count == 1 {
                    ["", "chaîne", "film", "série"][space]
                } else {
                    ["", "chaînes", "films", "séries"][space]
                };
                let line = format!("{count} {noun} · {}", self.source_label());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(
                        egui::vec2(
                            (if live {
                                383.
                            } else if count >= 10000 {
                                393.
                            } else {
                                356.
                            }) * u,
                            59. * u,
                        ),
                        egui::Sense::hover(),
                    );
                    let p = ui.painter_at(r);
                    p.text(
                        r.left_top(),
                        Align2::LEFT_TOP,
                        section,
                        bold(28. * u),
                        Color::WHITE,
                    );
                    p.text(
                        r.left_bottom() - egui::vec2(0., 2. * u),
                        Align2::LEFT_BOTTOM,
                        line,
                        FontId::proportional(17.5 * u),
                        Color::WHITE.gamma_multiply(0.66),
                    );
                    let placeholder = [
                        "",
                        "Rechercher une chaîne",
                        "Rechercher un film",
                        "Rechercher une série",
                    ][space];
                    let request = std::mem::take(&mut self.desk.search_focus);
                    let w = (ui.available_width() - 278. * u).clamp(85. * u, 600. * u);
                    let search = ui.allocate_ui_with_layout(
                        egui::vec2(w, 46. * u),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            changed |= catalog_ui::search(
                                ui,
                                &mut self.desk.art,
                                &mut self.query,
                                (placeholder, self.desk.home.english),
                                request,
                                Color::LIGHT_GRAY,
                                u,
                            );
                        },
                    );
                    if self.desk.target == Some(Target::Search) {
                        ui.painter().rect_stroke(
                            search.response.rect,
                            15. * u,
                            Stroke::new(2., Color::LIGHT_RED),
                            StrokeKind::Inside,
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        Self::layout_menu(ui, u, |ui| {
                            ui.label("Affichage");
                            let mut look = if self.desk.home.grid {
                                if live {
                                    0
                                } else {
                                    self.desk.home.display.min(2)
                                }
                            } else {
                                3
                            };
                            for (n, label) in
                                ["Jaquettes", "Grandes jaquettes", "Cartes larges", "Liste"]
                                    .iter()
                                    .enumerate()
                            {
                                if live && matches!(n, 1 | 2) {
                                    continue;
                                }
                                let name = match (self.desk.home.english, live, n) {
                                    (true, true, 0) => "Grid",
                                    (false, true, 0) => "Grille",
                                    (true, _, _) => {
                                        ["Sleeves", "Large sleeves", "Wide cards", "List"][n]
                                    }
                                    _ => label,
                                };
                                if ui.selectable_value(&mut look, n, name).clicked() {
                                    self.desk.home.grid = n != 3;
                                    if !live && n != 3 {
                                        self.desk.home.display = n;
                                    }
                                    self.desk.jump = true;
                                    self.desk.changed = true;
                                    ui.close_menu()
                                }
                            }
                            if !live {
                                ui.separator();
                                let h = &mut self.desk.home;
                                let mut redraw = ui
                                    .checkbox(
                                        &mut h.show_titles,
                                        desk::translated(h.english, "Titres sous les jaquettes"),
                                    )
                                    .changed();
                                ui.label(if h.english { "Spacing" } else { "Espacement" });
                                ui.horizontal(|ui| {
                                    for (n, (fr, en)) in [
                                        ("Serré", "Tight"),
                                        ("Normal", "Regular"),
                                        ("Large", "Wide"),
                                    ]
                                    .into_iter()
                                    .enumerate()
                                    {
                                        redraw |= ui
                                            .selectable_value(
                                                &mut h.spacing,
                                                n,
                                                if h.english { en } else { fr },
                                            )
                                            .changed();
                                    }
                                });
                                self.desk.changed |= redraw;
                                self.desk.jump |= redraw;
                            }
                            changed |= self.sort_choices(ui);
                            changed |= self.group_choices(ui, live);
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
                            && self.nav_icon(ui, 8, "Actualiser", 44. * u)
                        {
                            self.reload_catalogue(ui.ctx());
                        }
                        let resp = self.axis_button(ui, u);
                        resp.context_menu(|ui| {
                            changed |= self.sort_choices(ui);
                            changed |= self.group_choices(ui, live);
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
                    let remaining = ui.available_rect_before_wrap().intersect(ui.clip_rect());
                    let banner = catalog_ui::Grid::banner_height(
                        remaining.size() - egui::vec2(24. * u, ui.spacing().item_spacing.y),
                        u,
                        &self.desk.home,
                    );
                    let (r, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), banner),
                        egui::Sense::hover(),
                    );
                    let p = ui.painter_at(r);
                    let mut group = egui::text::LayoutJob::simple_singleline(
                        it.group.to_uppercase(),
                        bold(18. * u),
                        Color::WHITE,
                    );
                    group.sections[0].format.extra_letter_spacing = 1.9 * u;
                    let wall = &self.desk.art.wall;
                    wall.banner(&p, r.left_top(), p.layout_job(group));
                    let (name, _) = catalog_ui::printed_name(self.desk.person.caption(it));
                    wall.banner(
                        &p,
                        r.left_top() + egui::vec2(1.5, 28. * u),
                        p.layout_no_wrap(name.into(), bold(39. * u), Color::WHITE),
                    );
                    let mut y = 79.;

                    let release = catalog_ui::release_year(it).map(|y| y.to_string());
                    let time = home::duration(it, &self.lib)
                        .map(|ms| title_duration(&(ms / 60_000).to_string()));
                    let facts = [release.as_deref(), time.as_deref(), it.genre.as_deref()]
                        .into_iter()
                        .flatten()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join("  ·  ");
                    if !facts.is_empty() {
                        wall.banner(
                            &p,
                            r.left_top() + egui::vec2(0., y * u),
                            p.layout_no_wrap(facts, FontId::proportional(24. * u), Color::WHITE),
                        );
                        y += 33.;
                    }
                    if !self.desk.person.spoiler {
                        let mut story = egui::text::LayoutJob::simple(
                            it.description.clone(),
                            FontId::proportional(24. * u),
                            Color::WHITE,
                            r.width().min(915. * u),
                        );
                        story.wrap.max_rows = ((banner / u - y) / 30.).floor().max(1.) as usize;
                        wall.banner(
                            &p,
                            r.left_top() + egui::vec2(0., (y - 1.5) * u),
                            p.layout_job(story),
                        );
                    }
                } else {
                    ui.add_space(19. * u);
                }
                self.wall(ui, live, u)
            });
        });
    }
    fn wall(&mut self, ui: &mut Ui, live: bool, u: f32) {
        let list = !self.desk.home.grid;
        let across = (!live || !list) && self.desk.home.horizontal;
        let wide = !live && !list && self.desk.home.display == 2;
        let inset = if live && list {
            0.
        } else if live {
            14.
        } else {
            7.5
        } * u;
        let viewport = ui.available_rect_before_wrap().intersect(ui.clip_rect());
        if !viewport.is_positive() {
            return;
        }
        let room = viewport.size() - egui::vec2(2. * inset + 9. * u, 0.);
        let catalog_ui::Grid {
            columns: cols,
            gap,
            width: w,
            height: h,
            caption,
            row_gap,
        } = if live {
            let columns = if list {
                1
            } else if self.desk.folded && room.x >= 1620. * u {
                6
            } else {
                5
            };
            let gap = 6. * u;
            let width = ((room.x + gap) / columns as f32 - gap).max(58.);
            let height = if list {
                90. * u
            } else {
                // Keep a full fourth channel row above a magnified dock if
                // only the padding around the logos needs to contract. The
                // two caption lines always keep their original height.
                let picture = width * 9. / 16.;
                let four = (room.y - 3. * 14. * u) / 4. - 49. * u;
                if !across && four >= picture * 0.88 {
                    four.min(picture) + 49. * u
                } else {
                    picture + 49. * u
                }
            };
            catalog_ui::Grid {
                columns,
                gap,
                width,
                height,
                caption: 0.,
                row_gap: 14. * u,
            }
        } else {
            catalog_ui::Grid::media(room, u, &self.desk.home)
        };
        let full_h = h + caption;
        let row_pitch = full_h + row_gap;
        let rows = ((room.y + row_gap + 0.01) / row_pitch).floor().max(1.) as usize;
        let span = if across { rows } else { cols };
        self.desk.columns = span;
        let stacks = self.results.len().div_ceil(span);
        let pitch = if across { w + gap } else { row_pitch };
        let mut scroll = if across {
            egui::ScrollArea::horizontal()
        } else {
            egui::ScrollArea::vertical()
        };
        // Clip the scroll view only. Setting the parent height would move
        // the banner and the viewport together on a reverse layout.
        let height = if !across && full_h <= room.y {
            (rows - 1) as f32 * row_pitch + full_h
        } else {
            room.y
        };
        // Cards are painted with ui.interact, which reserves no layout space.
        // Shrinking to content would leave the pointer a zero-width (or
        // zero-height) scroll target, although the grid is visible.
        ui.style_mut().always_scroll_the_only_direction = across;
        ui.spacing_mut().scroll = egui::style::ScrollStyle::floating();
        scroll = scroll
            .auto_shrink([false, false])
            .max_width(viewport.width())
            .max_height(height)
            .min_scrolled_width(0.)
            .min_scrolled_height(0.)
            .id_salt(("wall", self.desk.space, self.year, across));
        if !self.desk.bar
            && self.desk.zone == 0
            && !ui.ctx().wants_keyboard_input()
            && !ui.memory(|m| m.any_popup_open())
            && self.desk.manage.is_none()
            && self.resume.is_none()
            && self.desk.unlock.is_none()
        {
            let page = ui.input(|i| {
                i.key_pressed(Key::PageDown) as isize - i.key_pressed(Key::PageUp) as isize
            });
            if page != 0 {
                self.desk.cursor = self
                    .desk
                    .cursor
                    .saturating_add_signed(page * (rows * cols) as isize)
                    .min(self.results.len().saturating_sub(1));
                self.desk.keys = true;
                self.desk.jump = true;
            }
        }
        if std::mem::take(&mut self.desk.jump) {
            // Keyboard paging lands on full rows/columns, including the
            // last incomplete group. The item order never depends on the axis.
            let visible = if across { cols } else { rows };
            let offset = catalog_ui::wall_offset(self.desk.cursor, span, visible, stacks, pitch);
            let offset = if across {
                egui::vec2(offset, 0.)
            } else {
                egui::vec2(0., offset)
            };
            scroll = scroll.scroll_offset(offset);
        }
        let mut open = None;
        let mut info = None;
        let mut favorite = None;
        // The sequence stays in provider order, with only the visible rows or
        // columns mounted. Switching axes keeps the same title under the cursor.
        scroll.show_viewport(ui, |ui, viewport| {
            let (start, end) = if across {
                ui.set_width(stacks as f32 * pitch - gap + 2. * inset + 9. * u);
                (viewport.min.x, viewport.max.x)
            } else {
                ui.set_height(stacks as f32 * pitch - (row_pitch - full_h));
                (viewport.min.y, viewport.max.y)
            };
            let first = ((start / pitch).floor() as usize).saturating_sub(1);
            let stop = ((end / pitch).ceil() as usize + 1).min(stacks);
            let origin = ui.max_rect().min + egui::vec2(inset, 0.);
            for n in first * span..(stop * span).min(self.results.len()) {
                let i = self.results[n];
                let (x, y) = if across {
                    (n / span, n % span)
                } else {
                    (n % span, n / span)
                };
                let r = Rect::from_min_size(
                    origin + egui::vec2(x as f32 * (w + gap), y as f32 * row_pitch),
                    egui::vec2(w, full_h),
                );
                if !ui.is_rect_visible(r) {
                    continue;
                }
                let active = self.desk.cursor == n
                    && !self.desk.bar
                    && self.desk.zone == 0
                    && self.desk.keys;
                if list && live {
                    let mut row =
                        ui.new_child(egui::UiBuilder::new().id_salt(("item", i)).max_rect(r));
                    let (clicked, details) = self.card(&mut row, i, w, h, active);
                    if clicked {
                        self.desk.cursor = n;
                        open = Some(i);
                    }
                    if details {
                        info = Some(i);
                    }
                    continue;
                }
                let resp = ui.interact(r, ui.id().with(("sleeve", i)), egui::Sense::click());
                if resp.hovered() && ui.input(|s| s.pointer.delta() != Vec2::ZERO) {
                    self.desk.cursor = n;
                    self.desk.zone = 0;
                    self.desk.bar = false;
                }
                let active = active || (resp.hovered() && !self.desk.keys);
                if list || wide {
                    self.title_card(ui, i, r, active, wide);
                } else {
                    self.sleeve(
                        ui,
                        i,
                        Rect::from_min_size(r.min, egui::vec2(w, h)),
                        active,
                        live.then_some(n + 1),
                    );
                }
                if caption > 0. {
                    let text = Rect::from_min_max(r.min + egui::vec2(0., h + 4. * u), r.max);
                    let p = ui.painter_at(text);
                    let mut job = egui::text::LayoutJob::simple(
                        self.desk.person.caption(&self.catalog.items[i]).into(),
                        bold(18. * u),
                        Color::WHITE,
                        text.width(),
                    );
                    job.wrap.max_rows = 2;
                    job.halign = egui::Align::Center;
                    p.galley(text.center_top(), p.layout_job(job), Color::WHITE);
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
                    if ui
                        .button(if self.lib.favorites.contains(&self.catalog.items[i].id) {
                            "Retirer des favoris"
                        } else {
                            "Ajouter aux favoris"
                        })
                        .clicked()
                    {
                        favorite = Some(i);
                        ui.close_menu()
                    }
                });
            }
        });
        if let Some(i) = favorite {
            self.lib.favorite(&self.catalog.items[i].id);
            self.filter();
            self.save_library();
        }
        if let Some(i) = open {
            self.show_title(ui.ctx(), i)
        }
        if let Some(i) = info {
            self.select(ui.ctx(), i)
        }
    }
}

pub fn control(
    art: &mut art::Art,
    ui: &mut Ui,
    n: usize,
    label: &str,
    size: f32,
    selected: bool,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());
    let p = ui.painter();
    let hover = resp.hovered() || resp.has_focus();
    p.circle_filled(
        r.center(),
        size * 0.49,
        if hover {
            Color::WHITE
        } else {
            Color::WHITE.gamma_multiply(match n {
                7 | 17 | 34 | 94 | 71 if size > 49. * unit(ui.ctx().screen_rect().size()) => 0.,
                11 | 12 => 0.16,
                69 => 0.12,
                _ => 0.10,
            })
        },
    );
    p.circle_stroke(
        r.center(),
        size * 0.49,
        Stroke::new(1., Color::WHITE.gamma_multiply(0.18)),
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
            Rect::from_center_size(
                r.center(),
                sz * (size
                    * if matches!(n, 7 | 69 | 34 | 94) {
                        0.42
                    } else {
                        0.50
                    }
                    / max),
            ),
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
            6 | 92 => "⚙",
            91 => "TV",
            17 => "▤",
            93 => "×",
            94 => "↙",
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
    resp.on_hover_text(label)
}

pub fn playback_overlay(
    ctx: &Context,
    title: &str,
    info: &str,
    logo: Option<&str>,
    mini: bool,
    full: bool,
    desk: &mut desk::Desk,
) -> (bool, bool, bool) {
    let u = unit(ctx.screen_rect().size());
    let mut close = false;
    let mut expand = false;
    let mut toggle = false;
    let en = desk.home.english;
    let narrow = mini || ctx.screen_rect().width() < 580.;
    let art = &mut desk.art;
    let inset = if narrow { 12. } else { 62. * u };
    let width = ctx.screen_rect().width() - 2. * inset;
    egui::Area::new(egui::Id::new("title"))
        .order(egui::Order::Foreground)
        .anchor(Align2::LEFT_TOP, egui::vec2(inset, inset))
        .movable(false)
        .show(ctx, |ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(width, 56. * u), egui::Sense::hover());
            let side = 54. * u;
            let r0 = Rect::from_center_size(
                r.left_center() + egui::vec2(side * 0.5, 0.),
                Vec2::splat(side),
            );
            close = ui
                .put(r0, |ui: &mut Ui| {
                    control(art, ui, 7, if en { "Back" } else { "Retour" }, side, false)
                })
                .clicked();
            let r1 = Rect::from_center_size(
                r.right_center() - egui::vec2(side * 0.5, 0.),
                Vec2::splat(side),
            );
            let full_label = match (full, en) {
                (true, true) => "Exit full screen",
                (false, true) => "Full screen",
                (true, false) => "Quitter le plein écran",
                _ => "Plein écran",
            };
            expand = ui
                .put(r1, |ui: &mut Ui| {
                    control(art, ui, if full { 94 } else { 34 }, full_label, side, false)
                })
                .clicked();
            let mut x = r0.right() + if logo.is_some() { 19. } else { 17. } * u;
            let mut end = r1.left() - 12. * u;
            if mini || logo.is_some() && !narrow {
                let key = r1.translate(egui::vec2(-75. * u, 0.));
                end = key.left() - 12. * u;
                let label = match (mini, en) {
                    (true, true) => "Restore window",
                    (false, true) => "Channel schedule",
                    (true, false) => "Rétablir la fenêtre",
                    _ => "Programmes de la chaîne",
                };
                if ui
                    .put(key, |ui: &mut Ui| {
                        control(art, ui, if mini { 71 } else { 17 }, label, side, false)
                    })
                    .clicked()
                {
                    if mini {
                        toggle = true;
                    } else {
                        desk.flyout = if desk.flyout == 17 { 0 } else { 17 };
                    }
                }
            }
            let p = ui.painter();
            if let Some(key) = logo.filter(|_| !narrow) {
                let logo_box = Rect::from_center_size(
                    egui::pos2(x + 42. * u, r.center().y),
                    egui::vec2(84., 65.) * u,
                );
                p.rect_filled(logo_box, 14. * u, Color::from_black_alpha(97));
                if let Some(tex) = art.get(ctx, key) {
                    art::paint(p, logo_box.shrink(6.75 * u), tex, false)
                }
                x = logo_box.right() + 16. * u;
            }
            let p = p.with_clip_rect(Rect::from_x_y_ranges(x..=end, r.expand(8. * u).y_range()));
            let sub = !narrow && !info.is_empty();
            p.text(
                egui::pos2(
                    x,
                    r.center().y
                        - if sub {
                            if logo.is_some() {
                                12. * u
                            } else {
                                14. * u
                            }
                        } else {
                            0.
                        },
                ),
                Align2::LEFT_CENTER,
                title,
                bold(29. * u),
                Color::WHITE,
            );
            if sub {
                let y = r.center().y + 19. * u;
                if logo.is_some() {
                    p.circle_filled(
                        egui::pos2(x + 5.4 * u, y),
                        5.4 * u,
                        Color::from_rgb(255, 60, 54),
                    );
                    x = p
                        .text(
                            egui::pos2(x + 20. * u, y),
                            Align2::LEFT_CENTER,
                            if en { "LIVE" } else { "EN DIRECT" },
                            bold(19. * u),
                            Color::WHITE,
                        )
                        .right()
                        + 11. * u;
                }
                p.text(
                    egui::pos2(x, y),
                    Align2::LEFT_CENTER,
                    info,
                    FontId::proportional(20. * u),
                    Color::WHITE.gamma_multiply(0.78),
                );
            }
        });
    (close, expand, toggle)
}

impl Dock {
    pub fn stars(&mut self, parent: &mut Ui) {
        let ui = &mut self.catalog_panel(parent);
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
        let mut movement = None;
        let mut toggle_pin = None;
        let english = self.desk.home.english;

        ui.spacing_mut().item_spacing = Vec2::splat(7. * u);

        ui.horizontal_top(|ui| {
            ui.add_space(18. * u);

            ui.allocate_ui_with_layout(egui::vec2(304. * u, h), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(304. * u);

                ui.add_space(14. * u);

                ui.horizontal(|ui| {
                    if self.nav_icon(ui, 7, "Retour", 38. * u) {
                        self.back()
                    }
                    if self.nav_icon(ui, 0, "Accueil", 38. * u) {
                        self.go(0)
                    }
                    ui.label(RichText::new("FAVORIS").font(bold(20. * u)).color(tint).extra_letter_spacing(1.));
                });

                egui::ScrollArea::vertical().id_salt("favorite-kinds").show(ui, |ui| {
                    for n in [1, 2, 3, 0] {
                        let rows = self
                            .desk
                            .person
                            .shelves
                            .iter()
                            .enumerate()
                            .filter(|(_, r)| r.kind == media[n] && r.available(&self.desk.person.active_source));

                        if n == 0 && rows.clone().next().is_none() {
                            continue;
                        }
                        ui.add_space(10. * u);

                        catalog_ui::section(ui, categories[n], tint, u);

                        let visible_ids: Vec<_> = rows.clone().map(|(i, _)| i).collect();
                        let mut button = |ui: &mut Ui, name: &str, id: Option<usize>, amount: usize, create: bool| {
                            let active = !create && id == self.desk.shelf && n == kind;

                            let (mut r, outer) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 49. * u), egui::Sense::hover());
                            if let Some(index) = id {
                                let area = Rect::from_min_max(egui::pos2(r.right() - 52. * u, r.top()), r.max);
                                r.max.x = area.min.x;
                                let in_dock = self.desk.person.shelves[index].dock;
                                ui.scope_builder(egui::UiBuilder::new().id_salt(("list-order", index)).max_rect(area)
                                    .layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)), |ui| {
                                    ui.menu_button(RichText::new("•••").size(17. * u).color(text), |ui| {
                                        ui.label(RichText::new(name).strong());
                                        let at = visible_ids.binary_search(&index).unwrap();
                                        for (step, label) in [(-1, if english {"Move up"} else {"Monter"}), (1, if english {"Move down"} else {"Descendre"})] {
                                            let to = at.checked_add_signed(step).and_then(|i| visible_ids.get(i));
                                            if ui.add_enabled(to.is_some(), egui::Button::new(label)).clicked() {
                                                movement = to.map(|&j| (index, j));
                                                ui.close_menu();
                                            }
                                        }
                                        if ui.selectable_label(in_dock, if english {"Pin to Dock"} else {"Épingler au Dock"}).clicked() {
                                            toggle_pin = Some(index);
                                            ui.close_menu();
                                        }
                                    }).response.on_hover_text(if english {"Organize list"} else {"Organiser la liste"});
                                });
                            }
                            let resp = ui.interact(r, outer.id.with("select"), egui::Sense::click());
                            let p = ui.painter_at(r);

                            let alpha = if active {
                                0.25
                            } else if create || resp.hovered() {
                                0.1
                            } else {
                                0.
                            };

                            p.rect_filled(r, 13. * u, text.gamma_multiply(alpha));

                            let color = if create { text } else { Color::WHITE };

                            let glyph = if create {
                                18
                            } else if id.is_none() {
                                5
                            } else {
                                39
                            };

                            if let Some((icon, _)) = self.desk.art.symbol(ui.ctx(), glyph) {
                                p.image(
                                    icon,
                                    Rect::from_center_size(r.left_center() + egui::vec2(23. * u, 0.), Vec2::splat(20. * u)),
                                    Rect::from_min_size(egui::Pos2::ZERO, Vec2::splat(1.)),
                                    if glyph == 5 { Color::GOLD } else { color },
                                );
                            }
                            let at = r.left_center() + egui::vec2(44. * u, 0.);

                            let right = if create { 8. * u } else {
                                p.text(
                                    r.right_center() - egui::vec2(13. * u, 0.),
                                    Align2::RIGHT_CENTER,
                                    format!("{}{}", catalog_ui::count(amount), if active { " ✓" } else { "" }),
                                    FontId::proportional(16. * u),
                                    if active { text } else { Color::LIGHT_GRAY },
                                ).width() + 21. * u
                            };
                            Line {size: 20. * u, weight: if active { 0.4 } else { 0. }, tracking: 0.}
                                .paint(&p, at, Align2::LEFT_CENTER, name, color, r.right() - at.x - right);
                            if resp.clicked() {
                                if create {
                                    self.desk.make_favorite = Some(n);
                                    self.desk.new_list.clear();
                                } else {
                                    next = Some((n, id))
                                }
                            }
                        };

                        if n != 0 {
                            button(ui, "Favoris", None, counts[n], false);
                        }
                        for (id, row) in rows {
                            let visible = row
                                .items
                                .iter()
                                .filter(|item| self.desk.by_id.get(*item).is_some_and(|&i| self.desk.person.permits(&self.catalog.items[i])))
                                .count();

                            button(ui, &row.title, Some(id), visible, false);
                        }
                        if n > 0 {
                            button(ui, "Nouvelle liste", None, 0, true);
                        }
                        if self.desk.make_favorite == Some(n) {
                            let r = ui.add(egui::TextEdit::singleline(&mut self.desk.new_list).char_limit(60).hint_text("Nom de la liste"));

                            r.request_focus();

                            if ui.button("Créer").clicked() || r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                create = Some(n)
                            }
                            if ui.button("Annuler").clicked() {
                                self.desk.make_favorite = None;
                            }
                        }
                    }
                });
            });

            if self.desk.space != 5 {
                return;
            }
            ui.add_space(21. * u);

            if let Some((from, to)) = movement {
                self.desk.swap_shelves(from, to);
            }
            if let Some(id) = toggle_pin {
                let shelf = &mut self.desk.person.shelves[id];
                shelf.dock = !shelf.dock;
                self.desk.changed = true;
            }
            if let Some(n) = create {
                let name = std::mem::take(&mut self.desk.new_list);

                match self.desk.new_shelf(&name, false, "", String::new()) {
                    Ok(i) => {
                        self.desk.person.shelves[i].kind = media[n].into();
                        self.desk.changed = true;
                        next = Some((n, Some(i)));
                        self.desk.make_favorite = None;
                    }
                    Err(e) => self.notice = e,
                }
            }
            if let Some((n, id)) = next {
                self.desk.favorite_kind = n;
                self.desk.shelf = id;
                self.query.clear();
                self.group.clear();
                self.desk.locale.clear();
                self.filter()
            }
            ui.vertical(|ui| {
                let title = self.desk.shelf.and_then(|i| self.desk.person.shelves.get(i)).map_or("Favoris", |s| &s.title);

                let kind = self.desk.favorite_kind.min(3);
                let heading = format!("{title} · {}", categories[kind]);

                let count = self.results.len();
                let plural = if count > 1 { "s" } else { "" };

                let line = format!("{count} {}{plural} · {}", names[kind], self.source_label());

                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(365. * u, 60. * u), egui::Sense::hover());

                    let p = ui.painter_at(r);

                    p.text(r.left_top(), Align2::LEFT_TOP, heading, bold(27. * u), Color::WHITE);

                    p.text(r.left_bottom(), Align2::LEFT_BOTTOM, line, FontId::proportional(17.5 * u), Color::LIGHT_GRAY);

                    let request = std::mem::take(&mut self.desk.search_focus);

                    let w = (ui.available_width() - 350. * u).clamp(85. * u, 600. * u);

                    ui.allocate_ui_with_layout(egui::vec2(w, 46. * u), egui::Layout::top_down(egui::Align::Min), |ui| {
                        changed |= catalog_ui::search(
                            ui,
                            &mut self.desk.art,
                            &mut self.query,
                            (["Rechercher", "Rechercher une chaîne", "Rechercher un film", "Rechercher une série"][kind],self.desk.home.english),
                            request,
                            Color::LIGHT_GRAY,
                            u,
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        Self::layout_menu(ui, u, |ui| {
                            if ui.button("Gérer les listes").clicked() {
                                self.desk.settings = 3;
                                self.go(6);
                                ui.close_menu();
                            }
                            if ui.button("Liste ou grille").clicked() {
                                self.toggle_layout();
                                ui.close_menu();
                            }
                            changed |= ui.checkbox(&mut self.sort, "A → Z").changed();
                        });

                        if self.nav_icon(ui, 8, "Actualiser la sélection", 44. * u) {
                            changed = true
                        }
                        let _ = self.axis_button(ui, u);

                        if let Some(row) = self.desk.shelf.and_then(|i| self.desk.person.shelves.get_mut(i)) {
                            if ui.button(if row.dock { "Retirer du dock" } else { "Afficher dans le dock" }).clicked() {
                                row.dock = !row.dock;
                                self.desk.changed = true;
                                self.refresh_rail();
                            }
                        } else if self.nav_icon(ui, 99, "Liste ou grille", 50. * u) {
                            self.toggle_layout();
                        }
                    });
                });

                if !self.notice.is_empty() {
                    ui.label(&self.notice);
                }
                ui.add_space(20. * u);

                if changed {
                    self.filter()
                }
                if self.results.is_empty() {
                    ui.label("Cette liste est vide. Utilisez l’étoile d’une fiche ou le menu d’un titre pour l’ajouter.");
                } else if self.desk.space == 5 {
                    self.wall(ui, kind == 1, u)
                }
            });
        });

        if self.desk.rescue {
            self.desk.rescue = false;

            self.filter()
        }
    }
}

/// Artwork and key sizes shared by the controls of the film sheet.
// MediaDetailPresentation.readingScrim uses identical stops on the two sheets.
pub fn detail_shade(p: &egui::Painter, screen: Rect) {
    shade(
        p,
        screen,
        true,
        &[(0., 219), (0.38, 186), (0.72, 56), (1., 31)],
    );
    shade(p, screen, false, &[(0.5, 0), (1., 122)]);
}

pub fn detail_control(
    p: &egui::Painter,
    art: &mut art::Art,
    n: usize,
    r: Rect,
    tint: Color,
    hot: bool,
    enabled: bool,
) {
    let u = r.height() / 65.;
    let primary = n == 11;
    let bg = if primary {
        Color::from_rgb(201, 15, 28)
    } else if hot {
        Color::WHITE.gamma_multiply(0.20)
    } else {
        Color::from_black_alpha(65)
    };
    let rim = if hot {
        Color::WHITE
    } else if primary {
        Color::from_rgb(245, 60, 67)
    } else {
        Color::WHITE.gamma_multiply(if enabled { 0.17 } else { 0.08 })
    };
    p.rect(
        r,
        15. * u,
        bg,
        Stroke::new(if primary || hot { 3. * u } else { 1. }, rim),
        StrokeKind::Inside,
    );
    let col = if enabled {
        tint
    } else {
        tint.gamma_multiply(0.24)
    };
    if let Some((id, size)) = art.symbol(p.ctx(), n) {
        let span = match n {
            7 => 20.,
            11 => 21.,
            29 => 26.,
            _ => 24.,
        };
        let bounds = Rect::from_center_size(r.center(), size * (span * u / size.max_elem()));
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
            73 => "○",
            74 => "✓",
            _ => "▥",
        };
        p.text(r.center(), Align2::CENTER_CENTER, text, bold(24. * u), col);
    }
}

pub fn detail_key(
    ui: &mut Ui,
    art: &mut art::Art,
    n: usize,
    label: &str,
    tint: Color,
    enabled: bool,
) -> bool {
    let u = unit(ui.ctx().screen_rect().size());
    let size = egui::vec2(if n == 11 { 65. } else { 48. }, 65.) * u;
    let (r, response) = ui.allocate_exact_size(
        size,
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    let hot = enabled && (response.hovered() || response.has_focus());
    detail_control(ui.painter(), art, n, r, tint, hot, enabled);
    response.on_hover_text(label).clicked() && enabled
}

pub fn fact_chip(ui: &mut Ui, art: &mut art::Art, text: &str, symbol: Option<usize>, u: f32) {
    let text = text.trim();
    if text.is_empty() || text == "0" {
        return;
    }
    let color = Color::WHITE.gamma_multiply(0.91);
    let galley = ui
        .painter()
        .layout_no_wrap(text.into(), bold(21. * u), color);
    let offset = if symbol.is_some() { 28. * u } else { 0. };
    let size = egui::vec2(
        (galley.size().x + offset + 30. * u).min(ui.max_rect().width()),
        41. * u,
    );
    let r = ui.allocate_space(size).1;
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    p.rect_filled(r, r.height() * 0.5, Color::WHITE.gamma_multiply(0.09));
    let start = r.left_center() + egui::vec2(15. * u, 0.);
    if let Some(s) = symbol {
        if let Some((id, sz)) = art.symbol(ui.ctx(), s) {
            let frame = Rect::from_center_size(
                start + egui::vec2(9. * u, 0.),
                sz * (18. * u / sz.max_elem()),
            );
            p.image(
                id,
                frame,
                Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                if s == 5 { Color::GOLD } else { Color::WHITE },
            );
        } else {
            p.text(
                start,
                Align2::LEFT_CENTER,
                match s {
                    5 => "★",
                    42 => "◷",
                    16 => "◎",
                    _ => "▦",
                },
                bold(18. * u),
                color,
            );
        }
    }
    p.galley(
        start + egui::vec2(offset, -galley.size().y * 0.5),
        galley,
        color,
    );
}

pub use dock_core::enrichment::title_duration;

pub fn release_label(raw: &str, english: bool) -> String {
    use chrono::Datelike;
    let value = raw.trim();
    if let Some(day) = value
        .get(..10)
        .and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
    {
        if english {
            return day.format("%b %-d, %Y").to_string();
        }
        let months = [
            "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.",
            "nov.", "déc.",
        ];
        return format!(
            "{} {} {}",
            day.day(),
            months[day.month0() as usize],
            day.year()
        );
    }
    value
        .as_bytes()
        .windows(4)
        .find_map(|s| {
            std::str::from_utf8(s)
                .ok()
                .filter(|s| s.parse::<u16>().is_ok_and(|n| (1800..2200).contains(&n)))
        })
        .unwrap_or(value)
        .to_owned()
}

pub fn names(list: &str, limit: usize) -> Vec<&str> {
    let mut names = Vec::new();
    for name in list.split([',', '|', '/', '·', ';']).map(str::trim) {
        if names.len() == limit {
            break;
        }
        if !matches!(name, "" | "0") && !names.contains(&name) {
            names.push(name)
        }
    }
    names
}

pub fn description_screen(
    ctx: &Context,
    art: &mut art::Art,
    title: &str,
    desc: &str,
    english: bool,
) -> bool {
    let r = ctx.screen_rect();
    let u = unit(r.size());
    let padding = 60. * u;
    let size = egui::vec2((1500. * u).min(r.width() - 40. * u), r.height() - 40. * u);
    let page = egui::Modal::new(egui::Id::new("description"))
        .frame(
            egui::Frame::NONE
                .fill(Color::from_rgba_unmultiplied(13, 15, 20, 246))
                .corner_radius(26. * u)
                .inner_margin(padding),
        )
        .show(ctx, |ui| {
            ui.set_width((size.x - 2. * padding).max(100.));
            ui.set_min_height((size.y - 2. * padding).max(100.));
            ui.spacing_mut().item_spacing.y = 26. * u;
            let back = detail_key(
                ui,
                art,
                7,
                if english {
                    "Back to details"
                } else {
                    "Retour à la fiche"
                },
                Color::WHITE,
                true,
            );
            ui.label(RichText::new(title).font(bold(44. * u)));
            let height = (ui.available_height() - 84. * u).max(45.);
            let mut job = egui::text::LayoutJob::simple(
                desc.into(),
                FontId::proportional(30. * u),
                Color::WHITE,
                ui.available_width(),
            );
            job.sections[0].format.line_height = Some(44. * u);
            let galley = ui.painter().layout_job(job);
            let scroll = galley.size().y > height;
            let step = ctx.input(|i| {
                let down = i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::PageDown);
                let up = i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::PageUp);
                (down as i32 - up as i32) as f32
            });
            egui::ScrollArea::vertical()
                .id_salt(title)
                .auto_shrink([false, false])
                .max_height(height)
                .show(ui, |ui| {
                    if step != 0. {
                        ui.scroll_with_delta(egui::vec2(0., -step * height * 0.8))
                    }
                    ui.label(galley);
                });
            let note = match (english, scroll) {
                (true, true) => "Up / Down to scroll  ·  Back to return",
                (true, false) => "Back to return",
                (false, true) => "Haut / Bas pour faire défiler  ·  Retour à la fiche",
                _ => "Retour à la fiche",
            };
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(note).size(18. * u).color(Color::LIGHT_GRAY))
            });
            back
        });
    page.should_close() || page.inner || ctx.input(|i| i.key_pressed(Key::Enter))
}

#[cfg(test)]
mod detail_tests {
    use super::*;
    #[test]
    fn original_title_facts_formats() {
        for value in ["01:48:00", "108", "108 min", "108 mins."] {
            assert_eq!(title_duration(value), "1 h 48")
        }
        assert_eq!(title_duration("42:30"), "42 min");
        assert_eq!(title_duration("1 h 58 min"), "1 h 58 min");
        assert_eq!(title_duration("00:00:00"), "");
        assert_eq!(release_label("2011-11-02", false), "2 nov. 2011");
        assert_eq!(release_label("2011-11-02", true), "Nov 2, 2011");
        assert_eq!(release_label("DVD (1994)", false), "1994");
        assert_eq!(
            names("Aventure | Drame / Aventure · Action", 2),
            ["Aventure", "Drame"]
        );
    }
}
