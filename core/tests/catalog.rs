use dock_core::*;
use url::Url;

fn login() -> Source {
    Source::parse(
        "https://tv.invalid:8080/proxy/get.php?username=u%2Bv&password=p%2Fw&type=m3u_plus",
    )
    .unwrap()
}

fn action(url: &str) -> String {
    let url = Url::parse(url).unwrap();
    assert_eq!(url.path(), "/proxy/player_api.php");
    let field = |key| {
        url.query_pairs()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.into_owned())
    };
    assert_eq!(field("username").as_deref(), Some("u+v"));
    assert_eq!(field("password").as_deref(), Some("p/w"));
    field("action").unwrap_or_default()
}

#[test]
fn m3u_follows_redirects_attributes_and_url_routes() {
    let raw="\u{feff}#EXTM3U x-tvg-url=\"guide.xml.gz,other.xml\"\r\n\
        #EXTINF:-1 tvg-id='t1' tvg-name = \"Télé, Sud\" tvg-logo=\"../image.png\" group-title=\"FR | Films\" type=live,Ignored\n\
        #EXTGRP:Not inherited\n../movie/u/p/23.ts\n\
        #EXTINF:-1,Soleil, le retour\n/movie/u/p/99.mp4\n\
        #EXTINF:-1,duplicate\n/movie/u/p/99.mp4\n\
        #EXTINF:-1,Les vacances\n#EXTGRP:FR - Séries\nseries.mkv\n\
        #EXTINF:-1,Unrelated\nfile:///tmp/other\n\
        #EXTINF:-1,Malformed\njavascript:evil()";
    let source = Source::parse("https://source.invalid/list").unwrap();
    let catalog = load_with(&source, |_| {
        Ok((
            "https://redirect.invalid/store/list.m3u".into(),
            raw.as_bytes().into(),
        ))
    })
    .unwrap();
    assert_eq!(
        catalog.guide_url.as_deref(),
        Some("https://redirect.invalid/store/guide.xml.gz")
    );
    let items = &catalog.items;
    assert_eq!(items.len(), 3);
    assert_eq!(items[0].title, "Télé, Sud");
    assert_eq!(items[0].kind, Kind::Live);
    assert_eq!(items[0].guide_id, "t1");
    assert_eq!(items[0].logo, "https://redirect.invalid/image.png");
    assert_eq!(items[1].title, "Soleil, le retour");
    assert_eq!(items[1].kind, Kind::Movie);
    assert_eq!(items[1].group, "Sans catégorie");
    assert_eq!(items[2].kind, Kind::Series);
    assert_eq!(
        catalog.search("tele FILMS sud", Some(Kind::Live), None),
        [0]
    );
    assert_eq!(catalog.search("  ", None, Some("FR - Séries")), [2]);
    assert!(catalog
        .search("FR film", Some(Kind::Movie), None)
        .is_empty());
    assert_eq!(episodes(&source, &items[2]).unwrap()[0].kind, Kind::Episode);
}

#[test]
fn local_playlist_and_remote_hls() {
    let path = std::env::temp_dir().join(format!("dock-{}-local playlist.m3u", std::process::id()));
    std::fs::File::create_new(&path).unwrap();
    std::fs::write(&path, "#EXTM3U\n#EXTINF:-1,Test\nhttps://cdn.invalid/1.ts").unwrap();
    let source = Source::parse(Url::from_file_path(&path).unwrap().as_str()).unwrap();
    let result = load(&source);
    std::fs::remove_file(path).unwrap();
    assert_eq!(result.unwrap().items[0].title, "Test");
    let url = "https://cdn.invalid/playlist.m3u8";
    let hls="#EXTM3U\n#EXT-X-TARGETDURATION:5\n#EXTINF:5,\nchunk-1.ts\n#EXTINF:5,\nchunk-2.ts\n#EXT-X-ENDLIST";
    let catalog = parse_m3u(hls, url).unwrap();
    assert_eq!(catalog.items.len(), 1);
    assert_eq!(catalog.items[0].url, url);
    assert_eq!(catalog.items[0].kind, Kind::Movie);
    assert!(parse_m3u("<html>error</html>", url).is_err());
    assert!(parse_m3u("not a playlist", url).is_err());
}

#[test]
fn credentials_stay_opaque_and_account_scoped() {
    let first = login();
    let next = Source::Xtream {
        server: "https://tv.invalid:8080/proxy/".into(),
        username: "u+v".into(),
        password: "new".into(),
    };
    assert_eq!(first.id(), next.id());
    assert!(first.id().chars().all(|c| c.is_ascii_hexdigit()));
    for raw in [
        "https://tv.invalid/get.php?username=x",
        "",
        "ftp://tv.invalid",
        "https://user:pass@tv.invalid/",
    ] {
        assert!(Source::parse(raw).is_err());
    }
    let error = load_with(&first, |_| {
        Ok((
            "".into(),
            br#"{"user_info":{"auth":0,"status":"Expired","message":"secret"}}"#.to_vec(),
        ))
    })
    .err()
    .unwrap();
    assert!(error.contains("expiré") && !error.contains("secret"));
}

#[test]
fn provider_catalog_and_seasons() {
    let mut calls = 0;
    let catalog=load_with(&login(),|url|{
        calls+=1;
        let reply=match action(url).as_str(){
            ""=>r#"{"user_info":{"auth":"1"},"server_info":{"timezone":"Europe/Paris"}}"#,
            "get_live_categories"=>r#"{"categories":[{"category_id":"1","category_name":"Info"}]}"#,
            "get_live_streams"=>r#"[null,{"stream_id":5,"name":"News","category_id":1,"tv_archive":1,"tv_archive_duration":"7","epg_channel_id":"news.fr"},{"stream_id":"5","name":"duplicate"}]"#,
            "get_vod_streams"=>r#"{"2":{"stream_id":7,"name":"C","direct_source":"https://media.invalid/c.mov"},"01":{"stream_id":"5","name":"A","container_extension":"MKV"},"1":{"stream_id":6,"name":"B","direct_source":"file:///bad"}}"#,
            "get_series"=>r#"{"series":[{"name":"S","series_id":5,"cover":"https://media.invalid/poster"}]}"#,
            _=>"[]",
        };
        Ok((url.to_owned(),reply.as_bytes().to_owned()))
    }).unwrap();
    assert_eq!(calls, 7);
    let list = &catalog.items;
    assert_eq!(
        list.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(),
        ["News", "A", "B", "C", "S"]
    );
    assert_eq!(list[0].group, "Info");
    assert_eq!(list[0].guide_id, "news.fr");
    assert_eq!(list[0].catchup.as_ref().unwrap().days, 7);
    assert_eq!(
        list[0].url,
        "https://tv.invalid:8080/proxy/live/u+v/p%2Fw/5.m3u8"
    );
    assert_ne!(list[0].id, list[1].id);
    assert!(list[1].url.ends_with("/5.mkv"));
    assert!(list[2].url.ends_with("/6.mp4"));
    assert_eq!(list[3].url, "https://media.invalid/c.mov");
    assert_eq!(
        Url::parse(catalog.guide_url.as_ref().unwrap())
            .unwrap()
            .path(),
        "/proxy/xmltv.php"
    );
    let episodes=episodes_with(&login(),&list[4],|url|{
        assert_eq!(action(url),"get_series_info");
        assert!(url.contains("&series_id=5"));
        Ok((url.into(),br#"{"episodes":{"2":[{"id":11,"episode_num":"1"}],"1":[{"id":7,"episode_num":2,"title":"B"},null,{"episode_id":6,"episode_num":1,"title":"A","container_extension":"../","info":{"container_extension":"avi","plot":"Story"}},{"id":6}]}}"#.to_vec()))
    }).unwrap();
    assert_eq!(episodes.len(), 3);
    assert_eq!(episodes[0].description, "Story");
    assert_eq!(episodes[0].group, "S · Saison 1");
    assert!(episodes[0].url.ends_with("/6.avi"));
    assert!(episodes[1].title.ends_with("B"));
    assert_eq!(episodes[2].group, "S · Saison 2");
    assert!(episodes_with(&login(), &list[0], |_| panic!()).is_err());
}

#[test]
fn malformed_section_does_not_leak_partial_rows() {
    let catalog = load_with(&login(), |url| {
        let reply = match action(url).as_str() {
            "" => r#"{"user_info":{"auth":true}}"#,
            "get_live_streams" => r#"[{"stream_id":5,"name":"Partial"},"#,
            "get_series" => r#"[{"series_id":"1","name":"Complete"}]"#,
            _ => return Err("Service indisponible".into()),
        };
        Ok((url.into(), reply.as_bytes().into()))
    })
    .unwrap();
    assert_eq!(catalog.items.len(), 1);
    assert_eq!(catalog.items[0].title, "Complete");
}

#[test]
fn normalize_protocol_typos_without_changing_provider() {
    for raw in [
        "http//tv.invalid:9000",
        "http:/tv.invalid:9000",
        "http;//tv.invalid:9000",
        "HTTP ://tv.invalid:9000",
    ] {
        let Source::Playlist(value) = Source::parse(raw).unwrap() else {
            panic!()
        };
        assert_eq!(value, "http://tv.invalid:9000/");
    }
    for raw in [
        "http",
        "http://http",
        "https://https",
        "http/http",
        "https://bad host.invalid/list",
    ] {
        assert!(Source::parse(raw).is_err());
    }
}

#[test]
fn replay_header_defaults_and_channel_overrides() {
    let catalog=parse_m3u("#extm3u\u{a0}catchup='append' catchup-days='5' catchup-source='?t={utc}' catchup-correction='-1'\n\
        #EXTINF:-1,One\nhttps://media.invalid/1.ts\n\
        #EXTINF:-1 catchup='shift' catchup-days='2' catchup-correction='2',Two\nhttps://media.invalid/2.ts\n\
        #EXTINF:-1 timeshift='3',Three\nhttps://media.invalid/3.ts","").unwrap();
    let settings: Vec<_> = catalog
        .items
        .iter()
        .map(|item| {
            let c = item.catchup.as_ref().unwrap();
            (c.mode.as_str(), c.days, c.correction_seconds)
        })
        .collect();
    assert_eq!(
        settings,
        [
            ("append", 5, -3600),
            ("shift", 2, 7200),
            ("shift", 3, -3600)
        ]
    );
}

#[test]
fn refresh_movie_info_preserves_playback_fallbacks_and_signed_trailers() {
    let source = login();
    let movie = Item {
        id: format!("{}:movie:55", source.id()),
        kind: Kind::Movie,
        url: "https://cdn.invalid/55.mkv".into(),
        ..Default::default()
    };
    let trailer = format!(
        "https://cdn.invalid/preview.MP4?signature={}",
        "a%2Bb".repeat(900)
    );
    let response = serde_json::json!({
        "info":{"rating":"0","rating_5based":"4,1","youtube_trailer":"abcdefghijk","tmdb_id":"55"},
        "movie_data":{"container_extension":" MP4 ","direct_source":"https://cdn.invalid/55.m3u8","trailer_url":trailer,"plot":"Résumé"}
    });
    let info = movie_info_with(&source, &movie, |url| {
        assert_eq!(action(url), "get_vod_info");
        assert!(url.contains("&vod_id=55"));
        Ok((url.into(), serde_json::to_vec(&response).unwrap()))
    })
    .unwrap();
    assert_eq!(
        info.playback_urls,
        [
            "https://tv.invalid:8080/proxy/movie/u+v/p%2Fw/55.mp4",
            "https://cdn.invalid/55.m3u8",
            "https://cdn.invalid/55.mkv"
        ]
    );
    assert_eq!(info.tmdb_id, Some(55));
    assert_eq!(info.description, "Résumé");
    assert_eq!(info.trailer, Some(trailer));
    assert_eq!(info.rating, Some(8.2));
    assert!(movie_info_with(&source, &movie, |url| Ok((
        url.into(),
        br#"{"error":"unavailable"}"#.to_vec()
    )))
    .is_err());
}

#[test]
fn rejects_downgrades_and_json_without_losing_relative_urls() {
    let base = "https://media.invalid/store/list.m3u";
    let source = Source::parse(base).unwrap();
    assert!(load_with(&source, |_| Ok((
        "http://media.invalid/list".into(),
        b"https://media.invalid/video.mp4".to_vec()
    )))
    .is_err());
    assert!(parse_m3u(r#"{"error":"https://media.invalid/login"}"#, base).is_err());
    let catalog = parse_m3u("#EXTM3U\n#EXT-X-PROVIDER:demo\n#EXTINF:-1,\nplay.ts", base).unwrap();
    assert_eq!(catalog.items[0].url, "https://media.invalid/store/play.ts");
}

#[test]
fn multi_section_failure_keeps_earlier_statuses_and_no_login() {
    let result = load_with(&login(), |url| match action(url).as_str() {
        "" => Ok((url.into(), br#"{"user_info":{"auth":true}}"#.to_vec())),
        "get_live_categories" => Err("HTTP 521.".into()),
        "get_vod_streams" => Err("HTTP 503.".into()),
        _ => Ok((url.into(), b"[]".to_vec())),
    })
    .err()
    .unwrap();
    assert!(result.contains("HTTP 521") && result.contains("HTTP 503"));
    assert!(!result.contains("tv.invalid") && !result.contains("username"));
}

#[test]
fn live_numbers_use_provider_precedence_and_legacy_cache_default() {
    let list = parse_m3u("#EXTM3U\n#EXTINF:-1 channel-number=4 tvg-chno=' 27 ',One\nhttps://tv.invalid/1.ts\n#EXTINF:-1 channel-number=99999,Two\nhttps://tv.invalid/2.ts\n#EXTINF:-1 tvg-chno=0 channel-number=3,Three\nhttps://tv.invalid/3.ts\n#EXTINF:-1 tvg-chno=100000,Four\nhttps://tv.invalid/4.ts\n#EXTINF:-1 tvg-chno=99,Movie\nhttps://tv.invalid/movie/u/p/5.mp4", "").unwrap();
    assert_eq!(
        list.items
            .iter()
            .map(|it| it.channel_number)
            .collect::<Vec<_>>(),
        [Some(27), Some(99999), None, None, None]
    );
    let bytes = serde_json::to_string(&list.items[2]).unwrap();
    assert!(!bytes.contains("channel_number"));
    assert_eq!(
        serde_json::from_str::<Item>(&bytes).unwrap().channel_number,
        None
    );
}

#[test]
fn xtream_accepts_numeric_or_text_live_numbers_only() {
    let catalog = load_with(&login(), |url| {
        let data = match action(url).as_str() {
            "" => r#"{"user_info":{"auth":1}}"#,
            "get_live_streams" => r#"[{"name":"TV1","num":570,"stream_id":1},{"name":"TV2","num":"025","stream_id":2}]"#,
            "get_vod_streams" => r#"[{"name":"Film","num":7,"stream_id":8}]"#,
            _ => "[]",
        };
        Ok((url.into(), data.as_bytes().into()))
    }).unwrap();
    assert_eq!(
        catalog
            .items
            .iter()
            .map(|it| it.channel_number)
            .collect::<Vec<_>>(),
        [Some(570), Some(25), None]
    );
}

#[test]
fn xtream_added_day_falls_back_to_modification_without_wrapping() {
    let list=load_with(&login(),|url| {
        let data=match action(url).as_str() {
            ""=>r#"{"user_info":{"auth":1}}"#,
            "get_vod_streams"=>r#"[{"name":"A","stream_id":1,"added":"946684801","last_modified":946771200},{"name":"B","stream_id":2,"added":"bad","last_modified":946771200},{"name":"C","stream_id":3,"added":946684800},{"name":"D","stream_id":4,"added":9999999999999}]"#,
            _=>"[]"
        };
        Ok((url.into(),data.as_bytes().into()))
    }).unwrap();
    assert_eq!(
        list.items.iter().map(|it| it.added_on).collect::<Vec<_>>(),
        [Some(0), Some(1), None, None]
    );
}
#[test]
fn provider_scores_preserve_thousandths_and_fall_back_to_five_stars() {
    let data=load_with(&login(),|url|{
        let body=match action(url).as_str(){
            ""=>r#"{"user_info":{"auth":1}}"#,
            "get_vod_streams"=>r#"[{"name":"Film","stream_id":1,"rating":"7,993 / 10","year":"2022-01-02"},{"name":"Film2","stream_id":2,"rating":72},{"name":"Film3","stream_id":3,"rating":0,"rating_5based":"4.2"}]"#,
            _=>"[]"
        };
        Ok((url.into(),body.as_bytes().into()))
    }).unwrap();
    assert_eq!(data.items[0].year, Some(2022));
    assert_eq!(
        data.items
            .iter()
            .map(|it| it.rating_milli)
            .collect::<Vec<_>>(),
        [Some(7993), Some(7200), Some(8400)]
    );
}

#[test]
fn genres_survive_provider_import_and_legacy_caches() {
    let list=load_with(&login(),|url| {
        let data=match action(url).as_str() {
            ""=>r#"{"user_info":{"auth":1}}"#,
            "get_vod_streams"=>r#"[{"name":"F","stream_id":1,"genre":" Action / Drame "},{"name":"G","stream_id":2,"genres":"Thriller"}]"#,
            _=>"[]"
        };
        Ok((url.into(),data.as_bytes().into()))
    }).unwrap();
    assert_eq!(list.items[0].genre.as_deref(), Some("Action / Drame"));
    assert_eq!(list.items[1].genre.as_deref(), Some("Thriller"));
    let m = parse_m3u(
        "#EXTM3U\n#EXTINF:-1 tvg-genre=\"Drame, Animation\",F\nhttps://example.invalid/film.mp4",
        "",
    )
    .unwrap();
    assert_eq!(m.items[0].genre.as_deref(), Some("Drame, Animation"));
    let mut legacy = serde_json::to_value(&list.items[0]).unwrap();
    legacy.as_object_mut().unwrap().remove("genre");
    assert!(serde_json::from_value::<Item>(legacy)
        .unwrap()
        .genre
        .is_none());
}
