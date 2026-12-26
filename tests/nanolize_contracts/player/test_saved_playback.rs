use dock_iptv_sdk::{playback::Library, Profiles};

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("saved_playback_bytes", saved_playback_bytes),
        ("missing_settings", missing_settings),
        ("playback_limits", playback_limits),
    ]
}

fn saved_playback_bytes() {
    let mut library = Library {
        volume: 100,
        delay_ms: -3_000,
        enhance: true,
        ..Library::default()
    };
    library.favorite("z");
    library.favorite("a");
    library.record("z", 6_700, 91_000, 42);
    library.record("a", 12_345, 12_345, 45);
    let saved = Profiles::from(library.clone()).encode().unwrap();
    let expected = concat!(
        r#"{"active":"Principal","entries":{"Principal":{"favorites":["a","z"],"#,
        r#""history":{"a":{"at":12345,"length":12345,"seen":45},"#,
        r#""z":{"at":6700,"length":91000,"seen":42}},"#,
        r#""delay_ms":-3000,"volume":100,"enhance":true}}}"#
    );
    assert_eq!(saved, expected.as_bytes());
    let mut restored = Profiles::decode(&saved).unwrap();
    assert_eq!(restored.library(), &library);
    assert_eq!(restored.library().resume("a"), 0);
    assert_eq!(restored.library().resume("z"), 6_700);

    library.favorite("a");
    library.record("z", 7_000, 91_000, 46);
    library.volume = 0;
    library.delay_ms = 3_000;
    library.enhance = false;
    restored.update(&library);
    let updated = Profiles::decode(&restored.encode().unwrap()).unwrap();
    assert_eq!(updated.library(), &library);
    assert_eq!(updated.library().resume("z"), 7_000);
    assert!(!updated.library().favorites.contains("a"));
}

fn missing_settings() {
    let saved = br#"{"active":"TV","entries":{"TV":{"favorites":["x","x"]}}}"#;
    let restored = Profiles::decode(saved).unwrap();
    let library = restored.library();
    assert_eq!(library.volume, 0);
    assert_eq!(library.delay_ms, 0);
    assert!(!library.enhance);
    assert_eq!(library.favorites.len(), 1);
    assert!(library.favorites.contains("x"));
    assert!(library.history.is_empty());
    assert_eq!(library.resume("x"), 0);
    assert_eq!(Profiles::default().library().volume, 75);
}

fn playback_limits() {
    let mut library = Library::default();
    library.record("long", 9_000, i64::MAX as u64, u64::MAX);
    let saved = Profiles::from(library.clone()).encode().unwrap();
    let restored = Profiles::decode(&saved).unwrap();
    assert_eq!(restored.library().resume("long"), 9_000);
    assert_eq!(restored.library().history["long"].seen, u64::MAX);

    for (volume, delay_ms, length) in [
        (101, 0, 40_000),
        (50, -3_001, 40_000),
        (50, 3_001, 40_000),
        (50, 0, i64::MAX as u64 + 1),
    ] {
        library.volume = volume;
        library.delay_ms = delay_ms;
        library.record("long", 9_000, length, 1);
        let bytes = Profiles::from(library.clone()).encode().unwrap();
        assert_eq!(
            Profiles::decode(&bytes).err(),
            Some("Sauvegarde des profils invalide.")
        );
    }

    let past_end = br#"{"active":"TV","entries":{"TV":{"history":{
        "clip":{"at":9001,"length":9000,"seen":3}
    }}}}"#;
    assert_eq!(
        Profiles::decode(past_end).err(),
        Some("Sauvegarde des profils invalide.")
    );
}
