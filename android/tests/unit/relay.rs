use super::*;
#[test]
fn http_ranges_must_match_the_requested_bytes_exactly() {
    assert_eq!(bounds("bytes 5-8/20", 5, 8), Ok((20, 4)));
    assert_eq!(bounds("BYTES 5-7/20", 5, 8), Ok((20, 3)));
    for raw in [
        "",
        "bytes 0-3/20",
        "bytes */20",
        "bytes 5-8/*",
        "bytes 5-9/20",
        "bytes 5-4/20",
        "bytes 5-8/8",
        "bytes +5-8/9",
        "bytes 5-8/20,30",
        "bytes 5-8/18446744073709551615",
        "bytes 5-18446744073709551615/0",
    ] {
        assert!(bounds(raw, 5, 8).is_err());
    }
}
#[test]
fn only_progressive_movies_and_episodes_use_a_descriptor() {
    let mut it = Item {
        url: "https://media.example/vid.MP4?stream=x".into(),
        kind: Kind::Movie,
        ..Default::default()
    };
    assert!(candidate(&it));
    it.kind = Kind::Episode;
    assert!(candidate(&it));
    it.kind = Kind::Live;
    assert!(!candidate(&it));
    it.kind = Kind::Movie;
    for raw in [
        "file:///tmp/a.mp4",
        "https://media.example/a.m3u8",
        "https://media.example/list?file=a.mp4",
        "https://u@media.example/a.mkv",
    ] {
        it.url = raw.into();
        assert!(!candidate(&it));
    }
    for raw in [
        "https://appassets.androidplatform.net/a.mp4",
        "http://host.flux-media.invalid/a.mp4",
    ] {
        assert!(!destination(&http(raw).unwrap()));
    }
}
struct Mock {
    calls: Vec<(u64, u64)>,
    fail: u8,
}
impl Source for Mock {
    fn request(
        &mut self,
        offset: u64,
        last: u64,
        tag: Option<&str>,
        closed: &AtomicBool,
    ) -> Result<Part> {
        self.calls.push((offset, last));
        let first = self.calls.len() == 1;
        if !first {
            assert_eq!(tag, Some("version1"));
        }
        let length = 32 + u64::from(!first && self.fail == 2);
        let tag = if !first && self.fail == 1 {
            "version2"
        } else {
            "version1"
        };
        let size = if !first && self.fail == 3 { 0 } else { 8 };
        let bytes = (offset..(offset + size).min(last + 1).min(length))
            .map(|n| n as u8)
            .collect();
        if !first && self.fail == 4 {
            closed.store(true, Ordering::Release);
        }
        Ok(Part {
            bytes,
            length,
            tag: Some(tag.into()),
        })
    }
}
fn fixture(fail: u8, flag: &AtomicBool) -> Window<Mock> {
    Window::open(
        Mock {
            calls: Vec::new(),
            fail,
        },
        flag,
    )
    .unwrap()
}
#[test]
fn callback_reuses_cache_and_serves_forward_backward_and_short_last_page() {
    let flag = AtomicBool::new(false);
    let mut r = fixture(0, &flag);
    assert_eq!(r.read_at(1, 5, &flag).unwrap(), [1, 2, 3, 4, 5]);
    assert_eq!(r.source.calls.len(), 1);
    assert_eq!(r.read_at(6, 6, &flag).unwrap(), [6, 7, 8, 9, 10, 11]);
    assert_eq!(r.source.calls[1], (8, 31));
    assert_eq!(r.read_at(30, 8, &flag).unwrap(), [30, 31]);
    assert_eq!(r.read_at(0, 8, &flag).unwrap(), [0, 1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(r.read_at(32, 128, &flag).unwrap(), Vec::<u8>::new());
    assert_eq!(r.read_at(u64::MAX, 0, &flag).unwrap(), Vec::<u8>::new());
    assert!(r.read_at(0, WINDOW as usize + 1, &flag).is_err());
    flag.store(true, Ordering::Release);
    assert_eq!(r.read_at(1, 5, &flag), Err(REVOKED));
}
#[test]
fn callback_rejects_mixed_versions_lengths_truncation_and_closure_during_a_request() {
    for fail in 1..=4 {
        let flag = AtomicBool::new(false);
        let mut r = fixture(fail, &flag);
        assert!(r.read_at(6, 6, &flag).is_err());
    }
}
