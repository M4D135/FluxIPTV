use dock_iptv_sdk::playback::{Action, Sample, Watch};

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("repeated_interrupt", repeated_interrupt),
        ("discontinuities", discontinuities),
        ("continuous_limits", continuous_limits),
        ("pause_and_end", pause_and_end),
    ]
}

fn playing(clock: u64) -> Sample {
    Sample {
        clock,
        position: clock,
        frames: 40,
        audio: clock / 20,
        lost: 8,
        duration: 120_000,
        live: false,
        playing: true,
        seekable: true,
    }
}

// The first four seconds are ignored. A fresh three-second freeze follows.
fn after_interrupt(watch: &mut Watch, start: Sample) {
    for delta in [
        1_000, 2_000, 3_000, 3_999, 4_000, 5_000, 6_000, 6_999, 7_000,
    ] {
        let next = Sample {
            clock: start.clock + delta,
            position: start.position + delta,
            audio: start.audio + delta / 20,
            ..start
        };
        let expected = if delta == 7_000 {
            Action::Resync
        } else {
            Action::Hold
        };
        assert_eq!(watch.read(next), expected, "{delta} ms after {start:?}");
    }
    assert_eq!(watch.resyncs, 1);
}

fn repeated_interrupt() {
    let mut watch = Watch::default();
    for t in [0, 1_000, 2_000] {
        assert_eq!(watch.read(playing(t)), Action::Hold);
    }
    watch.interrupt(2_500);
    for t in [3_000, 4_000, 5_000] {
        assert_eq!(watch.read(playing(t)), Action::Hold);
    }
    watch.interrupt(5_500);
    after_interrupt(&mut watch, playing(5_500));
}

fn discontinuities() {
    let next = playing(11_000);
    for sample in [
        Sample {
            clock: 9_999,
            ..next
        },
        Sample {
            clock: 10_000,
            ..next
        },
        Sample {
            clock: 12_001,
            ..next
        },
        Sample {
            position: 9_999,
            ..next
        },
        Sample {
            position: 13_001,
            ..next
        },
        Sample { frames: 39, ..next },
        Sample { audio: 499, ..next },
        Sample { lost: 7, ..next },
    ] {
        let mut watch = Watch::default();
        assert_eq!(watch.read(playing(10_000)), Action::Hold);
        assert_eq!(watch.read(sample), Action::Hold);
        after_interrupt(&mut watch, sample);
    }
}

fn continuous_limits() {
    let mut watch = Watch::default();
    assert_eq!(watch.read(playing(10_000)), Action::Hold);
    let step = Sample {
        position: 13_000,
        ..playing(12_000)
    };
    assert_eq!(watch.read(step), Action::Hold);
    assert_eq!(watch.read(playing(13_000)), Action::Resync);
    assert_eq!(watch.resyncs, 1);
}

fn pause_and_end() {
    for interrupted in [
        Sample {
            playing: false,
            ..playing(3_000)
        },
        Sample {
            duration: 8_000,
            ..playing(3_000)
        },
    ] {
        let mut watch = Watch::default();
        for t in [0, 1_000, 2_000] {
            assert_eq!(watch.read(playing(t)), Action::Hold);
        }
        assert_eq!(watch.read(interrupted), Action::Hold);
        for t in [4_000, 5_000, 6_000, 6_999] {
            assert_eq!(watch.read(playing(t)), Action::Hold);
        }
        assert_eq!(watch.read(playing(7_000)), Action::Resync);
        assert_eq!(watch.resyncs, 1);
    }
}
