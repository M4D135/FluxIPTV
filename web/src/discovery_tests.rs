//! Rust equivalents of assertions in Tests/Web/{trailers,fiche-facts,fiches}.test.mjs.
use super::{discovery::*, facts::*};
use serde_json::{json, Value};

fn film(name: &str) -> Film {
    let mut f = Film::default();
    f.add(name);
    f
}

#[test]
fn catalogue_names_and_private_titles() {
    assert_eq!(
        title("FR - Le Comte de Monte-Cristo (2024) 4K MULTI"),
        Some(("Le Comte de Monte-Cristo".into(), Some(2024)))
    );
    assert_eq!(
        title("|EN| Blade Runner 2049"),
        Some(("Blade Runner 2049".into(), None))
    );
    for s in ["Mission : Impossible", "Alien: Romulus"] {
        assert_eq!(title(s).unwrap().0, s)
    }
    for s in [
        "https://unit.invalid/movie/a/b/1.mp4",
        "user=x&password=y",
        "hello@invalid",
        "/movie/a/b",
    ] {
        assert!(title(s).is_none())
    }
    assert_eq!(
        comparable("The Fast & the Furious"),
        comparable("Fast and the Furious")
    );
    assert_eq!(film("Dune (2021) [4K]").year, Some(2021));
}
#[test]
fn classify_speech_and_prioritize_local_trailers() {
    assert_eq!(Speech::read("DUNE Bande Annonce VF"), Speech::said("fr"));
    assert_eq!(Speech::read("Bande-annonce VOST"), Speech::sub("fr"));
    assert_eq!(
        Speech::read("Dune Trailer German Deutsch"),
        Speech::said("de")
    );
    assert_eq!(Speech::read("Official Trailer"), Speech::default());
    let provider = route("https://provider.invalid/trailer.mp4");
    let mut results = vec![Clip {
        source: "Test",
        route: Route::Youtube("aaaaaaaaaaa".into()),
        speech: Speech::said("en"),
    }];
    assert_eq!(
        ranked(results.clone(), provider.clone(), "fr", "en")[0].source,
        "Fournisseur"
    );
    results.push(Clip {
        source: "Test",
        route: Route::Youtube("bbbbbbbbbbb".into()),
        speech: Speech::said("fr"),
    });
    results.push(Clip {
        source: "Test",
        route: Route::Youtube("ccccccccccc".into()),
        speech: Speech::said("de"),
    });
    let out = ranked(results, provider, "fr", "en");
    assert_eq!(out.len(), 3);
    assert_eq!(out[0].speech.spoken, "fr");
    assert_eq!(out[1].source, "Fournisseur");
}
#[test]
fn watch_pages_require_single_valid_public_id() {
    let id = Route::Youtube("ABCDEFGHIjk".into());
    for s in [
        "ABCDEFGHIjk",
        "https://youtu.be/ABCDEFGHIjk",
        "https://m.youtube.com/watch?v=ABCDEFGHIjk",
        "https://youtube-nocookie.com/embed/ABCDEFGHIjk",
        "https://youtube.com/shorts/ABCDEFGHIjk",
    ] {
        assert_eq!(route(s), Some(id.clone()))
    }
    for s in [
        "https://youtube.com/watch?v=ABCDEFGHIjk&v=aaaaaaaaaaa",
        "https://youtube.com:8080/watch?v=ABCDEFGHIjk",
        "https://user:test@media.invalid/clips/1.mp4",
        "file:///tmp/trailer.mp4",
        "https://youtube.com/embed/ABCDEFGHIjk/not",
        "https://dailymotion.com/video/1234",
    ] {
        assert_eq!(route(s), None)
    }
}
#[test]
fn store_accepts_only_full_matching_movies() {
    let answer = json!({"results":[{"kind":"feature-movie","trackName":"Dune","releaseDate":"2021-08-20","previewUrl":"https://video-ssl.itunes.apple.com/test.m4v"},{"kind":"tv-episode","trackName":"Dune","releaseDate":"2024","previewUrl":"https://video-ssl.itunes.apple.com/wrong.m4v"}]});
    assert!(film("Dune (2021)").match_store(&answer).is_some());
    assert!(film("Dune (2024)").match_store(&answer).is_none());
    assert!(film("Dune Part Two").match_store(&answer).is_none());
    let duplicates = json!({"results":[answer["results"][0],answer["results"][0]]});
    assert!(film("Dune").match_store(&duplicates).is_none());
    let mut f = film("FR - Alien: Romulus (2024)");
    f.add("Original");
    assert_eq!(f.store_terms(), ["Alien: Romulus", "Original", "Alien"]);
}
#[test]
fn archive_excludes_remakes_and_unplayable_files() {
    let f = film("Dune (2021)");
    let source = json!({"response":{"docs":[{"identifier":"a","title":"Dune: Part Two Trailer (2024)","year":2024},{"identifier":"b","title":"Dune Official Trailer (1984)","year":1984},{"identifier":"c","title":"Dune Official Trailer","year":2020},{"identifier":"d","title":"Dune explained","year":2021}]}});
    let found = archive_candidates(&f, &source, "fr", false);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, "c");
    let files = json!({"result":[{"name":"x x265.mp4","format":"MPEG4","size":"9000000"},{"name":"x.ia.mp4","format":"h.264 IA","size":"9000000","height":"480"},{"name":"x.mp4","format":"h.264","size":"9000000","height":"720"}]});
    assert_eq!(
        archive_stream("id", &files),
        route("https://archive.org/download/id/x.ia.mp4")
    );
    assert_eq!(
        archive_stream(
            "id",
            &json!({"result":[{"name":"../file.mp4","format":"MPEG4","size":3000000}]})
        ),
        None
    );
    assert!(archive_query(&f, false).unwrap().contains("movie_trailers"));
}
fn claim(v: Value) -> Value {
    json!([{"mainsnak":{"datavalue":{"value":v}}}])
}
#[test]
fn wikidata_preserves_public_identifiers_and_rejects_ambiguous_names() {
    let ids = wiki_ids(&json!({"search":[{"id":"Q1"},{"id":"P1"},{"id":"Q2"}]}));
    assert_eq!(ids, ["Q1", "Q2"]);
    let entity = |y| json!({"labels":{"fr":{"value":"Dune"}},"claims":{"P57":[{}],"P577":claim(json!({"time":format!("+{y}-01-01T00:00:00Z")})),"P364":claim(json!({"id":"Q1860"})),"P345":claim(json!("tt1234567")),"P4947":claim(json!("438631"))},"sitelinks":{"frwiki":{"title":"Dune (film, 2021)"}}});
    let answer = json!({"entities":{"Q1":entity(1984),"Q2":entity(2021)}});
    assert!(wiki_choice(&film("Dune"), &answer, &ids, false).is_none());
    let mut f = film("Dune (2021)");
    let picked = wiki_choice(&f, &answer, &ids, false).unwrap();
    assert_eq!(picked, &answer["entities"]["Q2"]);
    let (page, _) = wiki_read(&mut f, picked, "fr");
    assert_eq!(page.as_deref(), Some("Dune (film, 2021)"));
    assert_eq!(f.imdb, "tt1234567");
    assert_eq!(f.original, "en");
    assert_eq!(f.tmdb, Some(438631));
    assert!(wiki_read(&mut f, picked, "en").0.is_none());
    f.series = true;
    assert!(wiki_choice(&f, &answer, &ids, false).is_none());
}
#[test]
fn public_summary_and_portraits_require_unambiguous_matches() {
    let long = "Une histoire. ".repeat(12);
    assert_eq!(
        public_summary(&json!({"type":"standard","extract":long})),
        Some(long.trim().to_owned())
    );
    assert!(public_summary(&json!({"type":"disambiguation","extract":long})).is_none());
    assert!(public_summary(&json!({"type":"standard","extract":"Trop court."})).is_none());
    let row = json!({"person":{"name":"Anaïs Dupont","image":{"medium":"https://static.tvmaze.com/a.jpg"}}});
    assert!(portrait(&json!([row]), "Anais Dupont").is_some());
    assert!(portrait(&json!([row, row]), "Anais Dupont").is_none());
    assert!(portrait(&json!([row]), "Autre nom").is_none());
}
#[test]
fn tvmaze_series_and_language_specific_summaries() {
    let answer = json!([{"show":{"id":526,"name":"The Office","premiered":"2005-03-24"}},{"show":{"id":7,"name":"The Office","premiered":"2001-09-23"}}]);
    assert_eq!(film("The Office (2005)").match_tvmaze(&answer), Some(526));
    assert_eq!(film("The Office (2001)").match_tvmaze(&answer), Some(7));
    assert_eq!(film("The Office").match_tvmaze(&answer), None);
    let eps = json!([{"season":1,"number":1,"name":"Pilot","image":{"medium":"https://static.tvmaze.com/a.jpg"},"summary":"<p>The story.</p>"},{"season":1,"number":2,"image":{"medium":"https://x.invalid/a.jpg"}}]);
    let table = tvmaze(&eps, "fr");
    assert_eq!(table.len(), 1);
    assert!(table[&(1, 1)].summary.is_empty());
    assert_eq!(tvmaze(&eps, "en")[&(1, 1)].summary, "The story.");
}
#[test]
fn tmdb_id_release_trailers_and_minimum_rating_count() {
    let hit = json!({"results":[{"id":21,"title":"Dune","release_date":"2021"},{"id":1,"title":"Dune","release_date":"1984"}]});
    assert_eq!(film("Dune").match_tmdb(&hit), None);
    assert_eq!(film("Dune (1984)").match_tmdb(&hit), Some(1));
    let mut data = json!({"original_language":"en","vote_count":20,"vote_average":7.4,"poster_path":"/a.jpg","videos":{"results":[
 {"site":"YouTube","type":"Teaser","key":"aaaaaaaaaaa","iso_639_1":"en"},{"site":"YouTube","type":"Trailer","key":"bbbbbbbbbbb","iso_639_1":"fr"},{"site":"YouTube","type":"Trailer","key":"ccccccccccc","iso_639_1":"de"},{"site":"YouTube","type":"Clip","key":"ddddddddddd","iso_639_1":"fr"}]}});
    let clips = tmdb_clips(&data, "fr");
    assert_eq!(clips.len(), 2);
    assert_eq!(clips[0].route, Route::Youtube("bbbbbbbbbbb".into()));
    let mut extra = Extra::default();
    assert_eq!(tmdb(&data, &mut extra).rating, None);
    assert_eq!(extra.art, "https://image.tmdb.org/t/p/w500/a.jpg");
    data["vote_count"] = json!(21);
    assert_eq!(tmdb(&data, &mut extra).rating, Some(7.4));
}
#[test]
fn kinocheck_requires_echo_and_acceptable_language() {
    let mut f = film("Titre (2021)");
    f.tmdb = Some(321);
    assert!(kino(&f, "fr").is_none());
    f.original = "en".into();
    let mut reply = json!({"tmdb_id":321,"release_year":2021,"trailer":{"categories":["Trailer"],"youtube_video_id":"aaaaaaaaaaa","language":"en"}});
    assert_eq!(kino_clips(&reply, &f, "fr").len(), 1);
    reply["tmdb_id"] = json!(123);
    assert!(kino_clips(&reply, &f, "fr").is_empty());
}
#[test]
fn technical_metadata_and_seasons_are_explicit() {
    let details = json!({"video":{"width":3840,"height":2160,"codec_name":"hevc","color_transfer":"smpte2084","side_data_list":["DOVI"]},"audio":{"codec_name":"eac3","channels":8,"profile":"Atmos JOC"}});
    assert_eq!(
        technical(&details),
        [
            "4K",
            "Dolby Vision",
            "HEVC",
            "Dolby Digital Plus Atmos",
            "7.1"
        ]
    );
    assert!(technical(&Value::Null).is_empty());
    assert_eq!(season_name("Saison 2 : Le début"), "Le début");
    for name in ["Season 01", "S1", "Staffel 8", "Saison III"] {
        assert!(season_name(name).is_empty())
    }
    let (row,extra)=provider_sheet(br#"{"info":{"rating":"73","youtube_trailer":"aaaaaaaaaaa","trailer_url":"https://media.invalid/t.mp4"},"seasons":[{"season_number":2,"name":"Season 2: Start"}]}"#);
    assert_eq!(row.trailer.as_deref(), Some("https://media.invalid/t.mp4"));
    assert_eq!(row.rating, Some(7.3));
    assert_eq!(extra.seasons[&2].name, "Start");
}
