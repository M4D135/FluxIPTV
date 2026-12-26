use dock_iptv_sdk::{playback::Library, Profiles};

fn document(profiles: &Profiles) -> String {
    match profiles.encode() {
        Ok(bytes) => String::from_utf8(bytes).unwrap_or_else(|error| error.to_string()),
        Err(error) => error.to_string(),
    }
}

fn import(data: &str) -> String {
    match Profiles::decode(data.as_bytes()) {
        Ok(profiles) => document(&profiles),
        Err(message) => message.to_owned(),
    }
}

fn edit_both_clones() -> String {
    let mut home = Profiles::default();
    if let Err(message) = home.select("Salon") {
        return message.into();
    }
    let mut movie = home.library().clone();
    movie.favorite("film");
    movie.record("film", 6_000, 70_000, 8);
    home.update(&movie);
    let mut copy = home.clone();

    movie.favorite("film");
    movie.record("film", 30_000, 70_000, 15);
    copy.update(&movie);
    if let Err(message) = home.select("Voyage") {
        return message.into();
    }
    home.update(&Library {
        volume: 12,
        enhance: true,
        ..Library::default()
    });
    format!("{}\n{}", document(&home), document(&copy))
}

fn correct_excess_volume() -> String {
    let mut profiles = Profiles::from(Library {
        volume: 101,
        ..Library::default()
    });
    let first = document(&profiles);
    let result = import(&first);
    profiles.update(&Library {
        volume: 100,
        ..Library::default()
    });
    let second = document(&profiles);
    format!("{first}\n{result}\n{second}\n{}", import(&second))
}

fn unicode_name_variants() -> String {
    let mut profiles = Profiles::default();
    for name in ["Léa", "Le\u{301}a", "Léa B", "Léa\u{a0}B", "\r Léa \t"] {
        if let Err(message) = profiles.select(name) {
            return message.into();
        }
        let mut library = profiles.library().clone();
        library.favorite(name);
        profiles.update(&library);
    }
    document(&profiles)
}

fn extra_fields_and_duplicates() -> String {
    import(
        r#"{"version":2,"entries":{"Sam":{
            "favorites":["z","a","z"],"language":"fr",
            "history":{"film":{"seen":7,"at":30,"length":100,"label":"Film"}}
        }},"active":"Sam"}"#,
    )
}

fn duplicate_profile_key() -> String {
    import(r#"{"active":"A","entries":{"A":{"volume":7},"A":{"delay_ms":18}}}"#)
}

fn duplicate_active_field() -> String {
    import(r#"{"active":"A","entries":{"A":{},"B":{}},"active":"B"}"#)
}

pub fn scenarios() -> Vec<(&'static str, fn() -> String)> {
    vec![
        ("edit_both_clones", edit_both_clones),
        ("correct_excess_volume", correct_excess_volume),
        ("unicode_name_variants", unicode_name_variants),
        ("extra_fields_and_duplicates", extra_fields_and_duplicates),
        ("duplicate_profile_key", duplicate_profile_key),
        ("duplicate_active_field", duplicate_active_field),
    ]
}
