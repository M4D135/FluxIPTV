use dock_iptv_sdk::catalog::{load_with, Catalog, Kind, Source};

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("section_order_and_routes", section_order_and_routes),
        ("account_failures", account_failures),
        ("empty_and_failed_sections", empty_and_failed_sections),
        ("section_refresh", section_refresh),
        ("credential_boundaries", credential_boundaries),
        ("stream_id_limits", stream_id_limits),
    ]
}

fn account() -> Source {
    Source::parse("https://tv.invalid:8888/p/get.php?username=a%2Bb&password=x%2Fy").unwrap()
}

fn provider(auth: &str, live: &str, vod: &str, series: &str) -> Result<Catalog, String> {
    load_with(&account(), |url| {
        let api = "https://tv.invalid:8888/p/player_api.php?username=a%2Bb&password=x%2Fy";
        let reply = match url.strip_prefix(api).expect("account and proxy prefix") {
            "" => auth,
            "&action=get_live_categories" => {
                r#"{"categories":[{"category_id":"3","category_name":" Régions "}]}"#
            }
            "&action=get_live_streams" => live,
            "&action=get_vod_categories" => r#"[{"category_id":3,"category_name":"Soir"}]"#,
            "&action=get_vod_streams" => vod,
            "&action=get_series_categories" => return Err("Indisponible".into()),
            "&action=get_series" => series,
            _ => panic!("unexpected catalogue request"),
        };
        Ok((url.to_owned(), reply.as_bytes().to_vec()))
    })
}

const ACTIVE: &str = r#"{"user_info":{"auth":true},"server_info":{"timezone":"Asia/Kolkata"}}"#;

fn section_order_and_routes() {
    let list = provider(
        ACTIVE,
        r#"{"code":"0","streams":[null,{"stream_id":5,"name":" "},
           {"stream_id":" 5 ","name":"null","title":" Matin ","category_id":3,"tv_archive":true,
             "tv_archive_duration":"4","tvg_id":93,"stream_icon":"bad","cover":"https://CDN.invalid/c",
             "description":"Second","plot":" First "},
           {"stream_id":5,"name":"Duplicate"},
           {"stream_id":"a/b","name":"Direct","tv_archive":1,"tv_archive_duration":0}]}"#,
        r#"{"10":{"stream_id":3,"name":"Third","direct_source":"https://cdn.invalid/b?sig=ab%2Bc"},
            "2":{"stream_id":"2","name":"Second","direct_source":"file:///x","container_extension":"../","info":{"container_extension":" MKV "}},
            "02":{"stream_id":5,"name":"First","category_id":"3","container_extension":"null"}}"#,
        r#"{"data":[{"series_id":"5","title":"Chronique","category_id":3,"direct_source":"https://cdn.invalid/x"}]}"#,
    ).unwrap();
    assert_eq!(
        list.guide_url.as_deref(),
        Some("https://tv.invalid:8888/p/xmltv.php?username=a%2Bb&password=x%2Fy")
    );
    assert_eq!(
        list.items
            .iter()
            .map(|i| (i.title.as_str(), i.kind, i.group.as_str()))
            .collect::<Vec<_>>(),
        [
            ("Matin", Kind::Live, "Régions"),
            ("Direct", Kind::Live, "Sans catégorie"),
            ("First", Kind::Movie, "Soir"),
            ("Second", Kind::Movie, "Sans catégorie"),
            ("Third", Kind::Movie, "Sans catégorie"),
            ("Chronique", Kind::Series, "Sans catégorie"),
        ]
    );
    assert_eq!(
        list.items
            .iter()
            .map(|i| i.url.as_str())
            .collect::<Vec<_>>(),
        [
            "https://tv.invalid:8888/p/live/a+b/x%2Fy/5.m3u8",
            "https://tv.invalid:8888/p/live/a+b/x%2Fy/a%2Fb.m3u8",
            "https://tv.invalid:8888/p/movie/a+b/x%2Fy/5.mp4",
            "https://tv.invalid:8888/p/movie/a+b/x%2Fy/2.mkv",
            "https://cdn.invalid/b?sig=ab%2Bc",
            "",
        ]
    );
    let first = &list.items[0];
    assert_eq!(first.guide_id, "93");
    assert_eq!(first.description, "First");
    assert_eq!(first.logo, "https://cdn.invalid/c");
    let archive = first.catchup.as_ref().unwrap();
    assert_eq!(archive.days, 4);
    assert_eq!(archive.mode, "xc");
    assert_eq!(archive.timezone, "Asia/Kolkata");
    assert!(list.items[1].catchup.is_none());
    assert_eq!(list.search("regions MAT", None, None), [0]);
    assert_eq!(
        list.search("", Some(Kind::Movie), Some("Sans catégorie")),
        [3, 4]
    );
    let scope = "ca870f7ca3af8879b90b7f0f5f84014d";
    assert_eq!(first.id, format!("{scope}:live:5"));
    assert_eq!(list.items[2].id, format!("{scope}:movie:5"));
    assert_eq!(list.items[5].id, format!("{scope}:series:5"));
}

fn account_failures() {
    for (reply, message) in [
        ("<html/>", "Réponse Xtream invalide."),
        ("{}", "Connexion Xtream refusée."),
        (
            r#"{"user_info":{"auth":0,"message":"provider text"}}"#,
            "Connexion Xtream refusée.",
        ),
        (
            r#"{"user_info":{"status":" EXpired ","auth":1}}"#,
            "Abonnement expiré.",
        ),
        (
            r#"{"user_info":{"status":"Banned","auth":1}}"#,
            "Compte désactivé.",
        ),
        (
            r#"{"user_info":{"status":"disabled"}}"#,
            "Compte désactivé.",
        ),
    ] {
        let result = provider(reply, "[]", "[]", "[]");
        assert_eq!(result.err().as_deref(), Some(message));
    }
    let failure = load_with(&account(), |_| Err("Hors ligne.".into()));
    assert_eq!(
        failure.err().as_deref(),
        Some("Vérification du compte impossible. Hors ligne.")
    );
}

fn empty_and_failed_sections() {
    assert_eq!(
        provider(ACTIVE, "[]", "[]", r#"{"series":[]}"#)
            .err()
            .as_deref(),
        Some("Catalogue vide.")
    );
    for data in [
        r#"[true, 0, "x"]"#,
        r#"{"message":"Oops","streams":[{"stream_id":1,"name":"Lost"}]}"#,
        r#"{"code":1,"data":[]}"#,
        r#"{"data":[null]}"#,
        r#"{"key":{"stream_id":2,"name":"Bad"}}"#,
        r#"[{"stream_id":1,"name":"Incomplete"}] extra"#,
    ] {
        assert_eq!(
            provider(ACTIVE, data, "[]", "[]").err().as_deref(),
            Some("Compte vérifié. Catalogue indisponible. Réponse Xtream invalide.")
        );
    }
    let failure = load_with(&account(), |url| {
        if url.ends_with("action=get_series") {
            return Err("Dernier échec.".into());
        }
        if url.contains("&action=") {
            return Err("Premier échec.".into());
        }
        Ok((url.into(), ACTIVE.as_bytes().to_vec()))
    });
    assert_eq!(
        failure.err().as_deref(),
        Some("Compte vérifié. Catalogue indisponible. Dernier échec.")
    );
}

fn section_refresh() {
    let live = "\u{feff} [{\"stream_id\":2,\"name\":\"Live\"}]";
    let vod = r#"[{"stream_id":2,"name":"Movie"}]"#;
    let series = r#"[{"series_id":2,"name":"Show"}]"#;
    let first = provider(ACTIVE, live, &vod[..vod.len() - 1], series).unwrap();
    assert_eq!(
        first
            .items
            .iter()
            .map(|i| i.title.as_str())
            .collect::<Vec<_>>(),
        ["Live", "Show"]
    );
    let next = provider(ACTIVE, live, vod, series).unwrap();
    assert_eq!(
        next.items
            .iter()
            .map(|i| i.title.as_str())
            .collect::<Vec<_>>(),
        ["Live", "Movie", "Show"]
    );
    assert_eq!(first.items[0].id, next.items[0].id);
    assert_eq!(first.items[1].id, next.items[2].id);
}

fn credential_boundaries() {
    let with_password = |password: &str| Source::Xtream {
        server: "https://tv.invalid/p".into(),
        username: "u".into(),
        password: password.into(),
    };
    for bad in ["", ".", "..", "a\nb", &"x".repeat(4097)] {
        let result = load_with(&with_password(bad), |_| panic!("invalid account sent"));
        assert_eq!(
            result.err().as_deref(),
            Some("Identifiants Xtream invalides.")
        );
    }
    for password in ["x", &"x".repeat(4096)] {
        let result = load_with(&with_password(password), |url| {
            assert_eq!(
                url,
                format!("https://tv.invalid/p/player_api.php?username=u&password={password}")
            );
            Ok((url.into(), br#"{"user_info":{"auth":0}}"#.to_vec()))
        });
        assert_eq!(result.err().as_deref(), Some("Connexion Xtream refusée."));
    }
}

fn stream_id_limits() {
    let last = "x".repeat(256);
    let data = format!(
        r#"[
        {{"stream_id":"..","name":"Parent"}}, {{"stream_id":"a\nb","name":"Control"}},
        {{"stream_id":"{last}x","name":"Too long"}}, {{"stream_id":"","name":"Empty"}},
        {{"stream_id":0,"title":"Zero"}}, {{"stream_id":"{last}","name":"Limit"}}
    ]"#
    );
    let list = provider(ACTIVE, &data, "[]", "[]").unwrap();
    assert_eq!(list.items.len(), 2);
    assert_eq!(
        list.items[0].url,
        "https://tv.invalid:8888/p/live/a+b/x%2Fy/0.m3u8"
    );
    assert_eq!(
        list.items[1].url,
        format!("https://tv.invalid:8888/p/live/a+b/x%2Fy/{last}.m3u8")
    );
}
