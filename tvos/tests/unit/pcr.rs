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
