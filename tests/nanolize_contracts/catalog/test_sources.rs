use dock_iptv_sdk::catalog::{load, load_with, Source};
use std::fs;

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("playlist_addresses", playlist_addresses),
        ("account_links", account_links),
        ("input_errors", input_errors),
        ("address_length_limit", address_length_limit),
        ("local_reload", local_reload),
        ("redirect_then_retry", redirect_then_retry),
    ]
}

fn playlist_addresses() {
    for (input, expected) in [
        (
            " tv.invalid:8443/path/a b?sig=A%2Bb%2Fc&n=2#q ",
            "https://tv.invalid:8443/path/a%20b?sig=A%2Bb%2Fc&n=2#q",
        ),
        (
            "HtTp ;///TV.invalid:8080/a/../list",
            "http://tv.invalid:8080/list",
        ),
        (
            "https://TV.invalid:443/get.php?type=m3u",
            "https://tv.invalid/get.php?type=m3u",
        ),
        (
            "http://tv.invalid/list?username=a&password=b",
            "http://tv.invalid/list?username=a&password=b",
        ),
    ] {
        let Source::Playlist(value) = Source::parse(input).unwrap() else {
            panic!("expected an ordinary playlist");
        };
        assert_eq!(value, expected);
    }
}

fn account_links() {
    for endpoint in ["GET.php", "player_api.php", "xmlTV.PHP/"] {
        let url = format!("https://TV.invalid:8443/edge/{endpoint}?type=m3u&UserName=+A%2BB+&username=other&PASSWORD=+a%2Fb%26+%23#top");
        let account = Source::parse(&url).unwrap();
        let Source::Xtream {
            server,
            username,
            password,
        } = &account
        else {
            panic!("expected an account");
        };
        assert_eq!(server, "https://tv.invalid:8443/edge");
        assert_eq!(username, "A+B");
        assert_eq!(password, " a/b& #");

        let rotated =
            Source::parse("https://tv.invalid:8443/edge/get.php?username=A%2BB&password=new")
                .unwrap();
        let other_user =
            Source::parse("https://tv.invalid:8443/edge/get.php?username=A+B&password=new")
                .unwrap();
        let other_path =
            Source::parse("https://tv.invalid:8443/get.php?username=A%2BB&password=new").unwrap();
        assert_eq!(account.id(), "7ae986cf38a458efe3b2067004f5f071");
        assert_eq!(account.id(), rotated.id());
        assert_ne!(account.id(), other_user.id());
        assert_ne!(account.id(), other_path.id());
    }
}

fn input_errors() {
    for (raw, message) in [
        (" \n\t", "Indiquez une adresse ou un fichier M3U."),
        (
            "https://tv.invalid/get.php?password=a",
            "Identifiant Xtream manquant.",
        ),
        (
            "https://tv.invalid/player_api.php?username=+&password=a",
            "Identifiant Xtream manquant.",
        ),
        (
            "https://tv.invalid/xmltv.php?username=b",
            "Mot de passe Xtream manquant.",
        ),
        (
            "https://tv.invalid/get.php?username=b&password=",
            "Mot de passe Xtream manquant.",
        ),
        ("ftp://tv.invalid/f", "Adresse HTTP ou HTTPS invalide."),
        (
            "https://u:p@tv.invalid/f",
            "Adresse HTTP ou HTTPS invalide.",
        ),
        ("https://tv.invalid/a\tb", "Adresse HTTP ou HTTPS invalide."),
        ("https://http/list", "Adresse HTTP ou HTTPS invalide."),
    ] {
        assert_eq!(Source::parse(raw).err().as_deref(), Some(message));
    }
}

fn address_length_limit() {
    let prefix = "https://tv.invalid/";
    let limit = format!("{prefix}{}", "x".repeat(32768 - prefix.len()));
    let Source::Playlist(accepted) = Source::parse(&limit).unwrap() else {
        panic!("expected a playlist");
    };
    assert_eq!(accepted, limit);
    assert_eq!(
        Source::parse(&(limit + "y")).err().as_deref(),
        Some("Adresse HTTP ou HTTPS invalide.")
    );
}

fn local_reload() {
    let dir = std::env::temp_dir().join(format!("dock_catalog_reload_{}", std::process::id()));
    let path = dir.join("my list.m3u");
    let raw = path.to_str().unwrap();
    let source = Source::parse(raw).unwrap();
    let encoded = raw
        .replace(std::path::MAIN_SEPARATOR, "/")
        .replace('%', "%25")
        .replace('#', "%23")
        .replace('?', "%3F")
        .replace(' ', "%20");
    let file_uri = format!("file:///{}", encoded.trim_start_matches('/'));
    let Source::Playlist(decoded) = Source::parse(&file_uri).unwrap() else {
        panic!("expected a local playlist");
    };
    assert_eq!(decoded, raw);
    fs::create_dir(&dir).unwrap();
    fs::write(
        &path,
        b"#EXTINF:-1,Un\xff\nhttps://cdn.invalid/1\n#EXTINF:-1,Local\nrelative.ts",
    )
    .unwrap();
    let first = load(&source);
    fs::write(&path, b"").unwrap();
    let empty = load_with(&source, |_| panic!("unexpected transport for a file"));
    fs::write(&path, "#EXTINF:-1,Deux\nhttps://cdn.invalid/2").unwrap();
    let refreshed = load_with(&source, |_| panic!("unexpected transport for a file"));
    fs::remove_file(path).unwrap();
    let missing = load(&source);
    fs::remove_dir(dir).unwrap();

    let old = first.unwrap();
    let new = refreshed.unwrap();
    assert_eq!(old.items.len(), 1);
    assert_eq!(old.items[0].title, "Un\u{fffd}");
    assert_eq!(old.items[0].url, "https://cdn.invalid/1");
    assert_eq!(
        empty.err().as_deref(),
        Some("Aucun flux exploitable dans cette liste.")
    );
    assert_eq!(new.items.len(), 1);
    assert_eq!(new.items[0].title, "Deux");
    assert_eq!(new.items[0].url, "https://cdn.invalid/2");
    assert_eq!(
        missing.err().as_deref(),
        Some("Impossible d’ouvrir cette liste M3U.")
    );
}

fn redirect_then_retry() {
    let source = Source::parse("https://FIRST.invalid:443/list?ref=x%2By").unwrap();
    assert_eq!(source.id(), "31b64c60ed37d6820a8ca2df833b47b5");
    let body = b"#EXTM3U url-tvg='file:///bad, ../epg.xml.gz' x-tvg-url='ignored'\n\
        #EXTINF:-1 tvg-logo='./img/a b.png',Channel\n../live/1.ts?x=A%2Fb";
    for (to, error) in [
        ("http://cdn.invalid/a", "Redirection non sécurisée."),
        ("https://u@cdn.invalid/a", "Adresse HTTP ou HTTPS invalide."),
    ] {
        let result = load_with(&source, |_| Ok((to.into(), body.to_vec())));
        assert_eq!(result.err().as_deref(), Some(error));
    }
    let failure = load_with(&source, |_| Err("Hors ligne".into()));
    assert_eq!(failure.err().as_deref(), Some("Hors ligne"));

    let catalog = load_with(&source, |url| {
        assert_eq!(url, "https://first.invalid/list?ref=x%2By");
        Ok((
            "https://cdn.invalid:9443/base/data/list.m3u?key=z".into(),
            body.to_vec(),
        ))
    })
    .unwrap();
    assert_eq!(
        catalog.guide_url.as_deref(),
        Some("https://cdn.invalid:9443/base/epg.xml.gz")
    );
    assert_eq!(catalog.items.len(), 1);
    assert_eq!(
        catalog.items[0].url,
        "https://cdn.invalid:9443/base/live/1.ts?x=A%2Fb"
    );
    assert_eq!(
        catalog.items[0].logo,
        "https://cdn.invalid:9443/base/data/img/a%20b.png"
    );
}
