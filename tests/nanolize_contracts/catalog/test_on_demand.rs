use dock_iptv_sdk::catalog::{
    episodes_with, load_with, movie_info_with, Item, Kind, MovieInfo, Source,
};

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("movie_fields_and_urls", movie_fields_and_urls),
        ("scores_and_trailers", scores_and_trailers),
        ("movie_failure_and_retry", movie_failure_and_retry),
        ("numbered_seasons", numbered_seasons),
        ("mixed_episode_arrays", mixed_episode_arrays),
        ("episode_errors_and_retry", episode_errors_and_retry),
        ("different_provider", different_provider),
    ]
}

fn titles() -> (Source, Item, Item) {
    let source = Source::parse("https://tv.invalid/p/get.php?username=u&password=p").unwrap();
    let list = load_with(&source, |url| {
        let reply = match url.split_once("&action=") {
            None => r#"{"user_info":{"auth":"1"}}"#,
            Some((_, "get_vod_streams")) => {
                r#"[{"stream_id":"a+b","name":"Movie","container_extension":"avi"}]"#
            }
            Some((_, "get_series")) => {
                r#"[{"series_id":"a/b","name":"Show","cover":"https://cdn.invalid/poster"}]"#
            }
            _ => "[]",
        };
        Ok((url.into(), reply.as_bytes().to_vec()))
    })
    .unwrap();
    let mut items = list.items.into_iter();
    (source, items.next().unwrap(), items.next().unwrap())
}

fn details(source: &Source, film: &Item, reply: &str) -> Result<MovieInfo, String> {
    movie_info_with(source, film, |url| {
        assert_eq!(url,"https://tv.invalid/p/player_api.php?username=u&password=p&action=get_vod_info&vod_id=a%2Bb");
        Ok((url.into(), reply.as_bytes().to_vec()))
    })
}

fn movie_fields_and_urls() {
    let (source, movie, _) = titles();
    let info = details(&source,&movie,r#"{
        "info":{"description":" Résumé ","original_title":" Un soir ","director":"null",
                "actors":" A, B ","tmdb":17,"rating":"7,25","rating_5based":"5",
                "youtube_trailer":"abcdefghijk","container_extension":"avi","direct_source":"https://cdn.invalid/alt"},
        "movie_data":{"plot":"Backup","director":"D","cast":"Other","genre":"Comédie",
                      "year":1998,"container_extension":" MKV ","direct_source":"https://cdn.invalid/v",
                      "trailer":"https://cdn.invalid/t.WebM?x=a%2Bb"}
    }"#).unwrap();
    assert_eq!(info.description, "Résumé");
    assert_eq!(info.original_title, "Un soir");
    assert_eq!(info.director, "D");
    assert_eq!(info.cast, "A, B");
    assert_eq!(info.genre, "Comédie");
    assert_eq!(info.release_date, "1998");
    assert_eq!(info.tmdb_id, Some(17));
    assert!((info.rating.unwrap() - 7.25).abs() < 0.00001);
    assert_eq!(
        info.trailer.as_deref(),
        Some("https://cdn.invalid/t.WebM?x=a%2Bb")
    );
    assert_eq!(
        info.playback_urls,
        [
            "https://tv.invalid/p/movie/u/p/a+b.mkv",
            "https://cdn.invalid/v",
            "https://cdn.invalid/alt",
            "https://tv.invalid/p/movie/u/p/a+b.avi",
        ]
    );
}

fn scores_and_trailers() {
    let (source, film, _) = titles();
    let watch = Some("https://www.youtube.com/watch?v=Az_b-123456");
    for (rating, half, input, score, preview) in [
        ("0", "4,35", "Az_b-123456", Some(8.7), watch),
        (
            "10",
            "1",
            "https://youtu.be/Az_b-123456?t=2",
            Some(10.0),
            watch,
        ),
        (
            "10.1",
            "5",
            "https://www.youtube-nocookie.com/embed/Az_b-123456",
            Some(10.0),
            watch,
        ),
        (
            "-1",
            "0",
            "https://youtube.com/watch?v=Az_b-123456&v=aaaaaaaaaaa",
            Some(0.0),
            None,
        ),
        (
            "0",
            "-1",
            "https://youtube.com.invalid/watch?v=Az_b-123456",
            Some(0.0),
            None,
        ),
        (
            "NaN",
            "5.01",
            "https://cdn.invalid/movie.mp4.txt",
            None,
            None,
        ),
    ] {
        let response = format!(
            r#"{{"info":{{"rating":"{rating}","rating_5based":"{half}","trailer_url":"{input}","tmdb_id":"0"}}}}"#
        );
        let info = details(&source, &film, &response).unwrap();
        if let Some(expected) = score {
            assert!((info.rating.unwrap() - expected).abs() < 0.00001);
        } else {
            assert!(info.rating.is_none());
        }
        assert_eq!(info.trailer.as_deref(), preview);
        assert_eq!(info.tmdb_id, None);
        assert_eq!(
            info.playback_urls,
            ["https://tv.invalid/p/movie/u/p/a+b.avi"]
        );
    }
}

fn movie_failure_and_retry() {
    let (source, film, _) = titles();
    for invalid in [
        "",
        r#"{"info":{},"movie_data":{}}"#,
        r#"{"info":{"name":"M"},"code":400}"#,
        r#"{"movie_data":{"plot":"Partial"},"message":"blocked"}"#,
        r#"{"info":{"name":"M"},"status":"error"}"#,
    ] {
        assert_eq!(
            details(&source, &film, invalid).err().as_deref(),
            Some("Réponse Xtream invalide.")
        );
    }
    let text = "é".repeat(4000);
    let response = format!(
        r#"{{"code":399,"movie_data":{{"storyline":"{text}!","container_extension":"AVI",
        "direct_source":"https://tv.invalid/p/movie/u/p/a+b.avi"}}}}"#
    );
    let info = details(&source, &film, &response).unwrap();
    assert_eq!(info.description, text);
    assert_eq!(
        info.playback_urls,
        ["https://tv.invalid/p/movie/u/p/a+b.avi"]
    );
    assert!(info.rating.is_none());
    assert_eq!(info.trailer, None);
}

fn open_series(source: &Source, show: &Item, body: &str) -> Result<Vec<Item>, String> {
    episodes_with(source, show, |url| {
        assert_eq!(url,"https://tv.invalid/p/player_api.php?username=u&password=p&action=get_series_info&series_id=a%2Fb");
        Ok((url.into(), body.as_bytes().to_vec()))
    })
}

fn numbered_seasons() {
    let (source, _, show) = titles();
    let entries=open_series(&source,&show,r#"{"episodes":{
        "10":[{"id":30,"name":"Finale","info":{"direct_source":"https://cdn.invalid/last"}}],
        "2":[{"id":"a/b","episode_num":5,"title":"Late","season":8,"container_extension":"/bad","info":{"container_extension":" TS ","plot":"Inner","movie_image":"https://cdn.invalid/late"},"plot":"Outer"},
             {"id":5,"episode_num":2,"title":"Early","direct_source":"https://cdn.invalid/first","overview":"Outer","movie_image":"https://cdn.invalid/mid"},
             {"id":"5","episode_num":1,"title":"Duplicate"},
             {"episode_id":6,"episode_num":"2","info":{"cover":"https://cdn.invalid/cover"}}]
    }}"#).unwrap();
    assert_eq!(
        entries
            .iter()
            .map(|e| (e.kind, e.group.as_str(), e.title.as_str()))
            .collect::<Vec<_>>(),
        [
            (Kind::Episode, "Show · Saison 2", "E2 · Early"),
            (Kind::Episode, "Show · Saison 2", "Épisode 2"),
            (Kind::Episode, "Show · Saison 2", "E5 · Late"),
            (Kind::Episode, "Show · Saison 10", "Finale"),
        ]
    );
    assert_eq!(
        entries.iter().map(|e| e.url.as_str()).collect::<Vec<_>>(),
        [
            "https://cdn.invalid/first",
            "https://tv.invalid/p/series/u/p/6.mp4",
            "https://tv.invalid/p/series/u/p/a%2Fb.ts",
            "https://cdn.invalid/last",
        ]
    );
    assert_eq!(
        entries.iter().map(|e| e.logo.as_str()).collect::<Vec<_>>(),
        [
            "https://cdn.invalid/mid",
            "https://cdn.invalid/cover",
            "https://cdn.invalid/late",
            "https://cdn.invalid/poster",
        ]
    );
    assert_eq!(entries[0].description, "Outer");
    assert_eq!(entries[2].description, "Inner");
    assert_eq!(entries[2].id, format!("{}:episode:a/b", show.id));
}

fn mixed_episode_arrays() {
    let (source, _, show) = titles();
    let entries = open_series(
        &source,
        &show,
        r#"{"episodes":[
        [{"id":"p","season":"3","episode_num":"1"},{"id":"q","episode_num":0}],
        [{"stream_id":"r","name":"Named"}],
        {"id":"s","episode_num":2,"name":"Special"},
        {"id":"t","season":1,"episode_num":"bad","title":"Bonus"}]}"#,
    )
    .unwrap();
    assert_eq!(
        entries
            .iter()
            .map(|e| (e.group.as_str(), e.title.as_str()))
            .collect::<Vec<_>>(),
        [
            ("Show · Saison 0", "E2 · Special"),
            ("Show · Saison 1", "Épisode"),
            ("Show · Saison 1", "Bonus"),
            ("Show · Saison 2", "Named"),
            ("Show · Saison 3", "Épisode 1"),
        ]
    );
}

fn episode_errors_and_retry() {
    let (source, _, show) = titles();
    for (body, message) in [
        (r#"{"episodes":null}"#, "Réponse Xtream invalide."),
        (r#"{"episodes":[]}"#, "Aucun épisode disponible."),
        (
            r#"{"episodes":{"1":[null,{},{"id":".."}]}}"#,
            "Aucun épisode disponible.",
        ),
    ] {
        assert_eq!(
            open_series(&source, &show, body).err().as_deref(),
            Some(message)
        );
    }
    let entries = open_series(&source, &show, r#"{"episodes":[{"id":1}]}"#).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].title, "Épisode");
    assert_eq!(entries[0].url, "https://tv.invalid/p/series/u/p/1.mp4");
}

fn different_provider() {
    let (_, movie, show) = titles();
    let other = Source::parse("https://tv.invalid/p/get.php?username=other&password=p").unwrap();
    assert_eq!(
        movie_info_with(&other, &movie, |_| panic!())
            .err()
            .as_deref(),
        Some("Film invalide pour cette source.")
    );
    assert_eq!(
        episodes_with(&other, &show, |_| panic!()).err().as_deref(),
        Some("Cette série appartient à une autre source.")
    );
}
