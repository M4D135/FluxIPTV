//! Original SelectionInk contrast, sampled from an RGBA sRGB backdrop.
//! The caller provides a reduced, full-screen render, never a screen capture.
use std::sync::OnceLock;
pub const WIDTH: usize = 384;
pub const HEIGHT: usize = 216;
pub const BYTES: usize = 4 * WIDTH * HEIGHT;
fn linear() -> &'static [f64; 256] {
    static TABLE: OnceLock<[f64; 256]> = OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|i| {
            let c = i as f64 / 255.;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        })
    })
}
pub fn dark_letter(pixels: &[u8], x: f64, y: f64, w: f64, h: f64) -> bool {
    if pixels.len() != BYTES {
        return false;
    }
    let table = linear();
    let luma = |u: f64, v: f64| {
        let col = ((u / 5.) as usize).min(WIDTH - 1);
        let row = ((v / 5.) as usize).min(HEIGHT - 1);
        let start = 4 * (row * WIDTH + col);
        let [r, g, b] = [0, 1, 2].map(|i| table[pixels[start + i] as usize]);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (a, b) = (x + w / 2., y + h / 2.);
    let (dx, dy) = (w * 0.27, h * 0.24);
    let sum = luma(a - dx, b - dy)
        + luma(a + dx, b - dy)
        + luma(a - dx, b + dy)
        + luma(a + dx, b + dy)
        + 2. * luma(a, b);
    sum / 6. > 0.179
}
/// Measurements and coefficients from SelectionBanner and SelectionShade.
/// Only the poster changes trigger this work, never video frames.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shade(pub usize);
impl Shade {
    pub fn strength(self) -> f64 {
        [0., 0.4, 0.7, 1.][self.0 % 4]
    }
    pub fn tint(self) -> f64 {
        0.70 - 0.36 * self.strength()
    }
    pub fn masks(self, pixels: &[u8]) -> [f64; 4] {
        let strength = self.strength();
        let k = self.0 % 4;
        let side = brightness(pixels, [0.29, 0.58, 0.39, 0.25]);
        let head = brightness(pixels, [0.29, 0.84, 0.71, 0.13]);
        let mask = |value: f64, ceiling: f64, base: f64| {
            let normal = strength * value;
            if base > ceiling {
                normal.max(1. - ceiling / base)
            } else {
                normal
            }
        };
        [
            mask(
                (0.16 + 0.9 * (side - 0.3)).clamp(0.16, 0.62),
                [1., 0.50, 0.42, 1.][k],
                side,
            ),
            mask(
                (0.08 + 0.8 * (head - 0.3)).clamp(0.08, 0.50),
                [1., 0.60, 0.55, 1.][k],
                head,
            ),
            0.58 * strength,
            if k == 3 { 0.58 } else { 0.79 },
        ]
    }
}
fn brightness(pixels: &[u8], [x, y, width, height]: [f64; 4]) -> f64 {
    if pixels.len() != BYTES {
        return 0.5;
    }
    let mut sum = 0.;
    let mut brightest = 0_f64;
    for col in 0..12 {
        for row in 0..6 {
            let i = ((x + width * (col as f64 + 0.5) / 12.) * WIDTH as f64) as usize;
            let j = ((y + height * (row as f64 + 0.5) / 6.) * HEIGHT as f64) as usize;
            let offset = ((HEIGHT - 1 - j) * WIDTH + i) * 4;
            let v = (0.2126 * f64::from(pixels[offset])
                + 0.7152 * f64::from(pixels[offset + 1])
                + 0.0722 * f64::from(pixels[offset + 2]))
                / 255.;
            sum += v;
            brightest = brightest.max(v);
        }
    }
    (sum / 72. + brightest) / 2.
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_shade_floors_guard_white_sky_without_crushing_dark_areas() {
        let white = vec![255; BYTES];
        let black = vec![0; BYTES];
        let round = |x: Shade, rgba: &[u8]| x.masks(rgba).map(|v| (1000. * v).round() as u32);
        assert_eq!(round(Shade(0), &white), [0, 0, 0, 790]);
        assert_eq!(round(Shade(1), &white), [500, 400, 232, 790]);
        assert_eq!(round(Shade(2), &white), [580, 450, 406, 790]);
        assert_eq!(round(Shade(3), &white), [620, 500, 580, 580]);
        assert_eq!(round(Shade(1), &black), [64, 32, 232, 790]);
        assert!((Shade(3).tint() - 0.34).abs() < 0.0001);
        assert_eq!(Shade(0).tint(), 0.70);
    }
    #[test]
    fn original_ink_changes_at_the_srgb_contrast_threshold() {
        for value in [0, 117, 118, 255] {
            let rgba = vec![value; BYTES];
            assert_eq!(dark_letter(&rgba, 100., 0., 18., 22.), value >= 118);
        }
        let mut pixels = vec![0; BYTES];
        pixels[BYTES / 2..].fill(255);
        assert!(dark_letter(&pixels, 1900., 1060., 35., 31.));
        assert!(!dark_letter(&pixels, -4., 10., 35., 31.));
        assert!(!dark_letter(&[], 0., 0., 1., 1.));
    }
}
