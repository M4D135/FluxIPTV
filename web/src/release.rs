//! Manual check against the Web release used as the parity reference.
//! The offline file never checks automatically and does not replace itself.
use super::*;
use serde_json::Value;

pub const REFERENCE: &str = "0.9.92 (136)";
const FROM: [u64; 4] = [0, 9, 92, 136];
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
    let button = element("versions-check");
    attr(&button, "disabled", "");
    node.set_text_content(Some(&tr("Vérification en cours…")));
    spawn_local(async move {
        let data = provider::public_json("https://flux.estrasse.fr/version.json", &ctrl())
            .await
            .unwrap_or_default();
        let _ = button.remove_attribute("disabled");
        if !node.is_connected()
            || !APP.with_borrow(|a| a.admin() && a.me().id == admin && a.decoder.is_none())
        {
            return;
        }
        let Some(latest) = parts(&data) else {
            node.set_text_content(Some(&tr("Mise à jour indisponible.")));
            return;
        };
        if latest <= FROM {
            node.set_text_content(Some(&tr("La version Web de référence est à jour.")));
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
        if window().location().protocol().as_deref() == Ok("file:") {
            append(&node, "br", "");
            append(
                &node,
                "span",
                &tr("Ce fichier local doit être remplacé manuellement."),
            );
            let link = append(&node, "a", &tr("Télécharger Dock IPTV"));
            link.set_class_name("action");
            attr(&link, "href", "https://flux.estrasse.fr/applications.html");
            attr(&link, "target", "_blank");
            attr(&link, "rel", "noopener noreferrer");
        } else {
            let b = button_for_reload(&node);
            let action = Closure::once_into_js(|| {
                let _ = window().location().reload();
            });
            let _ = b.add_event_listener_with_callback("click", action.unchecked_ref());
        }
    });
}
fn button_for_reload(parent: &Element) -> HtmlElement {
    button(parent, "versions-reload", "Actualiser")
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
