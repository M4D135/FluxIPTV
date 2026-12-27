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
