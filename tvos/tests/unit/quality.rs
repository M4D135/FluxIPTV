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

#[test]
fn hd_movies_keep_native_decoder_priority_even_after_a_seek() {
    for resume in [0., 0.5, 7200.] {
        let hd = Decoder::opening(true, true, false, resume);
        assert_eq!(hd, Decoder::Native);
        assert_eq!(hd.options(), [":avcodec-hw=any"]);
        for live in [true, false] {
            assert_eq!(
                Decoder::opening(false, true, live, resume).options(),
                [":avcodec-hw=none", ":codec=avcodec,all"]
            );
        }
    }
    for (hd, live) in [(true, true), (true, false), (false, true), (false, false)] {
        assert_eq!(Decoder::select(true, hd, live), Decoder::Native);
        assert_eq!(Decoder::select(false, hd, live), Decoder::Software);
    }
    assert_eq!(
        Decoder::opening(true, false, false, 120.).options(),
        [":avcodec-hw=any", ":codec=avcodec,all"]
    );
}

#[test]
fn only_hd_hardware_vod_defers_the_first_play() {
    assert!(defer_vlc_start(true, false, true));
    for (hd, live) in [(false, true), (true, true), (false, false)] {
        assert!(!defer_vlc_start(hd, live, true));
    }
    assert!(!defer_vlc_start(true, false, false));
}

#[test]
fn prime_audio_only_for_cold_hardware_hd_vod() {
    assert!(prime_audio_at_decoder_start(true, false, true, 0.));
    assert!(!prime_audio_at_decoder_start(false, false, true, 0.)); // 4K
    assert!(!prime_audio_at_decoder_start(true, true, true, 0.)); // live
    assert!(!prime_audio_at_decoder_start(true, false, false, 0.)); // software
    assert!(!prime_audio_at_decoder_start(true, false, true, 5.)); // resume
    assert!(!prime_audio_at_decoder_start(true, false, true, 0.001));
    assert!(!prime_audio_at_decoder_start(true, false, true, f64::NAN));
}

#[test]
fn vlc_waits_for_an_attached_video_surface_of_usable_size() {
    use std::time::Duration;
    let age = Duration::from_millis(1200);
    assert!(!vlc_surface_ready(
        Duration::from_millis(1199),
        true,
        1920.,
        1080.
    ));
    assert!(!vlc_surface_ready(age, false, 1920., 1080.));
    assert!(!vlc_surface_ready(age, true, 31., 1080.));
    assert!(!vlc_surface_ready(age, true, 1920., 0.));
    assert!(vlc_surface_ready(age, true, 32., 32.));
    assert!(vlc_surface_ready(age, true, 1920., 1080.));
}

#[test]
fn vlc_clock_holds_overshoot_then_adopts_snap() {
    let mut c = VlcClock::default();
    assert_eq!(c.observe(Some(1743), 50, 198, 1000, true), Some(1743));
    assert_eq!(c.observe(Some(2707), 50, 198, 1150, true), Some(1743));
    assert!(c.held());
    assert_eq!(c.observe(Some(2000), 66, 210, 1217, true), Some(2000));
    assert!(!c.held());
}

#[test]
fn vlc_clock_holds_backward_snap_while_counters_advance() {
    let mut c = VlcClock::default();
    assert_eq!(c.observe(Some(1343), 34, 138, 1000, true), Some(1343));
    assert_eq!(c.observe(Some(1000), 41, 151, 1081, true), Some(1343));
    assert_eq!(c.observe(Some(1209), 41, 151, 1200, true), Some(1343));
    assert_eq!(c.observe(Some(2000), 56, 187, 1300, true), Some(2000));
}

#[test]
fn vlc_clock_expires_persistent_backward_correction() {
    let mut c = VlcClock::default();
    assert_eq!(c.observe(Some(2000), 10, 10, 0, true), Some(2000));
    assert_eq!(c.observe(Some(1000), 20, 20, 100, true), Some(2000));
    assert_eq!(c.observe(Some(1000), 20, 20, 400, true), Some(2000));
    assert_eq!(c.observe(Some(1000), 20, 20, 1100, true), Some(1000));
}

#[test]
fn vlc_clock_honours_discontinuity_and_pause_freeze() {
    let mut c = VlcClock::default();
    assert_eq!(c.observe(Some(5000), 10, 10, 0, true), Some(5000));
    assert_eq!(c.observe(Some(5100), 10, 10, 100, false), Some(5000));
    c.reset();
    assert_eq!(c.observe(Some(1000), 10, 10, 200, true), Some(1000));
}

#[test]
fn vlc_clock_adopts_forward_with_progress_but_rejects_small_reversals() {
    let mut c = VlcClock::default();
    assert_eq!(c.observe(Some(1140), 30, 83, 0, true), Some(1140));
    assert_eq!(c.observe(Some(1822), 86, 144, 100, true), Some(1822));
    assert_eq!(c.observe(Some(2000), 86, 144, 200, true), Some(2000));
    assert_eq!(c.observe(Some(1950), 86, 144, 300, true), Some(2000));
    assert_eq!(c.observe(None, 86, 144, 400, true), Some(2000));
}

#[test]
fn vlc_clock_guard_and_auto_resync_are_narrow() {
    assert!(vlc_clock_guard(true, true, false, false));
    for args in [
        (false, true, false, false),
        (true, false, false, false),
        (true, true, true, false),
        (true, true, false, true),
    ] {
        assert!(!vlc_clock_guard(args.0, args.1, args.2, args.3));
    }
    assert!(!auto_resync_allowed(1999, false));
    assert!(!auto_resync_allowed(3000, true));
    assert!(auto_resync_allowed(2000, false));
}
#[test]
fn vlc_clock_accepts_a_sparse_update_even_when_stats_are_batched() {
    let mut c = VlcClock::default();
    assert_eq!(c.observe(Some(1000), 20, 45, 50, true), Some(1000));
    assert_eq!(c.observe(Some(1000), 20, 45, 750, true), Some(1000));
    assert_eq!(c.observe(Some(2000), 20, 45, 1050, true), Some(2000));
    assert!(!c.held());
}

#[test]
fn vlc_clock_resets_on_changed_counters_and_explicit_rewind() {
    let mut c = VlcClock::default();
    assert_eq!(c.observe(None, 0, 0, 0, true), None);
    assert_eq!(c.observe(Some(4500), 50, 90, 100, true), Some(4500));
    assert_eq!(c.observe(Some(4000), 55, 96, 600, true), Some(4500));
    assert!(c.held());
    assert_eq!(c.observe(Some(200), 1, 1, 1100, true), Some(200));
    assert!(!c.held());
    c.reset();
    assert_eq!(c.position(), None);
    assert_eq!(c.observe(Some(0), 1, 1, 1101, false), Some(0));
}

#[test]
fn invalid_vlc_startup_clock_cannot_wrap_to_a_scene_in_the_film() {
    for invalid in [-1, i64::MIN, 4_643_000_109_586_448, i64::MAX] {
        assert_eq!(vlc_millis(invalid, 0), None);
    }
    assert_eq!(vlc_millis(65_001, 60_000), None);
    assert_eq!(vlc_millis(65_000, 60_000), Some(65_000));
    for valid in [0, 250, 7_200_000, i32::MAX as i64] {
        assert_eq!(vlc_millis(valid, 0), Some(valid as u64));
    }
}

#[test]
fn repeated_presses_accumulate_until_the_clock_acknowledges_the_target() {
    let mut intent = SeekIntent::default();
    intent.requested(122., 100);
    assert_eq!(intent.effective(2., 110) + 120., 242.);
    intent.requested(242., 110);
    intent.observe(122., 220);
    assert_eq!(intent.effective(122., 230), 242.);
    intent.observe(242.1, 330);
    assert_eq!(intent.effective(245., 350), 245.);
    intent.requested(124., 400);
    assert_eq!(intent.effective(10., 4401), 10.);
    intent.requested(241., 5000);
    intent.observe(241.5, 5500);
    assert_eq!(intent.effective(242., 6000), 242.);
}

#[test]
fn restart_needs_a_fresh_vlc_picture_and_a_matching_time_and_retries_only_once() {
    use ResumeDecision::*;
    assert_eq!(resume_decision(0., 900, true, false, false), Wait);
    assert_eq!(resume_decision(0., 100, true, true, false), Wait);
    assert_eq!(resume_decision(0., 200, true, true, false), Release);
    assert_eq!(resume_decision(0., 30, false, false, false), Release);
    for error in [f64::NAN, -345., 345.] {
        assert_eq!(resume_decision(error, 1900, true, true, false), Wait);
        assert_eq!(resume_decision(error, 2100, true, true, false), Retry);
        assert_eq!(resume_decision(error, 2100, true, true, true), Wait);
        assert_eq!(resume_decision(error, 5000, true, true, true), Fail);
    }
}

#[test]
fn matching_media_cursor_cannot_release_an_unrelated_picture() {
    let mut frame = OpeningPicture::default();
    for stamp in [None, Some(0.), Some(30.), Some(2100.), Some(f64::NAN), None] {
        assert!(!frame.native(1200., stamp));
    }
    assert!(frame.native(1200., Some(1199.96)));
    assert!(frame.native(1200., None));
    assert!(!frame.native(1200., Some(16.)));
    assert!(!frame.native(1200., None));
    assert!(!OpeningPicture::default().native(0.1, Some(-0.2)));
}

#[test]
fn vlc_keeps_the_cover_until_a_post_seek_picture_is_shown() {
    let mut frame = OpeningPicture::default();
    assert!(!frame.vlc(false, 40, 35, false));
    assert!(!frame.vlc(true, 43, 35, false));
    assert!(!frame.vlc(true, 43, 35, false));
    assert!(frame.vlc(true, 44, 35, false));
    assert!(!frame.vlc(false, 48, 35, false));
    assert!(!frame.vlc(true, 51, 35, false));
    assert!(!frame.vlc(true, 80, 80, true));
    assert!(frame.vlc(true, 81, 80, true));
}

#[test]
fn movie_edits_use_the_original_duration_tolerance() {
    for (duration, tolerance) in [(90., 2.), (7200., 7.2), (45000., 10.)] {
        assert!(compatible_duration(duration, duration + tolerance - 0.01));
        assert!(!compatible_duration(duration, duration - tolerance - 0.01));
    }
    assert!(compatible_duration(7202., 7200.));
    assert!(!compatible_duration(7200., 8100.));
    assert!(!compatible_duration(f64::NAN, 7200.));
    assert!(!compatible_duration(7200., f64::INFINITY));
    assert!(!compatible_duration(0., 2.));
}

#[test]
fn enhancement_is_limited_to_small_sdr_sources_and_respects_the_device() {
    assert_eq!(enhanced_size(640., 360., 30., true), Some((1280, 720)));
    assert_eq!(enhanced_size(1280., 720., 24., true), None);
    assert_eq!(enhanced_size(1280., 720., 24., false), Some((1920, 1080)));
    assert_eq!(enhanced_size(853., 480., 29.97, true), Some((1280, 720)));
    assert_eq!(enhanced_size(640., 360., 60., false), None);
    assert_eq!(enhanced_size(f64::NAN, 360., 24., false), None);
    assert_eq!(enhanced_size(1920., 1080., 25., false), None);
    let codec = |v: &[u8; 4], p| vlc_standard_range(u32::from_le_bytes(*v), p);
    assert!(codec(b"H264", 100));
    assert!(codec(b"hevc", 1));
    assert!(!codec(b"hevc", 2));
    assert!(!codec(b"vp09", 0));
}

#[test]
fn vod_resume_uses_stream_negotiation_and_preserves_live_and_software_policy() {
    assert_eq!(
        Decoder::opening(true, false, false, 5.),
        Decoder::AvcodecAuto
    );
    assert_eq!(Decoder::opening(true, false, false, 0.), Decoder::Native);
    assert_eq!(
        Decoder::opening(true, false, false, f64::NAN),
        Decoder::Native
    );
    assert_eq!(Decoder::opening(true, false, true, 5.), Decoder::Native);
    assert_eq!(Decoder::opening(false, false, false, 5.), Decoder::Software);
}

#[test]
fn cadence_probe_is_limited_to_direct_movies() {
    for ext in ["MKV", "mp4", "m4v", "Mov"] {
        assert!(inspect_cadence(ext));
    }
    for ext in ["", "m3u8", "mpd", "ts", "php", "mp4.ts"] {
        assert!(!inspect_cadence(ext));
    }
}

#[test]
fn declared_display_rates_keep_integer_and_fractional_families_separate() {
    assert_eq!(display_rate(1_000_000, 33_333, 0), Some(30.));
    assert_eq!(display_rate(1_000_000, 41_708, 0), Some(24000. / 1001.));
    for n in [24, 30, 50, 60] {
        assert_eq!(display_rate(n, 1, 0), Some(n as f32));
    }
    assert_eq!(display_rate(25, 1, 0), Some(50.));
    for n in [24_000, 30_000, 60_000] {
        assert_eq!(display_rate(n, 1001, 0), Some(n as f32 / 1001.));
    }
    for (n, d) in [(0, 1), (24, 0), (22, 1), (121, 2), (u32::MAX, 1)] {
        assert_eq!(display_rate(n, d, 0), None);
    }
}

#[test]
fn cadence_read_has_a_deadline_and_only_uses_completed_metadata() {
    use std::time::Duration;
    let before = Duration::from_millis(2499);
    let deadline = Duration::from_millis(2500);
    for status in [0, 1] {
        assert_eq!(CadenceRead::from_vlc(status, before), CadenceRead::Pending);
        assert_eq!(CadenceRead::from_vlc(status, deadline), CadenceRead::Cancel);
    }
    for status in [2, 3, 4, 5, 7, u32::MAX] {
        assert_eq!(
            CadenceRead::from_vlc(status, before),
            CadenceRead::Unavailable
        );
    }
    assert_eq!(CadenceRead::from_vlc(6, deadline), CadenceRead::Ready);
}

#[test]
fn preflight_full_rate_video_even_on_a_fifty_hertz_window() {
    assert_eq!(display_rate(25, 1, 50), None);
    assert_eq!(display_rate(50_000, 1_000, 50), Some(50.));
    for rate in [25, 50] {
        assert_eq!(display_rate(rate, 1, 60), Some(50.));
    }
    assert_eq!(display_rate(1_000_000, 33_333, 50), Some(30.));
    assert_eq!(display_rate(60_000, 1001, 60), Some(60_000. / 1001.));
}

#[test]
fn presentation_drops_stay_distinct_and_survive_layer_changes() {
    let mut watch = RenderWatch::default();
    assert_eq!(watch.dropped(), None);
    assert!(!watch.observe(true, 500, 300, 10, 11));
    assert_eq!(watch.dropped(), None);
    assert!(!watch.observe(true, 1000, 900, 45, 0));
    assert_eq!(watch.dropped(), Some(0));
    assert!(!watch.observe(false, 1500, 1300, 70, 5));
    assert!(!watch.observe(false, 2000, 1800, 5, 1));
    assert_eq!(watch.dropped(), Some(6));
    watch.replace_layer();
    assert_eq!(watch.dropped(), None);
    watch.replace_layer();
    assert!(!watch.observe(false, 3000, 2800, 90, 8));
    assert_eq!(watch.dropped(), Some(14));
}

#[test]
fn presentation_guard_requires_persistent_loss_while_filtering() {
    for active in [true, false] {
        let mut watch = RenderWatch::default();
        for t in 1..=8 {
            assert_eq!(
                watch.observe(active, t * 1000, t * 1000, t * 25, t * 6),
                active && t == 8
            );
        }
        watch.interrupt();
        assert!(!watch.observe(true, 9000, 9000, 225, 54));
    }
}

fn pressure(i: u64) -> DecodeSample {
    DecodeSample {
        time: i * 1000,
        decoded: 50 * i,
        lost: i * 15,
        audio: i * 32,
    }
}

#[test]
fn pressure_needs_two_bad_windows_and_advancing_audio() {
    let mut watch = DecodePressure::default();
    for i in 0..=4 {
        assert_eq!(watch.overloaded(true, pressure(i)), i == 4);
    }
    for i in 5..=12 {
        assert!(!watch.overloaded(
            true,
            DecodeSample {
                audio: 128,
                ..pressure(i)
            }
        ));
    }
}

#[test]
fn discontinuities_and_transient_loss_do_not_imply_decode_pressure() {
    for change in 0..7 {
        let mut watch = DecodePressure::default();
        for i in 0..=4 {
            let mut s = pressure(i);
            match change {
                0 if i == 3 => s.time = 1,
                1 if i == 3 => s.lost = 0,
                2 if i == 3 => s.audio = 0,
                3 if i == 3 => s.decoded = 0,
                4 if i > 2 => s.lost = 31,
                5 if i == 4 => s.time = 9000,
                _ => {}
            }
            assert!(!watch.overloaded(change != 6 || i != 3, s));
        }
    }
}

#[test]
fn live_opening_only_counts_continuous_playback_without_a_picture() {
    let mut watch = LiveOpening::default();
    for i in 0..=6 {
        assert_eq!(watch.no_picture(i * 500, 77. + i as f64 / 2., true), i == 6);
    }
    for (at, value, playing) in [
        (3500, 81., false),
        (4000, 0., true),
        (4500, 100., true),
        (5000, 100., true),
        (5500, 99., true),
        (6000, f64::NAN, true),
        (9000, 101., true),
    ] {
        assert!(!watch.no_picture(at, value, playing));
    }
}

#[test]
fn live_ts_clock_probe_is_independent_of_catalogue_loading_time() {
    assert!(prepare_live_transport(false, true));
    assert!(!prepare_live_transport(true, true));
    assert!(!prepare_live_transport(false, false));
    assert!(!prepare_live_transport(true, false));
    for age in [0, 1199, 1200, 3500, 100000] {
        assert_eq!(
            vlc_surface_ready(std::time::Duration::from_millis(age), true, 1920., 1080.),
            age >= 1200
        );
    }
}

#[test]
fn hevc_warning_waits_for_confirmed_pressure_and_free_screen_then_expires_once() {
    let mut warning = LiveWarning::default();
    assert!(!warning.visible(0, false, true));
    assert!(!warning.visible(5000, true, false));
    assert!(warning.visible(15000, true, true));
    assert!(!warning.visible(16000, true, false));
    assert!(warning.visible(22999, true, true));
    assert!(!warning.visible(23000, true, true));
    assert!(!warning.visible(52000, true, true));
}

#[test]
fn live_margin_ignores_noise_resets_and_counter_replays() {
    let mut m = LiveMargin::default();
    assert_eq!(m.observe(19, 2), None);
    assert_eq!(m.observe(20, 2), Some(4));
    assert_eq!(m.observe(20, 2), None);
    assert_eq!(m.observe(50, 3), None);
    assert_eq!(m.observe(1, 0), None);
    assert_eq!(m.observe(30, 0), None);
    assert_eq!(m.observe(55, 2), Some(8));
    assert_eq!(m.observe(80, 4), Some(12));
    assert_eq!(m.observe(110, 18), None);
}

#[test]
fn live_margin_primes_once_and_stays_below_a_frame() {
    let mut m = LiveMargin::default();
    assert_eq!(m.prime(), Some(8));
    assert_eq!(m.prime(), None);
    assert_eq!(m.observe(20, 1), None);
    assert_eq!(m.observe(39, 3), None);
    assert_eq!(m.observe(40, 3), Some(12));
    assert_eq!(m.observe(60, 12), None);
    assert_eq!(m.observe(1, 0), None);
    assert_eq!(m.prime(), None);
    assert_eq!(m.observe(30, 8), None);
}

#[test]
fn live_margin_rearmed_on_existing_layer_counts_only_new_skips() {
    let mut m = LiveMargin::default();
    assert_eq!(m.prime(), Some(8));
    assert_eq!(m.observe(1500, 40), None);
    assert_eq!(m.observe(1530, 41), None);
    assert_eq!(m.observe(1550, 43), Some(12));
}

#[test]
fn live_margin_rejects_bad_samples_before_and_after_first_valid_total() {
    let mut m = LiveMargin::default();
    assert_eq!(m.prime(), Some(8));
    assert_eq!(m.observe(50, 52), None);
    assert_eq!(m.observe(100, 8), None);
    assert_eq!(m.observe(115, 116), None);
    assert_eq!(m.observe(120, 10), Some(12));
}

#[test]
fn phase_correction_ignores_startup_and_isolated_misses() {
    let mut p = LivePhase::default();
    assert!(!p.observe(0, 40, 4));
    assert!(!p.observe(500, 90, 12));
    assert!(!p.observe(1000, 115, 13));
    assert!(!p.observe(1500, 140, 14));
    assert!(!p.observe(2500, 210, 17));
    assert!(!p.restore_due(3000, true));
    assert!(p.observe(3500, 260, 20));
    assert!(!p.restore_due(3999, true));
    assert!(p.restore_due(4000, true));
    assert!(!p.restore_due(4100, true));
    assert!(!p.observe(4500, 310, 32));
}

#[test]
fn phase_correction_restores_on_pause_even_without_another_sample() {
    let mut p = LivePhase::default();
    assert!(!p.observe(0, 100, 5));
    assert!(p.observe(1000, 150, 12));
    assert!(p.restore_due(1001, false));
    assert!(!p.restore_due(2000, true));
    assert!(!p.observe(2500, 220, 22));
}

#[test]
fn phase_correction_rebases_after_interrupt_invalid_totals_or_reset() {
    let mut p = LivePhase::default();
    assert!(!p.observe(0, 100, 5));
    assert!(!p.observe(100, 150, 151));
    assert!(!p.restore_due(150, false));
    assert!(!p.observe(1000, 150, 15));
    assert!(!p.observe(1100, 80, 2));
    assert!(!p.observe(5000, 300, 30));
    assert!(p.observe(6000, 350, 34));
}

#[test]
fn measured_phase_waits_for_a_fresh_miss_then_restores_once() {
    let mut p = LivePhase::default();
    assert!(!p.forecast(2500, 75, 3, 7500));
    assert!(!p.forecast(3000, 100, 3, 7510));
    assert!(p.forecast(3500, 125, 4, 7530));
    assert_eq!(p.trim_us(), 13000);
    assert!(!p.restore_due(3999, true));
    assert!(p.restore_due(4000, true));
    assert!(!p.forecast(4500, 175, 9, 7520));
    assert!(!p.observe(5000, 200, 15));
}

#[test]
fn measured_phase_rejects_clock_jumps_and_stale_or_invalid_counters() {
    for (at, frames, lost, phase) in [
        (3100, 104, 7, 12000),
        (3900, 120, 10, 10000),
        (3000, 9, 1, 10000),
        (3000, 100, 2, 10000),
        (3000, 100, 44, 10000),
        (3000, 100, 101, 10000),
        (3000, 100, 4, 2500),
        (3000, 100, 4, 19200),
    ] {
        let mut p = LivePhase::default();
        assert!(!p.forecast(2500, 75, 3, 10000));
        assert!(!p.forecast(at, frames, lost, phase));
        assert!(!p.restore_due(5500, true));
    }
}

#[test]
fn measured_phase_is_bounded_and_interrupted_on_pause() {
    let mut p = LivePhase::default();
    assert!(!p.forecast(2100, 50, 1, 10500));
    assert!(!p.forecast(2500, 75, 2, 10500));
    assert!(!p.restore_due(2540, false));
    assert!(!p.forecast(3000, 100, 3, 10500));
    assert!(p.forecast(4000, 150, 6, 10400));
    assert_eq!(p.trim_us(), 10600);
    assert!(p.restore_due(4001, false));
    assert!(!p.restore_due(5000, true));
}

#[test]
fn measured_phase_never_retimes_late_in_playback() {
    let mut p = LivePhase::default();
    assert!(!p.forecast(4500, 175, 1, 16700));
    assert!(!p.forecast(5001, 200, 7, 16500));
    assert!(!p.restore_due(5900, true));
}

#[test]
fn presentation_phase_corrects_half_a_cycle_and_wraps() {
    assert_eq!(presentation_phase(1_000_000, 1_000_000), 10_000);
    assert_eq!(presentation_phase(1_010_000, 1_000_001), 19_999);
    assert_eq!(presentation_phase(1_010_000, 1_000_000), 0);
    assert_eq!(presentation_phase(2_000, 11_000), 1_000);
    assert_eq!(presentation_phase(i64::MAX, i64::MIN), 1_615);
}

#[test]
fn only_identical_first_picture_inside_one_refresh_can_be_coalesced() {
    assert!(opening_redraw(true, 0., 0.));
    assert!(opening_redraw(true, 0.019_999, 0.017));
    assert!(!opening_redraw(false, 0.001, 0.001));
    for elapsed in [-0.001, 0.020, 0.1, f64::NAN, f64::INFINITY] {
        assert!(!opening_redraw(true, elapsed, 0.001));
        assert!(!opening_redraw(true, 0.001, elapsed));
    }
}

#[test]
fn pending_picture_must_still_be_queued_with_the_same_presentation_date() {
    assert!(pending_redraw(true, 0.3, 0.000_002, 0.2));
    assert!(!pending_redraw(false, 0.3, 0.000_002, 0.2));
    assert!(!pending_redraw(true, 0.3, 0.04, 0.2));
    assert!(!pending_redraw(true, 0.3, -0.000_001, 0.2));
    assert!(!pending_redraw(true, 1.2, 0.000_002, 0.2));
    for lead in [-0.05, 0., 0.000_5, 1., f64::NAN] {
        assert!(!pending_redraw(true, 0.3, 0., lead));
    }
}

#[test]
fn short_sampling_window_requires_progress_and_a_new_drop() {
    for (elapsed, frames, lost, expected) in [
        (99, 6, 1, false),
        (120, 3, 1, false),
        (120, 6, 0, false),
        (120, 6, 1, true),
    ] {
        let mut p = LivePhase::default();
        assert!(!p.forecast(2170, 60, 2, 6300));
        assert_eq!(
            p.forecast(2170 + elapsed, 60 + frames, 2 + lost, 6302),
            expected
        );
        if expected {
            assert_eq!(p.trim_us(), 13000);
        }
    }
}

#[test]
fn avc_first_picture_handles_rounding_and_short_bursts_only() {
    assert!(avc_redraw(true, 0.087, 0.087, -0.000002, 0.603));
    assert!(avc_redraw(true, 0.142, 0.0183, 0.0196, -0.020));
    assert!(!avc_redraw(false, 0.142, 0.0183, 0.0196, -0.020));
    assert!(avc_redraw(true, 1.64, 0.090871, -0.000001, 0.031288));
    assert!(!avc_redraw(true, 1.64, 0.085599, 0.173971, -0.051812));
    for (age, dt, delta, lead) in [
        (4., 0.02, 0., 0.4),
        (1.2, 0.015, 0.015, -0.02),
        (0.1, 0.08, -0.000002, -0.001),
        (0.1, 0.08, 0.04, 0.4),
        (0.2, 0.020, 0.018, -0.02),
        (0.1, 0.001, 0.04, 0.1),
        (0.1, 0.09, 0., f64::NAN),
    ] {
        assert!(!avc_redraw(true, age, dt, delta, lead));
    }
}

#[test]
fn avc_refresh_must_follow_host_on_both_submissions() {
    // Measured arrival dates and PTS of the same retained image.
    let dt = 1.137199 - 1.089025;
    let delta = 1.129447 - 1.088644;
    let lead = 1.088644 - 1.137199;
    assert!(avc_redraw(true, dt, dt, delta, lead));
    assert!(avc_redraw(true, 0.752612, 0.752612, 0.752726, -0.752993));
    assert!(!avc_redraw(false, dt, dt, delta, lead));
    assert!(!avc_redraw(true, dt, dt, delta + 0.040, lead));
    assert!(!avc_redraw(true, dt, dt, delta, lead - 0.020));
    assert!(!avc_redraw(true, 1.3, dt, delta, lead));
}

#[test]
fn hevc_waiting_for_more_data_keeps_the_same_pending_picture() {
    // Measured on 50p during recovery: frame at 14.356401, resubmitted
    // five times as its host deadline moved a few microseconds earlier.
    for i in 1..=5 {
        let d = -(i as f64) * 0.000001;
        let lead = 0.506 - i as f64 * 0.085;
        assert!(live_redraw(true, d, lead));
        assert!(live_redraw(true, -d, lead));
        assert!(!live_redraw(false, d, lead));
    }
    assert!(!live_redraw(true, -0.000001, 0.0002));
    assert!(!live_redraw(true, 0.000101, 0.25));
    assert!(!live_redraw(true, 0.020, 0.25));
}

#[test]
fn hevc_immediate_refresh_cannot_swallow_a_distinct_or_retimed_picture() {
    for delay in [0.085, 0.426, 4.009, 5.701] {
        assert!(live_redraw(true, delay, -delay - 0.0003));
        assert!(!live_redraw(false, delay, -delay - 0.0003));
        assert!(!live_redraw(true, delay, -delay + 0.005));
        assert!(!live_redraw(true, delay, -delay - 0.015));
    }
    for delta in [f64::NAN, f64::INFINITY, -0.085, 0.015, 11.] {
        assert!(!live_redraw(true, delta, -delta));
    }
    assert!(!live_redraw(true, 0.085, f64::NAN));
}

#[test]
fn refresh_margin_uses_only_recent_host_scheduled_pictures() {
    for tick in 0..20_000 {
        let t = 5000.0 + tick as f64 / 1e6;
        let delay = refresh_margin_us(t + 0.040, t, 5000.).unwrap();
        assert!((22_000..42_000).contains(&delay));
        assert_eq!((tick + delay) % 20_000, 10_000);
    }
    for (pts, now, stamp) in [
        (2., 2., 1.99),
        (1.8, 2., 1.99),
        (2.03, 2., 1.8),
        (2.03, 2., 2.01),
        (3., 2., 1.99),
        (2.03, 2., f64::NAN),
        (f64::INFINITY, 2., 1.99),
        (2.03, f64::NAN, 1.99),
    ] {
        assert_eq!(refresh_margin_us(pts, now, stamp), None);
    }
}

#[test]
fn avc_handoff_preserves_order_through_the_first_burst() {
    // At 25p the first scheduled picture arrived 25.5 ms late, followed
    // by the next picture just 5.5 ms later. Keep both deadlines distinct.
    assert!(avc_margin_us(0.9) - 25_500 > 20_000);
    assert_eq!(avc_margin_us(0.9), avc_margin_us(0.94));
    for n in 0..100 {
        let age = n as f64 * 0.04;
        let spacing = 40_000 + avc_margin_us(age + 0.04) - avc_margin_us(age);
        assert!((39_000..=40_000).contains(&spacing));
    }
    assert_eq!(avc_margin_us(2.), 36_000);
    assert_eq!(avc_margin_us(2.64), 20_000);
    assert_eq!(avc_margin_us(300.), 20_000);
}

#[test]
fn hevc_clock_relocks_only_across_a_pending_retimed_still() {
    assert!(hevc_clock_handoff(true, 2.0, 0.170, 0.102));
    assert!(!hevc_clock_handoff(false, 2.0, 0.170, 0.102));
    for (age, delta, lead) in [
        (0.6, 0.170, 0.102),
        (3.0, 0.170, 0.102),
        (2.0, 0.020, 0.102),
        (2.0, 0.170, 0.002),
        (2.0, 0.170, f64::NAN),
    ] {
        assert!(!hevc_clock_handoff(true, age, delta, lead));
    }
}

#[test]
fn hevc_audio_handoff_realigns_without_a_full_refresh_jump() {
    // Measured deadlines moved from +1.5 to +4.7 ms at audio handoff.
    let mut margin = 30_213;
    for _ in 0..4 {
        margin = follow_refresh_us(margin, 27_013);
    }
    assert_eq!(margin, 27_013);
    assert_eq!(follow_refresh_us(margin, margin + 99), margin);
    assert_eq!(follow_refresh_us(22_100, 41_900), 21_900);
    for last in (16_000..=48_000).step_by(100) {
        for target in (22_000..42_000).step_by(100) {
            let next = follow_refresh_us(last, target);
            assert!((16_000..=48_000).contains(&next));
            assert!(next.abs_diff(last) <= 1_000);
        }
    }
}

#[test]
fn hevc_submit_preserves_slack_and_ignores_outliers() {
    for lead in -10_000_i64..=150_000 {
        let wait = hevc_submit_wait_us(2000. + lead as f64 / 1e6, 2000.);
        if (29_000..=65_000).contains(&lead) {
            assert_eq!(lead - wait as i64, 29_000);
        } else {
            assert_eq!(wait, 0);
        }
    }
    assert_eq!(hevc_submit_wait_us(f64::NAN, 1.), 0);
    assert_eq!(hevc_submit_wait_us(f64::INFINITY, 1.), 0);
}

#[test]
fn avc_first_hold_requires_a_matching_immediate_replacement() {
    // Measured arrival and PTS of the two enqueues of the same pixels.
    let dt = 1.444235 - 1.422823;
    let delta = 1.499832 - 1.466371;
    let lead = 1.466371 - 0.056 - 1.444235;
    assert!(avc_redraw(true, dt, dt, delta, lead));
    assert!(!avc_redraw(false, dt, dt, delta, lead));
    assert!(!avc_redraw(true, dt, dt, delta + 0.02, lead));
    assert!(!avc_redraw(true, 0.25, dt, delta, lead));
}

#[test]
fn avc_first_submit_keeps_one_refresh_without_shifting_the_handoff() {
    assert!(avc_margin_us(0.) - 53_432 >= 20_000);
    assert_eq!(avc_margin_us(-0.02), 76_000);
    assert_eq!(avc_margin_us(0.8), 56_000);
    assert_eq!(avc_margin_us(1.2), 56_000);
    assert_eq!(avc_margin_us(3.0), 20_000);
}

#[test]
fn avc_worker_limits_wait_to_one_refresh_and_preserves_late_submissions() {
    let wait = |lead: i64| avc_submit_wait_us(4_000.0 + lead as f64 / 1e6, 4_000.);
    for lead in [-200_000, -1, 0, 25_500, 51_999, 52_000, 92_000, 780_000] {
        assert_eq!(wait(lead), 0);
    }
    assert_eq!(wait(55_000), 3_000);
    assert_eq!(wait(72_000), 20_000);
    for lead in 52_000..=92_000 {
        assert!(lead - wait(lead) as i64 >= 52_000);
        assert!(wait(lead) <= 20_000);
        assert!(wait(lead).abs_diff(wait(lead - 1)) <= 1);
    }
    assert_eq!(avc_submit_wait_us(f64::NAN, 1.), 0);
    assert_eq!(avc_submit_wait_us(2., f64::INFINITY), 0);
}

#[test]
fn avc_4k_handoff_recovers_the_observed_late_frame_then_returns_to_zero() {
    assert!(avc_4k_margin_us(0.84, 0) - 35_365 >= 40_000);
    assert_eq!(avc_4k_margin_us(1.2, 0), 76_000);
    for n in 0..110 {
        let age = n as f64 / 25.;
        assert!((0..=1_000).contains(&(avc_4k_margin_us(age, 0) - avc_4k_margin_us(age + 0.04, 0))));
    }
    assert_eq!(avc_4k_margin_us(4.24, 0), 0);
    assert_eq!(avc_4k_margin_us(60., 0), 0);
}

#[test]
fn hevc_rechecks_refresh_after_an_underrun_only_on_the_new_picture() {
    for gap in [0.300, 0.77, 3.10, 6.35] {
        assert!(hevc_resumed(false, 17., gap));
        assert!(!hevc_resumed(true, 17., gap));
        assert!(!hevc_resumed(false, 1.8, gap));
    }
    for gap in [f64::NAN, f64::INFINITY, -0.5, 0.02, 0.147, 0.299] {
        assert!(!hevc_resumed(false, 17., gap));
    }
    // A +3 ms phase after starvation should return to +10 ms
    // without advancing or holding a whole frame.
    let mut margin = 28_597;
    let target = refresh_margin_us(17.034403, 17.011, 17.).unwrap();
    for _ in 0..7 {
        let next = follow_refresh_us(margin, target);
        assert!((next - margin).abs() <= 1000);
        margin = next;
    }
    assert_eq!(margin, 35_597);
}

#[test]
fn live_opening_does_not_anchor_the_dvr_to_the_host_clock() {
    let mut clock = VlcClock::default();
    let mut origin = None;
    for (now, raw, expected) in [
        (150, 27_230_755, None),
        (400, 780, Some(0)),
        (1400, 1780, Some(1000)),
        (21400, 21780, Some(21000)),
    ] {
        let media = opening_live_time(Some(raw), now);
        let date = clock.observe(media, now / 40, now / 20, now, true);
        let elapsed = date.map(|d| d.saturating_sub(*origin.get_or_insert(d)));
        assert_eq!(elapsed, expected);
    }
    assert_eq!(opening_live_time(None, 800), None);
    assert_eq!(opening_live_time(Some(5000), 0), Some(5000));
    assert_eq!(opening_live_time(Some(60_000), 5000), Some(60_000));
}

#[test]
fn avc_retimes_only_a_display_boundary_after_the_opening_still() {
    let extra = avc_handoff_extra_us(2.284958 - 0.056, 2.241207, 2.222798, 0.834564);
    assert_eq!(extra, 7840);
    for gap in [0.040, 0.120, 0.299, 2., f64::NAN] {
        assert_eq!(avc_handoff_extra_us(2.228958, 2.241207, 2.222798, gap), 0);
    }
    for stamp in [0., 1.5, 2.3, f64::NAN] {
        assert_eq!(avc_handoff_extra_us(2.228958, 2.241207, stamp, 0.834564), 0);
    }
    for phase in -10_000..10_000i64 {
        let pts = 2.004 + phase as f64 / 1e6;
        let delta = avc_handoff_extra_us(pts, 2.010, 2., 0.8);
        if phase.abs() < 3000 {
            assert_eq!(phase + delta, 10000);
        } else {
            assert_eq!(delta, 0);
        }
    }
    for n in 20..100 {
        let a = n as f64 / 25.;
        assert!((0..=1000)
            .contains(&(avc_locked_margin_us(a, 12999) - avc_locked_margin_us(a + 0.04, 12999))));
    }
    assert_eq!(avc_locked_margin_us(4., 12999), 20_000);
}

#[test]
fn avc_coalesces_only_same_pending_picture_as_vlc_refines_its_date() {
    // At 50 Hz the same retained still was re-submitted eight times
    // before its presentation. Its deadline advanced by 1.741 ms.
    for (time, date) in [
        (2.224156, 3.130625),
        (2.479485, 3.130440),
        (2.569241, 3.130176),
        (2.657484, 3.129916),
        (2.746672, 3.129654),
        (2.833099, 3.129399),
        (2.918574, 3.129149),
        (3.010233, 3.128884),
    ] {
        let age = time - 2.090075;
        let elapsed = time - 2.140072;
        let lead = 3.130625 - 0.076 - time;
        let delta = date - 3.130625;
        assert!(avc_redraw(true, age, elapsed, delta, lead));
        assert!(!avc_redraw(false, age, elapsed, delta, lead));
        assert!(!avc_redraw(true, age, elapsed, 0.04 + delta, lead));
    }
    assert!(avc_redraw(true, 1.26, 0.086, -0.000246, 0.011));
    for (delta, lead) in [
        (-0.0021, 0.7),
        (0.001, 0.7),
        (-0.001, 0.0015),
        (-0.001, 1.5),
    ] {
        assert!(!avc_redraw(true, 0.8, 0.36, delta, lead));
    }
}

#[test]
fn matched_movie_requires_a_stable_output_and_the_exact_file_rate() {
    assert!(native_movie_50(50, false));
    assert!(!native_movie_50(50, true));
    for hz in [0, 24, 48, 60, 100] {
        assert!(!native_movie_50(hz, false));
    }
    assert!(movie_format_50(1920, 1080, 50, 1));
    assert!(movie_format_50(1920, 1080, 50_000, 1000));
    for (n, d) in [
        (0, 0),
        (50, 0),
        (25, 1),
        (49950, 1000),
        (50001, 1000),
        (60, 1),
        (u32::MAX, u32::MAX),
        (2_500_000_001, 50_000_000),
    ] {
        assert!(!movie_format_50(1920, 1080, n, d));
    }
    assert!(!movie_format_50(1280, 720, 50, 1));
    assert!(!movie_format_50(1920, 1088, 50, 1));
}

#[test]
fn local_movie_can_open_early_only_after_layout() {
    let age = std::time::Duration::from_millis;
    assert!(!movie_surface_ready(age(654), true, 1920., 1080.));
    assert!(movie_surface_ready(age(655), true, 1920., 1080.));
    assert!(!movie_surface_ready(age(655), false, 1920., 1080.));
    assert!(!movie_surface_ready(age(399), true, 1920., 1080.));
    assert!(!movie_surface_ready(age(400), true, 1920., 1080.));
    for size in [0., 31.9, f64::INFINITY, f64::NAN] {
        assert!(!video_surface_ready(true, size, 1080.));
        assert!(!video_surface_ready(true, 1920., size));
    }
    assert!(!vlc_surface_ready(
        std::time::Duration::from_millis(450),
        true,
        1920.,
        1080.
    ));
}

#[test]
fn movie_coalesces_only_the_same_still_through_the_audio_handoff() {
    for (age, delta) in [(0.019085, 0.02432), (0.102964, 0.103042), (0.0274, 0.0599)] {
        assert!(movie_redraw(true, age, delta));
        assert!(!movie_redraw(false, age, delta));
    }
    assert!(movie_redraw(true, 0.213, 0.247));
    assert!(!movie_redraw(false, 0.213, 0.247));
    for age in [0.62, 1.27, 1.42, 2.98] {
        assert!(movie_redraw(true, age, 0.1667));
        assert!(!movie_redraw(false, age, 0.1667));
    }
    for age in [-0.01, 3., 4., f64::NAN] {
        assert!(!movie_redraw(true, age, 0.01));
    }
    for delta in [-0.1, 0.48, f64::NAN] {
        assert!(!movie_redraw(true, 0.001, delta));
    }
}

#[test]
fn movie_keeps_first_still_immediate_and_spaces_the_audio_handoff() {
    assert_eq!(movie_margin_us(36_000, true, false, 0., true), 36_000);
    assert_eq!(movie_margin_us(36_000, false, false, 0., true), 76_000);
    assert_eq!(movie_submit_wait_us(1.007, 1.), 0);
    assert_eq!(movie_submit_wait_us(1.029, 1.), 0);
    assert_eq!(movie_submit_wait_us(1.069, 1.), 40_000);
    assert_eq!(movie_submit_wait_us(1.106, 1.), 48_000);
    for pts in [0.8, 1.3, f64::NAN, f64::INFINITY] {
        assert_eq!(movie_submit_wait_us(pts, 1.), 0);
    }
}

#[test]
fn movie_burst_has_one_phase_even_when_the_clock_reports_a_late_picture() {
    // At 50 Hz the same phase must survive a change from -33 ms to +7 ms.
    for index in -4..=9 {
        let stamp = 1.007 + f64::from(index) * 0.020;
        assert_eq!(
            movie_refresh_us(stamp, 1., 0.990),
            refresh_margin_us(1.007, 1., 0.990)
        );
    }
    assert_eq!(movie_refresh_us(1.01, 1., 0.8), None);
    assert_eq!(movie_refresh_us(f64::NAN, 1., 0.99), None);
    assert_eq!(movie_refresh_us(0.79, 1., 0.99), None);
    assert_eq!(movie_margin_us(36_000, false, true, 0., true), 56_000);
    assert!(movie_handoff(false, 1.35, 0.158));
    assert!(!movie_handoff(true, 1.35, 0.158));
    assert!(!movie_handoff(false, 1.35, 0.020));
    assert!(!movie_handoff(false, 3.8, 0.158));
}

#[test]
fn first_movie_frame_preserves_phase_and_leaves_time_for_the_layer() {
    assert_eq!(movie_margin_us(22_515, true, false, 0., true), 42_515);
    assert_eq!(movie_margin_us(35_000, true, false, -0.034, true), 75_000);
    assert_eq!(movie_margin_us(29_000, true, false, 0., true), 29_000);
    for lead in [-0.3, f64::INFINITY, f64::NAN] {
        assert_eq!(movie_margin_us(22_515, true, false, lead, true), 22_515);
    }
}

#[test]
fn movie_keeps_a_refresh_for_midstream_decoder_jitter() {
    // Measured deadlines before the safety interval, from two consecutive
    // enqueues after VLC returned a frame 28 ms late on the HD.
    let before = 9.853023 - 9.839631;
    let base = 33_369;
    let extra = movie_margin_us(base, false, true, -0.028, true) - base;
    assert_eq!(extra, 20_000);
    assert!(before + extra as f64 / 1e6 >= 0.029);
    assert_eq!(
        movie_margin_us(base, false, true, 0.016, true) - base,
        extra
    );
}

#[test]
fn faster_4k_returns_both_refreshes_at_audio_handoff() {
    assert_eq!(movie_margin_us(36_000, false, false, -0.030, false), 76_000);
    assert_eq!(movie_margin_us(36_000, false, true, 0.015, false), 36_000);
    assert_eq!(movie_margin_us(36_000, true, false, 0., false), 36_000);
}

#[test]
fn live_audio_needs_a_rendered_picture_not_just_vlc_output() {
    for frame in [None, Some(360)] {
        let mut probe = LivePicture::default();
        for n in 0..6 {
            assert!(!probe.missing(n * 500, n * 20, frame, true));
        }
        assert!(probe.missing(3000, 120, frame, true));
        assert!(!probe.missing(3500, 140, Some(361), true));
    }
}
#[test]
fn live_output_guard_ignores_pauses_buffering_and_resets() {
    let mut probe = LivePicture::default();
    for n in 0..24 {
        assert!(!probe.missing(n * 500, 90, None, true));
    }
    for n in 0..80 {
        assert!(!probe.missing(12000 + n * 500, n % 5, None, n % 11 != 0));
    }
    for n in 0..50 {
        assert!(!probe.missing(60000 + n * 500, n, Some(n / 4), true));
    }
}

#[test]
fn live_input_needs_five_seconds_without_audio_or_video_progress() {
    let mut input = LiveInput::default();
    for n in 0..10 {
        assert!(!input.stalled(500 * n, 1522, 1527, 750, true));
    }
    assert!(input.waiting());
    assert!(input.stalled(5000, 1522, 1527, 750, true));
    assert!(!input.stalled(5500, 1523, 1527, 750, true));
    assert!(!input.waiting());
    for n in 12..100 {
        assert!(!input.stalled(500 * n, 1523, 1527, 750 + n / 7, true));
    }
    for n in 100..140 {
        assert!(!input.stalled(500 * n, 1523, 1527 + n / 7, 820, true));
    }
}
#[test]
fn live_input_discards_opening_pause_reset_and_suspend() {
    let mut input = LiveInput::default();
    for n in 0..30 {
        assert!(!input.stalled(500 * n, 0, 0, 0, true));
    }
    for n in 30..100 {
        assert!(!input.stalled(500 * n, 20, 19, 9, n % 9 != 0));
    }
    for n in 100..160 {
        assert!(!input.stalled(500 * n, 200 - n / 8, 19, 9, true));
    }
    for n in 160..190 {
        assert!(!input.stalled(3000 * n, 100, 19, 9, true));
    }
}

#[test]
fn avc_4k_handoff_centres_the_deadline_and_returns_one_ms_per_frame() {
    for offset in [-0.002, 0., 0.002] {
        let pts = 100.004 + offset;
        let extra = avc_handoff_extra_us(pts, 100.001, 100., 0.92);
        assert!((7000..=13000).contains(&extra));
        let margin = |frame: u32| avc_4k_margin_us(1.2 + 0.04 * f64::from(frame), extra);
        assert_eq!(
            (((pts - 100.) * 1e6).round() as i64 + margin(0)) % 20000,
            10000
        );
        for n in 0..95 {
            assert!((0..=1000).contains(&(margin(n) - margin(n + 1))));
        }
        assert_eq!(margin(90), 0);
    }
}

#[test]
fn avc_4k_submissions_preserve_distinct_pictures_at_audio_handoff() {
    // Measured deadlines and callback dates on 4K after an 819 ms hold.
    let mut sent = 0_f64;
    for (date, at, expected) in [
        (0.89562, 0.84920, 0.84920),
        (0.93562, 0.85086, 0.88762),
        (0.97562, 0.86115, 0.92762),
    ] {
        sent = sent.max(at);
        sent += avc_4k_submit_wait_us(date, sent) as f64 / 1e6;
        assert!((sent - expected).abs() < 1e-6);
    }
    for date in [0., 1.5, f64::INFINITY, f64::NAN] {
        assert_eq!(avc_4k_submit_wait_us(date, 1.), 0);
    }
}

#[test]
fn refresh_is_reacquired_before_the_first_picture_after_input_starvation() {
    let mut input = LiveInput::default();
    for now in [0, 100, 399, 400, 900, 1400] {
        assert!(!input.stalled(now, 34, 30, 8, true));
        assert_eq!(input.resample_due(), now >= 400);
        assert!(!input.waiting());
    }
    assert!(!input.stalled(1900, 40, 36, 10, true));
    assert!(!input.resample_due());
    assert!(!input.stalled(2500, 40, 36, 10, true));
    assert!(input.resample_due());
    assert!(!input.stalled(3000, 40, 36, 10, false));
    assert!(!input.resample_due());
}

#[test]
fn hevc_relock_confirms_a_short_gap_against_the_host_clock() {
    // At 50 Hz the next deadline can be nine pictures away, but the
    // old one is not necessarily overdue. Never relock on a redraw.
    assert!(hevc_relock(false, 6., 0.180, 0.031));
    assert!(hevc_relock(false, 6., 0.120, 0.025));
    assert!(!hevc_relock(false, 6., 0.180, 0.110));
    assert!(!hevc_relock(true, 6., 0.180, 0.031));
    assert!(!hevc_relock(false, 2., 0.180, 0.031));
    for gap in [0.020, 0.040, 0.080, f64::NAN] {
        assert!(!hevc_relock(false, 6., gap, 0.010));
    }
    for lead in [-0.030, 0., 0.150, f64::INFINITY, f64::NAN] {
        assert!(!hevc_relock(false, 6., 0.180, lead));
    }
    assert!(hevc_relock(false, 6., 0.770, 0.));
}
