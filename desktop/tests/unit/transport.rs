use super::*;
const CLIPS: [&[u8]; 3] = [
    include_bytes!("../data/direct-0.mpegts"),
    include_bytes!("../data/direct-1.mpegts"),
    include_bytes!("../data/direct-2.mpegts"),
];
fn sample(n: usize, retention: u64) -> History {
    let mut h = History::new(n, retention);
    let mut split = Splitter::default();
    for piece in CLIPS.concat().chunks(113) {
        split.append(piece, |p| h.push(p))
    }
    h
}
#[test]
fn original_transport_files_keep_their_program_and_keyframes() {
    let h = sample(1000, 900_000);
    assert_eq!(h.next, 626);
    let (a, b) = h.window().unwrap();
    assert_eq!(a, 0);
    assert!((5500..6000).contains(&b));
    for (at, want) in [(0, 0), (1999, 0), (2000, 2000), (3722, 2000), (5900, 4000)] {
        let start = h.start(at).unwrap();
        assert_eq!(start.ms, want);
        assert_eq!(start.tables.len(), 376);
        assert_eq!(start.tables[0], 0x47);
        assert_eq!(start.tables[188], 0x47);
        assert_eq!(pid(h.packet(start.packet).unwrap()), 256);
        assert_eq!(h.packet(start.packet).unwrap()[5] & 64, 64);
    }
}
#[test]
fn byte_and_time_eviction_keep_only_reachable_frames() {
    let h = sample(210, 900_000);
    assert_eq!(h.window().unwrap().0, 4000);
    assert_eq!(h.start(0).unwrap().ms, 4000);
    assert!(h.packet(415).is_none());
    let h = sample(1000, 2400);
    assert_eq!(h.window().unwrap().0, 4000);
    assert_eq!(h.first(), h.start(0).unwrap().packet);
    assert!(h.packet(0).is_none());
    assert!(sample(8, 900_000).window().is_none());
}
#[test]
fn clock_wrap_duplicate_and_discontinuity_are_distinct() {
    let mut h = History::new(8, 900_000);
    for stamp in [WRAP - 90_000, 0, 45_000, 30_000, 90_000] {
        h.set_clock(stamp)
    }
    assert_eq!(h.ms(), 2000);
    let mut h = sample(1000, 900_000);
    assert!(h.window().is_some());
    h.set_clock(20_000_000);
    assert!(h.window().is_none());
}
#[test]
fn resynchronizes_after_noise_without_accepting_html_or_corrupt_headers() {
    let mut split = Splitter::default();
    let mut h = History::new(400, 900_000);
    split.append(b"HTTP 503 <html>", |p| h.push(p));
    assert_eq!(h.next, 0);
    split.append(&CLIPS[0][..188], |p| h.push(p));
    split.append(&CLIPS[0][188..], |p| h.push(p));
    assert_eq!(h.next, 209);
    assert!(h.window().is_some());
    let mut bad = [0xff; N];
    bad[..5].copy_from_slice(&[0x47, 0, 0, 0x30, 255]);
    h.push(bad);
    assert_eq!(h.next, 209);
}
#[test]
fn a_programme_change_discards_the_old_window() {
    let mut h = sample(1000, 900_000);
    let mut pat = *h.packet(1).unwrap();
    assert_eq!(pid(&pat), 0);
    pat[16] ^= 1;
    h.push(pat);
    assert!(h.window().is_none())
}
#[test]
fn detects_unmarked_intra_frames_but_rejects_parameter_sets_and_audio() {
    let mut start = [
        0, 0, 1, 0xe0, 0, 0, 128, 0, 0, 0, 0, 1, 0x67, 0, 0, 1, 0x65, 0, 8,
    ];
    assert!(intra(0x1b, &start));
    assert!(!intra(0x1b, &start[..13]));
    start[16] = 0x41;
    assert!(!intra(0x1b, &start));
    start[16] = 38;
    assert!(intra(0x24, &start));
    start[16] = 0;
    assert!(intra(2, &start));
    start[3] = 0xc0;
    assert!(!intra(2, &start));
    start[8] = 255;
    assert!(!intra(0x1b, &start));
}
#[test]
fn fragmented_map_requires_contiguous_packets_and_rejects_codec_switch() {
    let mut h = sample(1000, 900_000);
    let mut a = *h.packet(2).unwrap();
    let mut b = a;
    let section = &b[4..14].to_vec();
    a[3] |= 32;
    a[4] = 173;
    a[5] = 0;
    a[178..].copy_from_slice(section);
    b[1] &= !64;
    b.copy_within(14.., 4);
    b[3] = (a[3].wrapping_add(2) & 15) | 16;
    h.push(a);
    h.push(b);
    assert_eq!(h.programme.prefix.len(), 2 * N);
    b[3] = (a[3].wrapping_add(1) & 15) | 16;
    h.push(a);
    h.push(b);
    assert_eq!(h.programme.prefix.len(), 3 * N);
    assert!(h.window().is_some());
    let mut map = *h.packet(2).unwrap();
    assert_eq!(map[17], 0x1b);
    map[17] = 0x24;
    h.push(map);
    assert!(h.window().is_none());
}
