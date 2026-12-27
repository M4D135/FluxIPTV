//! Optional in-app macOS-style dock. All coordinates along the bar are
//! measured before magnification, as in FluxDockMagnifier.
use super::*;
use crate::desk::{Desk, NAMES};
use egui::{
    epaint::Vertex, pos2, vec2, Align2, Mesh, Pos2, Rect, Sense, Stroke, StrokeKind, TextureId,
};

#[derive(Debug, Default)]
struct Lens {
    cells: Vec<(f32, f32)>,
    left: f32,
    right: f32,
}
fn magnify(
    count: usize,
    cell: f32,
    gap: f32,
    pointer: Option<f32>,
    boost: f32,
    radius: f32,
) -> Lens {
    let pitch = cell + gap;
    let x = pointer
        .filter(|x| x.is_finite() && boost.is_finite())
        .unwrap_or(-radius);
    let mut grow = 0.;
    let mut anchor = 0.;
    let mut cells = Vec::with_capacity(count);
    for i in 0..count {
        let start = pitch * i as f32;
        let centre = start + cell * 0.5;
        let distance = ((centre - x).abs() / radius).min(1.);
        let extra =
            cell * boost.clamp(0., 1.4) * (1. + (distance * std::f32::consts::PI).cos()) * 0.5;
        anchor += extra * ((x - start) / cell).clamp(0., 1.);
        cells.push((centre + grow + extra * 0.5, cell + extra));
        grow += extra;
    }
    for (pos, _) in &mut cells {
        *pos -= anchor;
    }
    Lens {
        cells,
        left: -anchor,
        right: grow - anchor,
    }
}

/// Downsample once when a wallpaper arrives. The small texture is reused
/// for all lens positions, independently of the refresh rate.
pub fn frosted(ctx: &Context, im: &egui::ColorImage) -> egui::TextureHandle {
    let [w, h] = im.size;
    let mut mini = image::RgbImage::new(108, 68);
    for (x, y, p) in mini.enumerate_pixels_mut() {
        let mut sum = [0_u32; 3];
        for i in 0..4 {
            for j in 0..4 {
                let ix = ((x as usize * 4 + i) * w / (108 * 4)).min(w - 1);
                let iy = ((y as usize * 4 + j) * h / (68 * 4)).min(h - 1);
                let col = im.pixels[iy * w + ix];
                for c in 0..3 {
                    sum[c] += col[c] as u32;
                }
            }
        }
        *p = image::Rgb(sum.map(|x| (x / 16) as u8));
    }
    let blur = image::imageops::blur(&mini, 1.35);
    ctx.load_texture(
        "Reflet du fond",
        egui::ColorImage::from_rgb([108, 68], blur.as_raw()),
        egui::TextureOptions::LINEAR,
    )
}

fn glass(
    p: &egui::Painter,
    r: Rect,
    rad: f32,
    background: Option<(TextureId, Rect)>,
    normal: Vec2,
    contrast: bool,
) {
    for n in 1..=7 {
        let x = n as f32;
        p.rect_filled(
            r.expand(x).translate(vec2(0., x * 0.5)),
            rad + x,
            Color::from_black_alpha(6),
        );
    }
    let fill = if contrast {
        Color::from_rgb(50, 53, 60)
    } else {
        Color::from_rgba_unmultiplied(105, 121, 145, 78)
    };
    p.rect_filled(r, rad, fill);
    if let Some((id, wall)) = background.filter(|_| !contrast) {
        // A rounded rim refracts the underlying picture slightly more than
        // the centre of the pane. No framebuffer copy or per-frame CPU blur.
        let mut mesh = Mesh::with_texture(id);
        let mut push = |pos: Pos2, sample: Pos2, color: Color| {
            let uv = ((sample - wall.min) / wall.size())
                .clamp(Vec2::ZERO, Vec2::splat(1.))
                .to_pos2();
            mesh.vertices.push(Vertex { pos, uv, color });
        };
        push(r.center(), r.center(), Color::from_white_alpha(125));
        for (i, pivot) in [
            r.right_top() + vec2(-rad, rad),
            r.right_bottom() - Vec2::splat(rad),
            r.left_bottom() + vec2(rad, -rad),
            r.left_top() + Vec2::splat(rad),
        ]
        .into_iter()
        .enumerate()
        {
            for j in 0..=10 {
                let a = (i as f32 - 1. + j as f32 / 10.) * std::f32::consts::FRAC_PI_2;
                let dir = Vec2::angled(a);
                let pos = pivot + dir * rad;
                push(pos - dir * 4., pos - dir * 4., Color::from_white_alpha(125));
                push(pos, pos - dir * 12., Color::from_white_alpha(154));
            }
        }
        for i in 0..44 {
            let a = 1 + i * 2;
            let b = 1 + (i + 1) % 44 * 2;
            mesh.add_triangle(0, a, b);
            mesh.add_triangle(a, b, a + 1);
            mesh.add_triangle(b, b + 1, a + 1);
        }
        p.add(mesh);
        p.rect_filled(r, rad, Color::from_rgba_unmultiplied(61, 68, 82, 78));
    }
    for k in 0..4 {
        let v = k as f32;
        p.rect_stroke(
            r.shrink(v),
            rad - v,
            Stroke::new(1., Color::from_white_alpha([54, 11, 5, 2][k])),
            StrokeKind::Inside,
        );
    }
    let axis = vec2(normal.y.abs(), normal.x.abs());
    let half = (r.size().dot(axis) * 0.5 - rad) * axis;
    let edge = r.center() + normal * (r.size().dot(normal.abs()) * 0.5 - 0.65);
    p.line_segment(
        [edge - half, edge + half],
        Stroke::new(0.7, Color::from_white_alpha(87)),
    );
}

fn button(
    p: &egui::Painter,
    tile: Rect,
    image: Option<(TextureId, Vec2)>,
    dest: usize,
    tint: Color,
    focus: bool,
) {
    let size = tile.width();
    let rad = size * 0.263;
    for k in 1..=7 {
        let d = k as f32 * size * 0.009;
        p.rect_filled(
            tile.expand(d).translate(vec2(0., size * 0.035)),
            rad + d,
            Color::from_black_alpha(12),
        );
    }
    p.rect_filled(tile, rad, Color::from_gray(15));
    let shine = if focus { 35. } else { 23. };
    for k in 0..18 {
        let mut line = tile;
        line.min.y = tile.min.y + size * k as f32 / 18.;
        line.max.y = tile.min.y + size * (k + 1) as f32 / 18.;
        let l = (1. - k as f32 / 18.) * shine;
        p.with_clip_rect(line)
            .rect_filled(tile, rad, Color::from_gray(16 + l as u8));
    }
    p.rect_stroke(
        tile,
        rad,
        Stroke::new(1., Color::from_white_alpha(if focus { 76 } else { 40 })),
        StrokeKind::Inside,
    );
    let mut line = tile;
    line.max.y -= size * 0.8;
    p.with_clip_rect(line).rect_stroke(
        tile.shrink(1.),
        rad - 1.,
        Stroke::new(0.8, Color::from_white_alpha(22)),
        StrokeKind::Inside,
    );
    if let Some((id, sz)) = image {
        let glyph = Rect::from_center_size(
            tile.center(),
            sz * (size * [0.65, 0.69, 0.68, 0.68, 0.64, 0.69, 0.78][dest] / sz.max_elem()),
        );
        let mut m = Mesh::with_texture(id);
        let bright = Color::from_rgb(
            tint.r().saturating_add(38),
            tint.g().saturating_add(35),
            tint.b().saturating_add(38),
        );
        for (v, uv, col) in [
            (glyph.left_top(), pos2(0., 0.), bright),
            (glyph.right_top(), pos2(1., 0.), bright),
            (glyph.left_bottom(), pos2(0., 1.), tint),
            (glyph.right_bottom(), pos2(1., 1.), tint),
        ] {
            m.vertices.push(Vertex {
                pos: v,
                uv,
                color: col,
            });
        }
        m.add_triangle(0, 1, 2);
        m.add_triangle(1, 2, 3);
        p.add(m);
    } else {
        p.text(
            tile.center(),
            Align2::CENTER_CENTER,
            ["⌂", "▣", "▶", "▤", "⌕", "★", "⚙"][dest],
            chrome::bold(size * 0.63),
            tint,
        );
    }
}

fn tooltip(p: &egui::Painter, tile: Rect, normal: Vec2, title: &str, unit: f32, screen: Rect) {
    let label = p.layout_no_wrap(
        title.into(),
        egui::FontId::proportional(14.5 * unit),
        Color::from_gray(15),
    );
    let size = label.size() + vec2(26., 10.) * unit;
    let half = size * 0.5;
    let at = tile.center() + normal * (tile.width() * 0.5 + 17. * unit + normal.abs().dot(half));
    let c = at.clamp(
        screen.min + half + Vec2::splat(2.),
        screen.max - half - Vec2::splat(2.),
    );
    let rect = Rect::from_center_size(c, size);
    let pivot = c - normal * (normal.abs().dot(half) - 1.);
    let side = normal.rot90() * 8. * unit;
    let col = Color::from_rgba_unmultiplied(171, 181, 196, 226);
    p.rect_filled(
        rect.translate(vec2(0., 2.)),
        half.y,
        Color::from_black_alpha(69),
    );
    p.rect_filled(rect, half.y, col);
    p.rect_stroke(
        rect,
        half.y,
        Stroke::new(0.8, Color::from_white_alpha(141)),
        StrokeKind::Inside,
    );
    p.add(egui::Shape::convex_polygon(
        vec![pivot - side, pivot + side, pivot - normal * 8. * unit],
        col,
        Stroke::NONE,
    ));
    p.galley(c - label.size() * 0.5, label, Color::BLACK);
}

fn cell_size(height: f32, length: f32, count: usize, setting: u16) -> f32 {
    let size = if setting == 0 {
        100
    } else {
        setting.clamp(80, 145)
    };
    let room = length / (count as f32 * 1.32 + 5.0);
    (height * 0.065 / 1.66)
        .clamp(29., 75.)
        .mul_add(size as f32 * 0.01, 0.)
        .min(room)
}

// Use the measured control bounds for hit testing even when the
// background spans the entire edge. Empty glass must not select a tab.
fn pane(compact: Rect, screen: Rect, vertical: bool, full: bool) -> Rect {
    if !full {
        return compact;
    }
    if vertical {
        Rect::from_min_max(
            pos2(compact.left(), screen.top() - 8.),
            pos2(compact.right(), screen.bottom() + 8.),
        )
    } else {
        Rect::from_min_max(
            pos2(screen.left() - 8., compact.top()),
            pos2(screen.right() + 8., compact.bottom()),
        )
    }
}
pub fn draw(d: &mut Desk, ui: &mut Ui, edge: usize, extra: bool) -> (Option<usize>, Option<Rect>) {
    let ctx = ui.ctx().clone();
    let screen = ctx.screen_rect();
    let panel = ui.max_rect();
    let vertical = edge >= 2;
    let axis = if vertical { Vec2::Y } else { Vec2::X };
    let normal = match edge {
        1 => Vec2::Y,
        2 => Vec2::X,
        3 => -Vec2::X,
        _ => -Vec2::Y,
    };
    let len = panel.size().dot(axis);
    let count = d.home.order.len() + d.rail.visible.len();
    let u = (chrome::unit(screen.size()) * 1.35)
        .min(len / (count as f32 * 62. + 207.))
        .max(0.42);
    let cell = cell_size(screen.height(), len, count, d.home.liquid_size);
    let gap = cell * 0.32;
    let pitch = cell + gap;
    let width = pitch * count as f32 - gap;
    let tail = if extra { cell * 1.55 } else { 0. };
    let thickness = cell * 1.66;

    let origin = panel.center() - normal * panel.size().dot(normal.abs()) * 0.5
        + normal * (thickness * 0.5 + 6. * u)
        - axis * (width + tail) * 0.5;
    let raw = ui.input(|s| s.pointer.hover_pos());
    let moved = d.last_pointer != raw;
    d.last_pointer = raw;
    let base = (origin - panel.min).dot(axis);
    let pointer = raw
        .filter(|_| !d.keys && d.preview_path.is_none())
        .map(|pt| pt - origin)
        .filter(|v| {
            let distance = v.dot(normal);
            // Once inside, follow the cursor up the enlarged icon. Don't
            // open the lens while the pointer is over the catalogue.
            let over = d.lens_anchor.is_some() && d.last_pointer_on_glass;
            distance > -0.90 * cell && distance < cell * if over { 1.50 } else { 0.90 }
        })
        .map(|v| v.dot(axis))
        .filter(|x| *x >= -gap * 0.5 && *x <= width + gap * 0.5);
    d.last_pointer_on_glass = pointer.is_some();
    let target = if let Some(index) = d.lens_preview {
        Some(index * pitch + cell * 0.5)
    } else if d.bar && d.keys {
        Some(pitch * d.focus as f32 + cell * 0.5)
    } else {
        pointer
    };
    if let Some(x) = target {
        d.lens_anchor = Some(x);
    }
    let intensity = if d.drag.is_some() || d.person.still && d.preview_path.is_none() {
        0.
    } else if d.person.still {
        if target.is_some() {
            1.
        } else {
            0.
        }
    } else {
        ctx.animate_bool_with_time(egui::Id::new("dock-liquid-focus"), target.is_some(), 0.13)
    };
    let boost = [0., 0.36, 0.558, 0.756, 0.972][d.home.liquid_zoom.unwrap_or(3).min(4)] * intensity;
    let lens = magnify(count, cell, gap, d.lens_anchor, boost, pitch * 2.52);
    let start = lens.left - cell * 0.36;
    let end = width + tail + lens.right + cell * 0.36;
    let correction = (-base - start + 5.).max(0.) - (base + end - len + 5.).max(0.);
    let origin = origin + axis * correction;
    let centre = origin + axis * (start + end) * 0.5;
    let bar = Rect::from_center_size(
        centre,
        axis * (end - start).min(len - 6.) + normal.abs() * thickness,
    );
    let p = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("liquid-shelf"),
    ));
    let full = d.home.liquid_full_edge;
    glass(
        &p,
        pane(bar, screen, vertical, full),
        if full { 6. } else { cell * 0.46 },
        d.frost,
        normal,
        d.person.contrast,
    );
    let mut click = None;
    let mut swap = None;
    let mut tip = None;
    let mut nearest = None;
    if let Some(x) = target {
        nearest = Some(((x + gap * 0.5) / pitch).floor().max(0.) as usize);
    }
    for (i, (&dest, &(x, side))) in d.home.order.iter().zip(&lens.cells).enumerate() {
        let hover = Some(i) == nearest;
        let pos = origin + x * axis + normal * ((side - cell) * 0.5);
        let tile = Rect::from_center_size(pos, Vec2::splat(side));
        let resp = ui
            .interact(
                tile.expand(gap * 0.50),
                ui.id().with(("liquid", dest)),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            click = Some(dest);
        }
        if hover && moved && pointer.is_some() {
            d.focus = i;
            d.home_focus = None;
            d.bar = true;
        }
        if resp.drag_started() {
            d.drag = Some(i)
        }
        if ui.input(|k| {
            k.pointer.any_released()
                && k.pointer
                    .hover_pos()
                    .is_some_and(|pt| tile.expand(gap * 0.5).contains(pt))
        }) {
            if let Some(src) = d.drag.take() {
                swap = Some((src, i));
            }
        }
        let color = d
            .home
            .accents
            .get(&dest)
            .map(|[r, g, b]| Color::from_rgb(*r, *g, *b))
            .unwrap_or_else(|| match dest {
                1 => Color::from_rgb(0, 155, 255),
                2 => Color::from_rgb(255, 87, 27),
                3 => Color::from_rgb(161, 72, 253),
                4 => Color::from_rgb(15, 192, 145),
                5 => Color::from_rgb(253, 183, 0),
                _ => Color::from_rgb(160, 168, 181),
            });
        button(&p, tile, d.art.symbol(&ctx, dest), dest, color, hover);
        if d.space == dest || d.space == 0 && d.focus == i {
            p.circle_filled(
                origin + axis * x - normal * cell * 0.69,
                cell * 0.048,
                if d.person.contrast {
                    Color::WHITE
                } else {
                    Color::from_gray(7)
                },
            );
        }
        if hover && d.drag.is_none() {
            tip = Some((tile, dest));
        }
    }
    if !d.rail.visible.is_empty() {
        let first = d.home.order.len();
        let boundary = (lens.cells[first - 1].0 + lens.cells[first].0) * 0.5;
        let sep = origin + axis * boundary;
        p.line_segment(
            [sep - normal * cell * 0.62, sep + normal * cell * 0.62],
            Stroke::new(1., Color::from_black_alpha(172)),
        );
        for (n, &(x, side)) in lens.cells.iter().skip(first).enumerate() {
            let tile = Rect::from_center_size(
                origin + x * axis + normal * ((side - cell) * 0.5),
                Vec2::splat(side),
            );
            d.draw_extra(ui, n, tile, 0, &p, false, true);
            if nearest == Some(first + n) {
                tooltip(&p, tile, normal, d.rail.visible[n].label(), u, screen)
            }
        }
    }
    if let Some((a, b)) = swap.filter(|(a, b)| *a < d.home.order.len() && *b < d.home.order.len()) {
        d.home.order.swap(a, b);
        d.focus = b;
        d.changed = true;
    }
    if ui.input(|i| i.pointer.any_released()) {
        d.drag = None
    }
    if let Some((tile, dest)) = tip {
        tooltip(&p, tile, normal, d.t(NAMES[dest]), u, screen);
    }
    let more = extra.then(|| {
        let at = origin + axis * (width + lens.right + tail * 0.23);
        p.line_segment(
            [at - normal * cell * 0.62, at + normal * cell * 0.62],
            Stroke::new(1., Color::from_black_alpha(172)),
        );
        Rect::from_center_size(at + axis * cell * 0.76, Vec2::splat(cell))
    });
    (click, more)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_edge_only_extends_the_glass_along_the_dock() {
        let screen = Rect::from_min_size(pos2(40., 12.), vec2(1440., 900.));
        let compact = Rect::from_center_size(screen.center(), vec2(200., 120.));
        for vertical in [true, false] {
            assert_eq!(pane(compact, screen, vertical, false), compact);
            let wide = pane(compact, screen, vertical, true);
            assert!(wide.contains_rect(compact));
            if vertical {
                assert!(wide.top() < screen.top() && wide.bottom() > screen.bottom());
                assert_eq!(wide.width(), compact.width());
            } else {
                assert!(wide.left() < screen.left() && wide.right() > screen.right());
                assert_eq!(wide.height(), compact.height());
            }
        }
    }
    #[test]
    fn centred_at_pointer() {
        let rest = magnify(6, 72., 4., None, 0.5, 170.);
        assert!(rest.cells.iter().all(|(_, len)| *len == 72.));
        let l = magnify(6, 72., 4., Some(188.), 0.5, 170.);
        assert_eq!(l.cells[2], (188., 108.));
        assert_eq!(l.cells[1].1, l.cells[3].1);
        assert!(l.cells[0].1 < l.cells[1].1);
        assert!(l.left < 0. && l.right > 0.);
    }
    #[test]
    fn continuous_without_overlap() {
        let mut previous: Option<Lens> = None;
        for x in -80..=984 {
            let l = magnify(6, 72., 4., Some(x as f32 * 0.5), 0.6, 180.);
            for cells in l.cells.windows(2) {
                let [(a, w), (b, h)] = [cells[0], cells[1]];
                assert!(((b - h * 0.5) - (a + w * 0.5) - 4.).abs() < 0.001);
            }
            if let Some(prev) = previous {
                assert!(prev
                    .cells
                    .iter()
                    .zip(&l.cells)
                    .all(|(a, b)| (a.0 - b.0).abs() < 1.5));
            }
            previous = Some(l)
        }
    }
    #[test]
    fn safe_and_reduced() {
        assert_eq!(magnify(0, 10., 2., None, 0.3, 25.).cells.len(), 0);
        for coord in [f32::NAN, f32::INFINITY, 0., 162.] {
            let l = magnify(6, 50., 4., Some(coord), 0., 132.);
            assert!(l.cells.iter().all(|(_, s)| *s == 50.));
            assert_eq!(l.left, 0.);
            assert_eq!(l.right, 0.);
        }
    }
    #[test]
    fn height_matches_the_system_dock_and_small_windows_fit() {
        for h in [900., 1080., 1107., 1440.] {
            let cell = cell_size(h, 1440., 6, 0);
            assert!((cell * 1.66 / h - 0.065).abs() < 0.0001);
        }
        for height in [380., 510., 900., 1080.] {
            let cell = cell_size(height, height, 6, 145);
            assert!(cell * (1.32 * 6. + 4.) <= height);
        }
    }

    #[test]
    fn pointer_opens_the_hovered_section_on_every_edge() {
        for edge in 0..4 {
            let ctx = Context::default();
            let mut dock = Dock::default();
            dock.desk.home.order = (1..=6).collect();
            dock.desk.home.liquid_glass = true;
            dock.desk.home.edge = edge;
            dock.desk.space = 1;
            dock.desk.transient = true;
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.));
            let (axis, normal) = match edge {
                0 => (Vec2::X, -Vec2::Y),
                1 => (Vec2::X, Vec2::Y),
                2 => (Vec2::Y, Vec2::X),
                _ => (Vec2::Y, -Vec2::X),
            };
            let cell = cell_size(900., screen.size().dot(axis), 6, 0);
            let point = screen.center()
                - normal * (screen.size().dot(normal.abs()) * 0.5 - cell * 0.83 - 6.)
                - axis * cell * 1.32 * 1.5;
            let mut time = 0.;
            let mut frame = |events: Vec<egui::Event>| {
                time += 0.08;
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(screen),
                        events,
                        time: Some(time),
                        ..Default::default()
                    },
                    |ctx| dock.draw_dock(ctx),
                );
            };
            frame(vec![]);
            frame(vec![egui::Event::PointerMoved(point)]);
            frame(vec![]);
            for pressed in [true, false] {
                frame(vec![egui::Event::PointerButton {
                    pos: point,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                }]);
            }
            assert_eq!(dock.desk.space, 2, "edge {edge}");
        }
    }
    #[test]
    fn preferences_roundtrip_without_overwriting_other_themes() {
        let mut h: personal::Home = serde_json::from_str(r#"{"theme":16,"zoom":1}"#).unwrap();
        assert!(!h.liquid_glass);
        h.liquid_glass = true;
        h.liquid_full_edge = true;
        h.liquid_size = 110;
        h.liquid_zoom = Some(3);
        let got: personal::Home =
            serde_json::from_str(&serde_json::to_string(&h).unwrap()).unwrap();
        assert!(got.liquid_glass && got.liquid_full_edge);
        assert_eq!(
            (got.theme, got.zoom, got.liquid_size, got.liquid_zoom),
            (16, 1, 110, Some(3))
        );
    }
}
