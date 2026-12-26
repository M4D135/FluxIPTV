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
        let data =
            serde_json::to_vec(&serde_json::json!({"version":version,"build":build})).unwrap();
        assert_eq!(read(data.as_slice()).unwrap() > BASE, newer);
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
        let data = serde_json::to_vec(&serde_json::json!({"version":version,"build":0})).unwrap();
        assert!(read(data.as_slice()).is_none());
    }
    for raw in [
        r#"{"version":"1","build":-1}"#,
        r#"{"version":"1","build":"1"}"#,
        r#"{"version":"1","build":1.5}"#,
        r#"{"version":"1","build":9007199254740992}"#,
        r#"{"version":"2","build":4,"build":5}"#,
    ] {
        assert!(read(raw.as_bytes()).is_none());
    }
    let long = format!(
        r#"{{"version":"1","build":1}}{}"#,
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
    dock.release.result = Some(Ok(BASE));
    dock.switch("Autre profil", true);
    assert!(dock.release.result.is_none());
    assert!(tx.send(Ok(BASE)).is_err());
}
