//! Read cached catalogues one at a time. Only the UI thread commits an
//! import or writes a file, so a cancelled job can never apply a result.
use super::*;
use dock_core::portable as wire;
use personal::Directory;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Write},
};

#[derive(Default)]
pub struct Panel {
    path: String,
    data: Option<Value>,
    mapping: BTreeMap<String, String>,
    extras: BTreeSet<String>,
    pending: Pending<Outcome>,
}
enum Outcome {
    Preview(Value),
    Export(PathBuf, Vec<u8>),
    Restore(Value, Box<Directory>),
}
fn preview(path: PathBuf) -> Result<Outcome, String> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|f| f.take(wire::LIMIT as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| "Fichier illisible.")?;
    wire::preview(&bytes).map(Outcome::Preview)
}
fn write_new(path: PathBuf, data: &[u8]) -> Result<String, String> {
    let mut file =
        File::create_new(&path).map_err(|_| "Choisissez un nouveau fichier accessible.")?;
    if file.write_all(data).and_then(|_| file.sync_all()).is_err() {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err("Écriture interrompue.".into());
    }
    Ok("Sauvegarde créée.".into())
}
impl Dock {
    pub(crate) fn poll_transfer(&mut self) {
        if let Some(result) = finished(&mut self.desk.transfer.pending) {
            self.notice = result
                .and_then(|outcome| {
                    if self.desk.person.child || self.damaged {
                        return Err("Transfert indisponible.".into());
                    }
                    match outcome {
                        Outcome::Preview(data) => {
                            let mut aliases = BTreeSet::new();
                            personal::aliases(&data, &mut aliases);
                            self.desk.transfer.mapping = aliases
                                .into_iter()
                                .map(|key| (key, String::new()))
                                .collect();
                            self.desk.transfer.data = Some(data);
                            Ok(String::new())
                        }
                        Outcome::Export(path, bytes) => write_new(path, &bytes),
                        Outcome::Restore(data, d) => {
                            self.save_library();
                            let mut home = self.desk.home.clone();
                            let mut profiles = self.profiles.clone();
                            let n =
                                personal::restore_selected(&data, &d, &mut home, &mut profiles)?;
                            if !self.desk.transient {
                                storage::persist(&profiles, &home)
                                    .map_err(|_| "Échec d’écriture. Import annulé.")?;
                            }
                            self.desk.home = home;
                            self.profiles = profiles;
                            self.desk.transfer = Panel::default();
                            Ok(format!("Profils ajoutés · {n} correspondances."))
                        }
                    }
                })
                .unwrap_or_else(|e| e);
        }
    }
    pub(crate) fn transfer(&mut self, ui: &mut Ui) {
        ui.heading("Sauvegarde personnelle · format v1");
        if self.source.is_none() || self.damaged || self.desk.person.child {
            ui.label("Ouvrez une source depuis un profil adulte pour transférer vos profils.");
            return;
        }
        let current = &self.desk.person.active_source;
        let panel = &mut self.desk.transfer;
        if panel.pending.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Préparation de la sauvegarde…");
                if ui.button("Annuler").clicked() {
                    panel.pending = None;
                }
            });
            return;
        }
        let mut sources = vec![(current, "Source ouverte".to_string())];
        for s in &self.desk.home.sources {
            if &s.id != current {
                sources.push((&s.id, format!("{} · {} titres", s.name, s.titles)));
            } else {
                sources[0].1 = format!("{} · ouverte", s.name);
            }
        }
        ui.label("Profils, listes et progressions. Les identifiants de connexion et le code parental sont exclus.");
        if ui
            .add(
                egui::TextEdit::singleline(&mut panel.path)
                    .desired_width(500.)
                    .hint_text("Chemin du fichier .json"),
            )
            .changed()
        {
            panel.data = None;
            panel.mapping.clear();
        }
        let path = PathBuf::from(panel.path.trim());
        let mut export = false;
        let mut restore = false;
        if let Some(data) = panel.data.as_ref() {
            ui.label(format!(
                "Profils · {}",
                data["profiles"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(|p| p["name"].as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
            if !panel.mapping.is_empty() {
                ui.label("Associez chaque source à un catalogue local. Les titres sans correspondance seront ignorés.");
            }
            let mut used = BTreeSet::new();
            let mut duplicate = false;
            for (index, (alias, dest)) in panel.mapping.iter_mut().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    ui.monospace(alias);
                    let label = sources
                        .iter()
                        .find(|(id, _)| *id == dest)
                        .map_or("Ignorer", |p| p.1.as_str());
                    egui::ComboBox::from_id_salt(("pair", index))
                        .selected_text(label)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(dest, String::new(), "Ignorer");
                            for (id, name) in &sources {
                                ui.selectable_value(dest, (*id).clone(), name);
                            }
                        });
                });
                duplicate |= !dest.is_empty() && !used.insert(dest.clone());
            }
            if duplicate {
                ui.label("Un même catalogue ne peut pas être associé deux fois.");
            }
            restore = ui
                .add_enabled(
                    !duplicate && (panel.mapping.is_empty() || !used.is_empty()),
                    egui::Button::new("Importer dans de nouveaux profils"),
                )
                .clicked();
            if ui.button("Fermer l’aperçu").clicked() {
                panel.data = None;
                panel.mapping.clear();
            }
        } else {
            ui.label(format!("Incluse · {}", sources[0].1));
            if sources.len() > 1 {
                ui.label("Ajouter des catalogues enregistrés hors ligne");
                for (id, label) in sources.iter().skip(1) {
                    let mut selected = panel.extras.contains(*id);
                    if ui.checkbox(&mut selected, label).changed() {
                        if selected {
                            panel.extras.insert((*id).clone());
                        } else {
                            panel.extras.remove(*id);
                        }
                    }
                }
            }
            ui.add_enabled_ui(!path.as_os_str().is_empty(), |ui| {
                ui.horizontal(|ui| {
                    export = ui.button("Exporter sans écraser").clicked();
                    if ui.button("Prévisualiser").clicked() {
                        let file = path.clone();
                        panel.pending = Some(task(ui.ctx(), move || preview(file)));
                    }
                })
            });
        }
        if export || restore {
            let source = self.source.clone().unwrap();
            let catalog = self.catalog.clone();
            if export {
                self.save_library();
                let profiles = self.profiles.clone();
                let home = self.desk.home.clone();
                let extras = self.desk.transfer.extras.clone();
                self.desk.transfer.pending = Some(task(ui.ctx(), move || {
                    let mut d = Directory::for_export(&profiles, &home);
                    d.add(&wire::alias(&source), &source, &catalog)?;
                    for id in extras {
                        let (s, c) = storage::offline(&id)?;
                        d.add(&wire::alias(&s), &s, &c)?;
                    }
                    Ok(Outcome::Export(
                        path,
                        personal::encode(&profiles, &home, &d)?,
                    ))
                }));
            } else if let Some(data) = panel.data.clone() {
                let mapping = panel.mapping.clone();
                panel.pending = Some(task(ui.ctx(), move || {
                    let mut d = Directory::for_import(&data);
                    let active = source.id();
                    for (alias, id) in mapping {
                        if id.is_empty() {
                            continue;
                        }
                        if id == active {
                            d.add(&alias, &source, &catalog)?
                        } else {
                            let (s, c) = storage::offline(&id)?;
                            d.add(&alias, &s, &c)?;
                        }
                    }
                    Ok(Outcome::Restore(data, Box::new(d)))
                }));
            }
        }
    }
}
#[cfg(test)]
#[path = "../tests/unit/transfer.rs"]
mod tests;
