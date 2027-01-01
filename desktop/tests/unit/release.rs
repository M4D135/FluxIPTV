use super::*;
#[test]
fn original_release_is_compared_numerically() {
    for (version, build, newer) in [
        ("0.9.92", 136, false),
        ("0.9.92", 137, true),
        ("0.9.8", 999, false),
        ("0.10", 1, true),
        ("1", 0, true),
    ] {
        let data = serde_json::to_vec(
            &serde_json::json!({"channel":"rust","version":version,"build":build}),
        )
        .unwrap();
        assert_eq!(read(data.as_slice()).unwrap() > [0, 9, 92, 136], newer);
    }
}
#[test]
fn invalid_manifests_do_not_offer_an_update() {
    for version in [
        "0..9",
        "0.1.2.3",
        "1234567890",
        "-1",
        "+1",
        "",
        "2 beta",
        "2.",
    ] {
        let data =
            serde_json::to_vec(&serde_json::json!({"channel":"rust","version":version,"build":0}))
                .unwrap();
        assert!(read(data.as_slice()).is_none());
    }
    for raw in [
        r#"{"channel":"rust","version":"1","build":-1}"#,
        r#"{"channel":"rust","version":"1","build":"1"}"#,
        r#"{"channel":"rust","version":"1","build":1.5}"#,
        r#"{"channel":"rust","version":"1","build":9007199254740992}"#,
        r#"{"channel":"rust","version":"2","build":4,"build":5}"#,
    ] {
        assert!(read(raw.as_bytes()).is_none());
    }
    let long = format!(
        r#"{{"channel":"rust","version":"1","build":1}}{}"#,
        " ".repeat(LIMIT as usize)
    );
    assert!(read(long.as_bytes()).is_none());
}
#[test]
fn profile_change_discards_pending_query() {
    let mut dock = Dock::default();
    dock.desk.transient = true;
    let (tx, rx) = channel();
    dock.release.pending = Some(rx);
    dock.release.result = Some(Ok(current()));
    dock.switch("Autre profil", true);
    assert!(dock.release.result.is_none());
    assert!(tx.send(Ok(current())).is_err());
}

#[test]
fn rust_manifest_matches_the_installed_app_and_rejects_other_channels() {
    let manifest = include_bytes!("../../github-release.json");
    assert_eq!(read(&manifest[..]), Some(current()));
    // A GitHub package can precede the signed update on the distribution site.
    let site = include_bytes!("../../../deploy/rust/version.json");
    let published = read(&site[..]).expect("Rust distribution manifest");
    assert!(windows::authentic(site, published));
    assert!(published <= current());
    for raw in [
        r#"{"version":"0.9.92","build":136}"#,
        r#"{"channel":"legacy","version":"9","build":999}"#,
    ] {
        assert!(read(raw.as_bytes()).is_none());
    }
    assert!(number(env!("CARGO_PKG_VERSION"), BUILD + 1).unwrap() > current());
}

#[test]
fn automatic_checks_wait_for_a_loaded_adult_profile_and_respect_opt_out() {
    let ctx = Context::default();
    let mut dock = Dock::default();
    dock.desk.person.child = true;
    dock.update_offer(&ctx);
    assert!(dock.release.next.is_none());
    dock.desk.person.child = false;
    dock.desk.transient = true;
    dock.update_offer(&ctx);
    assert!(dock.release.next.is_none());
    dock.desk.transient = false;
    dock.desk.home.manual_updates = true;
    dock.update_offer(&ctx);
    assert!(dock.release.next.is_none());
    let saved = serde_json::to_vec(&dock.desk.home).unwrap();
    assert!(
        serde_json::from_slice::<personal::Home>(&saved)
            .unwrap()
            .manual_updates
    );
    dock.desk.home.manual_updates = false;
    dock.loading_form = true;
    dock.update_offer(&ctx);
    assert!(dock.release.next.is_none());
    dock.loading_form = false;
    let now = Instant::now();
    dock.update_offer(&ctx);
    let next = dock.release.next.unwrap();
    assert!(next >= now + Duration::from_secs(5));
    assert!(dock.release.pending.is_none());
    dock.update_offer(&ctx);
    assert_eq!(dock.release.next, Some(next));
}
