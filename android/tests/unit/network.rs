use super::*;
#[test]
fn http_source_allows_relative_paths_and_blocks_origin_changes() {
    let u = http("http://provider.invalid:8123/player_api.php").unwrap();
    let next = link(&u, "/moved/player_api.php", 0, true).unwrap();
    assert_eq!(next.path(), "/moved/player_api.php");
    for path in [
        "http://other.invalid/private",
        "//provider.invalid:81/private",
        "https://provider.invalid:8123/",
        "file:///local",
        "data:bad",
        "http://x@provider.invalid:8123/a",
        "foo\n",
    ] {
        assert!(link(&u, path, 0, true).is_none());
    }
    assert!(link(&u, "/redirect", MAX_HOPS, true).is_none());
    assert!(link(&u, "https://cdn.invalid/live", 1, false).is_some());
    assert!(link(
        &http("https://cdn.invalid/").unwrap(),
        "http://cdn.invalid/",
        0,
        false
    )
    .is_none());
    assert!(!AGENT.contains("Mozilla"));
}
#[test]
fn http_source_images_only_allow_supported_bitmaps_within_limits() {
    assert!(image_type("Image/PNG; charset=binary"));
    assert!(image_type("image/jpeg"));
    for s in [
        "video/mp4",
        "text/html",
        "image/svg+xml",
        "image/jpeg2",
        "application/json",
        "",
    ] {
        assert!(!image_type(s))
    }
    assert_eq!(image_format(b"RIFF1234WEBP"), Some("webp"));
    assert_eq!(image_format(b"RIFF1234WAVE"), None);
    assert_eq!(image_format(&[255, 216, 255]), Some("jpeg"));
    assert_eq!(image_format(b"<script>"), None);
    assert_eq!(bounded(std::io::repeat(0), None, IMAGE).unwrap_err(), LARGE);
    assert_eq!(
        bounded(std::io::empty(), Some(IMAGE as u64 + 1), IMAGE).unwrap_err(),
        LARGE
    );
    assert_eq!(
        bounded(&b"abc"[..], Some(4), IMAGE).unwrap_err(),
        INTERRUPTED
    );
    assert_eq!(bounded(&b"abc"[..], Some(3), IMAGE).unwrap(), b"abc");
}
#[test]
fn media_source_initial_private_addresses_require_the_entered_provider() {
    let src = http("http://192.168.10.2:8123/");
    assert!(media_authorized(
        "http://192.168.10.2:8123/live",
        src.as_ref()
    ));
    assert!(!media_authorized(
        "http://192.168.10.2:81/live",
        src.as_ref()
    ));
    assert!(media_authorized(
        "https://1.1.1.1/hls/video.m3u8",
        src.as_ref()
    ));
    for host in [
        "127.0.0.1",
        "0.0.0.0",
        "10.1.2.3",
        "172.16.0.1",
        "100.65.0.1",
        "169.254.1.2",
        "[::1]",
        "[fe80::2]",
        "[::ffff:127.0.0.1]",
        "[fd12::1]",
    ] {
        assert!(!media_authorized(
            &format!("http://{host}/segment.ts"),
            None
        ));
    }
    assert!(!only_public(&[
        "1.1.1.1:80".parse().unwrap(),
        "127.0.0.1:80".parse().unwrap()
    ]));
    assert!(!media_authorized("file:///data/local", src.as_ref()));
}
#[test]
fn playlist_credentials_never_become_an_origin_or_a_referrer() {
    let s = Source::Playlist("https://provider.invalid/playlist?format=m3u".into());
    assert_eq!(origin(&s).unwrap().as_str(), "https://provider.invalid/");
    assert_eq!(
        origin(&Source::Playlist("#EXTM3U\nhttps://media.invalid".into())),
        None
    );
    let http = Http::api(&s, LIST).unwrap();
    assert_eq!(
        http.fetch("https://foreign.invalid/").unwrap_err(),
        REJECTED
    );
}

#[test]
fn local_series_needs_no_remote_api_origin() {
    let playlist="#EXTM3U\n#EXTINF:-1 type=\"series\",Épisode local\nhttps://media.invalid/series/episode.mp4";
    let source = Source::Playlist(playlist.into());
    let list = dock_core::parse_m3u(playlist, "").unwrap();
    let series = &list.items[0];
    assert_eq!(series.kind, dock_core::Kind::Series);
    assert!(origin(&source).is_none());
    let episodes = episodes(&source, series).unwrap();
    assert_eq!(episodes[0].kind, dock_core::Kind::Episode);
    assert_eq!(episodes[0].url, series.url);
}
#[test]
fn only_generated_xtream_hls_can_try_transport_stream_on_retry() {
    use dock_core::{Item, Kind};
    let src = Source::Xtream {
        server: "https://ex.invalid/base/".into(),
        username: "user test".into(),
        password: "x/y".into(),
    };
    let generated = "https://ex.invalid/base/live/user%20test/x%2Fy/42.m3u8";
    let mut item = Item {
        url: generated.into(),
        id: "scope:live:42".into(),
        kind: Kind::Live,
        ..Default::default()
    };
    assert_eq!(
        transport_stream(&src, &item),
        Some(generated.replace(".m3u8", ".ts"))
    );
    assert_eq!(
        transport_stream(&Source::Playlist("https://ex.invalid".into()), &item),
        None
    );
    for out in [
        generated.replace("ex.invalid", "cdn.invalid"),
        generated.replace("42.", "24."),
        format!("{generated}?k=1"),
        format!("{generated}#x"),
    ] {
        item.url = out;
        assert!(transport_stream(&src, &item).is_none());
    }
}

#[test]
fn film_service_queries_are_https_only_and_restricted_to_expected_hosts() {
    for host in [
        "www.wikidata.org",
        "fr.wikipedia.org",
        "en.wikipedia.org",
        "itunes.apple.com",
        "archive.org",
        "api.tvmaze.com",
        "api.themoviedb.org",
        "api.kinocheck.com",
    ] {
        assert!(metadata_url(&format!("https://{host}/example")).is_some());
    }
    for raw in [
        "http://archive.org/",
        "https://archive.org:444/",
        "https://api.themoviedb.org.invalid/",
        "https://example@www.wikidata.org/",
        "https://fr.wikipedia.org/?api_key=ignored",
    ] {
        assert!(metadata_url(raw).is_none());
    }
}
