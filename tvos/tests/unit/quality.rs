use super::*;
fn loss(g: &mut FilterGuard, i: u64) -> bool {
    g.should_disable(true, i * 500, i * 500, i * 8, i * 3)
}

#[test]
fn hd_changes_monitoring_only() {
    let hd = Profile::new(true, false, 0);
    assert_eq!(
        hd,
        Profile {
            monitor_hd: true,
            ..Default::default()
        }
    );
    assert_eq!(Profile::new(false, false, 0), Profile::default());
    for monitor in [true, false] {
        assert_eq!(Profile::new(monitor, true, -50).audio_delay_us, -50000);
        assert_eq!(
            Profile::new(monitor, true, i32::MAX).audio_delay_us,
            3000000
        );
    }
}

#[test]
fn only_two_bad_windows_after_warmup() {
    let mut g = FilterGuard::default();
    for i in 0..14 {
        assert!(!loss(&mut g, i));
    }
    assert!(loss(&mut g, 14));
}

#[test]
fn isolated_burst_then_ordinary_playback() {
    let mut g = FilterGuard::default();
    for i in 0..=10 {
        assert!(!loss(&mut g, i));
    }
    for i in 11..=14 {
        assert!(!g.should_disable(true, i * 500, i * 500, i * 12, 30));
    }
    for i in 15..=18 {
        assert!(!g.should_disable(true, i * 500, i * 500, i * 12, 30 + 5 * (i - 14)));
    }
}

#[test]
fn pause_seek_clock_jump_and_counter_resets_restart_warmup() {
    for event in 0..7 {
        let mut g = FilterGuard::default();
        for i in 0..=10 {
            assert!(!loss(&mut g, i));
        }
        match event {
            0 => g.interrupt(), // explicit seek
            1 => assert!(!g.should_disable(false, 5500, 5500, 88, 33)),
            2 => assert!(!g.should_disable(true, 5500, 5500, 2, 33)),
            3 => assert!(!g.should_disable(true, 5500, 5500, 88, 1)),
            4 => assert!(!g.should_disable(true, 5500, 19000, 88, 33)),
            5 => assert!(!g.should_disable(true, 5500, 100, 88, 33)),
            _ => assert!(!g.should_disable(true, 9500, 9500, 88, 33)),
        }
        for i in 12..=23 {
            assert!(!loss(&mut g, i), "event {event}");
        }
    }
}

#[test]
fn frozen_clock_below_threshold_and_startup_drops_are_ignored() {
    for mode in 0..3 {
        let mut g = FilterGuard::default();
        for i in 0..50 {
            let (pos, shown, lost) = match mode {
                0 => (0, 0, i * 20),
                1 => (i * 500, i * 10, i * 2),
                _ => (i * 500, i * 10, i.min(6) * 50),
            };
            assert!(!g.should_disable(true, i * 500, pos, shown, lost));
        }
    }
}
#[test]
fn software_retry_requires_persistent_loss_and_a_safe_size() {
    let mut g = FilterGuard::default();
    for i in 0..6 {
        assert!(!g.hardware_starved(true, i * 500, i * 500, i * 6, i * 2));
    }
    assert!(g.hardware_starved(true, 3000, 3000, 36, 12));
    assert!(!g.hardware_starved(false, 3500, 3500, 42, 14));
    for n in 8..=24 {
        assert!(!g.hardware_starved(true, n * 500, n * 500, n * 6, 14));
    }
    assert!(software_candidate(160., 90., true));
    assert!(software_candidate(720., 1280., true));
    assert!(!software_candidate(1920., 1080., true));
    assert!(software_candidate(1920., 1080., false));
    assert!(!software_candidate(3840., 2160., false));
    assert!(!software_candidate(0., 0., false));
}

#[test]
fn picture_timestamps_in_either_direction_require_three_consecutive_mismatches() {
    let mut watch = PictureWatch::default();
    for t in [10, 510] {
        assert!(!watch.stamp(t, 10., 22.));
    }
    watch.interrupt();
    for t in [1010, 1510] {
        assert!(!watch.stamp(t, 10., 1.));
    }
    assert!(watch.stamp(2010, 10., 1.));
    for t in [3200, 3700, 4200] {
        assert!(!watch.stamp(t, 10., 22.));
    }
    for t in [63000, 63500] {
        assert!(!watch.stamp(t, 10., 22.));
    }
    assert!(watch.stamp(64000, 10., 22.));
    for t in [130000, 130500, 131000] {
        assert!(!watch.stamp(t, 10., 22.));
    }
}
#[test]
fn vlc_uses_late_pictures_and_audio_not_just_missing_frames() {
    let sample = |n: u64| Picture {
        ms: n * 500,
        position: n * 500,
        audio: n * 20,
        shown: n * 10,
        late: n * 6,
        dropped: n,
    };
    let mut watch = PictureWatch::default();
    for i in 1..5 {
        assert!(!watch.observe(sample(i)));
    }
    assert!(watch.observe(sample(5)));
    for i in 6..20 {
        assert!(!watch.observe(sample(i)));
    }
    let mut watch = PictureWatch::default();
    for i in 1..12 {
        assert!(!watch.observe(Picture {
            audio: 4,
            ..sample(i)
        }));
    }
    for i in [31, 32, 33, 66, 67, 68] {
        assert!(!watch.observe(sample(i)));
    }
}
