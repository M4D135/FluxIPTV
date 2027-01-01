//! Onde de l’accueil. Les deux bandes du triangle sont dessinées séparément.
use eframe::egui::{self, pos2, Color32, Mesh, Pos2, Rect, Stroke, Ui};
use std::time::Duration;

pub(super) fn welcome(ui: &Ui, center: Pos2, size: f32, rail: Rect, still: bool) {
    let (active, time, mouse) = ui.input(|i| (i.focused, i.time, i.pointer.hover_pos()));
    let hover = mouse.is_some_and(|p| p.distance(center) < size * 1.6 || rail.contains(p));
    let phase = if active && !still {
        ui.ctx().request_repaint_after(Duration::from_millis(50));
        (time * 2.1 % std::f64::consts::TAU) as f32
    } else {
        0.
    };
    let energy = 0.55 + 0.24 * phase.cos() + if hover { 0.44 } else { 0. };
    let color = |k: f32| Color32::from_rgb(255, (139. - 133. * k) as u8, (47. + 108. * k) as u8);
    let mut mesh = Mesh::default();
    for i in 0..=60 {
        let t = i as f32 / 60.;
        let x = 1.64 * t - 0.79;
        let edge = if x < -0.59 {
            0.72 + (0.04 - (x + 0.59).powi(2)).max(0.).sqrt()
        } else if x > 0.75 {
            (0.04 - (x - 0.65).powi(2)).max(0.).sqrt()
        } else {
            (0.65 - x) * 0.58 + 0.231
        };
        let wave = -(t * 12.566 + phase.sin() * 0.95 - 0.5).sin()
            * (0.08 + energy * 0.095)
            * (1. - t * 0.48);
        for y in [
            -edge,
            (wave - 0.088).clamp(-edge, edge),
            (wave + 0.088).clamp(-edge, edge),
            edge,
        ] {
            mesh.colored_vertex(
                center + egui::vec2(x, y) * size,
                color(0.54 * t + 0.46 * (y + 0.95) / 1.9),
            );
        }
        if i > 0 {
            for j in [4 * i - 4, 4 * i - 2] {
                mesh.add_triangle(j, j + 1, j + 4);
                mesh.add_triangle(j + 1, j + 5, j + 4);
            }
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    if rail.width() < size * 3. {
        return;
    }
    let y = rail.center().y;
    for i in 0..3 {
        let f = i as f32;
        let points = (0..=88)
            .map(|k| {
                let t = k as f32 / 88.;
                let wave = (t * 18.85 + phase + f * 0.72).sin() * (t * std::f32::consts::PI).sin();
                pos2(
                    rail.left() + t * rail.width(),
                    y + wave * size * (0.14 + energy * 0.25),
                )
            })
            .collect();
        ui.painter().add(egui::Shape::line(
            points,
            Stroke::new(1.35, color(f * 0.5).gamma_multiply(0.72 - f * 0.19)),
        ));
    }
}
