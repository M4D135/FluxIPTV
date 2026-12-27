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
#[cfg(test)]
mod tests {
    use super::*;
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
