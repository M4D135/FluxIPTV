//! HomeShelfMetrics uses television points (Desk.tv), even on macOS.
//! Round at the same steps as the Swift layout so the last column stays aligned.
use super::*;

pub(super) const LARGE: f32 = 1.28;

pub(super) fn caption(u: f32, text: f32) -> f32 {
    (7. + (18. + 15.) * text * 1.25 + 1.) * u
}

pub(super) fn tile(cover: f32, u: f32, live: bool) -> (f32, f32, usize) {
    let h = cover.round();
    if !live {
        return ((h * 2. / 3.).round(), h, 1);
    }
    let width = |h: f32, text| ((h - caption(u, text)).max(1.) * 16. / 9.).round();
    let row = ((h - 26. * u) * 0.5).floor();
    let small = width(row, 1.);
    if small >= 250. * u {
        (small, row, 2)
    } else {
        let row = h.min(284. * u).floor();
        (width(row, LARGE), row, 1)
    }
}

pub(super) fn progress(
    p: &egui::Painter,
    rect: Rect,
    u: f32,
    fraction: f32,
    catalog: bool,
    live: bool,
) {
    let (inset, height, radius, tint, minimum) = if catalog {
        (0., 4., 2., MINT, 0.)
    } else if live {
        (0., 5. * u, 0., MINT, 0.02)
    } else {
        (14. * u, 5. * u, 2.5 * u, Color::WHITE, 0.03)
    };
    let bar = Rect::from_min_size(
        rect.left_bottom() + egui::vec2(inset, -inset - height),
        egui::vec2((rect.width() - 2. * inset).max(1.), height),
    );
    if !catalog {
        if !live {
            let scrim = Rect::from_min_max(egui::pos2(rect.left(), bar.top() - 40. * u), rect.max);
            gradient(
                p,
                scrim,
                Color::TRANSPARENT,
                Color::from_black_alpha(217),
                false,
            );
        }
        p.rect_filled(
            bar,
            radius,
            Color::from_white_alpha(if live { 61 } else { 71 }),
        );
    }
    p.rect_filled(
        Rect::from_min_size(
            bar.min,
            egui::vec2(bar.width() * fraction.clamp(minimum, 1.), height),
        ),
        radius,
        tint,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn swift_shelf_rounds_before_deciding_channel_rows() {
        assert_eq!(tile(322.5, 0.75, false), (215., 323., 1));
        assert_eq!(tile(322.5, 0.75, true), (203., 151., 2));
        assert_eq!(tile(207.45, 0.67, true), (265., 190., 1));
        assert!((caption(1., LARGE) - 60.8).abs() < 0.001);
        for n in 50..=180 {
            let u = n as f32 / 100.;
            for v in 190..=430 {
                let (w, h, rows) = tile(v as f32 * u, u, true);
                assert!(
                    h * rows as f32 + 26. * u * (rows - 1) as f32 <= (v as f32 * u).round() + 0.01
                );
                let text = if rows == 2 { 1. } else { LARGE };
                assert!(((h - caption(u, text)) * 16. / 9. - w).abs() <= 0.501);
            }
        }
    }
}
