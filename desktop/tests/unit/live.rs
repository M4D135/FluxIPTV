use super::*;
const A: &[u8] = include_bytes!("../data/direct-0.mpegts");
const B: &[u8] = include_bytes!("../data/direct-1.mpegts");
const C: &[u8] = include_bytes!("../data/direct-2.mpegts");
fn populated(bytes: &[u8]) -> Feed {
    let shared = Arc::new(Shared::new(Mode::QuarterHour));
    Splitter::default().append(bytes, |p| shared.queue.lock().unwrap().history.push(p));
    Feed {
        shared,
        _cancel: None,
        cushion: Duration::ZERO,
    }
}
#[test]
fn one_feed_can_pause_seek_and_catch_up_without_a_second_source() {
    let feed = populated(&[A, B, C].concat());
    let first = feed.reader(None);
    let at = feed.reader(Some(3000));
    let live = feed.reader(Some(u64::MAX));
    assert_eq!((at.start, live.start), (2000, 4000));
    feed.shared.finish();
    for (reader, expected) in [
        (&first, [A, B, C].concat()),
        (&at, [&B[N..], C].concat()),
        (&live, C[N..].to_vec()),
    ] {
        let mut got = vec![];
        let mut scratch = [0u8; 123];
        loop {
            let count = reader.read(&mut scratch);
            if count == 0 {
                break;
            }
            got.extend_from_slice(&scratch[..count]);
        }
        assert_eq!(got.len(), expected.len());
        assert!(got == expected);
    }
}
#[test]
fn stop_unblocks_while_waiting_for_a_packet() {
    let feed = populated(&[]);
    let reader = feed.reader(None);
    let cloned = reader.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || tx.send(cloned.read(&mut [0; N])).unwrap());
    std::thread::sleep(Duration::from_millis(25));
    reader.cancel();
    assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), 0);
}
#[test]
fn only_http_ts_live_enters_the_history() {
    for addr in ["https://example.test/1.ts?x=3", "http://example.test/TV.TS"] {
        assert!(Mode::QuarterHour.accepts(addr));
        assert!(!Mode::Off.accepts(addr));
    }
    for addr in [
        "https://example.test/1.m3u8?x=.ts",
        "file:///tmp/1.ts",
        "bad.ts",
        "ftp://example.test/a.ts",
    ] {
        assert!(!Mode::Extended.accepts(addr));
    }
}
#[test]
fn reconnect_drops_exact_overlap_and_refuses_stuffing() {
    let feed = populated(A);
    let mut seam = Seam::new(&feed.shared.queue.lock().unwrap().history);
    let mut out = vec![];
    Splitter::default().append(&[A, B].concat(), |p| {
        if seam.accept(&p) {
            out.extend(p)
        }
    });
    assert!(out == B);
    let mut null = [0xff; N];
    null[..4].copy_from_slice(&[0x47, 0x1f, 0xff, 0x10]);
    let filler = populated(&null.repeat(20));
    assert!(Seam::new(&filler.shared.queue.lock().unwrap().history).expired());
}
#[test]
fn reconnect_finds_a_signature_after_a_repeated_prefix() {
    let p = *populated(A)
        .shared
        .queue
        .lock()
        .unwrap()
        .history
        .packet(3)
        .unwrap();
    let mut tail = vec![p; 16];
    tail[15][187] ^= 1;
    let feed = populated(&tail.concat());
    let mut seam = Seam::new(&feed.shared.queue.lock().unwrap().history);
    assert!(!seam.accept(&p));
    for part in tail {
        assert!(!seam.accept(&part));
    }
    assert!(seam.accept(&p));
}
