use super::*;
use dock_core::{Catchup, Programme, Source};

#[test]
fn completed_import_consumed_once_even_after_resume_and_many_ticks() {
    let (send, recv) = channel();
    let mut pending = Some(recv);
    assert!(take_finished(&mut pending).is_none());
    send.send(Ok(demo())).unwrap();
    let catalog = take_finished(&mut pending).unwrap().unwrap();
    assert_eq!(catalog.items.len(), 3);
    assert!(send.send(Ok(demo())).is_err());
    for _ in 0..100 {
        assert!(take_finished(&mut pending).is_none());
    }
    assert!(pending.is_none());
}

#[test]
fn cancelled_and_failed_imports_cannot_repopulate_the_catalogue() {
    let (send, recv) = channel();
    let mut pending = Some(recv);
    drop(pending.take());
    assert!(send.send(Ok(1)).is_err());
    let (send, recv) = channel::<Result<i32, String>>();
    pending = Some(recv);
    drop(send);
    assert!(take_finished(&mut pending).unwrap().is_err());
    assert!(pending.is_none());
    let mut pending = worker(|| Ok(8));
    let result = pending
        .take()
        .unwrap()
        .recv_timeout(Duration::from_secs(2))
        .unwrap()
        .unwrap();
    assert_eq!(result, 8);
}

#[test]
fn remote_selection_filters_and_episode_navigation() {
    let mut browser = Browser::new(demo(), false);
    let mut library = Library::default();
    assert_eq!(browser.current().unwrap().url, DEMO);
    browser.step(-(PAGE as isize));
    assert_eq!(browser.selected, 0);
    browser.step(PAGE as isize);
    assert_eq!(browser.current().unwrap().kind, Kind::Series);
    let key = browser.current().unwrap().id.clone();
    library.favorite(&key);
    browser.switch(-2, &library);
    assert_eq!(browser.matches, vec![2]);
    library.favorite(&key);
    browser.refresh(&library);
    assert!(browser.current().is_none());
    library.record("demo-0", 14_000, 120_000, 9);
    browser.switch(1, &library);
    assert_eq!(browser.matches, vec![0]);
    browser.switch(2, &library);
    assert_eq!(browser.matches, vec![1]);
    let mut episodes = Browser::new(
        Catalog {
            items: demo_episodes(),
            guide_url: None,
        },
        true,
    );
    episodes.switch(1, &library);
    episodes.step(1);
    assert_eq!(episodes.current().unwrap().id, "example-2");
}

#[test]
fn real_m3u_search_and_bookmark_without_plaintext_address() {
    let catalog=dock_core::parse_m3u("#EXTM3U\n#EXTINF:-1 group-title=\"Voyages\",Méditerranée\nhttps://media.invalid/reportage.mp4","https://example.invalid/list.m3u").unwrap();
    let mut browser = Browser::new(catalog, false);
    let mut library = Library::default();
    browser.query = "mediter voy".into();
    browser.refresh(&library);
    let key = &browser.current().unwrap().id;
    library.record(key, 7000, 90_000, 11);
    library.favorite(key);
    let file = std::env::temp_dir().join(format!("dock-android-{}.json", std::process::id()));
    write_library(&library, &file).unwrap();
    assert!(!std::fs::read_to_string(&file)
        .unwrap()
        .contains("media.invalid"));
    let saved = read_library(&file);
    assert_eq!(saved.resume(key), 7000);
    assert!(saved.favorites.contains(key));
    std::fs::write(&file, b"?").unwrap();
    assert!(read_library(&file).favorites.is_empty());
    std::fs::remove_file(file).unwrap();
}

#[test]
fn remote_keyboard_wraps_and_can_enter_correct_and_submit_address() {
    let mut editor = Entry::default();
    assert!(!editor.search);
    editor.horizontal(-1);
    editor.apply();
    editor.vertical(-1);
    assert_eq!(editor.col, 4);
    editor.horizontal(-2);
    editor.apply();
    assert!(editor.value.is_empty());
    editor.horizontal(-1);
    editor.apply();
    editor.vertical(1);
    editor.apply();
    assert_eq!(editor.value, "B");
    editor.vertical(-1);
    editor.horizontal(3);
    assert!(editor.apply());
    for y in 0..5 {
        for x in 0..13 {
            assert_eq!(editor.label(y, x).len(), 1);
        }
    }
}

#[test]
fn a_stalled_movie_has_two_retries_then_stops_without_a_catalogue_reload() {
    let now = Instant::now();
    let mut movie = Play::new(demo().items.remove(0), 16_000, now);
    assert_eq!(movie.last_save, now);
    for n in 1..=2 {
        assert!(matches!(
            movie.pulse(false, 0, -1, now + Duration::from_secs(n * 20)),
            Pulse::Retry
        ));
        assert_eq!(movie.position, 16_000);
    }
    assert!(matches!(
        movie.pulse(false, 0, -1, now + Duration::from_secs(60)),
        Pulse::Abort
    ));
}

#[test]
fn seek_pause_end_and_unseekable_live_clock() {
    let now = Instant::now();
    let mut movie = Play::new(demo().items.remove(0), 0, now);
    movie.paused = true;
    assert!(matches!(
        movie.pulse(false, 0, -1, now + Duration::from_secs(30)),
        Pulse::Continue
    ));
    movie.paused = false;
    let later = now + Duration::from_secs(31);
    movie.pulse(true, 3500, 120000, later);
    assert_eq!(movie.seek(-15_000, later), Some(0));
    assert_eq!(movie.seek(i32::MAX, later), Some(119999));
    assert!(matches!(movie.pulse(false, 0, -1, later), Pulse::End));
    assert_eq!(clock(3_661_000), "1:01:01");
    let mut live = Play::new(demo().items.remove(1), 0, now);
    assert!(matches!(
        live.pulse(true, 0, 120000, later),
        Pulse::Continue
    ));
    assert_eq!(live.seek(15_000, later), None);
}

#[test]
fn guide_starts_at_live_and_only_opens_available_replay() {
    let mut channel = demo().items.remove(1);
    channel.url = "https://media.invalid/live.m3u8".into();
    channel.catchup = Some(Catchup {
        mode: "append".into(),
        days: 1,
        template: "?from={utc}".into(),
        ..Default::default()
    });
    let source = Source::parse("https://media.invalid/list.m3u").unwrap();
    let schedule = [90_000, 100_000, 110_000].map(|start| Programme {
        start,
        end: start + 10000,
        ..Default::default()
    });
    let mut b = programmes(&schedule, &source, &channel, 100_000);
    assert_eq!(b.selected, 1);
    assert_eq!(b.current().unwrap().url, channel.url);
    b.step(-1);
    assert!(b.current().unwrap().url.ends_with("?from=90000"));
    b.step(2);
    assert!(b.current().unwrap().url.is_empty());
    channel.catchup = None;
    assert_eq!(
        programmes(&schedule, &source, &channel, 100_000)
            .matches
            .len(),
        2
    );
}
#[test]
fn live_clock_can_stay_positive_and_static_while_video_progresses() {
    let start = Instant::now();
    let mut p = Play::new(demo().items.remove(1), 0, start);
    p.timeout = 5;
    let mut previous = None;
    for second in 0..=15 {
        let s = dock_playback::Sample {
            clock: second * 1000,
            playing: true,
            live: true,
            frames: second.min(10) * 50,
            audio: second * 40,
            position: 15000,
            lost: 0,
            duration: 0,
            seekable: false,
        };
        let now = start + Duration::from_secs(second);
        p.rendered(previous, s, now);
        let pulse = p.pulse(true, 15000, 0, now);
        assert_eq!(matches!(pulse, Pulse::Retry), second == 15);
        previous = Some(s);
    }
}

#[test]
fn live_clock_discontinuities_do_not_hide_a_video_stall() {
    let mut progress = VideoProgress::default();
    let mut retries = 0;
    for n in 0..=16 {
        let s = dock_playback::Sample {
            clock: n * 500,
            playing: true,
            live: true,
            frames: 80,
            audio: n * 15,
            position: (n % 2) * 9000,
            lost: 0,
            duration: 0,
            seekable: false,
        };
        assert_eq!(progress.observe(s, true, &mut retries), n == 16);
    }
}

#[test]
fn live_video_without_first_frame_detects_only_video_and_preserves_radios() {
    use dock_playback::Sample;
    let sample = |tick: u64| Sample {
        clock: tick * 500,
        playing: true,
        live: true,
        frames: 0,
        audio: tick * 10,
        position: 0,
        lost: 0,
        duration: 0,
        seekable: false,
    };
    let mut radio = VideoProgress::default();
    let mut picture = VideoProgress::default();
    let mut retries = 1;
    for n in 0..=16 {
        assert!(!radio.observe(sample(n), false, &mut retries));
        assert_eq!(picture.observe(sample(n), true, &mut retries), n == 16);
    }
    for n in 17..=77 {
        assert!(!picture.observe(
            Sample {
                frames: n,
                ..sample(n)
            },
            true,
            &mut retries
        ));
        if n < 77 {
            assert_eq!(retries, 1);
        }
    }
    assert_eq!(retries, 0);
    for n in 78..=93 {
        assert_eq!(
            picture.observe(
                Sample {
                    frames: 77,
                    ..sample(n)
                },
                true,
                &mut retries
            ),
            n == 93
        );
    }
    for n in 94..=140 {
        let no_stats = Sample {
            audio: 0,
            ..sample(n)
        };
        assert!(!picture.observe(no_stats, true, &mut retries));
    }
}
#[test]
fn live_seek_needs_a_window_and_does_not_finish_like_a_movie() {
    let now = Instant::now();
    let mut p = Play::new(demo().items.remove(1), 0, now);
    assert_eq!(p.item.kind, Kind::Live);
    p.pulse(true, 15000, 60000, now);
    assert!(p.seek(-5000, now).is_none());
    p.dvr = true;
    assert_eq!(p.seek(-5000, now), Some(10000));
    assert_eq!(p.seek(100000, now), Some(59999));
    assert!(matches!(p.pulse(false, 0, 0, now), Pulse::Continue));
    assert!(matches!(
        p.pulse(false, 0, 0, now + Duration::from_secs(21)),
        Pulse::Retry
    ));
    assert_eq!(p.position, 0);
}
#[test]
fn seasons_remote_preserves_scope_and_respects_first_last() {
    let mut b = Browser::new(
        Catalog {
            items: showroom_episodes(),
            guide_url: None,
        },
        true,
    );
    b.change_season(false);
    assert_eq!(b.selected, 0);
    b.step(6);
    b.change_season(true);
    assert_eq!(b.selected, 16);
    b.change_season(false);
    assert_eq!(b.selected, 0);
    b.matches = (160..176).collect();
    b.change_season(true);
    assert_eq!(b.matches[0], 176);
    b.change_season(true);
    assert_eq!(b.matches[0], 176);
    b.change_season(false);
    assert_eq!(b.matches, (160..176).collect::<Vec<_>>());
}

#[test]
fn film_version_is_per_profile_survives_reload_and_respects_permissions() {
    use crate::house::Member;
    let items = [
        "Été 2001 HD",
        "Été (2001) 4K VF",
        "Été 2002",
        "Été 2001 IMAX",
        "Été 2001 S02E03",
        "Été",
    ]
    .into_iter()
    .enumerate()
    .map(|(i, name)| Item {
        id: format!("movie:{i}"),
        title: name.into(),
        kind: Kind::Movie,
        ..Default::default()
    })
    .collect();
    let mut b = Browser::new(
        Catalog {
            items,
            guide_url: None,
        },
        false,
    );
    let mut m = Member::new("Adulte", false);
    assert_eq!(b.variants(&m, "one"), [0, 1]);
    assert!(!b.choose_variant(&mut m, "one", Some(3)));
    assert!(b.choose_variant(&mut m, "one", Some(1)));
    let mut m: Member = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
    assert_eq!(b.preferred(&m, "one").unwrap().id, "movie:1");
    assert!(b.preferred(&Member::new("Autre", false), "one").is_none());
    m.hidden.insert("movie:1".into());
    assert!(b.preferred(&m, "one").is_none());
    m.hidden.clear();
    m.child = true;
    m.allowed.insert("movie:0".into());
    assert!(b.variants(&m, "one").is_empty());
    assert!(!b.choose_variant(&mut m, "one", Some(1)));
    m.child = false;
    b.catalog.items.reverse();
    let mut b = Browser::new(b.catalog, false);
    b.selected = 5;
    assert_eq!(b.preferred(&m, "one").unwrap().id, "movie:1");
    assert!(b.choose_variant(&mut m, "one", None));
    assert!(b.preferred(&m, "one").is_none());
}
#[test]
fn network_preset_bounds_retry_without_expiring_an_active_pause() {
    for &seconds in crate::quality::TIMEOUTS.iter().chain([0, 255].iter()) {
        let start = Instant::now();
        let limit = Duration::from_secs(seconds.clamp(5, 90) as u64);
        let mut player = Play::new(demo().items.remove(0), 0, start);
        player.timeout = seconds;
        player.paused = true;
        assert!(matches!(
            player.pulse(false, 0, 0, start + limit),
            Pulse::Continue
        ));
        player.paused = false;
        assert!(matches!(
            player.pulse(false, 0, 0, start + limit * 2 - Duration::from_millis(1)),
            Pulse::Continue
        ));
        assert!(matches!(
            player.pulse(false, 0, 0, start + limit * 2),
            Pulse::Retry
        ));
    }
}

#[test]
fn selected_version_owns_the_media_and_preflight_errors_share_the_player_budget() {
    use crate::house::Member;
    let items = ["Été 2001 HD", "Été (2001) 4K VF"]
        .into_iter()
        .enumerate()
        .map(|(i, name)| Item {
            id: format!("movie:{i}"),
            title: name.into(),
            kind: Kind::Movie,
            url: format!("https://example.invalid/list-{i}.mp4"),
            ..Default::default()
        })
        .collect();
    let b = Browser::new(
        Catalog {
            items,
            guide_url: None,
        },
        false,
    );
    let mut m = Member::new("Adulte", false);
    let info = (
        "movie:1".to_string(),
        dock_core::MovieInfo {
            playback_urls: vec![
                "file:///invalid".into(),
                "https://example.invalid/direct.mp4".into(),
                "https://example.invalid/direct.mp4".into(),
                "https://example.invalid/movie.mkv".into(),
            ],
            ..Default::default()
        },
    );
    let mut original = b.effective(&m, "one").unwrap().clone();
    assert!(crate::film::playback(&mut original, Some(&info)).is_empty());
    assert_eq!(original.url, "https://example.invalid/list-0.mp4");
    assert!(b.choose_variant(&mut m, "one", Some(1)));
    let mut item = b.effective(&m, "one").unwrap().clone();
    assert_eq!(item.id, "movie:1");
    assert_eq!(
        crate::film::playback(&mut item, Some(&info)),
        [
            "https://example.invalid/movie.mkv",
            "https://example.invalid/list-1.mp4"
        ]
    );
    assert_eq!(item.url, "https://example.invalid/direct.mp4");
    m.hidden.insert("movie:1".to_string());
    assert_eq!(b.effective(&m, "one").unwrap().id, "movie:0");
    let now = Instant::now();
    let mut p = Play::new(item, 85_000, now);
    assert!(matches!(p.failure(false), Pulse::Abort));
    assert_eq!(p.retries, 0);
    assert!(matches!(p.failure(true), Pulse::Retry));
    assert!(matches!(
        p.pulse(false, 0, 0, now + Duration::from_secs(30)),
        Pulse::Retry
    ));
    assert_eq!(p.position, 85_000);
    assert!(matches!(p.failure(true), Pulse::Abort));
}

#[test]
fn collapse_after_permissions_and_filters_preserves_remakes_and_latest_progress() {
    use crate::{
        dock::Bar,
        house::{Member, Selection},
    };
    let items = [
        "Été 2001 HD",
        "Été (2001) 4K VF",
        "Été 2002",
        "Été 2001 IMAX",
    ]
    .into_iter()
    .enumerate()
    .map(|(i, name)| Item {
        id: format!("movie:{i}"),
        title: name.into(),
        kind: Kind::Movie,
        group: format!("G{i}"),
        ..Default::default()
    })
    .collect();
    let mut b = Browser::new(
        Catalog {
            items,
            guide_url: None,
        },
        false,
    );
    let mut p = Member::new("Maison", false);
    let one = Selection::default();
    one.apply(&mut b, &p, "one");
    assert_eq!(b.matches, [0, 2, 3]);
    assert_eq!(b.work_position(1), Some(0));
    assert_eq!(Bar::build(&b, &p, "one").tiles[1].total, 3);
    let hd = &b.catalog.items[0];
    let uhd = &b.catalog.items[1];
    p.record(hd, 60_000, 600_000, 11);
    assert_eq!(b.resume(&p, "one", uhd), 60_000);
    p.record(uhd, 125_000, 600_000, 12);
    assert_eq!(b.resume(&p, "one", hd), 125_000);
    p.hidden.insert(uhd.id.clone());
    assert_eq!(b.resume(&p, "one", hd), 60_000);
    p.hidden.clear();
    Selection {
        group: "G1".into(),
        ..Default::default()
    }
    .apply(&mut b, &p, "one");
    assert_eq!(b.matches, [1]);
    p.child = true;
    p.allowed.insert("movie:1".into());
    one.apply(&mut b, &p, "one");
    assert_eq!(b.matches, [1]);
    assert_eq!(b.current().unwrap().id, "movie:1");
}

#[test]
fn vod_ignores_stale_start_and_rewinds_then_bounds_unrequested_clock_jumps() {
    let now = Instant::now();
    let mut landing = Landing::default();
    landing.expect(0, now);
    assert_eq!(landing.clock(600_000, now, true), LandingState::Wait);
    assert!(landing.pending());
    assert_eq!(landing.clock(0, now, true), LandingState::Ready);
    assert!(!landing.pending());
    // Continuous 2x playback is valid even if the main thread briefly stalled.
    let now = now + Duration::from_secs(5);
    assert_eq!(landing.clock(10_000, now, true), LandingState::Ready);
    for _ in 0..2 {
        assert_eq!(
            landing.clock(200_000, now, true),
            LandingState::Seek(10_000)
        );
        assert!(landing.pending());
        assert_eq!(landing.clock(10_000, now, true), LandingState::Ready);
    }
    assert_eq!(landing.clock(200_000, now, true), LandingState::Failed);
    landing.expect(200_000, now);
    assert_eq!(landing.clock(200_000, now, true), LandingState::Ready);
    assert_eq!(landing.clock(0, now, true), LandingState::Seek(200_000));
    landing.expect(1_000, now);
    assert_eq!(landing.clock(200_000, now, false), LandingState::Wait);
    assert_eq!(landing.clock(1_000, now, false), LandingState::Ready);
    assert_eq!(landing.clock(200_000, now, false), LandingState::Ready);
}

#[test]
fn tuning_uses_the_visible_provider_number_before_position_and_commits_once() {
    let mut tv = demo().items.remove(1);
    let mut items = vec![tv.clone(), tv.clone(), tv.clone(), demo().items.remove(0)];
    items[1].channel_number = Some(1);
    tv.channel_number = Some(42);
    items.push(tv);
    let mut b = Browser::new(
        Catalog {
            items,
            guide_url: None,
        },
        false,
    );
    b.matches = vec![0, 1, 2, 3];
    assert_eq!(b.channel(1), Some(1));
    assert_eq!(b.channel(2), None);
    assert_eq!(b.channel(3), Some(2));
    assert_eq!(b.channel(4), None);
    assert_eq!(b.channel(42), None);
    b.matches.push(4);
    assert_eq!(b.channel(42), Some(4));
    let now = Instant::now();
    let mut digits = Digits::default();
    digits.push(4, now);
    digits.push(2, now);
    assert_eq!(digits.number(), Some(42));
    assert_eq!(digits.take(now, false), None);
    assert_eq!(
        digits.take(now + Duration::from_millis(1500), false),
        Some(42)
    );
    assert_eq!(digits.take(now, true), None);
    for n in [1, 0, 0, 0, 0, 0] {
        digits.push(n, now);
    }
    assert_eq!(digits.take(now, true), Some(100_000));
    digits.push(4, now);
    let later = now + Duration::from_secs(2);
    digits.push(2, later);
    assert_eq!(digits.take(later, true), Some(2));
}

#[test]
fn hardware_editor_accepts_layout_unicode_and_respects_the_paste_byte_limit() {
    let mut editor = Entry::default();
    for c in "élève@/✓".chars() {
        assert!(editor.type_character(c as i32));
    }
    assert!(!editor.type_character(-1));
    assert!(!editor.type_character(0));
    assert!(!editor.type_character(10));
    assert_eq!(editor.value, "élève@/✓");
    editor.value = "a".repeat(31999);
    editor.type_character('é' as i32);
    assert_eq!(editor.value.len(), 31999);
    editor.type_character('z' as i32);
    editor.remote(8);
    editor.apply();
    assert_eq!(editor.value.len(), 32000);
}

#[test]
fn live_rewind_uses_the_broadcast_window_and_vod_keeps_full_length() {
    let now = Instant::now();
    let mut live = Play::new(demo().items.remove(1), 2_400_000, now);
    live.duration = 2_500_000;
    live.dvr = true;
    assert_eq!(live.seek_window(-2_000_000, now, false), Some(1_600_000));
    assert_eq!(live.seek_window(-2_000_000, now, true), Some(0));
    let mut movie = Play::new(demo().items.remove(0), 2_400_000, now);
    movie.duration = 2_500_000;
    assert_eq!(movie.seek_window(-2_000_000, now, false), Some(400_000));
}

#[test]
fn videos_from_the_document_picker_are_not_playlist_or_demo_grants() {
    let opaque = "content://documents/42";
    assert!(selected_video(opaque, "video/mp4", false));
    assert!(selected_video(opaque, "application/octet-stream", true));
    assert!(selected_video("content://usb/a.MKV?x=1", "", false));
    assert!(!selected_video(opaque, "audio/x-mpegurl", false));
    assert!(!selected_video(
        "file:///data/example.mp4",
        "video/mp4",
        true
    ));
    assert!(!local(opaque));
}

#[test]
fn explicit_video_and_named_files_do_not_query_mime() {
    fn no_mime() -> Result<String, ()> {
        panic!("no provider query expected")
    }
    assert_eq!(picked_video("content://usb/42", true, no_mime), Ok(true));
    assert_eq!(
        picked_video("content://usb/film.mkv", false, no_mime),
        Ok(true)
    );
    assert_eq!(picked_video("content://usb/\n", true, no_mime), Ok(false));
    assert_eq!(
        picked_video("file:///data/example.mp4", true, no_mime),
        Ok(false)
    );
    let ambiguous = "content://documents/42";
    assert_eq!(
        picked_video(ambiguous, false, || Ok::<_, ()>("video/mp4".into())),
        Ok(true)
    );
    assert_eq!(
        picked_video(ambiguous, false, || Ok::<_, ()>("audio/x-mpegurl".into())),
        Ok(false)
    );
    assert_eq!(picked_video(ambiguous, false, || Err(())), Err(()));
}

#[test]
fn read_ahead_is_bounded_and_skips_pipes_resumes_and_retries() {
    assert_eq!(document_read_ahead(-1, 0, 0), None);
    assert_eq!(document_read_ahead(0, 0, 0), None);
    assert_eq!(document_read_ahead(100, 0, 0), Some(100));
    assert_eq!(document_read_ahead(i64::MAX, 0, 0), Some(524_288));
    assert_eq!(document_read_ahead(i64::MAX, 2500, 0), None);
    assert_eq!(document_read_ahead(i64::MAX, 0, 1), None);
}

#[test]
fn document_and_decoder_share_the_opening_deadline() {
    let start = Instant::now();
    let mut movie = Play::new(
        dock_core::media::video_item("content://usb/42".into(), "Vidéo"),
        0,
        start,
    );
    movie.timeout = 5;
    let before = start + Duration::from_millis(4999);
    assert!(!movie.opening_expired(before));
    assert!(matches!(movie.pulse(false, 0, 0, before), Pulse::Continue));
    let deadline = start + Duration::from_secs(5);
    assert!(movie.opening_expired(deadline));
    assert!(matches!(movie.pulse(false, 0, 0, deadline), Pulse::Retry));
    assert!(!movie.opening_expired(deadline));
}

#[test]
fn episode_shelf_keeps_the_selection_visible_and_does_not_mix_seasons() {
    let mut b = Browser::new(
        dock_core::Catalog {
            items: showroom_episodes(),
            guide_url: None,
        },
        true,
    );
    for selected in 0..b.matches.len() {
        b.selected = selected;
        let range = b.episode_range();
        assert_eq!(range.len(), 6);
        assert!(range.contains(&selected));
        assert!(range.into_iter().all(|i| i / 16 == selected / 16));
    }
    b.selected = 0;
    for (code, selected) in [(22, 1), (21, 0), (20, 16), (22, 17), (19, 0)] {
        b.episode_key(code);
        assert_eq!(b.selected, selected);
    }
    b.matches.clear();
    assert!(b.episode_range().is_empty());
}
