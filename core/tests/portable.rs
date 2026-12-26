use dock_core::{portable::*, Source};
use serde_json::{json, Value};
fn data() -> Value {
    json!({"format":FORMAT,"schemaVersion":1,"exportedAt":"2026-12-24T12:00:00Z","profiles":[empty_profile("1","Maison")]})
}
#[test]
fn explicit_alias_and_episode_pairing() {
    let s = Source::Xtream {
        server: "https://media.invalid".into(),
        username: "user".into(),
        password: String::new(),
    };
    let id = format!("{}:series:34:episode:71", s.id());
    let p = reference(&s, &id).unwrap();
    assert_eq!(paired(&s, "", &p), None);
    assert_eq!(paired(&s, &alias(&s), &p), Some(id));
    assert!(reference(&s, "https://media.invalid/123").is_none());
    assert!(paired(&s, "unresolved", "unresolved:live-1").is_none());
}
#[test]
fn rejects_folder_cycles_too_large_and_invalid_histories() {
    let mut v = data();
    let check = |v: &Value| preview(&serde_json::to_vec(v).unwrap()).is_ok();
    assert!(check(&v));
    v["profiles"][0]["portableState"]["dockSections"] = json!([{"id":"a","parentID":"b","name":"A","itemIDs":[]},{"id":"b","parentID":"a","name":"B","itemIDs":[]}]);
    assert!(!check(&v));
    let mut v = data();
    v["profiles"][0]["portableState"]["history"] = json!([{"id":"a","seconds":155,"duration":60,"completed":false,"updated":"2026-12-24T12:00:00Z"}]);
    assert!(!check(&v));
    assert!(preview(&vec![0; LIMIT + 1]).is_err());
}

#[test]
fn legacy_schema_rejects_private_or_unknown_fields_at_any_depth() {
    let mut v = data();
    let check = |v: &Value| preview(&serde_json::to_vec(v).unwrap()).is_ok();
    v["profiles"][0]["preferences"]["token"] = json!("unexpected");
    assert!(!check(&v));
    let mut v = data();
    v["profiles"][0]["overrides"] = json!([{"id":"a","artworkURL":"http://127.0.0.1/image.jpg"}]);
    assert!(!check(&v));
    v["profiles"][0]["overrides"][0]["artworkURL"] = json!("https://example.invalid/art.jpg");
    assert!(check(&v));
    v["profiles"][0]["overrides"][0]["title"] = json!("password = rejected");
    assert!(!check(&v));
    let mut v = data();
    v["profiles"][0]["smartShelves"] = json!([{"id":"a","name":"Action","kind":"movie","order":"provider","query":{"minYear":2020,"maxYear":1990}}]);
    assert!(!check(&v));
    v["profiles"][0]["smartShelves"][0]["query"]["maxYear"] = json!(2026);
    assert!(check(&v));
    assert!(valid_language("fr-CA") && valid_language("original") && !valid_language("fr_CA"));
}
