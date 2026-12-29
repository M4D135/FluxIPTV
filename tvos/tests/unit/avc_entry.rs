use super::*;
type Ts = [u8; PACKET];

const IDR: &[u8] = &[
    0, 0, 1, 0x67, 100, 0, 40, 0xa0, 0, 0, 1, 0x68, 0xee, 0x3c, 0, 0, 1, 0x65, 0x88, 0x84,
];

fn date(prefix: u8, t: u64) -> [u8; 5] {
    [
        prefix | ((t >> 29) as u8 & 14),
        (t >> 22) as u8,
        (t >> 14) as u8 | 1,
        (t >> 7) as u8,
        (t << 1) as u8 | 1,
    ]
}

fn stream(idr: usize) -> Vec<Ts> {
    // One programme, AVC/PCR PID 256, AAC PID 257, complete PSI with CRC.
    let mut pat = [255; PACKET];
    pat[..21].copy_from_slice(&[
        71, 64, 0, 16, 0, 0, 176, 13, 0, 1, 193, 0, 0, 0, 1, 240, 0, 42, 177, 4, 178,
    ]);
    let mut pmt = [255; PACKET];
    pmt[..31].copy_from_slice(&[
        71, 80, 0, 16, 0, 2, 176, 23, 0, 1, 193, 0, 0, 225, 0, 240, 0, 27, 225, 0, 240, 0, 15, 225,
        1, 240, 0, 47, 68, 185, 155,
    ]);
    let mut out = vec![pat, pmt];
    let start = (1_u64 << 33) - 90_000;
    for i in 0..=idr + 1 {
        let clock = start + i as u64 * 3600;
        let mut p = video_packet(clock);
        p[3] |= i as u8 & 15;
        p[10] |= 126;
        if i != 0 && i != idr && i + 1 != idr {
            p[5] = 16;
        }
        p[12..21].copy_from_slice(&[0, 0, 1, 224, 0, 0, 128, 192, 10]);
        let order = [0, 4, 2, 1, 3].get(i).copied().unwrap_or(i);
        p[21..26].copy_from_slice(&date(49, start + 70_200 + order as u64 * 3600));
        p[26..31].copy_from_slice(&date(17, clock + 63_000));
        p[31..].fill(0xff);
        let data = if i == idr {
            IDR
        } else {
            &[0, 0, 1, 0x41, 0x98, 1]
        };
        p[31..31 + data.len()].copy_from_slice(data);
        out.push(p);
    }
    out
}

fn reserve(packets: &[Ts]) -> Reserve {
    let mut store = Reserve::new(None, 64, false);
    for chunk in packets.as_flattened().chunks(173) {
        store.append(chunk);
    }
    store
}

#[test]
fn idr_immediately_after_false_access_preserves_dvr_and_tables() {
    for n in [30, 35, 37, 40, 62] {
        let packets = stream(n);
        let mut store = reserve(&packets[..n + 3]);
        assert!(store.avc_entry().is_none());
        store.append(&packets[n + 3]);
        let mut entry = store.avc_entry().unwrap();
        assert!((entry.time - n as f64 * 0.04).abs() < 1e-8);
        assert_eq!(entry.offset, ((n + 2) * PACKET) as u64);
        // The DVR still indexes the random-access flag just before the IDR.
        assert_eq!(
            store.cursor(10.).unwrap().offset,
            entry.offset - PACKET as u64
        );
        let mut buf = [0; 2 * PACKET];
        assert_eq!(store.read(&mut entry, &mut buf).unwrap(), buf.len());
        assert_eq!(&buf, packets[..2].as_flattened());
        assert_eq!(store.read(&mut entry, &mut buf).unwrap(), buf.len());
        assert_eq!(&buf, packets[n + 2..].as_flattened());
        let mut all = vec![0; packets.len() * PACKET];
        assert_eq!(
            store.read(&mut Cursor::first(), &mut all).unwrap(),
            all.len()
        );
        assert_eq!(all, packets.as_flattened());
    }
}

#[test]
fn split_annex_b_start_code_and_latest_programme_tables() {
    let mut packets = stream(37);
    for i in 0..2 {
        let mut repeat = packets[i];
        repeat[3] += 1;
        packets.insert(4 + i, repeat);
    }
    let mut continuation = packets[41];
    continuation[1] &= !64;
    continuation[3] = 16 | (continuation[3] + 1) & 15;
    continuation[4..].fill(255);
    continuation[4..4 + IDR.len() - 2].copy_from_slice(&IDR[2..]);
    packets[41][31..].fill(0);
    packets[42][3] += 1;
    packets.insert(42, continuation);
    let store = reserve(&packets);
    let entry = store.avc_entry().unwrap();
    assert_eq!(entry.offset, (41 * PACKET) as u64);
    assert_eq!(entry.prefix, packets[4..6].as_flattened());
}

#[test]
fn no_skip_on_early_decodable_picture_ambiguity_or_bad_timing() {
    for n in [0, 8, 29, 63] {
        assert!(reserve(&stream(n)).avc_entry().is_none());
    }
    let mut consecutive = stream(37);
    consecutive[38][31..31 + IDR.len()].copy_from_slice(IDR);
    assert_eq!(
        reserve(&consecutive).avc_entry().unwrap().offset,
        (38 * PACKET) as u64
    );
    for i in [2, 19, 37] {
        let mut packets = stream(37);
        packets[i][31..31 + IDR.len()].copy_from_slice(IDR);
        assert!(reserve(&packets).avc_entry().is_none());
    }
    for (i, j, mask) in [
        (0, 19, 1),
        (1, 17, 1),
        (2, 34, 4),
        (7, 2, 1),
        (8, 3, 1),
        (8, 5, 128),
        (8, 6, 1),
        (8, 24, 2),
        (8, 30, 1),
        (39, 5, 64),
        (39, 34, 1),
        (39, 42, 1),
        (39, 48, 4),
        (40, 3, 1),
    ] {
        let mut packets = stream(37);
        packets[i][j] ^= mask;
        assert!(reserve(&packets).avc_entry().is_none(), "{i} {j} {mask}");
    }
}

#[test]
fn ignores_idr_beyond_the_bounded_prefix() {
    let packets = stream(37);
    let mut store = reserve(&packets[..39]);
    let mut null = [255; PACKET];
    null[..4].copy_from_slice(&[71, 31, 255, 16]);
    store.append(&null.repeat(3 * BLOCK / PACKET));
    store.append(packets[39..].as_flattened());
    assert!(store.avc_entry().is_none());
}

#[test]
fn old_entry_is_invalid_after_a_clock_reset() {
    let packets = stream(37);
    let mut store = reserve(&packets);
    assert!(store.avc_entry().is_some());
    let mut packet = packets[2];
    packet[5] |= 128;
    store.append(&packet);
    assert!(store.avc_entry().is_none());
}

#[test]
fn an_initial_request_before_bytes_arrive_can_still_use_a_verified_access_point() {
    let packets = stream(37);
    let mut store = reserve(&[]);
    assert!(store.checking_avc_entry());
    assert!(store.avc_entry().is_none());
    store.append(packets[..40].as_flattened());
    assert!(store.checking_avc_entry());
    assert!(store.avc_entry().is_none());
    store.append(&packets[40]);
    assert!(!store.checking_avc_entry());
    assert_eq!(store.avc_entry().unwrap().offset, 39 * PACKET as u64);
    let rejected = reserve(&stream(8));
    assert!(!rejected.checking_avc_entry());
    assert!(rejected.avc_entry().is_none());
    let mut ended = reserve(&packets[..3]);
    ended.done = true;
    assert!(!ended.checking_avc_entry());
    assert!(ended.avc_entry().is_none());
}
