use super::*;
#[test]
fn no_noise_halos_clipping_or_changes_on_the_border() {
    let mut filter = Clarity::default();
    for center in [
        [100, 100, 100, 255],
        [102, 102, 102, 255],
        [255, 255, 255, 255],
        [254, 79, 78, 255],
    ] {
        let mut data = [100, 100, 100, 255].repeat(9);
        data[16..20].copy_from_slice(&center);
        let reference = data.clone();
        filter.apply(&mut data, 3);
        assert_eq!(data, reference);
    }
}
#[test]
fn detail_is_bounded_symmetric_and_preserves_chroma_between_frames() {
    let mut filter = Clarity::default();
    for width in [7, 5, 3, 7] {
        let mut data = [100, 100, 100, 255].repeat(width * 5);
        let mid = width * 2 + width / 2;
        data[mid * 4..mid * 4 + 4].copy_from_slice(&[139, 130, 125, 255]);
        filter.apply(&mut data, width);
        assert_eq!(&data[mid * 4..mid * 4 + 4], &[145, 136, 131, 255]);
        assert_eq!(data[(mid - width) * 4], data[(mid + width) * 4]);
        assert_eq!(data[(mid - 1) * 4], data[(mid + 1) * 4]);
    }
}
