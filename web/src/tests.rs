use super::*;
use player::{candidates, reconnect, Engine::*};
use serde_json::{json, Value};

const LEGACY: &str = include_str!("../tests/portable-v1.json");
const ACCOUNT: &[u8] =
    br#"{"user_info":{"auth":1,"status":"Active"},"server_info":{"timezone":"UTC"}}"#;
const M3U:&str="#EXTM3U\n#EXTINF:-1 tvg-id=\"fr\" group-title=\"FR | Télévision\",Été en direct\nhttps://media.invalid/tv/3.ts\n#EXTINF:-1 group-title=\"Films\",Une aventure\nhttps://media.invalid/movie/demo/file.mp4\n";

#[test]
fn shared_legacy_backup_roundtrip() {
    let profile = Family::restore(LEGACY).unwrap();
    let alias = "acdecc23-1b49-10a9-d22b-bfc8594e50df";
    let key = format!("{alias}:movie-1");
    assert_eq!(profile.aliases(), BTreeSet::from([alias.into()]));
    assert!(profile.me().fav(&key));
    assert_eq!(profile.me().resume(&key), 52.);
    let out = profile.backup(1_700_000_000_000).unwrap();
    let copy = Family::restore(&out).unwrap();
    assert_eq!(copy.profiles.len(), 2);
    let record = dock_core::portable::preview(out.as_bytes()).unwrap();
    let origin: Value = serde_json::from_str(LEGACY).unwrap();
    assert_eq!(record["profiles"], origin["profiles"]);
}

#[test]
fn cross_device_binding_and_decline_are_explicit() {
    let f = Family::restore(LEGACY).unwrap();
    let alias = f.aliases().into_iter().next().unwrap();
    let denied = f.clone().paired(&alias, "").unwrap();
    assert!(!denied.me().fav(&format!("{alias}:movie-1")));
    let copied = f.paired("other", &alias).unwrap();
    assert!(copied.profiles[0].allows("other:movie-1", "other", "Films"));
    assert!(copied.me().fav("other:movie-1"));
    assert_eq!(copied.me().overrides[0].id, "other:movie-1");
    assert_eq!(copied.me().resume("other:movie-1"), 52.);
    assert!(copied.me().portable_state.dock_sections[0]
        .ids
        .contains("other:movie-1"));
}
#[test]
fn reject_tainted_backups_and_cycles() {
    let v: Value = serde_json::from_str(LEGACY).unwrap();
    for (ptr, value) in [
        (
            "/profiles/1/overrides/0/title",
            json!("https://example.invalid/a"),
        ),
        ("/profiles/1/portableState/history/0/seconds", json!(101)),
        ("/profiles/1/isChild", json!(true)),
        (
            "/profiles/1/portableState/dockSections/0",
            json!({"id":"cycle","name":"Folder","itemIDs":[],"parentID":"cycle"}),
        ),
        (
            "/profiles/1/portableState/audioPreferences/subtitleMode",
            json!("unexpected"),
        ),
        ("/profiles/1/allowedIDs", json!(["dupe", "dupe"])),
        (
            "/profiles/1/hiddenGroups",
            json!([{"name":"ABC","sourceID":"x"},{"name":"ABC","sourceID":"x"}]),
        ),
        ("/profiles/1/preferences/textScale", json!(2)),
    ] {
        let mut broken = v.clone();
        *broken.pointer_mut(ptr).unwrap() = value;
        assert!(
            Family::restore(&broken.to_string()).is_err(),
            "rejected {ptr}"
        );
    }
    assert!(Family::restore(&" ".repeat(MAX_BACKUP + 1)).is_err());
}
#[test]
fn safe_corrections_only() {
    assert!(public_art("https://images.example.org/cover.webp"));
    for s in [
        "https://images.example.org/cover.png?x=3",
        "https://127.0.0.1/x.png",
        "https://images.example.org/live/a/b/1.jpg",
        "file:///tmp/image.png",
        "https://internal.lan/x.jpg",
    ] {
        assert!(!public_art(s))
    }
}
#[test]
fn watched_and_resumed_are_distinct() {
    let mut p = Profile::default();
    let mut h = History {
        id: "work".into(),
        seconds: 29.,
        duration: 200.,
        updated: stamp(1),
        ..Default::default()
    };
    assert_eq!(h.resume(), 0.);
    h.seconds = 30.;
    assert_eq!(h.resume(), 30.);
    h.seconds = 170.;
    assert_eq!(h.resume(), 170.);
    h.seconds = 171.;
    assert_eq!(h.resume(), 0.);
    h.seconds = 40.;
    p.record(h);
    p.mark("work", 2);
    assert!(p.entry("work").unwrap().completed);
    assert_eq!(p.resume("work"), 0.);
    p.mark("work", 3);
    assert_eq!(p.resume("work"), 40.);
    p.mark("never-seen", 4);
    p.mark("never-seen", 5);
    assert!(p.entry("never-seen").is_none());
}
#[test]
fn providers_preserve_origin_and_reject_invalid_addresses() {
    let full = provider::source(
        "https://media.invalid/base/get.php?username=alice&password=test&output=ts",
        "",
        "",
        true,
    )
    .unwrap();
    let parts = provider::source("https://media.invalid/base", "alice", "synthetic", true).unwrap();
    assert!(matches!(full, Source::Xtream { .. }));
    assert_eq!(scope(&full), scope(&parts));
    assert_ne!(
        scope(&parts),
        scope(&provider::source("https://media.invalid/base", "bob", "test", true).unwrap())
    );
    assert!(matches!(
        provider::source(
            "https://media.invalid/get.php?username=a&password=b",
            "",
            "",
            false
        ),
        Ok(Source::Playlist(_))
    ));
    for raw in [
        "javascript:x",
        "data:video/x",
        "file:///tmp/v",
        "https://user:pass@media.invalid/x",
        "ftp://invalid.test/x",
        "https://media.invalid/\n",
    ] {
        assert!(!provider::remote(raw))
    }
}
#[test]
fn provider_plans_all_six_authenticated_sections() {
    let source = provider::source("https://media.invalid", "demo", "sample", true).unwrap();
    let urls = provider::parts(&source, ACCOUNT).unwrap();
    assert_eq!(urls.len(), 6);
    for (u, action) in urls.into_iter().zip([
        "get_live_categories",
        "get_live_streams",
        "get_vod_categories",
        "get_vod_streams",
        "get_series_categories",
        "get_series",
    ]) {
        assert!(u.contains(action))
    }
    assert!(provider::parts(&source, br#"{"user_info":{"auth":0}}"#).is_err());
}
#[test]
fn xtream_movies_series_episode_ids_and_portability() {
    let source = provider::source("https://media.invalid", "demo", "sample", true).unwrap();
    let c = dock_core::load_with(&source, |url| {
        let body = if url.contains("categories") {
            r#"[{"category_id":"9","category_name":"Aventure"}]"#
        } else if url.contains("get_live_streams") {
            r#"[{"stream_id":"5","name":"Télé"}]"#
        } else if url.contains("get_vod_streams") {
            r#"[{"stream_id":17,"name":"Aventure","category_id":"9"}]"#
        } else if url.contains("get_series") {
            r#"[{"series_id":"12","name":"Voyage"}]"#
        } else {
            std::str::from_utf8(ACCOUNT).unwrap()
        };
        Ok((url.into(), body.as_bytes().to_vec()))
    })
    .unwrap();
    let id = scope(&source);
    assert_eq!(c.items.len(), 3);
    assert_eq!(reference(&id, &c.items[0]), format!("{id}:live-5"));
    assert_eq!(reference(&id, &c.items[1]), format!("{id}:movie-17"));
    assert_eq!(c.items[1].group, "Aventure");
    let episodes=dock_core::episodes_with(&source,&c.items[2],|url|Ok((url.into(),br#"{"episodes":{"2":[{"id":"4","title":"Voyage","episode_num":5}],"1":[{"id":2,"title":"Start","episode_num":2}]}}"#.to_vec()))).unwrap();
    assert_eq!(episode_numbers(&episodes[1]), (Some(2), Some(5)));
    assert_eq!(reference(&id, &episodes[0]), format!("{id}:episode-12-2"));
    let mut f = Family::default();
    f.me_mut().favorite("movie", &reference(&id, &c.items[1]));
    let backup = f.backup(1).unwrap();
    assert!(!backup.contains("media.invalid"));
    assert!(!backup.contains("sample"));
    assert!(!backup.contains("demo"));
}
#[test]
fn m3u_fingerprint_matches_browser_checksum() {
    let c = dock_core::parse_m3u(M3U, "").unwrap();
    assert_eq!(c.items.len(), 2);
    assert_eq!(reference("s", &c.items[1]), "s:m3u-z845qg-1s4ndoa");
    let guide=dock_core::parse_xmltv(br#"<tv><programme channel="fr" start="20240101000000 +0000" stop="20240101010000 +0000"><title>Minuit</title></programme></tv>"#).unwrap();
    assert_eq!(guide.schedule(&c.items[0])[0].title, "Minuit");
}
#[test]
fn search_criteria_and_natural_sort() {
    assert_eq!(minutes("2011 · 1 h 48 · Aventure"), Some(108));
    assert_eq!(minutes("film · 2h10"), Some(130));
    assert_eq!(minutes("01:21:02"), Some(82));
    assert_eq!(minutes("04:70:30"), None);
    let q = Query {
        text: "ete".into(),
        genre: "drame".into(),
        person: "Chloé".into(),
        min_minutes: Some(100),
        max_year: Some(2022),
        watched: "any".into(),
        ..Default::default()
    }
    .normalized();
    assert!(q.accepts(&fold("Été · Drame · Chloé · 2019 · 1 h 45"), None));
    assert!(!q.accepts(&fold("Été · Drame · Chloé · 2025 · 2h30"), None));
    assert!(natural_key("Épisode 2") < natural_key("Episode 11"));
}
#[test]
fn automatic_alternatives_exclude_remakes_special_editions_and_episodes() {
    let movie = |s: &str| Item {
        title: s.into(),
        kind: Kind::Movie,
        ..Default::default()
    };
    assert_eq!(
        work_key(&movie("Journée (2020) UHD")),
        work_key(&movie("VF Journée (2020) HD"))
    );
    assert_ne!(
        work_key(&movie("Journée (2020)")),
        work_key(&movie("Journée (2023)"))
    );
    assert_ne!(
        work_key(&movie("Journée (2020)")),
        work_key(&movie("Journée (2020) IMAX"))
    );
    assert!(work_key(&movie("Titre sans année")).is_none());
    assert_eq!(level("VF 2160p"), 2160);
}
#[test]
fn retry_and_decoder_selection() {
    use player::Engine;
    assert_eq!(
        candidates("https://media.invalid/tv.m3u8", true, "auto", true),
        vec![Hls, Native]
    );
    assert_eq!(
        candidates("https://media.invalid/film.m3u8", false, "auto", true),
        vec![Native, Hls]
    );
    assert_eq!(
        candidates(
            "https://media.invalid/channel?output=ts",
            true,
            "auto",
            false
        ),
        vec![Ts, Native]
    );
    assert_eq!(
        candidates("data:unsafe", false, "auto", false),
        Vec::<Engine>::new()
    );
    assert_eq!(reconnect(0, false), Some(0));
    assert_eq!(reconnect(5, false), Some(20000));
    assert_eq!(reconnect(6, false), None);
    assert_eq!(reconnect(100, true), Some(30000));
}
#[test]
fn refresh_policy() {
    assert!(!due(300000000., "manual", true));
    assert!(due(0., "launch", true));
    assert!(!due(90000000., "launch", false));
    assert!(due(86400000., "1", false));
    assert!(!due(86400000., "3", false));
    assert!(due(259200000., "3", false));
}
#[test]
fn original_grid_fits_whole_rows() {
    let g = screen::grid(1106., 587., 7, 5.08248, 1.5, 0., false);
    assert_eq!(g.lanes, 6);
    assert!((g.width - 180.098).abs() < 0.01);
    assert!((g.dy - 15.5687).abs() < 0.01);
    let live = screen::grid(1106., 788., 5, 5.08248, 9. / 16., 13.892 * 3.2, false);
    assert_eq!(live.lanes, 4);
    assert!((live.width - 250.83).abs() < 0.1);
    let small = screen::grid(240., 128., 2, 2., 1.5, 0., true);
    assert!(small.width >= 36.);
    assert!(small.lanes > 0);
}

#[test]
fn routes_and_remote_grid_keys() {
    use navigation::*;
    assert_eq!(route("#favoris"), Some("stars"));
    assert_eq!(route("#recherche"), Some("all"));
    assert_eq!(route("#reglages"), Some("settings"));
    assert_eq!(route("#evil"), None);
    let next = |key, at, horizontal| next_index(key, at, 1002, 5, 4, horizontal);
    assert_eq!(next("ArrowDown", 996, false), Some(1001));
    assert_eq!(next("ArrowDown", 999, false), Some(1001));
    assert_eq!(next("ArrowDown", 1001, false), None);
    assert_eq!(next("ArrowRight", 4, false), None);
    assert_eq!(next("ArrowLeft", 5, false), None);
    assert_eq!(next("ArrowRight", 997, true), Some(1001));
    assert_eq!(next("PageDown", 19, true), Some(39));
    assert_eq!(next("PageUp", 19, false), Some(0));
    assert_eq!(next("End", 9, false), Some(1001));
    assert_eq!(next("Home", 1001, true), Some(0));
}
#[test]
fn recommendations_respect_hidden_categories_and_separators() {
    for name in [
        "XXX",
        "Adultes",
        "Adulti",
        "FR / 18+",
        "Con 18+",
        "Érotique",
    ] {
        assert!(!home::recommendable(name, "A"))
    }
    assert!(!home::recommendable("Films", "• · --"));
    assert!(home::recommendable("France 18", "France 18"));
    assert!(home::recommendable("Cinéma", "Été"));
}
#[test]
fn xmltv_and_m3u_replay_clip_to_available_window() {
    let input = r#"#EXTM3U
#EXTINF:-1 tvg-id="news" catchup="default" catchup-days="2" catchup-source="https://media.invalid/archive.ts?s={utc}&d={duration}",Live
https://media.invalid/tv/2.ts"#;
    let list = dock_core::parse_m3u(input, "").unwrap();
    let ch = &list.items[0];
    let guide=dock_core::parse_xmltv(br#"<tv><programme channel="news" start="20240101010000 +0100" stop="20240101020000 +0100"><title>Night</title></programme></tv>"#).unwrap();
    let p = &guide.schedule(ch)[0];
    let replay = |t| dock_core::replay_url(&Source::Playlist(String::new()), ch, p, t);
    assert_eq!(p.start, 1_704_067_200);
    assert_eq!(
        replay(p.start + 73).as_deref(),
        Some("https://media.invalid/archive.ts?s=1704067200&d=73")
    );
    assert_eq!(
        replay(p.end + 1).as_deref(),
        Some("https://media.invalid/archive.ts?s=1704067200&d=3600")
    );
    assert_eq!(replay(p.start), None);
    assert_eq!(replay(p.start + 172801), None);
}
#[test]
fn network_policy_honors_bitrate_and_retries() {
    let mut p = Connection {
        bitrate: 4,
        attempts: 2,
        ..Default::default()
    };
    assert!(p.accepts_level(1080, 4_000_000, 1080));
    assert!(!p.accepts_level(1080, 4_000_001, 1080));
    assert!(!p.accepts_level(2160, 3_000_000, 1080));
    assert!(p.retry(false, 1));
    assert!(!p.retry(false, 2));
    assert!(p.retry(true, 100));
    p.live = false;
    assert!(!p.retry(true, 0));
    p.vod = false;
    assert!(!p.retry(false, 0));
}

#[test]
fn portable_binding_multiple_sources_is_atomic_and_declined_aliases_stay_distinct() {
    let mut f = Family::restore(LEGACY).unwrap();
    let a = f.aliases().into_iter().next().unwrap();
    let b = "88996733-5888-4411-a567-86ba7abc1234".to_owned();
    f.me_mut().portable_state.favorite_lists[0]
        .ids
        .insert(format!("{b}:movie-2"));
    let invalid = f
        .clone()
        .associate(&[(a.clone(), a.clone()), (b.clone(), a.clone())]);
    assert!(invalid.is_err());
    let untouched = f
        .clone()
        .associate(&[(a.clone(), String::new()), (b.clone(), String::new())])
        .unwrap();
    assert_eq!(untouched.aliases().len(), 2);
    assert!(!untouched.aliases().contains(&a) && !untouched.aliases().contains(&b));
    assert!(untouched.backup(1_700_000_000_000).is_ok());
    let switched = f
        .associate(&[(a.clone(), b.clone()), (b.clone(), a.clone())])
        .unwrap();
    assert!(switched.me().fav(&format!("{b}:movie-1")));
    assert!(switched.me().fav(&format!("{a}:movie-2")));
    assert_eq!(switched.me().resume(&format!("{b}:movie-1")), 52.);
    let out = switched.backup(1_700_000_000_000).unwrap();
    assert_eq!(
        Family::restore(&out).unwrap().aliases(),
        BTreeSet::from([a, b])
    );
}
#[test]
fn system_language_follows_supported_browser_priority() {
    assert_eq!(resolve_language("en-AU", || unreachable!()), "en");
    assert_eq!(resolve_language("fr", || unreachable!()), "fr");
    assert_eq!(
        resolve_language("system", || vec![
            "ar".to_string(),
            "fr_CA".to_string(),
            "en".to_string()
        ]),
        "fr"
    );
    assert_eq!(resolve_language("es", || vec!["de-CH".to_string()]), "en");
}

#[test]
fn hbbtv_keys_and_reserved_bindings_match_hardware() {
    use remote::*;
    for (code, name) in [
        (461, "BrowserBack"),
        (403, "ColorF0Red"),
        (415, "MediaPlay"),
        (19, "MediaPause"),
        (413, "MediaStop"),
        (417, "MediaFastForward"),
    ] {
        assert_eq!(token("Unidentified", code).as_deref(), Some(name));
        assert_eq!(token(name, 0).as_deref(), Some(name));
    }
    for key in [
        "F5",
        "F11",
        "F12",
        "VolumeUp",
        "Power",
        "BrowserHome",
        "AudioVolumeUp",
        "AudioVolumeMute",
        "Tab",
        "Dead",
        "Process",
    ] {
        assert_eq!(token(key, 0), None);
    }
    for code in [0, 175, 229] {
        assert_eq!(token("Unidentified", code), None);
    }
    assert_eq!(token("GoBack", 0).as_deref(), Some("BrowserBack"));
    assert_eq!(token("NumpadEnter", 0).as_deref(), Some("Enter"));
    assert_eq!(token("Unidentified", 9999).as_deref(), Some("Code:9999"));
    assert_eq!(token("m", 0).as_deref(), Some("Letter:m"));
    assert_eq!(label("Letter:m"), "M");
    assert_eq!(label("Character:/"), "/")
}
#[test]
fn profiles_are_independent_conflicts_disable_only_the_preceding_action() {
    use remote::*;
    let mut p = Appearance {
        device: "keyboard".into(),
        ..Default::default()
    };
    assert_eq!(effective(&p, "films"), "Letter:f");
    assert!(conflict(&p, "ArrowDown", "films"));
    assert_eq!(custom(&p, "ArrowDown"), None);
    assert!(assign(&mut p, "films", "ArrowDown"));
    assert_eq!(custom(&p, "ArrowDown"), Some("films"));
    assert_eq!(custom(&p, "Letter:f"), Some(""));
    assert!(!assign(&mut p, "films", "Escape"));
    assert!(!assign(&mut p, "films", "Power"));
    assert!(!assign(&mut p, "pointer", "Letter:p"));
    p.device = "android-basic".into();
    assert_eq!(custom(&p, "ArrowDown"), None);
    assert!(assign(&mut p, "films", "ColorF0Red"));
    let mut p: Appearance = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert_eq!(custom(&p, "ColorF0Red"), Some("films"));
    p.device = "keyboard".into();
    assert_eq!(custom(&p, "ArrowDown"), Some("films"));
    assert!(assign(&mut p, "films", "Letter:m"));
    assert_eq!(custom(&p, "ArrowDown"), None);
}

#[test]
fn recent_searches_are_local_to_each_viewer_and_bounded() {
    let mut family = Family::restore(LEGACY).unwrap();
    let options = family.options();
    for invalid in [
        " ",
        "x",
        "https://example.invalid",
        "api_key=ignored",
        "a\nb",
    ] {
        assert!(!options.record_search(invalid));
    }
    for i in 0..7 {
        assert!(options.record_search(&format!("Recherche {i}")));
    }
    assert!(options.record_search("  récherche 3  "));
    assert_eq!(
        options.searches,
        [
            "récherche 3",
            "Recherche 6",
            "Recherche 5",
            "Recherche 4",
            "Recherche 2",
            "Recherche 1"
        ]
    );
    assert!(!options.record_search("récherche 3"));
    family.active = 1 - family.active;
    assert!(family.options().searches.is_empty());
    assert!(!family.backup(1700000000000).unwrap().contains("récherche"));
}

#[test]
fn edit_undo_stays_in_memory_and_its_own_profile() {
    let mut family = Family::restore(LEGACY).unwrap();
    let old_name = family.me().name.clone();
    let mut edited = family.me().clone();
    edited.name = "Parent".into();
    family.edit(edited.clone());
    assert!(family.can_undo());
    let saved = serde_json::to_string(&family).unwrap();
    assert!(!saved.contains("previous"));
    assert!(!serde_json::from_str::<Family>(&saved).unwrap().can_undo());
    assert!(family.undo());
    assert_eq!(family.me().name, old_name);
    assert!(!family.undo());
    family.edit(edited.clone());
    family.me_mut().name = "Nouveau nom".into();
    assert!(!family.undo());
    assert_eq!(family.me().name, "Nouveau nom");
    family.edit(edited);
    family.active = 1 - family.active;
    assert!(!family.undo());
}

#[test]
fn player_clock_and_channel_number_match_original() {
    assert_eq!(elapsed(20.), "0:20");
    assert_eq!(elapsed(3599.), "59:59");
    assert_eq!(elapsed(3665.), "1:01:05");
    let list = M3U.replace("tvg-id=", "tvg-chno=\"42\" tvg-id=");
    let items = dock_core::parse_m3u(&list, "https://media.invalid")
        .unwrap()
        .items;
    assert_eq!(items[0].channel_number, Some(42));
    assert_eq!(items[1].channel_number, None);
}

#[test]
fn series_alerts_do_not_reannounce_known_or_missing_episodes() {
    let mut s = Follow::default();
    let episodes = |keys: &[&str]| {
        keys.iter()
            .copied()
            .map(String::from)
            .collect::<BTreeSet<_>>()
    };
    assert!(s.observe(episodes(&["s:1"]), 1));
    assert!(s.new.is_empty());
    assert!(s.observe(episodes(&["s:1", "s:2", "s:3"]), 2));
    assert_eq!(s.new, episodes(&["s:2", "s:3"]));
    assert!(!s.observe(BTreeSet::new(), 3));
    assert_eq!(s.new, episodes(&["s:2", "s:3"]));
    s.new.remove("s:2");
    assert!(s.observe(episodes(&["s:1", "s:2", "s:4"]), 4));
    assert_eq!(s.new, episodes(&["s:4"]));
}

#[test]
fn alternative_versions_accept_provider_year_and_respect_ambiguous_names() {
    let movie = |title: &str, year| {
        work_key(&Item {
            title: title.into(),
            kind: Kind::Movie,
            year,
            ..Default::default()
        })
    };
    let target = movie("Dune (2021)", None);
    assert!(target.is_some());
    for name in [
        "Dune FRENCH (2021)",
        "Dune | English (2021)",
        "Dune TRUEFRENCH HD (2021)",
        "Dune (2021 VF) HD",
        "Dune (VF)(2021)",
        "FR - Dune (2021) HD",
        "EN - Dune (2021) 4K",
    ] {
        assert_eq!(movie(name, None), target, "{name}");
    }
    assert_eq!(movie("Dune WEBRip 2160p", Some(2021)), target);
    assert_ne!(movie("Dune (1984)", None), target);
    assert!(movie("Dune (1984)", Some(2021)).is_none());
    assert!(movie("Dune 2160p", None).is_none());
    assert!(movie("1984 HD", None).is_none());
    assert_ne!(
        movie("Johnny English (2003)", None),
        movie("Johnny (2003)", None)
    );
    assert_ne!(
        movie("Voyage en France (2020)", None),
        movie("Voyage France (2020)", None)
    );
    assert_ne!(
        movie("La Longue Marche", Some(2021)),
        movie("La Marche", Some(2021))
    );
    assert!(movie("Dune S01E02 (2021)", None).is_none());
    assert_ne!(
        movie("Archives (1914-1918) (2021)", None),
        movie("Archives (2021)", None)
    );
}

#[test]
fn channel_alternatives_preserve_regions_and_time_shifts() {
    let channel = |title: &str, group: &str, guide: &str| {
        work_key(&Item {
            title: title.into(),
            group: group.into(),
            guide_id: guide.into(),
            kind: Kind::Live,
            ..Default::default()
        })
    };
    let base = channel("France 2 FHD", "FR", "same");
    assert_eq!(base, channel("France 2 HD", "FR", "same"));
    assert_ne!(base, channel("France 2 +1 HD", "FR", "same"));
    assert_ne!(base, channel("France 2 Nord", "FR", "same"));
    assert_ne!(base, channel("France 2 FHD", "BE", "same"));
    assert_ne!(base, channel("France 2 FHD", "FR", "other"));
    assert!(channel("France 2 FHD", "FR", "").is_none());
}

#[test]
fn explicit_version_choice_key_survives_reordering_without_clear_text() {
    let movie = |title: &str| Item {
        title: title.into(),
        kind: Kind::Movie,
        year: Some(2022),
        ..Default::default()
    };
    let hd = movie("Archive HD");
    let sd = movie("Archive SD");
    let key = version_key("scope", &hd).unwrap();
    assert_eq!(version_key("scope", &sd).as_ref(), Some(&key));
    assert_ne!(version_key("other", &sd).as_ref(), Some(&key));
    assert!(!key.contains("archive"));
}
