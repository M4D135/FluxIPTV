//! Manual check only. The public release track belongs to the original app.
//! Its binaries must never be installed over the Rust preview.
use super::*;
use std::io::Read;

const MANIFEST: &str = "https://flux.estrasse.fr/version.json";
const BASE: [u64; 4] = [0, 9, 92, 136];
const LIMIT: u64 = 16 * 1024;
#[derive(serde::Deserialize)]
struct Release {
    version: String,
    build: u64,
}
fn read(input: impl Read) -> Option<[u64; 4]> {
    let mut buffer = Vec::new();
    input.take(LIMIT + 1).read_to_end(&mut buffer).ok()?;
    if buffer.len() as u64 > LIMIT {
        return None;
    }
    let release = serde_json::from_slice::<Release>(&buffer).ok()?;
    let mut id = [0; 4];
    for (i, s) in release.version.split('.').enumerate() {
        if i > 2 || s.len() > 9 || s.is_empty() || !s.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        id[i] = s.parse().ok()?;
    }
    if release.build > 9_007_199_254_740_991 {
        return None;
    }
    id[3] = release.build;
    Some(id)
}
fn check() -> Result<[u64; 4], String> {
    let error = || "Version indisponible.".to_owned();
    let client = reqwest::blocking::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(7))
        .build()
        .map_err(|_| error())?;
    let response = client
        .get(MANIFEST)
        .header("Cache-Control", "no-cache")
        .send()
        .map_err(|_| error())?;
    if response.status() != reqwest::StatusCode::OK || response.url().as_str() != MANIFEST {
        return Err(error());
    }
    read(response).ok_or_else(error)
}
#[derive(Default)]
pub struct Versions {
    pending: Pending<[u64; 4]>,
    result: Option<Result<[u64; 4], String>>,
}
impl Versions {
    pub fn panel(&mut self, ui: &mut Ui, english: bool) {
        let t = |fr: &'static str, en: &'static str| if english { en } else { fr };
        if let Some(result) = finished(&mut self.pending) {
            self.result = Some(result);
        }
        ui.separator();
        ui.heading(t("Versions", "Versions"));
        ui.label(concat!(
            "Dock IPTV Rust · ",
            env!("CARGO_PKG_VERSION"),
            " · build 10"
        ));
        ui.label(t(
            "Version d’origine de référence · 0.9.92 (136)",
            "Original release used for comparison · 0.9.92 (136)",
        ));
        ui.label(t("La vérification consulte flux.estrasse.fr pour l’application d’origine. Ce port Rust se met à jour manuellement.",
                   "This checks flux.estrasse.fr for releases of the original app. Update the Rust preview manually."));
        if self.pending.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(t("Vérification…", "Checking…"));
                if ui.button(t("Annuler", "Cancel")).clicked() {
                    self.pending = None;
                }
            });
            return;
        }
        if ui
            .button(t("Rechercher une mise à jour…", "Check for updates…"))
            .clicked()
        {
            self.result = None;
            self.pending = Some(task(ui.ctx(), check));
        }
        match &self.result {
            Some(Ok(id)) => {
                let [a, b, c, build] = id;
                let label = if *id > BASE {
                    t(
                        "Nouvelle version de l’application d’origine",
                        "New release of the original app",
                    )
                } else {
                    t(
                        "Aucune version plus récente que la référence",
                        "No release newer than the reference",
                    )
                };
                ui.label(format!("{label} · {a}.{b}.{c} ({build})"));
                if *id > BASE {
                    ui.hyperlink_to(
                        t("Voir les applications publiées", "View published apps"),
                        "https://flux.estrasse.fr/applications.html",
                    );
                }
            }
            Some(Err(_)) => {
                ui.label(t(
                    "Vérification indisponible. Réessayez plus tard.",
                    "Check unavailable. Try again later.",
                ));
            }
            None => {}
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/release.rs"]
mod tests;
