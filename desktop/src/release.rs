//! Desktop release checks are confined to the Rust channel.
#[cfg(any(windows, test))]
pub(super) mod windows;
use super::*;
use std::io::Read;

const MANIFEST: &str = "https://flux.estrasse.fr/version.json";
pub(crate) const BUILD: u64 = 21;
fn current() -> [u64; 4] {
    number(env!("CARGO_PKG_VERSION"), BUILD).expect("numeric release version")
}
const LIMIT: u64 = 16 * 1024;
#[derive(serde::Deserialize)]
struct Release {
    channel: String,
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
    if release.channel != "rust" {
        return None;
    }
    number(&release.version, release.build)
}
fn number(version: &str, build: u64) -> Option<[u64; 4]> {
    let mut id = [0; 4];
    for (i, s) in version.split('.').enumerate() {
        if i > 2 || s.len() > 9 || s.is_empty() || !s.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        id[i] = s.parse().ok()?;
    }
    if build > 9_007_199_254_740_991 {
        return None;
    }
    id[3] = build;
    Some(id)
}
fn manifest() -> Result<Vec<u8>, String> {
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
    let mut buffer = Vec::new();
    response
        .take(LIMIT + 1)
        .read_to_end(&mut buffer)
        .map_err(|_| error())?;
    if buffer.len() as u64 > LIMIT {
        return Err(error());
    }
    Ok(buffer)
}
fn check() -> Result<[u64; 4], String> {
    let body = manifest()?;
    let id = read(body.as_slice()).ok_or("Version indisponible.")?;
    #[cfg(windows)]
    if id > current() && !windows::authentic(&body, id) {
        return Err("Signature invalide.".into());
    }
    Ok(id)
}
#[derive(Default)]
pub struct Versions {
    pending: Pending<[u64; 4]>,
    result: Option<Result<[u64; 4], String>>,
    next: Option<Instant>,
    dismissed: bool,
    #[cfg(windows)]
    download: Download,
}

#[derive(Default)]
#[cfg(windows)]
struct Download {
    pending: Pending<windows::Ready>,
    progress: windows::Progress,
    ready: Option<windows::Ready>,
    installed: Option<windows::Installed>,
    failed: bool,
}
#[cfg(windows)]
impl Drop for Download {
    fn drop(&mut self) {
        self.progress.cancel()
    }
}

impl Versions {
    fn start(&mut self, ctx: &Context) {
        self.next = Some(Instant::now() + Duration::from_secs(86400));
        self.result = None;
        self.dismissed = false;
        self.pending = Some(task(ctx, check));
    }
    fn newer(&self) -> Option<[u64; 4]> {
        self.result
            .as_ref()?
            .as_ref()
            .ok()
            .copied()
            .filter(|n| *n > current())
    }
    fn poll(&mut self, ctx: &Context, auto: bool) {
        if let Some(result) = finished(&mut self.pending) {
            self.result = Some(result);
            #[cfg(windows)]
            if auto && self.newer().is_some() {
                self.fetch(ctx)
            }
        }
        #[cfg(windows)]
        if let Some(result) = finished(&mut self.download.pending) {
            self.download.failed = result.is_err();
            self.download.ready = result.ok();
        }
        if auto && self.pending.is_none() && self.newer().is_none() {
            let now = Instant::now();
            let next = *self.next.get_or_insert(now + Duration::from_secs(5));
            if now >= next {
                self.start(ctx)
            } else {
                ctx.request_repaint_after(next - now)
            }
        }
    }
    #[cfg(windows)]
    fn fetch(&mut self, ctx: &Context) {
        let Some(id) = self.newer() else { return };
        self.download = Download::default();
        let progress = self.download.progress.clone();
        self.download.pending = Some(task(ctx, move || progress.download(id)));
    }
    #[cfg(windows)]
    pub(super) fn restart(&mut self) {
        if let Some(install) = self.download.installed.take() {
            install.restart()
        }
    }
    fn offer(&mut self, ui: &mut Ui, en: bool) {
        let Some([a, b, c, build]) = self.newer() else {
            return;
        };
        let t = |fr, en_text| if en { en_text } else { fr };
        ui.strong(format!("Dock Player {a}.{b}.{c} · build {build}"));
        #[cfg(windows)]
        {
            if self.download.pending.is_some() {
                ui.label(t(
                    "Téléchargement et vérification…",
                    "Downloading and verifying…",
                ));
                ui.add(egui::ProgressBar::new(self.download.progress.fraction()).show_percentage());
                ui.ctx().request_repaint_after(Duration::from_millis(150));
                if ui.button(t("Annuler", "Cancel")).clicked() {
                    self.download = Default::default();
                    self.dismissed = true;
                }
                return;
            }
            if self.download.ready.is_some() {
                ui.label(t(
                    "Mise à jour vérifiée et prête à installer.",
                    "Verified update ready to install.",
                ));
                if ui
                    .button(t("Installer et redémarrer", "Install and restart"))
                    .clicked()
                {
                    if let Some(ready) = self.download.ready.take() {
                        match ready.install() {
                            Ok(new) => {
                                self.download.installed = Some(new);
                                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                            Err(_) => self.download.failed = true,
                        }
                    }
                }
                return;
            }
            if self.download.installed.is_some() {
                ui.spinner();
                return;
            }
            if self.download.failed {
                ui.label(t("Installation indisponible. Vérifiez la connexion et les droits du dossier, ou utilisez le ZIP.","Update unavailable. Check your connection and folder permissions, or use the ZIP."));
            }
            if ui
                .button(t("Télécharger la mise à jour", "Download update"))
                .clicked()
            {
                self.fetch(ui.ctx())
            }
        }
        ui.hyperlink_to(
            t("Téléchargement manuel", "Manual download"),
            "https://flux.estrasse.fr/rust/",
        );
    }
    pub(super) fn panel(&mut self, ui: &mut Ui, home: &mut personal::Home, blocked: bool) -> bool {
        let en = home.english;
        let t = |fr, en_text| if en { en_text } else { fr };
        ui.separator();
        ui.heading("Versions");
        ui.label(format!(
            "Dock Player · {} · build {BUILD}",
            env!("CARGO_PKG_VERSION")
        ));
        let mut auto = !home.manual_updates;
        let label = if cfg!(windows) {
            t(
                "Rechercher et télécharger les mises à jour automatiquement",
                "Check for and download updates automatically",
            )
        } else {
            t(
                "Rechercher les mises à jour automatiquement",
                "Check for updates automatically",
            )
        };
        let changed = ui.checkbox(&mut auto, label).changed();
        if changed {
            home.manual_updates = !auto;
            if auto {
                self.next = Some(Instant::now())
            } else {
                self.pending = None;
                #[cfg(windows)]
                if self.download.pending.is_some() {
                    self.download = Default::default();
                }
            }
        }
        ui.label(if cfg!(windows) {
            t(
                "Le redémarrage nécessite votre confirmation.",
                "You choose when to restart.",
            )
        } else {
            t(
                "Installation manuelle depuis le site de Dock Player.",
                "Install manually from the Dock Player website.",
            )
        });
        if blocked {
            ui.label(t(
                "Attendez la fin de l’opération en cours.",
                "Wait for the current operation to finish.",
            ));
            return changed;
        }
        if self.pending.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(t("Vérification…", "Checking…"));
                if ui.button(t("Annuler", "Cancel")).clicked() {
                    self.pending = None;
                }
            });
        } else if self.newer().is_some() {
            self.offer(ui, en);
            #[cfg(windows)]
            if self.download.failed && ui.button(t("Revérifier", "Check again")).clicked() {
                self.download = Default::default();
                self.start(ui.ctx())
            }
        } else {
            if ui
                .button(t("Rechercher une mise à jour…", "Check for updates…"))
                .clicked()
            {
                self.start(ui.ctx())
            }
            match &self.result {
                Some(Ok(_)) => {
                    ui.label(t("Dock Player est à jour", "Dock Player is up to date"));
                }
                Some(Err(_)) => {
                    ui.label(t(
                        "Vérification indisponible. Réessayez plus tard.",
                        "Check unavailable. Try again later.",
                    ));
                }
                _ => (),
            }
        }
        changed
    }
}
impl Dock {
    pub(super) fn update_offer(&mut self, ctx: &Context) {
        if self.desk.person.child
            || self.damaged
            || self.session.is_some()
            || self.desk.preview_path.is_some()
            || self.loading_form
            || self.import.is_some()
            || self.desk.store.is_some()
            || self.desk.unlock.is_some()
        {
            return;
        }
        self.release
            .poll(ctx, !self.desk.transient && !self.desk.home.manual_updates);
        if self.release.dismissed
            || self.release.newer().is_none()
            || self.selected.is_some()
            || self.desk.space == 6
            || self.desk.manage.is_some()
            || self.resume.is_some()
        {
            return;
        }
        let en = self.desk.home.english;
        egui::Window::new(if en {
            "Update available"
        } else {
            "Mise à jour disponible"
        })
        .anchor(egui::Align2::RIGHT_TOP, [-18., 18.])
        .resizable(false)
        .collapsible(false)
        .default_width(295.)
        .show(ctx, |ui| {
            self.release.offer(ui, en);
            if ui.button(if en { "Later" } else { "Plus tard" }).clicked() {
                self.release.dismissed = true
            }
        });
    }
}
#[cfg(test)]
#[path = "../tests/unit/release.rs"]
mod tests;
