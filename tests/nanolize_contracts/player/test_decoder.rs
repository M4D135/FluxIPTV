use dock_iptv_sdk::playback::{Action, Sample, Watch};
use Action::{Hold, Reopen, Resync};

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("frozen_video", frozen_video),
        ("late_frames", late_frames),
        ("new_freeze", new_freeze),
        ("duration_edges", duration_edges),
        ("stream_modes", stream_modes),
        ("audio_returns", audio_returns),
    ]
}

fn video(clock: u64) -> Sample {
    Sample {
        clock,
        position: 20_000 + clock,
        frames: 90,
        audio: 20 + clock / 20,
        lost: 13,
        duration: 180_000,
        live: false,
        playing: true,
        seekable: true,
    }
}

fn frozen_video() {
    let mut watch = Watch::default();
    assert_eq!(watch.resyncs, 0);
    for t in [0, 1_000, 2_999] {
        assert_eq!(watch.read(video(t)), Hold);
    }
    assert_eq!(watch.read(video(3_000)), Resync);
    assert_eq!(watch.resyncs, 1);

    let mut watch = Watch::default();
    for (clock, advance, audio, expected) in [
        (0, 0, 20, Hold),
        (2_000, 1_000, 20, Hold),
        (3_000, 1_999, 21, Hold),
        (3_001, 2_000, 21, Resync),
    ] {
        let sample = Sample {
            position: 20_000 + advance,
            audio,
            ..video(clock)
        };
        assert_eq!(watch.read(sample), expected, "clock {clock}");
    }
    assert_eq!(watch.resyncs, 1);
}

fn late_frames() {
    for (initial, clock, shown, lost, expected) in [
        (0, 3_000, 0, 9, Hold),
        (0, 3_000, 0, 10, Resync),
        (90, 3_000, 29, 9, Hold),
        (90, 3_000, 29, 10, Resync),
        (90, 3_000, 30, 10, Hold),
        (90, 3_099, 30, 11, Hold),
        (90, 3_100, 30, 11, Resync),
    ] {
        let mut watch = Watch::default();
        assert_eq!(
            watch.read(Sample {
                frames: initial,
                ..video(0)
            }),
            Hold
        );
        assert_eq!(
            watch.read(Sample {
                frames: initial + shown / 2,
                lost: 18,
                ..video(1_500)
            }),
            Hold
        );
        let sample = Sample {
            frames: initial + shown,
            lost: 13 + lost,
            ..video(clock)
        };
        assert_eq!(
            watch.read(sample),
            expected,
            "{clock} ms, +{shown} frames, +{lost} lost"
        );
        assert_eq!(watch.resyncs, u8::from(expected == Resync));
    }
}

fn new_freeze() {
    let mut watch = Watch::default();
    for t in [0, 1_000, 2_000, 3_000, 4_000, 5_000, 5_999, 6_000] {
        let sample = Sample {
            frames: 90 + t.min(3_000) / 40,
            ..video(t)
        };
        let expected = if t == 6_000 { Resync } else { Hold };
        assert_eq!(watch.read(sample), expected, "clock {t}");
    }
}

fn duration_edges() {
    for (duration, expected) in [
        (0, Resync),
        (27_999, Hold),
        (28_000, Hold),
        (28_001, Resync),
    ] {
        let mut watch = Watch::default();
        for t in [0, 1_500, 3_000] {
            let sample = Sample {
                duration,
                ..video(t)
            };
            assert_eq!(watch.read(sample), if t == 3_000 { expected } else { Hold });
        }
    }
    let mut watch = Watch::default();
    for t in (0..=12_000).step_by(1_000) {
        let sample = Sample {
            position: u64::MAX,
            duration: u64::MAX,
            ..video(t)
        };
        assert_eq!(watch.read(sample), Hold);
    }
}

fn stream_modes() {
    for (live, seekable, frames, expected) in [
        (true, false, 1, Reopen),
        (true, true, 90, Reopen),
        (false, false, 90, Hold),
        (false, true, 0, Hold),
        (true, true, 0, Hold),
    ] {
        let mut watch = Watch::default();
        for t in (0..=11_000).step_by(1_000).chain([11_999, 12_000]) {
            let sample = Sample {
                live,
                seekable,
                frames,
                duration: if live { 20_000 } else { 180_000 },
                ..video(t)
            };
            assert_eq!(
                watch.read(sample),
                if t == 12_000 { expected } else { Hold },
                "live {live}, seekable {seekable}, frames {frames}, clock {t}"
            );
        }
        assert_eq!(watch.resyncs, 0);
    }
}

fn audio_returns() {
    for (final_audio, expected) in [(20, Reopen), (21, Resync)] {
        let mut watch = Watch::default();
        for t in (0..=11_000).step_by(1_000).chain([11_999]) {
            assert_eq!(
                watch.read(Sample {
                    audio: 20,
                    ..video(t)
                }),
                Hold
            );
        }
        let last = Sample {
            audio: final_audio,
            ..video(12_000)
        };
        assert_eq!(watch.read(last), expected);
    }
}
