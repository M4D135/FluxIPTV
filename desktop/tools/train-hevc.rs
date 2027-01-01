//! Exercise both decoding modes on synthetic input, with no rendering or timers.
#![forbid(unsafe_code)]
use std::{fs, hint::black_box};

fn main() {
    for (height, count, workers) in [(1080, 100, 1), (2160, 75, 3)] {
        let data = fs::read(format!("{height}.hevc")).unwrap();
        let mut decoder = rust_h265::Decoder::new()
            .with_display_order()
            .with_threads(workers);
        let mut frames = 0;
        for nal in rust_h265::parse_annex_b(&data) {
            frames += usize::from(black_box(decoder.decode_nal(&nal).unwrap()).is_some());
            while black_box(decoder.next_output()).is_some() {
                frames += 1;
            }
        }
        while black_box(decoder.flush()).is_some() {
            frames += 1;
        }
        assert!(decoder.next_error().is_none());
        assert_eq!(frames, count);
        println!("HEVC {height}p · {frames} images");
    }
}
