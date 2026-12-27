use dock_core::{enrichment::*, MovieInfo};
use serde_json::json;

#[test]
fn public_results_fill_only_missing_provider_data() {
    let mut extra = Extra::default();
    let result = tmdb(
        &json!({
            "id": 47, "overview": "Autre synopsis", "runtime": 128,
            "production_countries": [{"name": "France"},{"name":"Canada"}],
            "credits": {"cast":[{"name":"Jules","character":"Léo","profile_path":"/leo.jpg"}]},
            "release_date":"2022-10-04", "vote_average": 9.1, "vote_count":100
        }),
        &mut extra,
    );
    let mut provider = MovieInfo {
        description: "Du fournisseur".into(),
        rating: Some(8.5),
        cast: "Jean, Jules".into(),
        ..Default::default()
    };
    merge(&mut provider, result);
    assert_eq!(provider.description, "Du fournisseur");
    assert_eq!(provider.cast, "Jean, Jules");
    assert_eq!(provider.rating, Some(8.5));
    assert_eq!(provider.country, "France, Canada");
    assert_eq!(title_duration(&provider.duration), "2 h 08");
    assert_eq!(extra.roles["Jules"], "Léo");
    assert_eq!(
        extra.credits["Jules"],
        "https://image.tmdb.org/t/p/w185/leo.jpg"
    );
}
#[test]
fn discard_implausible_times_and_foreign_image_addresses() {
    let mut extra = Extra::default();
    let result = tmdb(
        &json!({
            "runtime": 999999, "poster_path": "//outside.invalid/poster",
            "backdrop_path":"/../private", "vote_average": 10, "vote_count":1,
            "credits":{"cast":[{"name":"Jean","profile_path":"https://other.invalid/img.jpg"}]}
        }),
        &mut extra,
    );
    assert!(result.duration.is_empty());
    assert_eq!(result.rating, None);
    assert!(extra.credits.is_empty() && extra.art.is_empty() && extra.backdrop.is_empty());
}
#[test]
fn ambiguous_person_search_never_attaches_a_portrait() {
    let actor =
        json!({"person":{"name":"Léa D.", "image":{"medium":"https://static.tvmaze.com/a.jpg"}}});
    let one = json!([actor]);
    assert!(portrait(&one, "Lea D").is_some());
    assert!(portrait(&json!([actor, actor]), "Lea D").is_none());
}
