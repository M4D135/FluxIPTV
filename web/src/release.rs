//! Manual update check for the published Rust channel.
//! The offline file never checks automatically and does not replace itself.
use super::*;
use serde_json::Value;

const INSTALLED: &str = include_str!("../version.json");

fn current() -> [u64; 4] {
    rust_release(&serde_json::from_str(INSTALLED).expect("web/version.json"))
        .expect("Rust Web release")
}
pub fn label() -> String {
    format!("{} ({})", env!("CARGO_PKG_VERSION"), current()[3])
}
fn rust_release(data: &Value) -> Option<[u64; 4]> {
    // The historical client used an independent, higher version number.
    // Unknown channels cannot trigger a downgrade or an endless reload.
    if data["channel"] != "rust" {
        return None;
    }
    parts(data)
}
fn hosted() -> bool {
    window().location().origin().as_deref() == Ok("https://flux.estrasse.fr")
}
pub fn reload() {
    if hosted() && shown("modal") && doc().get_element_by_id("versions-reload").is_some() {
        let _ = window().location().reload_with_forceget(true);
    }
}
fn parts(v: &Value) -> Option<[u64; 4]> {
    let mut value = [0u64; 4];
    for (i, p) in v["version"].as_str()?.split('.').enumerate() {
        if i >= 3 || p.len() > 9 || p.is_empty() || !p.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        value[i] = p.parse().ok()?;
    }
    value[3] = v["build"].as_u64().filter(|n| *n <= 9007199254740991)?;
    Some(value)
}
pub fn check(app: &App) {
    let Some(node) = doc().get_element_by_id("versions-status") else {
        return;
    };
    let admin = app.me().id.clone();
    let check_button = element("versions-check");
    attr(&check_button, "disabled", "");
    node.set_text_content(Some(&tr("Vérification en cours…")));
    spawn_local(async move {
        let data = provider::public_json("https://flux.estrasse.fr/version.json", &ctrl())
            .await
            .unwrap_or_default();
        let _ = check_button.remove_attribute("disabled");
        if !node.is_connected()
            || !APP.with_borrow(|a| a.admin() && a.me().id == admin && a.decoder.is_none())
        {
            return;
        }
        let Some(latest) = rust_release(&data) else {
            node.set_text_content(Some(&tr("Mise à jour indisponible.")));
            return;
        };
        if latest <= current() {
            node.set_text_content(Some(&tr("Dock Player est à jour.")));
            return;
        }
        node.set_text_content(Some(&format!(
            "{} · {}.{}.{} ({})",
            tr("Mise à jour disponible"),
            latest[0],
            latest[1],
            latest[2],
            latest[3]
        )));
        if !hosted() {
            append(&node, "br", "");
            append(
                &node,
                "span",
                &tr("Ce fichier local doit être remplacé manuellement."),
            );
            let link = append(&node, "a", &tr("Télécharger Dock Player"));
            link.set_class_name("action");
            attr(&link, "href", "https://flux.estrasse.fr/applications.html");
            attr(&link, "target", "_blank");
            attr(&link, "rel", "noopener noreferrer");
        } else if doc()
            .query_selector("dialog[open]")
            .ok()
            .flatten()
            .is_none()
        {
            let root = dialog("Mise à jour disponible");
            append(
                &root,
                "p",
                &format!(
                    "Dock Player {}.{}.{} ({})",
                    latest[0], latest[1], latest[2], latest[3]
                ),
            );
            let refresh = button(&root, "versions-reload", "Actualiser");
            refresh.set_class_name("action");
            let later = button(&root, "versions-later", "Plus tard");
            let _ = later.focus();
        }
    });
}

#[test]
fn public_manifest_and_web_version_match() {
    let v: Value = serde_json::from_str(INSTALLED).unwrap();
    assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(v["channel"], "rust");
    assert_eq!(label(), "0.2.16 (19)");
    assert_eq!(current(), [0, 2, 16, 19]);
}

#[test]
fn channel_prevents_downgrades_from_the_old_web_line() {
    use serde_json::json;
    for channel in [Value::Null, json!("classic"), json!("Rust"), json!(1)] {
        assert_eq!(
            rust_release(&json!({"version":"0.9.92","build":136,"channel":channel})),
            None
        );
    }
    for (version, build, newer) in [
        ("0.2.12", 17, false),
        ("0.2.13", 16, false),
        ("0.2.14", 99, false),
        ("0.2.15", 18, false),
        ("0.2.16", 19, false),
        ("0.2.16", 20, true),
        ("0.2.17", 1, true),
    ] {
        assert_eq!(
            rust_release(&json!({"version":version,"build":build,"channel":"rust"})).unwrap()
                > current(),
            newer
        )
    }
}
#[test]
fn web_versions_are_numeric_and_malformed_releases_are_ignored() {
    use serde_json::json;
    let x = [0, 9, 30, 72];
    for (version, build) in [("0.10.0", 1), ("1", 0), ("0.9.30", 73)] {
        assert!(parts(&json!({"version":version,"build":build})).unwrap() > x)
    }
    for (version, build) in [("0.9.30", 72), ("0.9.30", 71), ("0.9.3", 999)] {
        assert!(parts(&json!({"version":version,"build":build})).unwrap() <= x)
    }
    for version in ["2.bad", "1..0", "1234567890", "1.2.3.4"] {
        assert_eq!(parts(&json!({"version":version,"build":1})), None)
    }
    for build in [
        json!(-1),
        json!(1.5),
        json!("1"),
        json!(9007199254740992u64),
    ] {
        assert_eq!(parts(&json!({"version":"2","build":build})), None)
    }
}
