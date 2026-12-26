use dock_iptv_sdk::{catalog::*, Profiles};

#[test]
fn restored_profiles_isolate_resume_and_favorites_without_provider_data() {
    let c = parse_m3u(
        "#EXTM3U\n#EXTINF:-1,Été à Paris\nhttps://media.invalid/movie/90.mp4",
        "https://tv.invalid/channels",
    )
    .unwrap();
    let item = &c.items[c.search("ete", None, None)[0]];
    let mut group = Profiles::default();
    let mut library = group.library().clone();
    library.record(&item.id, 61700, 130000, 71);
    library.favorite(&item.id);
    group.update(&library);
    group.select(" Salon ").unwrap();
    assert!(group.library().favorites.is_empty());
    assert_eq!(group.library().resume(&item.id), 0);
    let bytes = group.encode().unwrap();
    let text = std::str::from_utf8(&bytes).unwrap();
    assert!(!text.contains("media.invalid") && !text.contains("Paris"));
    let mut restored = Profiles::decode(&bytes).unwrap();
    assert_eq!(restored.current(), "Salon");
    restored.select("Principal").unwrap();
    assert_eq!(restored.library().resume(&item.id), 61700);
    assert!(restored.library().favorites.contains(&item.id));
}
#[test]
fn malformed_backups_and_invalid_names_are_rejected() {
    let mut group = Profiles::default();
    assert!(group.select("   ").is_err());
    assert!(group.select("A\nB").is_err());
    assert!(Profiles::decode(br#"{"active":"Unknown","entries":{}}"#).is_err());
    assert!(Profiles::decode(br#"{"active":"A","entries":{"A":{"volume":200}}}"#).is_err());
    assert_eq!(group.current(), "Principal");
}
