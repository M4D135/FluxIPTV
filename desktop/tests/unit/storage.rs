use super::*;
#[test]
fn encrypted_catalogue_is_account_bound_and_corruption_is_detected() {
    let c = Catalog {
        items: vec![
            Item {
                title: "Film fictif".into(),
                url: "https://media.invalid/demo".into(),
                ..Default::default()
            };
            4001
        ],
        ..Default::default()
    };
    let key = [42; 32];
    let mut bytes = seal(&c, "a", &key).unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("media.invalid"));
    assert_eq!(open(bytes.clone(), "a", &key).unwrap().items.len(), 4001);
    assert!(open(bytes.clone(), "b", &key).is_err());
    bytes[10] ^= 1;
    assert!(open(bytes, "a", &key).is_err());
    assert!(location("../elsewhere").is_err())
}

#[test]
fn password_rotation_preserves_catalog_and_profile_links() {
    let source = |pin: &str| Source::Xtream {
        server: "https://media.invalid".into(),
        username: "Test".into(),
        password: pin.into(),
    };
    let before = source("first");
    let after = source("second");
    let mut home = personal::Home::default();
    home.remember(&before, "Abonnement TV", 42);
    let id = format!("{}:movie:24", before.id());
    let mut library = Library::default();
    library.favorite(&id);
    library.record(&id, 45000, 90000, 1);
    let bytes = seal(
        &Catalog {
            items: vec![Item {
                id: id.clone(),
                ..Default::default()
            }],
            ..Default::default()
        },
        &before.id(),
        &[36; 32],
    )
    .unwrap();
    home.remember(&after, "", 44);
    assert_eq!(home.sources.len(), 1);
    assert_eq!(home.sources[0].name, "Abonnement TV");
    assert_eq!(home.startup, after.id());
    let restored = open(bytes, &after.id(), &[36; 32]).unwrap();
    assert!(library.favorites.contains(&restored.items[0].id));
    assert_eq!(library.resume(&restored.items[0].id), 45000);
}
