//! Contrast for surfaces actually drawn by the app. A flat TextView only needs
//! one sample. The local WebView can apply the same curve to wallpaper pixels
//! clipped to the glyphs, without script, network access or GPU readback.
use std::sync::OnceLock;

// Crossover of the contrast ratios with pure black and pure white.
const THRESHOLD: f32 = 0.179;
fn linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}
fn light(argb: u32) -> f32 {
    let a = (argb >> 24) as f32 / 255.;
    // Dark native overlays can cover a completely white video frame.
    let channel = |shift: u32| linear((1. - a) + a * ((argb >> shift) & 255) as f32 / 255.);
    0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
}
pub fn native(bg: u32) -> u32 {
    if light(bg) >= THRESHOLD {
        0xff00_0000
    } else {
        0xffff_ffff
    }
}
pub fn filter() -> &'static str {
    static FILTER: OnceLock<String> = OnceLock::new();
    FILTER.get_or_init(|| {
        // Map 0.179 to the 0.5 boundary of a two-entry, discrete transfer.
        // RGB channels are strictly binary. Preserve antialiased glyph alpha.
        let k = 0.5 / THRESHOLD;
        let row = format!("{} {} {} 0 0", 0.2126 * k, 0.7152 * k, 0.0722 * k);
        format!("<svg aria-hidden='true' width='0' height='0' style='position:absolute'><defs><filter id='tv-ink' color-interpolation-filters='linearRGB'><feColorMatrix type='matrix' values='{row} {row} {row} 0 0 0 1 0'/><feComponentTransfer><feFuncR type='discrete' tableValues='1 0'/><feFuncG type='discrete' tableValues='1 0'/><feFuncB type='discrete' tableValues='1 0'/></feComponentTransfer></filter></defs></svg>")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ratio(bg: u32) -> f32 {
        let a = light(bg);
        let b = light(native(bg));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    #[test]
    fn native_and_wallpaper_keep_mixed_colours_readable_across_the_switch() {
        for r in (0..=255).step_by(5) {
            for g in (0..=255).step_by(5) {
                for b in (0..=255).step_by(5) {
                    let bg = 0xff00_0000 | (r << 16) | (g << 8) | b;
                    assert!(matches!(native(bg), 0xff00_0000 | 0xffff_ffff));
                    assert!(ratio(bg) >= 4.5, "{bg:08x}");
                }
            }
        }
        let mixed = [
            0xff00_0000,
            0xffff_ffff,
            0xff77_7777,
            0xff00_ff00,
            0xff00_00ff,
        ];
        assert_eq!(
            mixed.map(|bg| native(bg) & 255 > 128),
            [true, false, false, false, true]
        );
        for bg in [0xff00_0000, 0xffff_ffff, 0xd407_1021, 0xff78_ead0] {
            assert!(ratio(bg) > 7.);
        }
        assert_eq!(native(0xff75_7575), 0xffff_ffff);
        assert_eq!(native(0xff76_7676), 0xff00_0000);
        assert_eq!(
            filter()
                .matches("type='discrete' tableValues='1 0'")
                .count(),
            3
        );
    }
}
