use super::*;
type Ts = [u8; 188];
fn packet(id: u16, cc: u8) -> Ts {
    let mut p = [255; 188];
    p[0] = 71;
    p[1] = 0x40 + (id >> 8) as u8;
    p[2] = id as u8;
    p[3] = 16 + cc;
    p
}
fn psi(p: &mut Ts, b: &[u8]) {
    p[4] = 0;
    p[5..5 + b.len()].copy_from_slice(b);
    let mut c = u32::MAX;
    for x in b {
        c ^= u32::from(*x) << 24;
        for _ in 0..8 {
            if c & 0x80000000 != 0 {
                c = c << 1 ^ 0x04c11db7
            } else {
                c <<= 1
            }
        }
    }
    p[5 + b.len()..9 + b.len()].copy_from_slice(&c.to_be_bytes());
}
fn sample(start: u64) -> Vec<Ts> {
    let mut pat = packet(0, 0);
    psi(&mut pat, &[0, 176, 13, 0, 1, 193, 0, 0, 0, 6, 0xe5, 0xda]);
    let mut pmt = packet(0x5da, 0);
    psi(
        &mut pmt,
        &[
            2, 176, 23, 0, 6, 193, 0, 0, 0xe6, 0xbb, 240, 0, 36, 0xe6, 0xbb, 240, 0, 15, 0xe4,
            0xab, 240, 0,
        ],
    );
    let mut out = vec![pat, pmt];
    for (i, k) in [0u64, 3, 1, 2, 6, 4, 5, 9, 7, 8, 12, 10, 11, 15, 13, 14]
        .into_iter()
        .enumerate()
    {
        let mut p = packet(0x6bb, i as u8);
        let mut j = 4;
        if i % 5 == 0 {
            p[3] |= 32;
            p[4] = 7;
            p[5] = 16;
            let tick = (start + STEP * i as u64) & MASK;
            p[6..10].copy_from_slice(&((tick >> 1) as u32).to_be_bytes());
            p[10] = (tick as u8) << 7 | 127;
            p[11] = 33;
            j = 12;
        }
        let t = (start + LEAD + k * STEP) & MASK;
        p[j..j + 14].copy_from_slice(&[
            0,
            0,
            1,
            224,
            0,
            0,
            128,
            128,
            5,
            33 | ((t >> 29) as u8 & 14),
            (t >> 22) as u8,
            (t >> 14) as u8 | 1,
            (t >> 7) as u8,
            (t << 1) as u8 | 1,
        ]);
        if i == 0 {
            p[j + 14..j + 27].copy_from_slice(&[0, 0, 1, 66, 1, 1, 1, 0, 0, 3, 0, 0, 128]);
        }
        out.push(p)
    }
    out
}
fn eligible(a: &[Ts]) -> bool {
    PcrBias::opening(a.as_flattened(), true, 32).is_some()
}
#[test]
fn shift_is_constant_and_reversible_across_wrap_with_reordered_video() {
    for source in [sample(MASK - 100), sample(MASK - LEAD - 7000), sample(1)] {
        for bias in [LIVE_ADVANCE_MS, 64, -64, 1, -1] {
            let mut clock = PcrBias::opening(source.as_flattened(), true, bias).unwrap();
            let mut reverse = PcrBias::opening(source.as_flattened(), true, -bias).unwrap();
            for before in &source {
                let mut copy = *before;
                clock.packet(&mut copy);
                if let Some(t) = unpack(before).unwrap().clock {
                    assert_eq!(
                        unpack(&copy).unwrap().clock,
                        Some(((t as i64 + i64::from(bias) * 90) as u64) & MASK)
                    );
                    assert_eq!(&copy[..6], &before[..6]);
                    assert_eq!(&copy[11..], &before[11..]);
                    assert_eq!(copy[10] & 127, before[10] & 127);
                } else {
                    assert_eq!(copy, *before)
                }
                reverse.packet(&mut copy);
                assert_eq!(copy, *before);
            }
        }
    }
}
#[test]
fn rejects_partial_dvr_and_unbounded() {
    let a = sample(3);
    for bytes in 0..a.len() * 188 {
        assert!(PcrBias::opening(&a.as_flattened()[..bytes], true, 15).is_none());
    }
    assert!(PcrBias::opening(a.as_flattened(), false, 15).is_none());
    for bias in [0, 65, -65, i32::MIN, i32::MAX] {
        assert!(PcrBias::opening(a.as_flattened(), true, bias).is_none())
    }
}
#[test]
fn rejects_gaps_wrong_rate_interlacing_and_corruption() {
    for (idx, byte, mask) in [
        (0, 13, 1),
        (1, 12, 1),
        (2, 38, 64),
        (2, 5, 128),
        (2, 5, 4),
        (2, 17, 1),
        (2, 3, 128),
        (4, 3, 1),
        (4, 17, 1),
        (5, 0, 1),
        (7, 8, 64),
        (7, 10, 4),
        (7, 4, 255),
        (7, 5, 16),
        (7, 3, 32),
        (8, 1, 128),
        (13, 11, 128),
    ] {
        let mut a = sample(10);
        a[idx][byte] ^= mask;
        assert!(!eligible(&a), "idx={idx} byte={byte}");
    }
    let mut a = sample(0);
    let pts = a[3][13..18].to_owned();
    a[4][13..18].copy_from_slice(&pts);
    assert!(!eligible(&a));
}
#[test]
fn recomputed_crc_is_not_enough() {
    for (pos, value) in [(12, 27), (9, 45), (3, 3), (17, 36)] {
        let mut a = sample(1);
        let mut b = a[1][5..27].to_owned();
        b[pos] = value;
        psi(&mut a[1], &b);
        assert!(!eligible(&a));
    }
    let mut a = sample(1);
    let mut b = a[1][5..27].to_owned();
    b[2] += 2;
    b[21] += 2;
    b.extend_from_slice(&[9, 0]);
    psi(&mut a[1], &b);
    assert!(!eligible(&a));
    let mut a = sample(1);
    let mut b = a[0][5..17].to_owned();
    b[2] += 4;
    b.extend_from_slice(&[0, 2, 225, 12]);
    psi(&mut a[0], &b);
    assert!(!eligible(&a));
}
#[test]
fn reset_latches_without_modifying_bad_packet() {
    let a = sample(0);
    for mut bad in [packet(872, 0), packet(0, 0), packet(0x5da, 0), {
        let mut b = a[2];
        b[5] |= 128;
        b
    }] {
        let mut clock = PcrBias::opening(a.as_flattened(), true, 8).unwrap();
        let original = bad;
        clock.packet(&mut bad);
        assert_eq!(bad, original);
        let mut good = a[2];
        clock.packet(&mut good);
        assert_eq!(good, a[2]);
    }
}
#[test]
fn explicit_dts_preserved_and_checked() {
    let mut a = sample(1700);
    let b = &mut a[2];
    b[19] = 192;
    b[20] = 10;
    b[21] |= 16;
    b.copy_within(26..39, 31);
    b[26..31].copy_from_slice(&[17, 0, 3, 242, 73]);
    let mut filter = PcrBias::opening(a.as_flattened(), true, -40).unwrap();
    let mut p = a[2];
    filter.packet(&mut p);
    assert_ne!(p, a[2]);
    assert_eq!(p[12..], a[2][12..]);
    a[2][30] ^= 1;
    assert!(!eligible(&a));
}

#[test]
fn continuous_filter_rejects_bad_video_before_writing() {
    let a = sample(0);
    for (offset, xor) in [(21, 1), (1, 64), (5, 4), (17, 1), (3, 1)] {
        let mut clock = PcrBias::opening(a.as_flattened(), true, 40).unwrap();
        let mut prev = a[2];
        prev[3] |= 15; // next packet must wrap to continuity counter 0
        clock.packet(&mut prev);
        assert!(clock.active());
        let mut bad = a[2];
        bad[offset] ^= xor;
        let original = bad;
        clock.packet(&mut bad);
        assert_eq!(bad, original);
        assert!(!clock.active());
        let mut next = a[2];
        clock.packet(&mut next);
        assert_eq!(next, a[2]);
    }
}

#[test]
fn retry_only_incomplete_start_and_never_relax_validation() {
    let source = sample(MASK - 10);
    let bytes = source.as_flattened();
    for cut in [0, 187, 188, 376, 1024, bytes.len() - 1] {
        assert!(matches!(PcrBias::probe(&bytes[..cut]), Opening::Incomplete));
    }
    assert!(matches!(PcrBias::probe(bytes), Opening::Ready(_)));
    let mut broken = source.clone();
    broken[0][0] = 0;
    assert!(matches!(
        PcrBias::probe(broken.as_flattened()),
        Opening::Rejected
    ));
    broken = source;
    broken[4][3] ^= 1;
    assert!(matches!(
        PcrBias::probe(broken.as_flattened()),
        Opening::Rejected
    ));
}

fn date(prefix: u8, t: u64) -> [u8; 5] {
    [
        prefix | 1 | ((t >> 29) as u8 & 14),
        (t >> 22) as u8,
        (t >> 14) as u8 | 1,
        (t >> 7) as u8,
        (t << 1) as u8 | 1,
    ]
}

// Numeric equivalent of the restarting remux. No captured media.
fn segment() -> Vec<Ts> {
    let source = sample((1 + MASK) - 63000);
    let mut list = vec![packet(17, 0), source[0], source[1]];
    for p in &mut list {
        p.copy_within(4..186, 6);
        p[3] = 48;
        p[4] = 1;
        p[5] = 128;
    }
    for (i, p) in source[2..].iter().enumerate() {
        let body = unpack(p).unwrap().body;
        let mut v = packet(0x6bb, i as u8);
        let at = if i == 0 {
            v = *p;
            v[5] = 208;
            12
        } else {
            4
        };
        v[at..at + 14].copy_from_slice(&body[..14]);
        v[at + 7] = 192;
        v[at + 8] = 10;
        v[at + 9] |= 16;
        v[at + 14..at + 19].copy_from_slice(&date(16, STEP * i as u64));
        v[at + 19..at + 32].copy_from_slice(&body[14..27]);
        list.push(v);
    }
    let mut a = packet(0x4ab, 0);
    a[3] = 48;
    a[4] = 1;
    a[5] = 192;
    a[6..15].copy_from_slice(&[0, 0, 1, 192, 0, 26, 128, 128, 5]);
    a[15..20].copy_from_slice(&date(32, 1260));
    list.push(a);
    list
}

#[test]
fn segmented_clock_repairs_repeated_resets_and_keeps_av_offsets() {
    let source = segment();
    let Opening::Ready(mut clock) = PcrBias::probe(source.as_flattened()) else {
        panic!()
    };
    for cycle in 0..3 {
        let base = 900_000 + cycle * 16 * STEP;
        for (i, original) in source.iter().enumerate() {
            let mut out = *original;
            clock.packet(&mut out);
            assert!(clock.active(), "cycle {cycle}, packet {i}");
            if i < 3 {
                assert_eq!(out, *original);
                continue;
            }
            let input = parse(original, true).unwrap();
            let p = unpack(&out).unwrap();
            let audio = i == 19;
            assert_eq!(out[3] & 15, if audio { cycle as u8 } else { (i - 3) as u8 });
            let (time, body) = pes(p.body, audio).unwrap();
            let (before, payload) = pes(input.body, audio).unwrap();
            assert_eq!(body, payload);
            assert_eq!(time, base + before);
            if i == 3 {
                assert_eq!(p.clock, Some(base - 63000 + 4500));
                assert_eq!(out[10] & 127, original[10] & 127);
                assert_eq!(out[11], original[11]);
            }
            if !audio {
                assert_eq!(epochs::dts(p.body), Some(base + (i - 3) as u64 * STEP));
            }
        }
    }
}

#[test]
fn segmented_clock_requires_a_complete_marked_restart() {
    let source = segment();
    for (index, byte, mask) in [
        (0, 5, 128),
        (1, 5, 128),
        (2, 5, 128),
        (3, 5, 64),
        (3, 5, 128),
        (3, 3, 1),
        (3, 30, 2),
        (4, 18, 1),
    ] {
        let mut bad = source.clone();
        bad[index][byte] ^= mask;
        assert!(
            matches!(PcrBias::probe(bad.as_flattened()), Opening::Rejected),
            "{index}/{byte}"
        );
    }
    for (index, byte) in [(3, 5), (3, 3), (3, 26), (19, 15)] {
        let Opening::Ready(mut clock) = PcrBias::probe(source.as_flattened()) else {
            panic!()
        };
        for mut p in source[..index].iter().copied() {
            clock.packet(&mut p);
        }
        let mut p = source[index];
        p[byte] ^= 1;
        let original = p;
        clock.packet(&mut p);
        assert_eq!(p, original);
        assert!(!clock.active());
    }
}

// Synthetic 24 kHz ADTS payloads split across transport packets.
fn splice_aac(time: u64, cc: u8, frames: usize, chunk: usize) -> Vec<Ts> {
    let mut pes = vec![0, 0, 1, 192];
    pes.extend_from_slice(&((8 + frames * 352) as u16).to_be_bytes());
    pes.extend_from_slice(&[128, 128, 5]);
    pes.extend_from_slice(&date(32, time));
    for i in 0..frames {
        let mut frame = [i as u8; 352];
        frame[..7].copy_from_slice(&[255, 241, 0x58, 0x80, 44, 31, 252]);
        pes.extend_from_slice(&frame);
    }
    pes.chunks(chunk)
        .enumerate()
        .map(|(i, bytes)| {
            let mut ts = packet(0x4ab, (cc + i as u8) & 15);
            ts[3] |= 32;
            ts[4] = 183 - bytes.len() as u8;
            ts[5] = if i == 0 { 64 } else { 0 };
            if i != 0 {
                ts[1] &= !64;
            }
            ts[188 - bytes.len()..].copy_from_slice(bytes);
            ts
        })
        .collect()
}

fn splice_video(mut ts: Ts, cc: u8, decoded: u64, shown: u64) -> Ts {
    ts[3] = 48 | cc;
    ts[5] = 16;
    set_clock(&mut ts, decoded.wrapping_sub(63_000) & MASK);
    ts[21..26].copy_from_slice(&date(48, shown));
    ts[26..31].copy_from_slice(&date(16, decoded));
    ts
}

fn before_audio_splice(old: Vec<Ts>) -> PcrBias {
    let src = segment();
    let Opening::Ready(mut clock) = PcrBias::probe(src.as_flattened()) else {
        panic!()
    };
    for mut ts in src.iter().copied() {
        clock.packet(&mut ts);
    }
    for i in 16..336 {
        if i == 290 {
            for mut ts in sbr_pes(492_750, 1) {
                clock.packet(&mut ts);
            }
        }
        let shown = match i {
            333 => 606_600,
            334 => 603_000,
            335 => 604_800,
            _ => (i + 2) * STEP,
        };
        let mut ts = splice_video(src[3], (i & 15) as u8, i * STEP, shown);
        clock.packet(&mut ts);
    }
    for mut ts in old {
        clock.packet(&mut ts);
    }
    assert!(clock.active());
    clock
}

fn audio_splice() -> Vec<Ts> {
    let mut data = splice_aac(1_402_830, 11, 8, 182);
    data.extend(splice_aac(1_433_610, 11, 8, 182));
    let video = segment()[3];
    data.push(splice_video(video, 0, 1_468_830, 1_476_030));
    data.push(splice_video(video, 1, 1_470_630, 1_472_430));
    data
}

#[test]
fn two_audio_pes_wait_for_a_common_video_jump_without_losing_payload_or_phase() {
    let mut clock = before_audio_splice(splice_aac(523_530, 3, 4, 182));
    let source = audio_splice();
    let mut data = source.clone();
    let mut scratch = vec![];
    for end in (188..33 * 188).step_by(188).chain([33 * 188 - 1]) {
        let (n, out) = clock.rewrite(&mut data.as_flattened_mut()[..end], &mut scratch);
        assert_eq!((n, out.len()), (0, 0));
        assert!(clock.active());
        assert_eq!(data, source);
    }
    let (n, out) = clock.rewrite(data.as_flattened_mut(), &mut scratch);
    assert_eq!((n, out.len()), (34 * 188, 34 * 188));
    assert!(clock.active());
    let mut expected = source;
    // The common 35,970-tick offset preserves both AAC/video differences.
    // First audio advances 15,270 ticks (4 frames minus 1 ms).
    expected[0][15..20].copy_from_slice(&date(32, 1_438_800));
    expected[16][15..20].copy_from_slice(&date(32, 1_469_580));
    expected[32] = splice_video(expected[32], 0, 1_504_800, 1_512_000);
    expected[33] = splice_video(expected[33], 1, 1_506_600, 1_508_400);
    set_clock(&mut expected[32], 1_446_300);
    set_clock(&mut expected[33], 1_448_100);
    assert_eq!(out, expected.as_flattened());
}

#[test]
fn audio_first_splice_refuses_incomplete_or_conflicting_evidence_before_writing() {
    let check = |old, mut data: Vec<Ts>| {
        let mut clock = before_audio_splice(old);
        let before = data.clone();
        let mut scratch = vec![];
        let (n, out) = clock.rewrite(data.as_flattened_mut(), &mut scratch);
        assert!(!clock.active());
        assert_eq!(n, before.len() * 188);
        assert_eq!(out, before.as_flattened());
    };
    let old = splice_aac(523_530, 3, 4, 182);
    for (i, byte, xor) in [
        (0, 3, 1),
        (3, 3, 1),
        (16, 3, 1),
        (32, 3, 1), // CC
        (0, 20, 1),
        (16, 22, 4),
        (16, 11, 1), // ADTS or PES length
        (16, 18, 8),
        (0, 18, 8), // AAC PTS
        (32, 5, 64),
        (32, 9, 1),
        (32, 25, 2),
        (32, 29, 2), // flags, PCR, PTS, DTS
        (4, 2, 1),
        (18, 5, 128), // foreign PID or restart
    ] {
        let mut data = audio_splice();
        data[i][byte] ^= xor;
        check(old.clone(), data);
    }
    let mut invalid = old.clone();
    invalid[0][20] ^= 1;
    check(invalid, audio_splice());
    check(splice_aac(523_531, 3, 4, 182), audio_splice());
    let mut slow = splice_aac(1_402_830, 11, 8, 32);
    slow.truncate(64);
    check(old, slow);
}

#[test]
fn forward_splice_needs_random_access_and_matching_clocks() {
    let source = segment();
    for corrupt in [None, Some(5), Some(9), Some(24), Some(29)] {
        let Opening::Ready(mut clock) = PcrBias::probe(source.as_flattened()) else {
            panic!()
        };
        for mut p in source.iter().copied() {
            clock.packet(&mut p);
        }
        let mut v = source[3];
        let jump = 720_000;
        v[5] = 80;
        set_clock(&mut v, jump - 63000);
        v[21..26].copy_from_slice(&date(48, jump + 3600));
        v[26..31].copy_from_slice(&date(16, jump));
        if let Some(i) = corrupt {
            v[i] ^= if i == 5 { 64 } else { 2 };
        }
        let before = v;
        clock.packet(&mut v);
        if corrupt.is_some() {
            assert_eq!(v, before);
            assert!(!clock.active());
            continue;
        }
        let base = 900_000 + 16 * STEP;
        assert_eq!(epochs::dts(unpack(&v).unwrap().body), Some(base));
        // A trailing PES from the old timeline precedes the new audio.
        for (i, t, expected) in [(1, 27_000, 927_000), (2, jump + 1260, base + 1260)] {
            let mut a = source[19];
            a[3] |= i;
            a[5] = 64;
            a[15..20].copy_from_slice(&date(32, t));
            clock.packet(&mut a);
            assert!(clock.active());
            assert_eq!(timestamp(&a[15..]), expected);
        }
    }
}

#[test]
fn suppressed_negative_pcr_is_recovered_without_consuming_the_partial_packet() {
    let source = segment();
    let Opening::Ready(mut clock) = PcrBias::probe(source.as_flattened()) else {
        panic!()
    };
    let mut buffer = source.as_flattened().to_vec();
    let end = buffer.len() - 13;
    let mut scratch = Vec::new();
    let (n, written) = clock.rewrite(&mut buffer[..end], &mut scratch);
    assert_eq!(n, 19 * 188);
    assert_eq!(written.len(), 22 * 188);
    let mut ticks = vec![];
    let mut video = 0;
    for packet in written.chunks_exact(188).skip(3) {
        let p = unpack(packet).unwrap();
        if let Some(t) = p.clock {
            ticks.push(t);
        }
        if p.body.is_empty() {
            assert_eq!(packet[3] & 15, video - 1);
            assert!(!p.start);
        } else {
            assert_eq!(packet[3] & 15, video);
            video += 1;
        }
    }
    assert_eq!(video, 16);
    assert_eq!(ticks, [841500, 850500, 859500, 868500]);
    assert_eq!(buffer[n..], source[19]);
    let (count, output) = clock.rewrite(&mut buffer[n..], &mut scratch);
    assert_eq!(count, 188);
    assert_eq!(output.len(), 188);
    assert!(clock.active());
}

#[test]
fn observed_clock_restarts_do_not_rewind_or_change_the_audio_phase() {
    // Measured last video PTS before 3600, and first AAC PTS after reset.
    for (last, audio) in [
        (1_801_800, 1260),
        (2_147_400, 1260),
        (1_585_800, 270),
        (2_295_000, 3150),
    ] {
        let source = segment();
        let Opening::Ready(mut clock) = PcrBias::probe(source.as_flattened()) else {
            panic!()
        };
        for mut p in source.iter().copied() {
            clock.packet(&mut p);
        }
        for i in 16..=last / STEP - 2 {
            let mut p = source[4];
            p[3] = 16 | (i as u8 & 15);
            p[13..18].copy_from_slice(&date(48, i * STEP + 3600));
            p[18..23].copy_from_slice(&date(16, i * STEP));
            clock.packet(&mut p);
            assert!(clock.active());
        }
        let mut next = segment();
        next[19][15..20].copy_from_slice(&date(32, audio));
        for p in &mut next {
            clock.packet(p);
        }
        assert!(clock.active());
        let shown = timestamp(&next[3][21..]);
        assert_eq!(shown, 900_000 + last + STEP);
        assert_eq!(shown - timestamp(&next[19][15..]), 3600 - audio);
    }
}

fn continuation() -> Continuation {
    let source = segment();
    let data = source.as_flattened();
    let Opening::Ready(clock) = PcrBias::probe(data) else {
        panic!()
    };
    Continuation::from_opening(&clock, data).unwrap()
}

#[test]
fn live_continuation_needs_a_full_clean_response_and_is_single_use() {
    let mut c = continuation();
    assert!(matches!(c.receive(&[99]), Part::Pass([99])));
    let size = 32_259_296;
    for (status, received, clean) in [
        (403, size, true),
        (206, size, true),
        (200, size, false),
        (200, -1, true),
        (200, 188, true),
        (200, size - 1, true),
    ] {
        assert!(!c.begin(status, received, clean));
    }
    assert!(c.begin(200, size, true));
    assert!(!c.begin(200, size, true));
    assert!(matches!(c.receive(b"error"), Part::Reject));
    let src = sample(90_000);
    let Some(clock) = PcrBias::opening(src.as_flattened(), true, 50) else {
        panic!()
    };
    assert!(Continuation::from_opening(&clock, src.as_flattened()).is_none());
}

#[test]
fn live_continuation_checks_fresh_media_before_releasing_original_bytes() {
    let mut next = segment();
    let mut c = continuation();
    assert!(c.begin(200, 32_259_296, true));
    assert!(matches!(c.receive(next.as_flattened()), Part::Reject));
    next[4][120] ^= 1;
    let mut invalid = next.clone();
    invalid[1][11] ^= 1;
    let mut c = continuation();
    assert!(c.begin(200, 32_259_296, true));
    assert!(matches!(c.receive(invalid.as_flattened()), Part::Reject));
    let mut data = next.as_flattened().to_vec();
    data.extend_from_slice(segment().as_flattened());
    for step in [1, 187, 188, 1024, 3030, 1_000_000] {
        let mut c = Some(continuation());
        assert!(c.as_mut().unwrap().begin(200, 32_259_296, true));
        let mut out = Vec::new();
        for piece in data.chunks(step) {
            let Some(resume) = c.as_mut() else {
                out.extend_from_slice(piece);
                continue;
            };
            match resume.receive(piece) {
                Part::Wait => assert!(out.is_empty()),
                Part::Join(b) => {
                    out.extend(b);
                    c = None;
                }
                _ => panic!(),
            }
        }
        assert_eq!(out, data);
    }
}

#[test]
fn disabling_rejoin_never_exposes_unverified_tail() {
    let mut c = continuation();
    c.disable();
    assert!(!c.begin(200, 32_259_296, true));
    assert!(matches!(c.receive(&[123]), Part::Pass([123])));
    let mut c = continuation();
    assert!(c.begin(200, 32_259_296, true));
    assert!(matches!(c.receive(&[0x47]), Part::Wait));
    c.disable();
    assert!(c.checking());
    assert!(matches!(c.receive(&[123]), Part::Reject));
}

#[test]
fn bursty_probe_gets_a_bounded_extension_without_resetting_the_deadline() {
    use std::time::Duration;
    assert_eq!(PcrBias::probe_budget(188), Duration::from_millis(80));
    let age = Duration::from_millis(79);
    for size in [99_640, 422_624, 8192 * 188] {
        assert_eq!(
            PcrBias::probe_budget(size) - age,
            Duration::from_millis(161)
        );
    }
}

// Synthetic ADTS structure for the detector only. The payload is not decoded.
fn sbr_pes(t: u64, cc: u8) -> [Ts; 2] {
    let mut pes = vec![0, 0, 1, 0xc0, 0, 194, 128, 128, 5];
    pes.extend_from_slice(&date(32, t));
    for n in 0..6 {
        let mut frame = [0; 31];
        frame[..7].copy_from_slice(&[0xff, 0xf1, 0x58, 0x80, 3, 0xff, 0xfc]);
        frame[8] = n;
        frame[13..16].copy_from_slice(&[0xde, 0x03, 0xa0]);
        frame[29..].copy_from_slice(&[1, 0xc0]);
        pes.extend_from_slice(&frame);
    }
    let mut a = packet(0x4ab, cc);
    let mut b = packet(0x4ab, (cc + 1) & 15);
    a[4..].copy_from_slice(&pes[..184]);
    b[1] &= !64;
    b[3] |= 32;
    b[4] = 167;
    b[5] = 0;
    b[172..].copy_from_slice(&pes[184..]);
    [a, b]
}

fn sbr_program() -> Vec<Ts> {
    let mut v = sample(10_000);
    let start = MASK - 2222;
    v.extend(sbr_pes(start, 15));
    let mut pmt = v[1];
    pmt[3] += 1;
    v.push(pmt);
    v.extend(sbr_pes((start + 6 * 3840 + 60) & MASK, 1));
    v
}

#[test]
fn aac_needs_both_sbr_and_matching_adts_timing() {
    let source = sbr_program();
    let detected = |packets: &[Ts]| {
        let bytes = packets.as_flattened();
        matches!(PcrBias::probe(bytes), Opening::Ready(profile) if profile.he_aac_48k(bytes))
    };
    assert!(detected(&source));
    for n in 0..=21 {
        assert!(!detected(&source[..n]));
    }
    for (packet, byte, mask) in [
        (1, 17, 0x3f),  // Not the HEVC programme
        (18, 3, 0x80),  // Scrambled
        (18, 11, 0x80), // Invalid PES PTS
        (18, 18, 0x01), // Sync
        (18, 19, 0x01), // ADTS CRC not supported
        (18, 20, 0x14), // 48 kHz core
        (18, 24, 0x01), // Multiple raw data blocks
        (18, 31, 0x20), // Bad FIL id
        (18, 32, 0x04), // Incorrect escaped size
        (18, 63, 0x01), // Second frame has no SBR
        (19, 3, 0x01),  // CC gap in fragmented frame
        (19, 187, 1),   // Missing ID_END
        (20, 5, 1),     // Corrupt repeated PMT
        (21, 16, 0x02), // Wrong PES spacing
    ] {
        let mut bad = source.clone();
        bad[packet][byte] ^= mask;
        assert!(!detected(&bad), "{packet} {byte}");
    }
    let mut later = source.clone();
    later.push(source[1]);
    later.last_mut().unwrap()[17] = 0x1b;
    assert!(!detected(&later));
    let mut lc = source;
    for frame in 0..5 {
        lc[18][31 + frame * 31] = 0;
    }
    assert!(!detected(&lc));
}

#[test]
fn sbr_evidence_can_cross_timed_pes_but_never_a_gap() {
    let mut v = sbr_program();
    for frame in 0..3 {
        v[18][31 + frame * 31] = 0;
        v[21][31 + frame * 31] = 0;
    }
    let bytes = v.as_flattened();
    let Opening::Ready(profile) = PcrBias::probe(bytes) else {
        panic!()
    };
    assert!(!profile.he_aac_48k(bytes));
    v.extend(sbr_pes((MASK - 2222 + 12 * 3840 + 60) & MASK, 3));
    assert!(profile.he_aac_48k(v.as_flattened()));
    v[22][3] ^= 1;
    assert!(!profile.he_aac_48k(v.as_flattened()));
}

#[test]
fn segmented_audio_retries_within_one_deadline_and_requires_a_complete_pes() {
    use std::time::Duration;
    let mut packets = segment();
    packets.pop();
    let data = packets.as_flattened();
    assert_eq!(PcrBias::live_probe_budget(data), Duration::from_millis(640));
    assert_eq!(
        PcrBias::live_probe_budget(&data[188..]),
        Duration::from_millis(80)
    );
    let Opening::Ready(profile) = PcrBias::probe(data) else {
        panic!()
    };
    assert!(profile.needs_more_audio(data));
    packets.extend(sbr_pes(1260, 0));
    assert!(profile.needs_more_audio(packets.as_flattened()));
    packets.extend(sbr_pes(1260 + 6 * 3840, 2));
    assert!(profile.he_aac_48k(packets.as_flattened()));
    assert!(!profile.needs_more_audio(packets.as_flattened()));
    packets.last_mut().unwrap()[3] ^= 1;
    assert!(!profile.needs_more_audio(packets.as_flattened()));
}

#[test]
fn hevc_audio_does_not_depend_on_the_pcr_lead_or_authorise_clock_rewriting() {
    let mut s = sbr_program();
    s[2][8] ^= 16;
    assert!(matches!(
        PcrBias::probe(s.as_flattened()),
        Opening::Rejected
    ));
    assert_eq!(PcrBias::hevc_audio(s.as_flattened()), Some(true));
    for (n, i, mask) in [
        (1, 17, 0x3f),
        (19, 3, 1),
        (18, 20, 0x14),
        (21, 16, 2),
        (18, 31, 32),
    ] {
        let mut broken = s.clone();
        broken[n][i] ^= mask;
        assert_ne!(PcrBias::hevc_audio(broken.as_flattened()), Some(true));
    }
    assert_eq!(PcrBias::hevc_audio(s[..20].as_flattened()), Some(false));
}

fn short_cut() -> (Cuts, Vec<Ts>) {
    let source = sample(100_000);
    let mut filter = Cuts::new(&source[0], &source[1]).unwrap();
    let mut input = vec![];
    for i in 0..16 {
        let dts = 163_000 + i * STEP;
        input.push(splice_video(segment()[3], i as u8, dts, dts + 2 * STEP));
    }
    input.extend(splice_aac(159_000, 0, 3, 182));
    assert_eq!(filter.rewrite(input.as_flattened_mut()), input.len() * 188);
    let mut after = splice_aac(458_520, 6, 3, 182);
    let mut key = splice_video(segment()[3], 0, 479_800, 483_400);
    key[5] = 80;
    after.push(key);
    (filter, after)
}

#[test]
fn three_aac_frames_before_keyframe_confirm_the_same_3200ms_cut_on_both_tracks() {
    let (mut filter, mut after) = short_cut();
    let original = after.clone();
    let n = after.len() * 188;
    for end in (188..n).step_by(188).chain([n - 1]) {
        assert_eq!(filter.rewrite(&mut after.as_flattened_mut()[..end]), 0);
        assert_eq!(after, original);
    }
    assert_eq!(filter.rewrite(after.as_flattened_mut()), n);
    assert_eq!(filter.count(), 1);
    let audio = unpack(&after[0]).unwrap();
    let video = unpack(after.last().unwrap()).unwrap();
    assert_eq!(pes(audio.body, true).unwrap().0, 170_520);
    assert_eq!(video.clock, Some(128_800));
    assert_eq!(epochs::dts(video.body), Some(191_800));
    assert_eq!(pts(video.body).unwrap().0, 195_400);
    assert_eq!(after[1..6], original[1..6]);
}

#[test]
fn unproven_short_cut_never_changes_a_byte() {
    for (n, i) in [(0, 18), (0, 20), (1, 3), (6, 5), (6, 8), (6, 24), (6, 29)] {
        let (mut filter, mut data) = short_cut();
        data[n][i] ^= 1;
        // A bad audio timestamp can leave only the video candidate.
        // Supply the following normal PES to resolve that lookahead.
        data.extend(splice_aac(470_040, 12, 3, 182));
        let original = data.clone();
        let size = data.len() * 188;
        assert_eq!(filter.rewrite(data.as_flattened_mut()), size);
        assert_eq!(filter.count(), 0);
        assert_eq!(data, original);
    }
}

#[test]
fn video_first_cut_accepts_short_rounded_aac_intervals_and_rejects_an_unrelated_clock() {
    for step in [291870, 303390, 311040, 299520, 307000] {
        let (mut filter, mut after) = short_cut();
        let key = after.pop().unwrap();
        let mut data = vec![key];
        data.extend(splice_aac(159_000 + step, 6, 8, 182));
        let copy = data.clone();
        let n = data.len() * 188;
        assert_eq!(filter.rewrite(&mut data.as_flattened_mut()[..188]), 0);
        assert_eq!(filter.rewrite(data.as_flattened_mut()), n);
        if step == 307000 {
            assert_eq!(filter.count(), 0);
            assert_eq!(data, copy);
        } else {
            assert_eq!(filter.count(), 1);
            assert_eq!(epochs::dts(unpack(&data[0]).unwrap().body), Some(191_800));
            assert_eq!(
                pes(unpack(&data[1]).unwrap().body, true).unwrap().0,
                159_000 + step - 288_000
            );
        }
    }
}

#[test]
fn buffered_opening_can_advance_pcr_before_a_cut_without_rewriting_presentation() {
    let source = sample(100_000);
    let mut filter = Cuts::new(&source[0], &source[1]).unwrap();
    assert!(!filter.prime(source[..12].as_flattened()));
    assert!(filter.prime(source.as_flattened()));
    let mut key = splice_video(segment()[3], 0, 163_000, 166_600);
    let old = key;
    assert_eq!(filter.rewrite(&mut key), 188);
    assert_eq!(unpack(&key).unwrap().clock, Some(104_500));
    assert_eq!(key[12..], old[12..]);
    assert!(!filter.prime(source.as_flattened()));
    let mut marked = Cuts::new(&source[0], &source[1]).unwrap();
    assert!(!marked.prime(segment().as_flattened()));
}

#[test]
fn consecutive_cuts_keep_pts_dts_and_audio_phase_through_clock_wrap() {
    let source = sample(100_000);
    let mut filter = Cuts::new(&source[0], &source[1]).unwrap();
    assert!(filter.prime(source.as_flattened()));
    let step = 16 * STEP;
    let gap = 288_000;
    let base = MASK - 164_000;
    let mut cc = 0;
    for block in 0..=3 {
        let start = (base + block * (gap + step)) & MASK;
        let audio = (base - 4000 + block * (gap + 8 * 3840)) & MASK;
        let mut batch = splice_aac(audio, cc, 8, 182);
        cc = (cc + batch.len() as u8) & 15;
        let key = batch.len();
        for i in 0..16 {
            let time = (start + i * STEP) & MASK;
            let mut ts = splice_video(segment()[3], i as u8, time, (time + 2 * STEP) & MASK);
            if i == 0 {
                ts[5] = 80;
            }
            batch.push(ts);
        }
        let bytes = batch.len() * 188;
        assert_eq!(filter.rewrite(batch.as_flattened_mut()), bytes);
        assert!(filter.active());
        assert_eq!(filter.count(), block);
        let target = (base + block * step) & MASK;
        let first = unpack(&batch[key]).unwrap();
        assert_eq!(
            first.clock,
            Some((target + MASK + 1 - 63_000 + 4500) & MASK)
        );
        assert_eq!(epochs::dts(first.body), Some(target));
        assert_eq!(pts(first.body).unwrap().0, (target + 3600) & MASK);
        assert_eq!(
            pes(unpack(&batch[0]).unwrap().body, true).unwrap().0,
            (base - 4000 + block * 8 * 3840) & MASK
        );
    }
}

#[test]
fn the_fast_probe_keeps_pts_only_and_segmented_programmes_on_their_own_filter() {
    let source = sample(100_000);
    let filter = Cuts::new(&source[0], &source[1]).unwrap();
    assert!(!filter.explicit_dts(source.as_flattened()));
    let mut batch = segment();
    assert!(!filter.explicit_dts(batch.as_flattened()));
    let s = &mut batch[3..19];
    s[0][5] &= 127;
    assert!(!filter.explicit_dts(s[..15].as_flattened()));
    assert!(filter.explicit_dts(s.as_flattened()));
    s[0][26] ^= 1;
    assert!(!filter.explicit_dts(s.as_flattened()));
}

#[test]
fn double_interval_requires_the_same_gap_on_each_track_in_either_order() {
    // Measured jumps of 577800 (video) and 579870 ticks (audio).
    for video_first in [true, false] {
        for (video_gap, audio_gap) in [
            (576000, 576000),
            (576000, 288000),
            (288000, 576000),
            (864000, 864000),
        ] {
            let (mut filter, _) = short_cut();
            let dts = 191800 + video_gap;
            let mut key = splice_video(segment()[3], 0, dts, dts + 3600);
            key[5] = 80;
            let mut data = splice_aac(159000 + 3870 + audio_gap, 6, 3, 182);
            data.insert(if video_first { 0 } else { data.len() }, key);
            let before = data.clone();
            let bytes = data.len() * 188;
            assert_eq!(filter.rewrite(data.as_flattened_mut()), bytes);
            if video_gap == 576000 && audio_gap == video_gap {
                assert!(filter.active());
                assert_eq!(filter.count(), 1);
                let video = unpack(if video_first {
                    &data[0]
                } else {
                    data.last().unwrap()
                })
                .unwrap();
                assert_eq!(epochs::dts(video.body), Some(191800));
                assert_eq!(video.clock, Some(128800));
                assert_eq!(
                    pes(unpack(&data[usize::from(video_first)]).unwrap().body, true)
                        .unwrap()
                        .0,
                    162870
                );
            } else {
                assert_eq!(filter.count(), 0);
                assert_eq!(before, data);
            }
        }
    }
}

#[test]
fn buffered_epoch_recovers_after_a_short_first_burst_and_corrects_resets() {
    let source = segment();
    let mut store = crate::transport::Reserve::new(None, 0, false);
    let mut snapshot = vec![0; 8192 * 188];
    let split = 7 * 188 + 15;
    let bytes = source.as_flattened();
    store.append(&bytes[..split]);
    let n = store.copy_opening(&mut snapshot).unwrap();
    assert!(matches!(
        PcrBias::probe(&snapshot[..n]),
        Opening::Incomplete
    ));
    assert!(PcrBias::buffered_segment(&snapshot[..n]).is_none());
    store.append(&bytes[split..]);
    let n = store.copy_opening(&mut snapshot).unwrap();
    assert_eq!(&snapshot[..n], bytes);
    let mut clock = PcrBias::buffered_segment(&snapshot[..n]).unwrap();
    let mut last = None;
    for _ in 0..3 {
        for &ts in &source {
            let mut out = ts;
            clock.packet(&mut out);
            assert!(clock.active());
            let p = parse(&out, true).unwrap();
            if p.id == 0x6bb && p.start {
                let t = epochs::dts(p.body).unwrap();
                if let Some(prev) = last {
                    assert_eq!(t, prev + STEP);
                }
                last = Some(t);
            }
        }
    }
    assert_eq!(store.copy_opening(&mut snapshot).unwrap(), n);
    assert_eq!(&snapshot[..n], bytes);
    snapshot[188 + 5] ^= 128;
    assert!(PcrBias::buffered_segment(&snapshot[..n]).is_none());
    assert!(PcrBias::buffered_segment(sample((1 + MASK) - 63000).as_flattened()).is_none());
}

fn rewritten_epochs(input: &[u8], split: usize) -> (PcrBias, Vec<u8>) {
    let Opening::Ready(mut clock) = PcrBias::probe(input) else {
        panic!()
    };
    let mut buffer = input.to_vec();
    let mut scratch = Vec::new();
    let (n, prefix) = clock.rewrite(&mut buffer[..split], &mut scratch);
    let mut output = prefix.to_vec();
    let (m, suffix) = clock.rewrite(&mut buffer[n..], &mut scratch);
    output.extend_from_slice(suffix);
    // At EOF the pump forwards any unconfirmed suffix untouched.
    output.extend_from_slice(&buffer[n + m..]);
    (clock, output)
}

#[test]
fn segmented_clock_repairs_clipped_packet_at_every_phase_without_touching_payloads() {
    let ts = segment();
    let group = ts.as_flattened();
    let continuous = [group, group].concat();
    let (_, expected) = rewritten_epochs(&continuous, group.len());
    let partial = packet(0x6bb, 0);
    for clipped in 1..188 {
        let input = [group, &partial[..clipped], group].concat();
        for split in [0, 188, clipped + 3, clipped + 188, clipped + 4 * 188 - 1] {
            let (clock, actual) = rewritten_epochs(&input, group.len() + split);
            assert!(clock.active(), "fragment {clipped}, split {split}");
            assert_eq!(clock.realignments(), 1);
            assert_eq!(actual, expected, "fragment {clipped}, split {split}");
        }
    }
}

#[test]
fn clipped_restart_refuses_bad_tables_unmarked_clocks_and_partial_eof() {
    let ts = segment();
    let group = ts.as_flattened();
    let fragment = packet(0x6bb, 0);
    let (_, first) = rewritten_epochs(group, 0);
    for (i, b, mask) in [
        (0, 5, 128),
        (1, 12, 1),
        (2, 16, 1),
        (3, 5, 64),
        (3, 3, 1),
        (3, 30, 2),
    ] {
        let mut bad = segment();
        bad[i][b] ^= mask;
        let input = [group, &fragment[..180], bad.as_flattened()].concat();
        let (clock, _) = rewritten_epochs(&input, group.len() + 188);
        assert_eq!(clock.realignments(), 0);
        assert!(!clock.active());
    }
    for end in [8, 188, 2 * 188, 4 * 188 - 1] {
        let input = [group, &fragment[..180], &group[..end]].concat();
        let (clock, out) = rewritten_epochs(&input, group.len() + 188);
        assert_eq!(clock.realignments(), 0);
        assert_eq!(out, [&first[..], &input[group.len()..]].concat());
    }
}

#[test]
fn buffered_audio_checks_late_second_pes_and_rejects_corruption() {
    let v = sbr_program();
    let mut delayed = v[..21].to_vec();
    let mut null = packet(8191, 0);
    null[1] &= !64;
    delayed.resize(9000, null);
    delayed.extend_from_slice(&v[21..]);
    let data = delayed.as_flattened();
    assert_eq!(PcrBias::hevc_audio(&data[..8192 * 188]), Some(false));
    assert_eq!(PcrBias::buffered_audio(data), Some(true));
    let mut beyond = delayed[..9000].to_vec();
    beyond.resize(16384, null);
    beyond.extend_from_slice(&v[21..]);
    assert_eq!(PcrBias::buffered_audio(beyond.as_flattened()), Some(false));
    delayed[19][3] ^= 1;
    assert_eq!(PcrBias::buffered_audio(delayed.as_flattened()), None);
}
