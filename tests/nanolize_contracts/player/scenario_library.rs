use dock_iptv_sdk::{playback::Library, Profiles};

pub fn scenarios() -> Vec<(&'static str, fn() -> String)> {
    vec![
        ("spacing_in_item_ids", spacing_in_item_ids),
        ("replay_after_completion", replay_after_completion),
        ("same_title_in_two_profiles", same_title_in_two_profiles),
    ]
}

fn save(library: &Library) -> String {
    String::from_utf8(Profiles::from(library.clone()).encode().unwrap()).unwrap()
}

fn spacing_in_item_ids() -> String {
    let mut library = Library::default();
    for (id, at) in [("", 7_000), (" ", 8_000), ("été", 9_000), (" été ", 10_000)] {
        library.favorite(id);
        library.record(id, at, 40_000, 1);
    }
    library.favorite("été");
    save(&library)
}

fn replay_after_completion() -> String {
    let mut library = Library::default();
    let mut text = String::new();
    library.favorite("clip");
    for (at, seen) in [(12_000, 1), (30_000, 2), (0, 3), (1_500, 4), (5_000, 5)] {
        library.record("clip", at, 30_000, seen);
        let json = save(&library);
        library = Profiles::decode(json.as_bytes()).unwrap().library().clone();
        text.push_str(&format!("{json} resume={}\n", library.resume("clip")));
    }
    text
}

fn same_title_in_two_profiles() -> String {
    let mut library = Library {
        delay_ms: -275,
        volume: 67,
        enhance: true,
        ..Library::default()
    };
    library.record("episode", 65_100, 90_000, 9);
    library.favorite("episode");
    let mut profiles = Profiles::from(library);
    profiles.select("Salon").unwrap();
    let mut other = profiles.library().clone();
    other.delay_ms = 80;
    other.record("episode", 13_450, 90_000, 10);
    profiles.update(&other);
    let mut loaded = Profiles::decode(&profiles.encode().unwrap()).unwrap();
    let mut text = String::new();
    for name in ["Salon", "Principal", "Salon"] {
        loaded.select(name).unwrap();
        let current = loaded.library();
        text.push_str(&format!(
            "{} resume={} favorite={} volume={} delay={} enhance={}\n",
            loaded.current(),
            current.resume("episode"),
            current.favorites.contains("episode"),
            current.volume,
            current.delay_ms,
            current.enhance
        ));
    }
    text
}
