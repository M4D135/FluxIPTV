use dock_iptv_sdk::{
    playback::{Bookmark, Library},
    Profiles,
};

fn rejects(bytes: &[u8]) {
    assert_eq!(
        Profiles::decode(bytes).err(),
        Some("Sauvegarde des profils invalide."),
        "input: {bytes:?}"
    );
}

fn encoded_household() {
    let mut library = Library {
        delay_ms: -73,
        volume: 32,
        enhance: true,
        ..Library::default()
    };
    library.favorite("z");
    library.favorite("a");
    library.record("z", 8_000, 30_000, 11);
    library.record("a", 9_000, 60_000, 12);
    let mut profiles = Profiles::from(library.clone());
    profiles.select("A \"É\"").unwrap();
    let expected = concat!(
        r#"{"active":"A \"É\"","entries":{"A \"É\"":{"favorites":[],"history":{},"#,
        r#""delay_ms":0,"volume":75,"enhance":false},"Principal":{"favorites":["a","z"],"#,
        r#""history":{"a":{"at":9000,"length":60000,"seen":12},"#,
        r#""z":{"at":8000,"length":30000,"seen":11}},"delay_ms":-73,"volume":32,"enhance":true}}}"#
    );
    assert_eq!(profiles.encode().unwrap(), expected.as_bytes());
    let mut loaded = Profiles::decode(expected.as_bytes()).unwrap();
    assert_eq!(loaded.current(), "A \"É\"");
    assert_eq!(loaded.library().volume, 75);
    loaded.select("Principal").unwrap();
    assert_eq!(loaded.library(), &library);
}

fn partial_libraries() {
    let mut profiles = Profiles::decode(
        br#"{"entries":{"B":{"favorites":["x"],"enhance":true},"A":{}},"active":"B"}"#,
    )
    .unwrap();
    assert_eq!(profiles.current(), "B");
    assert_eq!(profiles.names().collect::<Vec<_>>(), ["A", "B"]);
    assert_eq!(
        profiles.library(),
        &Library {
            favorites: ["x".to_owned()].into(),
            history: Default::default(),
            delay_ms: 0,
            volume: 0,
            enhance: true,
        }
    );
    profiles.select("A").unwrap();
    assert_eq!(profiles.library(), &Library::default());
    profiles.select("Principal").unwrap();
    assert_eq!(profiles.library().volume, 75);
    profiles.select("A").unwrap();
    assert_eq!(profiles.library().volume, 0);
}

fn inclusive_limits() {
    let mut profiles = Profiles::decode(
        br#"{"active":"Min","entries":{
            "Min":{"volume":0,"delay_ms":-3000,"history":{"start":{"at":0,"length":0,"seen":0}}},
            "Max":{"volume":100,"delay_ms":3000,"history":{"end":{
                "at":9223372036854775807,"length":9223372036854775807,"seen":18446744073709551615
            }}}
        }}"#,
    )
    .unwrap();
    assert_eq!(profiles.current(), "Min");
    let start = Bookmark {
        at: 0,
        length: 0,
        seen: 0,
    };
    assert_eq!(
        profiles.library(),
        &Library {
            volume: 0,
            delay_ms: -3000,
            history: [("start".to_owned(), start)].into(),
            ..Library::default()
        }
    );
    profiles.select("Max").unwrap();
    let end = Bookmark {
        at: i64::MAX as u64,
        length: i64::MAX as u64,
        seen: u64::MAX,
    };
    assert_eq!(
        profiles.library(),
        &Library {
            volume: 100,
            delay_ms: 3000,
            history: [("end".to_owned(), end)].into(),
            ..Library::default()
        }
    );
}

fn malformed_backups() {
    rejects(b"\xff");
    for data in [
        "",
        "{",
        "null",
        "{}",
        r#"{"active":"A"}"#,
        r#"{"entries":{"A":{}}}"#,
        r#"{"active":"A","entries":{}}"#,
        r#"{"active":"B","entries":{"A":{}}}"#,
        r#"{"active":" A ","entries":{"A":{}}}"#,
        r#"{"active":"A","entries":{"A":null}}"#,
        r#"{"active":"A","entries":{"A":{"volume":-1}}}"#,
        r#"{"active":"A","entries":{"A":{"enhance":1}}}"#,
        r#"{"active":"A","entries":{"A":{"history":{"x":{"at":1,"length":2}}}}}"#,
        r#"{"active":"A","entries":{"A":{}}}!"#,
    ] {
        rejects(data.as_bytes());
    }
}

fn invalid_stored_names() {
    let too_long = "é".repeat(33);
    for name in [
        "",
        " B",
        "B ",
        "\u{2003}B",
        r#"B\tC"#,
        r#"B\u0000C"#,
        r#"B\u009fC"#,
        too_long.as_str(),
    ] {
        let data = r#"{"active":"A","entries":{"A":{},"NAME":{}}}"#.replace("NAME", name);
        rejects(data.as_bytes());
    }
    rejects(br#"{"active":" A ","entries":{" A ":{}}}"#);
}

fn thirteen_stored_profiles() {
    rejects(
        br#"{"active":"A","entries":{
            "A":{},"B":{},"C":{},"D":{},"E":{},"F":{},"G":{},
            "H":{},"I":{},"J":{},"K":{},"L":{},"M":{}
        }}"#,
    );
}

fn invalid_inactive_library() {
    for library in [
        r#"{"volume":101}"#,
        r#"{"delay_ms":-3001}"#,
        r#"{"delay_ms":3001}"#,
        r#"{"history":{"a":{"at":1,"length":2,"seen":1},"z":{"at":8,"length":7,"seen":2}}}"#,
        r#"{"history":{"x":{"at":0,"length":9223372036854775808,"seen":1}}}"#,
    ] {
        let data = r#"{"active":"A","entries":{"A":{},"B":LIBRARY}}"#.replace("LIBRARY", library);
        rejects(data.as_bytes());
    }
}

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("encoded_household", encoded_household),
        ("partial_libraries", partial_libraries),
        ("inclusive_limits", inclusive_limits),
        ("malformed_backups", malformed_backups),
        ("invalid_stored_names", invalid_stored_names),
        ("thirteen_stored_profiles", thirteen_stored_profiles),
        ("invalid_inactive_library", invalid_inactive_library),
    ]
}
