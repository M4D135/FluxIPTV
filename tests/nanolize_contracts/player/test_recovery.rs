use dock_iptv_sdk::playback::{Action, Sample, Watch};
use Action::{Hold, Reopen, Resync, Stop};

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("persistent_freeze", persistent_freeze),
        ("resync_spacing", resync_spacing),
        ("resync_limit", resync_limit),
        ("reopen_after_progress", reopen_after_progress),
    ]
}

fn movie(clock: u64) -> Sample {
    Sample {
        clock,
        position: 30_000 + clock,
        frames: 10,
        audio: clock / 20,
        lost: 0,
        duration: 600_000,
        live: false,
        playing: true,
        seekable: true,
    }
}

fn live(clock: u64, frames: u64) -> Sample {
    Sample {
        live: true,
        seekable: false,
        frames,
        duration: 0,
        ..movie(clock)
    }
}

fn persistent_freeze() {
    let mut watch = Watch::default();
    for t in (0..=51_000).step_by(500) {
        let expected = match t {
            3_000 => Resync,
            19_000 | 35_000 => Reopen,
            51_000 => Stop,
            _ => Hold,
        };
        assert_eq!(watch.read(movie(t)), expected, "clock {t}");
        assert_eq!(watch.resyncs, u8::from(t >= 3_000));
    }
}

fn first_resync() -> Watch {
    let mut watch = Watch::default();
    assert_eq!(watch.read(movie(0)), Hold);
    assert_eq!(watch.read(movie(1_500)), Hold);
    assert_eq!(watch.read(movie(3_000)), Resync);
    assert_eq!(watch.resyncs, 1);
    watch
}

fn resync_spacing() {
    for (interrupt, due) in [(None, 63_000), (Some(20_000), 80_000)] {
        let mut watch = first_resync();
        if let Some(t) = interrupt {
            watch.interrupt(t);
        }
        for t in [due - 3_001, due - 1_501, due - 1] {
            assert_eq!(watch.read(movie(t)), Hold, "clock {t}");
            assert_eq!(watch.resyncs, 1);
        }
        assert_eq!(watch.read(movie(due)), Resync);
        assert_eq!(watch.resyncs, 2);
    }
}

fn resync_limit() {
    let mut watch = first_resync();
    assert_eq!(watch.read(movie(60_000)), Hold);
    assert_eq!(watch.read(movie(61_500)), Hold);
    assert_eq!(watch.read(movie(63_000)), Resync);
    // The picture freezes at 130 s after over a minute of good video.
    for t in (67_000..=142_000).step_by(1_000) {
        let sample = Sample {
            frames: t.min(130_000) / 40,
            ..movie(t)
        };
        let expected = if t == 142_000 { Reopen } else { Hold };
        assert_eq!(watch.read(sample), expected, "clock {t}");
        assert_eq!(watch.resyncs, 2);
    }
}

fn reopen_after_progress() {
    // First new frame at 33 s. A half-second without progress breaks the run.
    for (last_frame, gap, expected) in [
        (62_999, 0, Stop),
        (63_000, 0, Reopen),
        (63_000, 499, Reopen),
        (63_000, 500, Stop),
    ] {
        let mut watch = Watch::default();
        for t in (0..=28_000).step_by(1_000) {
            let action = if t == 12_000 || t == 28_000 {
                Reopen
            } else {
                Hold
            };
            assert_eq!(watch.read(live(t, 10)), action, "clock {t}");
        }
        for t in (32_000..=62_000).step_by(1_000) {
            assert_eq!(watch.read(live(t, t / 1_000)), Hold);
            if t == 48_000 && gap > 0 {
                assert_eq!(watch.read(live(t + gap, 48)), Hold);
            }
        }
        assert_eq!(watch.read(live(last_frame, 63)), Hold);
        for t in (64_000..77_000).step_by(1_000) {
            assert_eq!(watch.read(live(t, 63)), Hold);
        }
        assert_eq!(
            watch.read(live(77_000, 63)),
            expected,
            "last frame {last_frame}, gap {gap}"
        );
        assert_eq!(watch.resyncs, 0);
        if expected == Reopen {
            for t in (78_000..=109_000).step_by(1_000) {
                let action = match t {
                    93_000 => Reopen,
                    109_000 => Stop,
                    _ => Hold,
                };
                assert_eq!(watch.read(live(t, 63)), action, "clock {t}");
            }
        }
    }
}
