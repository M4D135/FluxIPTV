use super::*;
#[path = "avc_entry.rs"]
mod avc_entry;
fn file() -> File {
    let p = std::env::temp_dir().join(format!(
        "tvos-ring-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .read(true)
        .open(&p)
        .unwrap();
    std::fs::remove_file(p).unwrap();
    file
}
#[test]
fn old_bytes_roll_over_on_disk_recent_bytes_stay_in_memory() {
    let mut store = Reserve::new(Some(file()), 2, false);
    store.hot_limit = BLOCK;
    for n in 0..5 {
        store.append(&vec![n; BLOCK]);
    }
    store.append(&[0; PACKET - 1]);
    assert_eq!(store.received(), (5 * BLOCK + PACKET - 1) as u64);
    assert_eq!(store.floor, 2 * BLOCK as u64);
    assert_eq!(store.start, 4 * BLOCK as u64);
    let mut pos = Cursor::first();
    let mut data = [0; 512];
    assert!(store.read(&mut pos, &mut data).is_err());
    pos.offset = store.floor;
    for n in 2..5 {
        for _ in 0..BLOCK / 512 {
            assert_eq!(store.read(&mut pos, &mut data).unwrap(), 512);
            assert!(data.iter().all(|v| *v == n));
        }
    }
    assert_eq!(store.read(&mut pos, &mut data).unwrap(), 0);
}
#[test]
fn invalid_transport_never_announces_a_seek() {
    let mut store = Reserve::new(None, 64, false);
    for n in 0..=255 {
        let mut bytes = [0x47; 188];
        bytes[4] = n;
        store.append(&bytes);
    }
    assert_eq!(store.extent(), None);
    assert!(store.cursor(30.).is_none());
}
#[test]
fn fragmented_transport_seeks_at_video_access_points_only() {
    let Some(path) = std::env::var_os("TV_TS_FILE") else {
        // A self-contained minimal PAT, PMT and video PCR below run on all hosts.
        let mut p = [0xff; 188];
        p[..5].copy_from_slice(&[0x47, 0x40, 0, 0x10, 0]);
        p[5..17].copy_from_slice(&[0, 0xb0, 13, 0, 1, 0xc1, 0, 0, 0, 1, 0xf0, 0]);
        let mut stream = p.to_vec();
        p[1] = 0x50;
        p[5..22].copy_from_slice(&[
            2, 0xb0, 18, 0, 1, 0xc1, 0, 0, 0xe1, 0, 0xf0, 0, 0x1b, 0xe1, 0, 0xf0, 0,
        ]);
        stream.extend_from_slice(&p);
        p[..6].copy_from_slice(&[0x47, 0x41, 0, 0x30, 7, 0x50]);
        for n in 0..36u32 {
            p[6..10].copy_from_slice(&(n * 45000).to_be_bytes());
            p[10] = 0;
            stream.extend_from_slice(&p);
        }
        validate(&stream);
        return;
    };
    validate(&std::fs::read(path).unwrap());
}
fn validate(bytes: &[u8]) {
    let mut store = Reserve::new(None, 64, false);
    for part in bytes.chunks(211) {
        store.append(part);
    }
    let extent = store.extent().unwrap();
    assert!(extent.duration() > 30.);
    let mut cursor = store.cursor(17.4).unwrap();
    assert!(cursor.time <= 17.4 && cursor.time >= 14.);
    let mut prefix = [0; PACKET * 2];
    assert_eq!(store.read(&mut cursor, &mut prefix).unwrap(), 2 * PACKET);
    assert_eq!(prefix[0], 0x47);
    assert_eq!(pid(&prefix[1..]), 0);
    assert_eq!(Some(pid(&prefix[PACKET + 1..])), store.index.table);
    let mut p = [0; 188];
    assert_eq!(store.read(&mut cursor, &mut p).unwrap(), 188);
    assert_eq!(Some(pid(&p[1..])), store.index.video);
    assert_ne!(p[5] & 0x40, 0);
}

#[test]
fn fragmented_programme_tables_require_unbroken_packet_counters() {
    let mut index = Index {
        table: Some(4096),
        ..Default::default()
    };
    let pmt = [
        2, 0xb0, 18, 0, 1, 0xc1, 0, 0, 0xe1, 0, 0xf0, 0, 0x1b, 0xe1, 0, 0xf0, 0, 0, 0, 0, 0,
    ];
    let mut packet = [0u8; 188];
    packet[1] = 0x50;
    packet[3] = 0x1f;
    let mut first = vec![0];
    first.extend_from_slice(&pmt[..9]);
    index.psi(&packet, 4096, &first);
    packet[1] = 0x10;
    packet[3] = 0x11;
    index.psi(&packet, 4096, &pmt[9..]);
    assert!(index.video.is_none());
    packet[1] = 0x50;
    packet[3] = 0x1f;
    index.psi(&packet, 4096, &first);
    packet[1] = 0x10;
    packet[3] = 0x10;
    index.psi(&packet, 4096, &pmt[9..]);
    assert_eq!(index.video, Some(256));
    assert_eq!(index.pmt.len(), 2 * PACKET);
    assert!(index.avc && !index.hevc);
    // A replacement PMT can reuse the video PID with another codec.
    let mut hevc = vec![0];
    hevc.extend_from_slice(&pmt);
    hevc[13] = 0x24;
    packet[1] = 0x50;
    index.psi(&packet, 4096, &hevc);
    assert_eq!(index.video, Some(256));
    assert!(!index.avc && index.hevc);
    hevc[13] = 0x1b;
    index.psi(&packet, 4096, &hevc);
    assert!(index.avc && !index.hevc);
}

fn video_index() -> Index {
    Index {
        pat: vec![1; PACKET],
        pmt: vec![2; PACKET],
        video: Some(256),
        clock: Some(256),
        ..Default::default()
    }
}
fn video_packet(ticks: u64) -> [u8; PACKET] {
    let mut packet = [0; PACKET];
    packet[..6].copy_from_slice(&[0x47, 0x41, 0, 0x30, 7, 0x50]);
    packet[6..10].copy_from_slice(&((ticks >> 1) as u32).to_be_bytes());
    packet[10] = (ticks as u8 & 1) << 7;
    packet
}

#[test]
fn resync_across_every_split_keeps_dvr_bytes_and_seek_offsets() {
    let mut burst = vec![0x11; 17];
    burst[0] = 0x47; // False sync. The next sync must be checked across the cut.
    burst.extend_from_slice(&video_packet(90_000));
    burst.extend_from_slice(&video_packet(180_000));
    burst.extend_from_slice(&video_packet(270_000)[..31]);
    for split in 1..PACKET {
        let mut store = Reserve::new(None, 64, false);
        store.index = video_index();
        store.append(&video_packet(0));
        store.append(&burst[..split]);
        store.append(&burst[split..]);
        assert_eq!(store.remainder, &burst[17 + 2 * PACKET..]);
        assert_eq!(store.index.points.len(), 3);
        let mut cursor = store.cursor(1.5).unwrap();
        assert_eq!(cursor.offset, (PACKET + 17) as u64);
        assert_eq!(cursor.time, 1.);
        let mut prefix = [0; 2 * PACKET];
        assert_eq!(store.read(&mut cursor, &mut prefix).unwrap(), prefix.len());
        assert_eq!(prefix[..PACKET], [1; PACKET]);
        assert_eq!(prefix[PACKET..], [2; PACKET]);
        let mut data = [0; 2 * PACKET];
        assert_eq!(store.read(&mut cursor, &mut data).unwrap(), data.len());
        assert_eq!(data, &burst[17..17 + 2 * PACKET]);
        let mut raw = vec![0; PACKET + 17 + 2 * PACKET];
        let n = store.read(&mut Cursor::first(), &mut raw).unwrap();
        assert_eq!(n, raw.len());
        assert_eq!(&raw[PACKET..], &burst[..17 + 2 * PACKET]);
    }
}

#[test]
fn short_corrupt_fragments_then_large_burst_keep_scratch_bounded() {
    let mut store = Reserve::new(None, 64, false);
    store.index = video_index();
    store.append(&[0x11; PACKET - 1]);
    store.append(&[0x22, 0x33]);
    assert_eq!(store.tail.len(), 2);
    assert_eq!(store.remainder.len(), PACKET - 1);
    let burst = video_packet(0).repeat(8192);
    store.append(&burst);
    assert!(store.remainder.is_empty());
    assert!(store.remainder.capacity() <= 4 * PACKET);
    assert_eq!(store.tail.len(), PACKET + 1 + burst.len());
    assert_eq!(store.cursor(0.).unwrap().offset, (PACKET + 1) as u64);
    assert_eq!(store.tail[PACKET - 1], 0x22);
    assert_eq!(store.tail[PACKET], 0x33);
}

#[test]
fn pcr_wrap_keeps_history_but_signalled_and_unsignalled_cuts_reset_it() {
    let mut index = video_index();
    index.packet(&video_packet((1 << 33) - 45001), 0);
    index.packet(&video_packet(44999), 188);
    assert_eq!(index.elapsed, 1.);
    assert_eq!(index.points.len(), 2);
    index.packet(&video_packet(44900), 376);
    index.packet(&video_packet(134999), 564);
    assert_eq!(index.elapsed, 2.);
    assert_eq!(index.points.len(), 3);
    index.packet(&video_packet(0), 752);
    assert_eq!(index.points.len(), 1);
    assert_eq!(index.points[0].offset, 752);
    let mut cut = video_packet(90000);
    cut[5] |= 0x80;
    index.packet(&cut, 940);
    assert_eq!(index.points.len(), 1);
    assert_eq!(index.points[0].offset, 940);
}

#[test]
fn long_programme_tables_cannot_exhaust_memory_when_unlimited() {
    let mut index = video_index();
    index.pmt = vec![2; PACKET * 32];
    for i in 0..4000 {
        index.packet(&video_packet(i * 90000), i * 188);
    }
    assert!(index.index_size <= INDEX_LIMIT);
    assert!(index.points.front().unwrap().offset > 0);
    assert_eq!(index.points.back().unwrap().offset, 3999 * 188);
    index.reset_points();
    assert_eq!(index.index_size, 0);
}

#[test]
fn wrapped_hot_block_spills_in_order_and_a_failed_write_expires_it() {
    let mut store = Reserve::new(Some(file()), 1, false);
    store.hot_limit = BLOCK;
    store.tail = VecDeque::with_capacity(2 * BLOCK);
    let len = store.tail.capacity();
    store.tail.resize(len, 0x11);
    store.tail.drain(..len - 37);
    store.tail.resize(2 * BLOCK, 0x22);
    assert_eq!(store.tail.as_slices().0.len(), 37);
    store.append(&[]);
    let mut cursor = Cursor::first();
    let mut bytes = vec![0; BLOCK];
    assert_eq!(store.read(&mut cursor, &mut bytes).unwrap(), BLOCK);
    assert!(bytes[..37].iter().all(|&b| b == 0x11));
    assert!(bytes[37..].iter().all(|&b| b == 0x22));

    store.file = Some(File::open("/dev/null").unwrap());
    store.tail.resize(2 * BLOCK, 0x33);
    store.append(&[]);
    assert!(store.file.is_none());
    assert_eq!(store.floor, store.start);
    assert!(store.read(&mut cursor, &mut bytes).is_err());
    cursor.offset = store.floor;
    assert_eq!(store.read(&mut cursor, &mut bytes).unwrap(), BLOCK);
    assert!(bytes.iter().all(|&b| b == 0x33));
}

#[test]
fn live_reader_outlasts_a_buffered_segment_without_unbounded_idle() {
    // At 50 fps the measured first burst had 1255 pictures. With the
    // old 20s deadline the connection was cancelled while still playing.
    let buffered = 1255_f64 / 50.;
    assert!(f64::from(network_idle_secs(20)) > buffered + 20.);
    assert_eq!(network_idle_secs(0), network_idle_secs(5));
    assert_eq!(network_idle_secs(u32::MAX), 90);
    for stall in 5..=90 {
        assert!((stall..=90).contains(&network_idle_secs(stall)));
    }
}

#[test]
fn opening_reserve_uses_programme_time_but_bounds_even_a_dead_feed() {
    assert!(!wait_for_live_head(3000, 40, 3000, false));
    assert!(!wait_for_live_head(16000, 50, 3000, true));
    assert!(wait_for_live_head(5200, 50, 3000, true));
    assert!(!wait_for_live_head(5200, 3000, 3000, true));
    assert!(!wait_for_live_head(600, 3000, 60000, true));
    assert!(!wait_for_live_head(0, 0, 0, true));
}

#[test]
fn opening_snapshot_crosses_spool_boundary_and_never_uses_an_expired_head() {
    let mut store = Reserve::new(Some(file()), 32, false);
    store.hot_limit = BLOCK;
    let data = video_packet(0).repeat(12_000);
    store.append(&data);
    assert!(store.start > 0);
    let mut out = vec![0; 188 * 8192];
    let n = store.copy_opening(&mut out).unwrap();
    assert_eq!(n, out.len());
    assert_eq!(out, data[..n]);
    store.floor = 188;
    assert_eq!(store.copy_opening(&mut out).unwrap(), 0);
}

#[test]
fn independent_segment_wait_is_bounded_and_only_for_advancing_media() {
    // Measured first bursts before the two 8-drop handoffs in 0.3.7.
    for (ms, elapsed) in [(3000, 3545), (2700, 3800), (9099, 500)] {
        assert!(wait_for_segment(ms, elapsed, 3000));
    }
    assert!(!wait_for_segment(15_000, 30, 3000));
    assert!(!wait_for_segment(9000, 12_000, u64::MAX));
    assert!(!wait_for_segment(0, 0, 3000));
    assert!(!wait_for_segment(500, 300, 0));
    assert!(!wait_for_segment(3000, 2000, 500));
}

#[test]
fn cold_reader_preserves_space_in_memory_and_disk_rings() {
    let mut r = Reserve::new(None, 256, false);
    assert!(r.room_for_opening());
    r.start = (HOT - BLOCK) as u64;
    assert!(!r.room_for_opening());
    r.file = Some(file());
    assert!(r.room_for_opening());
    r.start += r.capacity;
    assert!(!r.room_for_opening());
    r.start = 100;
    r.floor = 1;
    assert!(!r.room_for_opening());
}

#[test]
fn segmented_head_tolerates_a_burst_gap_without_resetting_the_deadline() {
    // Two 9 s groups with independent PCR origins and a clipped packet
    // between them. Feed the actual DVR index in unaligned reads.
    let mut group = Vec::new();
    for frame in 0..=450 {
        let mut packet = video_packet(frame * 1800);
        if frame == 0 {
            packet[5] |= 0x80;
        }
        group.extend_from_slice(&packet);
    }
    for (gap, expected) in [(11_000, 11_000), (13_500, 12_000)] {
        let mut store = Reserve::new(None, 64, false);
        store.index = video_index();
        let mut started = None;
        for ms in (0..=28_000u64).step_by(20) {
            if ms == 0 || ms == gap {
                if ms != 0 {
                    store.append(&video_packet(0)[..71]);
                }
                for chunk in group.chunks(211) {
                    store.append(chunk);
                }
            }
            let media = store.opening_ms();
            if started.is_none() && !wait_for_segment(media, ms, 3000) {
                started = Some(ms);
            }
            if let Some(t) = started {
                // One picture must be available every 20 ms from frame one.
                assert!(media >= ms - t + 20);
            }
        }
        assert_eq!(started, Some(expected));
        assert!(store.opening_ms().abs_diff(18_000) <= 1);
    }
}
