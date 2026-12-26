use dock_iptv_sdk::playback::{Sample, Watch};
use std::fmt::Write;

pub fn scenarios() -> Vec<(&'static str, fn() -> String)> {
    vec![
        ("seek_after_stop", seek_after_stop),
        ("seek_with_sample_gap", seek_with_sample_gap),
        ("pause_during_recovery", pause_during_recovery),
        ("frame_before_reopen", frame_before_reopen),
        ("loss_in_three_windows", loss_in_three_windows),
        ("clock_at_maximum", clock_at_maximum),
    ]
}

fn movie(t: u64) -> Sample {
    Sample {
        clock: t,
        position: 50_000 + t,
        frames: 40,
        audio: 10 + t / 20,
        lost: 0,
        duration: 300_000,
        live: false,
        playing: true,
        seekable: true,
    }
}

fn record(text: &mut String, watch: &mut Watch, sample: Sample) {
    let action = watch.read(sample);
    writeln!(text, "{} {action:?} {}", sample.clock, watch.resyncs).unwrap();
}

fn seek_after_stop() -> String {
    let mut watch = Watch::default();
    let mut text = String::new();
    for t in (0..=62_000).step_by(1_000) {
        if t == 45_000 {
            watch.interrupt(t);
        }
        let position = if t < 45_000 { 80_000 } else { 10_000 };
        record(
            &mut text,
            &mut watch,
            Sample {
                position,
                ..movie(t)
            },
        );
    }
    text
}

fn seek_with_sample_gap() -> String {
    let mut watch = Watch::default();
    let mut text = String::new();
    for t in [0, 1_000, 2_000] {
        record(&mut text, &mut watch, movie(t));
    }
    watch.interrupt(2_500);
    for t in [6_500, 7_500, 8_500, 9_499, 9_500] {
        let sample = Sample {
            position: t - 6_500,
            frames: 1,
            ..movie(t)
        };
        record(&mut text, &mut watch, sample);
    }
    text
}

fn pause_during_recovery() -> String {
    let mut watch = Watch::default();
    let mut text = String::new();
    for t in (0..=79_000).step_by(1_000) {
        let sample = Sample {
            frames: 40 + (t.clamp(32_000, 66_000) - 32_000) / 40,
            live: true,
            seekable: false,
            playing: t != 50_000,
            ..movie(t)
        };
        record(&mut text, &mut watch, sample);
    }
    text
}

fn frame_before_reopen() -> String {
    let mut watch = Watch::default();
    let mut text = String::new();
    for t in (0..=11_000)
        .step_by(1_000)
        .chain([11_999, 12_000])
        .chain((13_000..=23_000).step_by(1_000))
        .chain([23_998, 23_999])
    {
        let sample = Sample {
            frames: if t < 11_999 { 40 } else { 41 },
            audio: 10,
            ..movie(t)
        };
        record(&mut text, &mut watch, sample);
    }
    text
}

fn loss_in_three_windows() -> String {
    let mut watch = Watch::default();
    let mut text = String::new();
    for (t, lost) in [
        (0, 3),
        (1_500, 7),
        (3_000, 12),
        (4_500, 16),
        (6_000, 21),
        (7_500, 25),
        (9_000, 31),
    ] {
        let sample = Sample {
            frames: 40 + t / 150,
            lost,
            ..movie(t)
        };
        record(&mut text, &mut watch, sample);
    }
    text
}

fn clock_at_maximum() -> String {
    let mut watch = Watch::default();
    let mut text = String::new();
    for t in (0..=12_000).step_by(1_000).chain([12_999, 13_000]) {
        let sample = Sample {
            clock: u64::MAX - 13_000 + t,
            ..movie(t)
        };
        record(&mut text, &mut watch, sample);
    }
    text
}
