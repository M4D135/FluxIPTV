//! Indexed sprites from DockPixelPicture.draw at b6b76be, in the original order.
//! Each cell is transparent, ink, paper, accent, light or shade.
use super::*;
use egui::{vec2, Rect};
const CELLS: &str = include_str!("../assets/dock/pixels.txt");
fn colors(theme: usize, icon: usize, on: bool) -> [Color; 5] {
    let b = Color::BLACK;
    let w = Color::WHITE;
    let rgb = Color::from_rgb;
    let grey = Color::from_gray;
    match theme {
        14 => {
            let green = rgb(64, 255, 107);
            let d = |t: f32| rgb((64. * t) as u8, (255. * t) as u8, (107. * t) as u8);
            if on {
                [b, d(0.58), d(0.28), rgb(159, 255, 181), d(0.4)]
            } else {
                [green, d(0.14), d(0.68), rgb(182, 255, 199), d(0.42)]
            }
        }
        13 => {
            if on {
                [w, b, w, b, w]
            } else {
                [b, w, b, w, b]
            }
        }
        12 => {
            let navy = rgb(0, 0, 33);
            let orange = rgb(255, 135, 0);
            let blue = rgb(0, 84, 171);
            if on {
                [w, navy, blue, navy, orange]
            } else {
                [navy, w, orange, w, blue]
            }
        }
        11 => [
            b,
            grey(219),
            match icon {
                2 => rgb(217, 140, 115),
                3 | 5 | 7 => rgb(204, 179, 148),
                6 => grey(191),
                _ => rgb(102, 135, 186),
            },
            w,
            grey(122),
        ],
        _ => [
            b,
            w,
            match icon {
                1 => rgb(0, 128, 128),
                2 => rgb(128, 0, 0),
                3 => rgb(128, 0, 128),
                4 => rgb(0, 255, 255),
                6 => grey(191),
                _ => Color::YELLOW,
            },
            w,
            grey(128),
        ],
    }
}
pub fn paint(p: &egui::Painter, r: Rect, theme: usize, icon: usize, on: bool) {
    let Some(cells) = CELLS.lines().nth(icon.wrapping_sub(1)) else {
        return;
    };
    let palette = colors(theme, icon, on);
    let scale = p.ctx().pixels_per_point();
    let unit = ((r.width() / 16. * scale).floor().max(1.)) / scale;
    let mut origin = r.center() - Vec2::splat(unit * 8.);
    if on {
        let fill = match theme {
            10 => Color::from_gray(220),
            11 => Color::from_gray(143),
            13 => Color::BLACK,
            14 => Color::from_rgb(64, 255, 107),
            _ => Color::TRANSPARENT,
        };
        p.rect_filled(r, 0, fill);
        if theme == 10 || theme == 11 {
            skins::bevel(p, r, (unit * 0.55).max(1.), true, theme == 10);
        }
        if theme == 10 {
            origin += Vec2::splat(unit);
        }
    }
    for (n, row) in cells.as_bytes().chunks_exact(16).enumerate() {
        let mut start = 0;
        while start < 16 {
            let col = row[start];
            let mut end = start + 1;
            while end < 16 && row[end] == col {
                end += 1
            }
            if (b'1'..=b'5').contains(&col) {
                p.rect_filled(
                    Rect::from_min_size(
                        origin + vec2(start as f32, n as f32) * unit,
                        vec2((end - start) as f32, 1.) * unit,
                    ),
                    0,
                    palette[(col - b'1') as usize],
                );
            }
            start = end;
        }
    }
}
#[test]
fn original_glyphs_and_palette() {
    assert_eq!(CELLS.lines().count(), 7);
    for line in CELLS.lines() {
        assert_eq!(line.len(), 256);
        assert!(line.bytes().all(|v| (b'0'..=b'5').contains(&v)));
    }
    assert_eq!(colors(13, 1, true)[0], Color::WHITE);
    assert_eq!(colors(13, 1, false)[0], Color::BLACK);
}
