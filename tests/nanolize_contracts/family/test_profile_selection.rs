use dock_iptv_sdk::{playback::Library, Profiles};

const INVALID_NAME: &str = "Choisissez un nom de 1 à 32 caractères.";
const FULL: &str = "Limite de douze profils atteinte.";

fn fresh_library() -> Library {
    Library {
        volume: 75,
        ..Library::default()
    }
}

fn initial_household() {
    let profiles = Profiles::default();
    assert_eq!(profiles.current(), "Principal");
    assert_eq!(profiles.names().collect::<Vec<_>>(), ["Principal"]);
    assert_eq!(profiles.library(), &fresh_library());
}

fn independent_libraries() {
    let mut original = Library {
        volume: 0,
        delay_ms: -450,
        enhance: true,
        ..Library::default()
    };
    original.favorite("series");
    original.record("episode", 12_000, 90_000, 10);
    let mut profiles = Profiles::from(original.clone());
    assert_eq!(profiles.current(), "Principal");
    assert_eq!(profiles.names().collect::<Vec<_>>(), ["Principal"]);
    assert_eq!(profiles.library(), &original);

    profiles.select(" Enfants ").unwrap();
    assert_eq!(profiles.current(), "Enfants");
    assert_eq!(profiles.library(), &fresh_library());
    let mut kids = Library {
        volume: 34,
        delay_ms: 125,
        ..Library::default()
    };
    kids.favorite("cartoons");
    kids.record("episode", 51_000, 90_000, 20);
    profiles.update(&kids);
    assert_eq!(profiles.library(), &kids);
    profiles.select("Enfants").unwrap();
    assert_eq!(profiles.library(), &kids);
    profiles.select("Principal").unwrap();
    assert_eq!(profiles.library(), &original);
    assert_eq!(profiles.library().resume("episode"), 12_000);

    let mut restored = Profiles::decode(&profiles.encode().unwrap()).unwrap();
    assert_eq!(restored.current(), "Principal");
    assert_eq!(restored.library(), &original);
    restored.select("Enfants").unwrap();
    assert_eq!(restored.library(), &kids);
    assert_eq!(restored.library().resume("episode"), 51_000);

    // Replacing a library also clears its old favourites and positions.
    restored.update(&Library::default());
    assert_eq!(restored.library(), &Library::default());
    restored.select("Principal").unwrap();
    assert_eq!(restored.library(), &original);
    restored.select("Enfants").unwrap();
    assert_eq!(restored.library(), &Library::default());
    assert_eq!(
        restored.names().collect::<Vec<_>>(),
        ["Enfants", "Principal"]
    );
}

fn trimmed_unicode_names() {
    let mut profiles = Profiles::default();
    let longest = "🎬".repeat(32);
    profiles.select(&format!("\t{longest}\u{2003}")).unwrap();
    assert_eq!(profiles.current(), longest);
    profiles.select("\u{a0}a\n").unwrap();
    assert_eq!(profiles.current(), "a");
    profiles.select("A").unwrap();
    profiles.select(" A  B ").unwrap();
    assert_eq!(profiles.current(), "A  B");
    assert_eq!(
        profiles.names().collect::<Vec<_>>(),
        ["A", "A  B", "Principal", "a", longest.as_str()]
    );
    let restored = Profiles::decode(&profiles.encode().unwrap()).unwrap();
    assert_eq!(restored.current(), "A  B");
    assert_eq!(
        restored.names().collect::<Vec<_>>(),
        ["A", "A  B", "Principal", "a", longest.as_str()]
    );
}

fn failed_selection_keeps_state() {
    let mut profiles = Profiles::default();
    profiles.select("Salon").unwrap();
    let mut saved = fresh_library();
    saved.favorite("cinema");
    profiles.update(&saved);
    let too_long = "é".repeat(33);
    for bad in [
        "",
        " \t\n\u{2003}",
        "\0",
        "A\tB",
        "A\nB",
        "A\u{7f}B",
        "A\u{9f}B",
        too_long.as_str(),
    ] {
        assert_eq!(profiles.select(bad), Err(INVALID_NAME), "{bad:?}");
        assert_eq!(profiles.current(), "Salon");
        assert_eq!(profiles.library(), &saved);
        assert_eq!(profiles.names().collect::<Vec<_>>(), ["Principal", "Salon"]);
    }
    profiles.select("Principal").unwrap();
    assert_eq!(profiles.library(), &fresh_library());
    profiles.select(" Salon ").unwrap();
    assert_eq!(profiles.library(), &saved);
}

fn full_household() {
    let mut profiles = Profiles::default();
    for name in ["K", "J", "I", "H", "G", "F", "E", "D", "C", "B", "A"] {
        profiles.select(name).unwrap();
        assert_eq!(profiles.current(), name);
    }
    let names = [
        "A",
        "B",
        "C",
        "D",
        "E",
        "F",
        "G",
        "H",
        "I",
        "J",
        "K",
        "Principal",
    ];
    assert_eq!(profiles.names().collect::<Vec<_>>(), names);
    let mut saved = fresh_library();
    saved.record("film", 9_000, 40_000, 4);
    profiles.update(&saved);
    assert_eq!(profiles.select("L"), Err(FULL));
    assert_eq!(profiles.select(" \t "), Err(INVALID_NAME));
    assert_eq!(profiles.current(), "A");
    assert_eq!(profiles.library(), &saved);
    assert_eq!(profiles.names().collect::<Vec<_>>(), names);

    let mut restored = Profiles::decode(&profiles.encode().unwrap()).unwrap();
    assert_eq!(restored.current(), "A");
    restored.select("Principal").unwrap();
    assert_eq!(restored.library(), &fresh_library());
    restored.select(" A ").unwrap();
    assert_eq!(restored.current(), "A");
    assert_eq!(restored.library(), &saved);
    assert_eq!(restored.select("L"), Err(FULL));
    assert_eq!(restored.names().collect::<Vec<_>>(), names);
}

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("initial_household", initial_household),
        ("independent_libraries", independent_libraries),
        ("trimmed_unicode_names", trimmed_unicode_names),
        ("failed_selection_keeps_state", failed_selection_keeps_state),
        ("full_household", full_household),
    ]
}
