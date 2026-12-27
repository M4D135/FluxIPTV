//! Shared drawing for the destination cells of DockSkins.swift and StudioDock.
use super::*;
use egui::{pos2, vec2, FontId, Pos2, Rect, Stroke, StrokeKind};

const GREEN: Color = Color::from_rgb(64, 255, 107);
fn tint(dest: usize) -> Color {
    let [r, g, b] = [
        [51, 163, 255],
        [255, 128, 46],
        [158, 92, 245],
        [46, 204, 168],
        [255, 199, 41],
        [148, 158, 179],
    ][dest - 1];
    Color::from_rgb(r, g, b)
}

pub fn bevel(p: &egui::Painter, r: Rect, w: f32, pressed: bool, double: bool) {
    let rim = |r: Rect, a: Color, b: Color| {
        let (hi, lo) = if pressed { (b, a) } else { (a, b) };
        p.line_segment([r.left_bottom(), r.left_top()], Stroke::new(w, hi));
        p.line_segment([r.left_top(), r.right_top()], Stroke::new(w, hi));
        p.line_segment([r.right_top(), r.right_bottom()], Stroke::new(w, lo));
        p.line_segment([r.right_bottom(), r.left_bottom()], Stroke::new(w, lo));
    };
    rim(r.shrink(w * 0.5), Color::WHITE, Color::BLACK);
    if double {
        rim(
            r.shrink(w * 1.5),
            Color::from_gray(222),
            Color::from_gray(128),
        );
    }
}

pub fn plate(p: &egui::Painter, r: Rect, radius: f32, theme: usize) {
    let scale = (r.width().min(r.height()) / 90.).clamp(0.25, 2.);
    let (corner, bg, stroke) = match theme {
        5 => (
            radius,
            Color::from_rgba_unmultiplied(109, 115, 130, 205),
            Color::from_white_alpha(87),
        ),
        6 => (
            r.height().min(r.width()) * 0.5,
            Color::from_rgba_unmultiplied(28, 31, 38, 237),
            Color::from_white_alpha(18),
        ),
        7 => (
            radius * 0.45,
            Color::from_rgba_unmultiplied(41, 44, 55, 222),
            Color::from_white_alpha(33),
        ),
        8 => (
            radius * 0.5,
            Color::from_white_alpha(235),
            Color::from_white_alpha(242),
        ),
        9 => (
            radius * 0.4,
            Color::from_rgb(74, 138, 250),
            Color::from_rgb(13, 43, 133),
        ),
        10 => (0., Color::from_gray(191), Color::BLACK),
        11 => (0., Color::from_gray(171), Color::BLACK),
        12 => (0., Color::from_rgb(0, 84, 171), Color::WHITE),
        13 => (0., Color::from_rgb(0, 148, 0), Color::BLACK),
        _ => (
            0.,
            Color::from_rgba_unmultiplied(0, 9, 3, 242),
            Color::from_rgb(35, 140, 59),
        ),
    };
    p.add(
        egui::epaint::Shadow {
            offset: [0, if theme == 14 { 0 } else { (7. * scale) as i8 }],
            blur: (12. * scale) as u8,
            spread: 0,
            color: if theme == 14 {
                GREEN.gamma_multiply(0.25)
            } else {
                Color::from_black_alpha(89)
            },
        }
        .as_shape(r, corner as u8),
    );
    if theme == 9 {
        chrome::tile_gradient(
            p,
            r,
            corner as u8,
            Some((bg, Color::from_rgb(28, 74, 199))),
            (Color::from_rgb(163, 204, 255), stroke),
        );
        return;
    }
    p.rect_filled(r, corner, bg);
    if matches!(theme, 8 | 14) {
        let half = (2. * scale).max(1.);
        let colour = if theme == 8 {
            Color::from_black_alpha(30)
        } else {
            Color::from_black_alpha(89)
        };
        let mut y = r.top() + half;
        while y + half <= r.bottom() {
            let v = (corner - (y - r.top()).min(r.bottom() - y - half)).max(0.);
            let inset = corner - (corner * corner - v * v).max(0.).sqrt();
            p.rect_filled(
                Rect::from_min_max(pos2(r.left() + inset, y), pos2(r.right() - inset, y + half)),
                0,
                colour,
            );
            y += 2. * half;
        }
    }
    if matches!(theme, 10 | 11) {
        bevel(
            p,
            r,
            if theme == 10 { 1.5 } else { 2. } * scale,
            false,
            theme == 10,
        );
    } else {
        let width = match theme {
            12 => 3.,
            13 | 14 => 2.,
            _ => 1.,
        } * scale;
        p.rect_stroke(r, corner, Stroke::new(width, stroke), StrokeKind::Inside);
        if theme == 12 {
            p.rect_stroke(
                r.shrink(width),
                0,
                Stroke::new(1.5 * scale, Color::from_rgb(0, 0, 33)),
                StrokeKind::Inside,
            );
        }
    }
}

fn face(p: &egui::Painter, rect: Rect, theme: usize, selected: bool, col: Color) -> (Rect, Color) {
    let side = rect.height();
    let lighten = |v| col.lerp_to_gamma(Color::WHITE, v);
    let darken = |v| col.lerp_to_gamma(Color::BLACK, v);
    let radius = side * [0.225, 0.5, 0.2, 0.30, 0.22][theme - 5];
    let mut r = rect;
    let (a, b, ink) = match theme {
        6 => {
            if selected {
                r = r.expand2(vec2(side * 0.17, 0.));
            }
            let c = lighten(if selected { 0.42 } else { 0.64 });
            (c, c, darken(if selected { 0.66 } else { 0.55 }))
        }
        7 => {
            let c = Color::from_white_alpha(if selected { 37 } else { 17 });
            (c, c, lighten(0.23))
        }
        8 => (darken(0.22), lighten(0.15), Color::WHITE),
        9 => {
            if selected {
                p.rect(
                    rect.expand(side * 0.10),
                    side * 0.28,
                    Color::from_white_alpha(56),
                    Stroke::new(1., Color::from_white_alpha(102)),
                    StrokeKind::Inside,
                );
            }
            (lighten(0.45), darken(0.25), Color::WHITE)
        }
        _ => (lighten(0.3), darken(0.14), Color::WHITE),
    };
    let rim = if matches!(theme, 8 | 9) {
        darken(0.45)
    } else {
        Color::from_white_alpha(48)
    };
    chrome::tile_gradient(p, r, radius as u8, Some((a, b)), (rim, rim));
    if theme == 8 {
        let gloss = Rect::from_center_size(
            rect.center() - vec2(0., 0.20 * side),
            vec2(0.84, 0.46) * side,
        );
        chrome::tile_gradient(
            p,
            gloss,
            (side * 0.24) as u8,
            Some((Color::from_white_alpha(225), Color::from_white_alpha(25))),
            (Color::TRANSPARENT, Color::TRANSPARENT),
        );
    } else if theme == 9 {
        p.add(egui::Shape::ellipse_filled(
            rect.min + vec2(0.33, 0.17) * side,
            vec2(0.23, 0.10) * side,
            Color::from_white_alpha(107),
        ));
    }
    (r, ink)
}

pub fn icon(
    art: &mut art::Art,
    p: &egui::Painter,
    rect: Rect,
    theme: usize,
    dest: usize,
    selected: bool,
    focus: Option<Color>,
) {
    let side = rect.height();
    let r = if theme >= 10 {
        retro::paint(p, rect, theme, dest, selected);
        rect.expand(side * 0.035)
    } else {
        let (r, ink) = face(p, rect, theme, selected, tint(dest));
        if let Some((texture, size)) = art.symbol(p.ctx(), dest) {
            let ratio = [0.6, 0.55, 0.63, 0.60, 0.60][theme - 5];
            let bounds =
                Rect::from_center_size(rect.center(), size * (side * ratio / size.max_elem()));
            p.image(
                texture,
                bounds,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                ink,
            );
        }
        r
    };
    if let Some(c) = focus {
        let corner = if theme >= 10 {
            0.
        } else {
            side * [0.225, 0.50, 0.2, 0.3, 0.22][theme - 5]
        };
        p.rect_stroke(
            r,
            corner,
            Stroke::new((side * 0.055).max(1.), c),
            StrokeKind::Inside,
        );
    }
}

pub fn label(p: &egui::Painter, at: Pos2, text: &str, theme: usize, selected: bool, size: f32) {
    let (ink, bg) = match (theme, selected) {
        (13, true) => (Color::WHITE, Color::BLACK),
        (13, false) => (Color::BLACK, Color::WHITE),
        (14, true) => (Color::BLACK, GREEN),
        (14, false) => (GREEN, Color::TRANSPARENT),
        (12, true) => (Color::from_rgb(255, 135, 0), Color::TRANSPARENT),
        (10 | 11, _) => (Color::BLACK, Color::TRANSPARENT),
        (8, _) => (Color::from_gray(25), Color::TRANSPARENT),
        _ => (Color::WHITE, Color::TRANSPARENT),
    };
    let font = match theme {
        10 | 11 => FontId::proportional(size * 0.94),
        12..=14 => FontId::monospace(size * 0.9),
        7 => FontId::proportional(size),
        _ => chrome::bold(size),
    };
    let title = if theme == 14 {
        text.to_uppercase()
    } else {
        text.into()
    };
    let galley = p.layout_no_wrap(title, font, ink);
    let r = Rect::from_center_size(at, galley.size());
    if bg != Color::TRANSPARENT {
        p.rect_filled(r.expand2(vec2(size * 0.22, 0.)), 0, bg);
    }
    p.galley(r.min, galley, ink);
}

pub fn indicator(p: &egui::Painter, at: Pos2, theme: usize, dest: usize, edge: usize, side: f32) {
    let d = match edge {
        1 => vec2(0., 1.),
        2 => vec2(1., 0.),
        3 => vec2(-1., 0.),
        _ => vec2(0., -1.),
    };
    let axis = vec2(-d.y, d.x);
    match theme {
        5 => {
            p.circle_filled(at, (side * 0.045).max(2.), Color::WHITE);
        }
        7 => {
            let w = axis * side * 0.17;
            p.line_segment(
                [at - w, at + w],
                Stroke::new((side * 0.06).max(3.), tint(dest)),
            );
        }
        8 => {
            let tip = d * side * 0.055;
            let w = axis * side * 0.1;
            p.add(egui::Shape::convex_polygon(
                vec![at + tip, at - tip + w, at - tip - w],
                Color::from_black_alpha(199),
                Stroke::NONE,
            ));
        }
        _ => {}
    }
}
