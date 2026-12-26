use super::*;
#[test]
fn original_shade_levels_and_sky_limits() {
    use Shade::*;
    for (y, side, head) in [(0.1, 0.16, 0.08), (0.5, 0.34, 0.24), (1., 0.62, 0.5)] {
        assert!((Strong.veil(y, false) - side).abs() < 0.00001);
        assert!((Strong.veil(y, true) - head).abs() < 0.00001);
    }
    for i in 0..=20 {
        let y = i as f32 / 20.;
        for head in [true, false] {
            assert_eq!(None.veil(y, head), 0.);
            let [a, b, c, d] = Shade::LEVELS.map(|(level, _, _)| level.veil(y, head));
            assert!(a < b && b < c && c < d);
            assert!(y * (1. - b) <= if head { 0.60001 } else { 0.50001 });
            assert!(y * (1. - c) <= if head { 0.55001 } else { 0.42001 });
        }
    }
}
#[test]
fn top_right_preserves_picture_and_controls_stay_dark() {
    let white = ColorImage::new([160, 90], Color::WHITE);
    let frame = compose(&white, Shade::None);
    assert!(frame[(545, 90)].r() > 210);
    assert!(frame[(545, 10)].r() < 50);
    assert!(frame[(32, 90)].r() < 45);
    let poster = compose(&ColorImage::new([1, 1], Color::BLACK), Shade::None);
    assert!(poster.pixels.iter().all(|c| *c == Color::BLACK));
}
#[test]
fn old_profiles_use_automatic_and_new_ones_persist() {
    let mut home: personal::Home = serde_json::from_str("{}").unwrap();
    assert_eq!(home.shade, Shade::None);
    home.shade = Shade::Medium;
    let restored: personal::Home =
        serde_json::from_slice(&serde_json::to_vec(&home).unwrap()).unwrap();
    assert_eq!(restored.shade, Shade::Medium);
}
