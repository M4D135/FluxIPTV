//! Read cached catalogues one at a time. Only the UI thread commits an
//! import or writes a file, so a cancelled job can never apply a result.
mod legacy;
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
    marks: Option<legacy::History>,
    mapping: BTreeMap<String, String>,
    extras: BTreeSet<String>,
    pending: Pending<Outcome>,
    #[cfg(target_os = "macos")]
    style: Option<dock_core::apple_cloud::Appearance>,
}
enum Outcome {
    Preview(Value),
    #[cfg(target_os = "macos")]
    CloudPreview(Value, dock_core::apple_cloud::Appearance),
    #[cfg(target_os = "macos")]
    CloudSave(Vec<u8>, dock_core::apple_cloud::Appearance),
    History(legacy::History),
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
                    #[cfg(target_os = "macos")]
                    let outcome = match outcome {
                        Outcome::CloudSave(bytes, style) => {
                            dock_core::apple_cloud::save(&bytes, style)?;
                            return Ok("Copie transmise à iCloud pour synchronisation.".into());
                        }
                        Outcome::CloudPreview(data, style) => {
                            self.desk.transfer.style = Some(style);
                            Outcome::Preview(data)
                        }
                        Outcome::Preview(data) => {
                            self.desk.transfer.style = None;
                            Outcome::Preview(data)
                        }
                        other => other,
                    };
                    match outcome {
                        #[cfg(target_os = "macos")]
                        Outcome::CloudPreview(..) | Outcome::CloudSave(..) => unreachable!(),
                        Outcome::History(mut marks) => {
                            marks
                                .marks
                                .retain(|id, _| !self.lib.history.contains_key(id));
                            marks.choices.retain(|id, _| {
                                !self.desk.person.tracks.contains_key(id)
                                    && !self.desk.person.imported_tracks.contains_key(id)
                            });
                            self.desk.transfer.marks = Some(marks);
                            Ok(String::new())
                        }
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
                            #[cfg(target_os = "macos")]
                            if let Some(style) = self.desk.transfer.style {
                                home.hide_bar = style.edge == 4;
                                home.edge = style.edge.min(3);
                                home.recent_off = !style.recent;
                                for (name, person) in &mut home.people {
                                    if self.profiles.get(name).is_none() {
                                        person.autoplay = style.autoplay;
                                    }
                                }
                            }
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
        ui.heading(desk::translated(
            self.desk.home.english,
            "Sauvegarde personnelle · format v1",
        ));
        if self.source.is_none() || self.damaged || self.desk.person.child {
            ui.label(desk::translated(
                self.desk.home.english,
                "Ouvrez une source depuis un profil adulte pour transférer vos profils.",
            ));
            return;
        }
        let current = &self.desk.person.active_source;
        let panel = &mut self.desk.transfer;
        if panel.pending.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(desk::translated(
                    self.desk.home.english,
                    "Préparation de la sauvegarde…",
                ));
                if ui
                    .button(desk::translated(self.desk.home.english, "Annuler"))
                    .clicked()
                {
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
        ui.label(desk::translated(self.desk.home.english,"Profils, listes et progressions. Les identifiants de connexion et le code parental sont exclus."));
        if ui
            .add(
                egui::TextEdit::singleline(&mut panel.path)
                    .desired_width(500.)
                    .hint_text(desk::translated(
                        self.desk.home.english,
                        "Chemin du fichier .json",
                    )),
            )
            .changed()
        {
            panel.data = None;
            panel.marks = None;
            panel.mapping.clear();
        }
        let path = PathBuf::from(panel.path.trim());
        let mut export = false;
        let mut restore = false;
        #[cfg(target_os = "macos")]
        let mut cloud = false;
        #[cfg(target_os = "macos")]
        if panel.data.is_none() && panel.marks.is_none() {
            ui.heading("iCloud");
            if self.desk.transient || !dock_core::apple_cloud::enabled() {
                ui.label(dock_core::apple_cloud::UNAVAILABLE);
            } else {
                ui.horizontal_wrapped(|ui| {
                    cloud = ui.button("Remplacer ma copie iCloud").clicked();
                    if ui.button("Prévisualiser la copie iCloud").clicked() {
                        panel.pending = Some(task(ui.ctx(), || {
                            let (bytes, style) = dock_core::apple_cloud::read()?;
                            Ok(Outcome::CloudPreview(wire::preview(&bytes)?, style))
                        }))
                    }
                });
            }
            ui.separator();
        }
        if let Some(marks) = panel.marks.as_ref() {
            let count = marks.marks.len();
            let choices = marks.choices.len();
            ui.label(format!(
                "{} · {} · {}",
                self.profiles.current(),
                count,
                desk::translated(self.desk.home.english, "lectures sans doublon")
            ));
            if choices > 0 {
                let label = if self.desk.home.english {
                    "Track selections"
                } else {
                    "Choix de pistes"
                };
                ui.label(format!("{label} · {choices}"));
            }
            ui.small(desk::translated(self.desk.home.english,"Seules les correspondances exactes avec cette source seront ajoutées au profil ouvert. Les autres lectures restent inchangées."));
            if ui
                .add_enabled(
                    count + choices > 0,
                    egui::Button::new(desk::translated(
                        self.desk.home.english,
                        "Ajouter à mon historique",
                    )),
                )
                .clicked()
            {
                let mut next = self.lib.clone();
                let imported = panel.marks.take().unwrap_or_default();
                let mut person = self.desk.person.clone();
                for (id, pair) in imported.choices {
                    person.imported_tracks.entry(id).or_insert(pair);
                }
                let mut home = self.desk.home.clone();
                home.people
                    .insert(self.profiles.current().into(), person.clone());
                for (id, mark) in imported.marks {
                    next.history.entry(id).or_insert(mark);
                }
                let mut profiles = self.profiles.clone();
                profiles.update(&next);
                if self.desk.transient || storage::persist(&profiles, &home).is_ok() {
                    self.desk.home = home;
                    self.desk.person = person;
                    self.profiles = profiles;
                    self.lib = next;
                    self.save_library();
                    self.filter();
                } else {
                    self.notice = "Échec d’écriture. Import annulé.".into();
                }
            } else if ui
                .button(desk::translated(self.desk.home.english, "Annuler"))
                .clicked()
            {
                panel.marks = None;
            }
            return;
        }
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
                ui.label(desk::translated(self.desk.home.english,"Associez chaque source à un catalogue local. Les titres sans correspondance seront ignorés."));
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
                ui.label(desk::translated(
                    self.desk.home.english,
                    "Un même catalogue ne peut pas être associé deux fois.",
                ));
            }
            restore = ui
                .add_enabled(
                    !duplicate && (panel.mapping.is_empty() || !used.is_empty()),
                    egui::Button::new("Importer dans de nouveaux profils"),
                )
                .clicked();
            if ui
                .button(desk::translated(self.desk.home.english, "Fermer l’aperçu"))
                .clicked()
            {
                panel.data = None;
                panel.mapping.clear();
            }
        } else {
            ui.label(format!("Incluse · {}", sources[0].1));
            if sources.len() > 1 {
                ui.label(desk::translated(
                    self.desk.home.english,
                    "Ajouter des catalogues enregistrés hors ligne",
                ));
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
                    export = ui
                        .button(desk::translated(
                            self.desk.home.english,
                            "Exporter sans écraser",
                        ))
                        .clicked();
                    if ui
                        .button(desk::translated(self.desk.home.english, "Prévisualiser"))
                        .clicked()
                    {
                        let file = path.clone();
                        panel.pending = Some(task(ui.ctx(), move || preview(file)));
                    }
                });
                if ui
                    .button(desk::translated(
                        self.desk.home.english,
                        "Prévisualiser un historique PC",
                    ))
                    .clicked()
                {
                    let file = path.clone();
                    let source = self.source.clone().unwrap();
                    let cat = self.catalog.clone();
                    panel.pending = Some(task(ui.ctx(), move || legacy::read(file, source, cat)));
                }
            });
        }
        #[cfg(target_os = "macos")]
        let export = export || cloud;
        if export || restore {
            let source = self.source.clone().unwrap();
            let catalog = self.catalog.clone();
            if export {
                self.save_library();
                let profiles = self.profiles.clone();
                let home = self.desk.home.clone();
                #[cfg(target_os = "macos")]
                let style = dock_core::apple_cloud::Appearance {
                    edge: if home.hide_bar { 4 } else { home.edge.min(3) },
                    recent: !home.recent_off,
                    autoplay: self.desk.person.autoplay,
                };
                let extras = self.desk.transfer.extras.clone();
                self.desk.transfer.pending = Some(task(ui.ctx(), move || {
                    let mut d = Directory::for_export(&profiles, &home);
                    d.add(&wire::alias(&source), &source, &catalog)?;
                    for id in extras {
                        let (s, c) = storage::offline(&id)?;
                        d.add(&wire::alias(&s), &s, &c)?;
                    }
                    let bytes = personal::encode(&profiles, &home, &d)?;
                    #[cfg(target_os = "macos")]
                    if cloud {
                        return Ok(Outcome::CloudSave(bytes, style));
                    }
                    Ok(Outcome::Export(path, bytes))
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
