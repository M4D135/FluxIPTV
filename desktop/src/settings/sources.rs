//! Mac Sources settings. The card actions wrap below the name on small screens.
use super::*;
use egui::{vec2, Align2, Frame, Sense, Stroke};
use personal::SavedSource;

const CYAN: Color = Color::from_rgb(103, 226, 252);
const RED: Color = Color::from_rgb(255, 143, 145);

fn card(active: bool, pt: f32) -> Frame {
    Frame::NONE
        .inner_margin((16. * pt).round() as i8)
        .corner_radius(20. * pt)
        .fill(Color::from_black_alpha(if active { 77 } else { 51 }))
        .stroke(if active {
            Stroke::new(1.5, CYAN.gamma_multiply(0.55))
        } else {
            Stroke::new(1., Color::WHITE.gamma_multiply(0.09))
        })
}

fn add_outline(ui: &Ui, rect: egui::Rect, pt: f32) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let mut path = Vec::new();
    egui::epaint::tessellator::path::rounded_rectangle(&mut path, rect, (20. * pt).into());
    path.push(path[0]);
    ui.painter().extend(egui::Shape::dashed_line(
        &path, Stroke::new(1.2, Color::WHITE.gamma_multiply(0.28)), 7., 6.,
    ));
}
fn button(ui: &mut Ui, art: &mut art::Art, symbol: usize, title: &str, tint: Color) -> bool {
    let size = (18. * chrome::unit(ui.ctx().screen_rect().size())).clamp(12., 15.);
    let label = RichText::new(title).font(chrome::bold(size)).color(tint);
    let button = match art.symbol(ui.ctx(), symbol) {
        Some((texture, size)) => {
            let image = egui::Image::new((texture, size * (15. / size.max_elem()))).tint(tint);
            egui::Button::image_and_text(image, label)
        }
        None => egui::Button::new(label),
    };
    ui.add(button.fill(tint.gamma_multiply(0.105))
        .stroke(Stroke::new(1., tint.gamma_multiply(0.16)))
        .corner_radius(15.).min_size(vec2(76., 33.)))
        .on_hover_text(title).clicked()
}
fn summary(src: &SavedSource, counts: Option<[usize; 4]>, en: bool) -> String {
    let kind = if src.provider {
        "Xtream Codes"
    } else if en {
        "Playlist or file"
    } else {
        "Liste ou fichier"
    };
    let Some([_, tv, films, series]) = counts else {
        return format!(
            "{kind}  ·  {} {}",
            src.titles,
            if en { "titles" } else { "titres" }
        );
    };
    let plural = |n| if n == 1 { "" } else { "s" };
    if en {
        format!(
            "{kind}  ·  {tv} channel{}  ·  {films} movie{}  ·  {series} series",
            plural(tv),
            plural(films)
        )
    } else {
        format!(
            "{kind}  ·  {tv} chaîne{}  ·  {films} film{}  ·  {series} série{}",
            plural(tv),
            plural(films),
            plural(series)
        )
    }
}

impl Dock {
    pub(super) fn sources(&mut self, ui: &mut Ui) {
        let en = self.desk.home.english;
        let t = |fr, en_text| if en { en_text } else { fr };
        let pt = 1.35 * chrome::unit(ui.ctx().screen_rect().size());
        let title_size = (18. * pt).max(15.);
        let subtitle_size = (15. * pt).max(12.);
        let busy = self.desk.store.is_some() || self.import.is_some();
        let demo = self.desk.transient && self.desk.preview_path.is_some();
        ui.style_mut()
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(15.));
        ui.style_mut()
            .text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(14.));
        let mut sources = self.desk.home.sources.clone();
        if demo && sources.is_empty() && self.source.is_some() {
            sources.push(SavedSource {
                id: self.desk.person.active_source.clone(),
                name: "Catalogue de démonstration".into(),
                titles: self.catalog.items.len(),
                ..Default::default()
            });
        }
        ui.scope(|ui|{
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing=vec2(9.,16.)*pt;
            if busy { ui.horizontal(|ui|{ui.spinner();ui.label(t("Chargement…","Loading…"));}); }
            if sources.is_empty(){
                ui.label(RichText::new(t("Aucune source pour l’instant. Ajoutez votre abonnement ou votre playlist pour retrouver vos chaînes, films et séries.",
                    "No sources yet. Add your subscription or playlist to find your channels, movies and shows.")).size(17.).color(MUTED));
            }
            for src in sources{
                ui.push_id(&src.id, |ui| {
                    let active=self.desk.person.active_source==src.id;
                    let slot=ui.painter().add(egui::Shape::Noop);
                    let surface=card(active,pt).show(ui,|ui|{
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing=vec2(12.,5.)*pt;
                        let actions_width = if pt < 0.9 { 336. } else { 378. };
                        let inline=ui.available_width() >= actions_width + 58.*pt + 264.;
                        ui.horizontal(|ui|{
                            self.source_icon(ui,if src.provider{21}else{9},active);
                            let width=(ui.available_width()-if inline{actions_width}else{0.}).max(100.);
                            ui.allocate_ui_with_layout(vec2(width,58.*pt),egui::Layout::top_down(egui::Align::Min),|ui|{
                                ui.set_width(width);
                                ui.horizontal(|ui|{
                                    let max_title = (ui.available_width()-if active { 86. } else { 0. }).max(32.);
                                    let title_width = ui.painter().layout_no_wrap(src.name.clone(),chrome::bold(title_size),Color::WHITE).size().x.ceil().min(max_title);
                                    let title = RichText::new(&src.name).font(chrome::bold(title_size)).color(Color::WHITE);
                                    ui.allocate_ui_with_layout(vec2(title_width,1.3*title_size),egui::Layout::top_down(egui::Align::Min),|ui|{
                                        ui.set_width(title_width);
                                        ui.add(egui::Label::new(title).truncate()).on_hover_text(&src.name);
                                    });
                                    if active {
                                        Frame::NONE.fill(CYAN.gamma_multiply(0.16)).inner_margin(egui::Margin::symmetric(7,3)).corner_radius(12.).show(ui,|ui|{
                                            ui.label(RichText::new("ACTIVE").font(chrome::bold(11.)).extra_letter_spacing(1.).color(CYAN));
                                        });
                                    }
                                });
                                ui.label(RichText::new(summary(&src,active.then_some(self.desk.counts),en)).size(subtitle_size).color(MUTED));
                            });
                            if inline {ui.vertical(|ui|self.source_actions(ui,&src,active,busy||demo));}
                        });
                        if !inline {self.source_actions(ui,&src,active,busy||demo);}
                    });
                    self.settings_glass(ui,slot,surface.response.rect,20.*pt);
                });
            }
            if !self.desk.transient {self.refresh_card(ui);}
            let slot=ui.painter().add(egui::Shape::Noop);
            let add=card(false,pt).fill(Color::WHITE.gamma_multiply(0.045)).stroke(Stroke::NONE).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui|{
                    self.source_icon(ui,18,true);
                    ui.vertical(|ui| {
                        ui.set_width((ui.available_width()-30.).max(99.));
                        ui.spacing_mut().item_spacing.y=4.;
                        ui.label(RichText::new(t("Ajouter une source","Add a source")).font(chrome::bold(title_size)));
                        ui.label(RichText::new(t("Dossier, USB, réseau, vidéo, M3U ou compte Xtream","Folder, USB, network, video, M3U or Xtream account")).size(subtitle_size).color(MUTED));
                    });
                    ui.label(RichText::new("›").size(26.).color(MUTED));
                });
            }).response.interact(Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            self.settings_glass(ui,slot,add.rect,20.*pt);
            add.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,!busy,t("Ajouter une source","Add a source")));
            if add.hovered()||add.has_focus(){
                ui.painter().rect_stroke(add.rect,20.*pt,Stroke::new(1.5,CYAN),egui::StrokeKind::Inside);
            } else {
                add_outline(ui,add.rect,pt);
            }
            if add.clicked() && !busy {
                self.draft=Default::default();
                self.loading_form=true;
                self.desk.name.clear();
                self.desk.remember=false;
                self.desk.updating=None;
                self.desk.pending_delete=None;
                self.notice.clear();
            }
            if self.desk.transient && !demo {return;}
            ui.label(RichText::new(t("Les identifiants restent sur cet appareil, dans le stockage choisi pour chaque source.","Credentials stay on this device in the storage selected for each source.")).size(subtitle_size).color(MUTED));
            #[cfg(target_os="macos")]
            self.original_source_button(ui);
            // Keep the optional per-session override discoverable without
            // expanding a third form below the Mac source cards at launch.
            let guide = RichText::new(self.desk.t("Guide XMLTV")).font(chrome::bold(title_size));
            egui::CollapsingHeader::new(guide)
                .id_salt("source-xmltv")
                .default_open(self.epg.manual.is_some() || self.epg.xml_error || !self.desk.guide_url.is_empty())
                .show(ui, |ui| {
                    let slot=ui.painter().add(egui::Shape::Noop);
                    let surface=card(false, pt).show(ui,|ui|{
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y=8.;
                        self.source_guide(ui);
                    });
                    self.settings_glass(ui,slot,surface.response.rect,20.*pt);
                });
        });
    }

    fn source_icon(&mut self, ui: &mut Ui, n: usize, active: bool) {
        let pt = 1.35 * chrome::unit(ui.ctx().screen_rect().size());
        let (r, _) = ui.allocate_exact_size(Vec2::splat(58.*pt), Sense::hover());
        let p = ui.painter();
        p.rect_filled(
            r,
            16.*pt,
            if active {
                CYAN.gamma_multiply(0.16)
            } else {
                Color::WHITE.gamma_multiply(0.07)
            },
        );
        if let Some(texture) = self.desk.art.symbol(ui.ctx(), n) {
            art::paint(p, r.shrink(15.*pt), texture, false)
        } else {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                if n == 18 { "+" } else { "≡" },
                chrome::bold(24.),
                CYAN,
            );
        }
    }

    fn source_actions(&mut self, ui: &mut Ui, src: &SavedSource, active: bool, disabled: bool) {
        let en = self.desk.home.english;
        let t = |fr, en_text| if en { en_text } else { fr };
        ui.add_enabled_ui(!disabled, |ui| {
            if self.desk.pending_delete.as_deref() == Some(&src.id) {
                ui.label(
                    RichText::new(t("Supprimer cette source ?", "Remove this source?"))
                        .font(chrome::bold(14.)),
                );
                ui.horizontal_wrapped(|ui| {
                    if button(ui, &mut self.desk.art, 82, t("Annuler", "Cancel"), Color::WHITE) {
                        self.desk.pending_delete = None;
                    }
                    if button(ui, &mut self.desk.art, 69, t("Supprimer", "Remove"), RED) {
                        self.remove_source(&src.id);
                    }
                });
                return;
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().button_padding.x = if ui.available_width() < 360. { 6. } else { 9. };
                if active {
                    if button(ui, &mut self.desk.art, 8, t("Actualiser", "Refresh"), CYAN) {
                        self.refresh_active(ui.ctx());
                    }
                } else if button(ui, &mut self.desk.art, 11, t("Utiliser", "Use"), CYAN) {
                    self.saved_source(ui.ctx(), src.id.clone())
                }
                if button(ui, &mut self.desk.art, 77, t("Modifier", "Edit"), Color::WHITE) {
                    match storage::edit(&src.id) {
                        Ok(source) => {
                            self.desk.name = src.name.clone();
                            self.desk.updating = Some(src.id.clone());
                            self.desk.remember = true;
                            self.draft = source_sheet::Draft::edit(source);
                            self.loading_form = true;
                            self.desk.pending_delete = None;
                            self.notice.clear();
                        }
                        Err(e) => self.notice = e,
                    }
                }
                if button(ui, &mut self.desk.art, 69, t("Supprimer", "Remove"), RED) {
                    self.desk.pending_delete = Some(src.id.clone());
                }
            });
            let mut startup = self.desk.home.startup == src.id;
            if ui
                .checkbox(
                    &mut startup,
                    RichText::new(t("Au démarrage", "Open at startup")).size(14.),
                )
                .changed()
            {
                self.desk.home.startup = if startup {
                    src.id.clone()
                } else {
                    String::new()
                };
                self.desk.changed = true;
            }
        });
    }

    fn remove_source(&mut self, id: &str) {
        if let Err(e) = storage::forget(id) {
            self.notice = e;
            return;
        }
        self.desk.home.sources.retain(|s| s.id != id);
        self.desk.person.catalog_preferences.remove(id);
        for person in self.desk.home.people.values_mut() {
            person.catalog_preferences.remove(id);
        }
        if self.desk.home.startup == id {
            self.desk.home.startup.clear();
        }
        if self.source.as_ref().is_some_and(|s| s.id() == id) {
            self.source = None;
            self.desk.person.active_source.clear();
            self.desk.transfer = Default::default();
            self.catalog = Catalog::default();
            self.guide = None;
            self.epg = Default::default();
            self.schedule = None;
            self.desk.index(&self.catalog);
            self.go(0);
        }
        self.desk.pending_delete = None;
        self.save_library();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Pos2, Rect, Shape};
    #[test]
    fn source_cards_wrap_and_removal_can_be_cancelled() {
        for width in [405., 682., 880.] {
            let ctx = Context::default();
            let mut dock = Dock::new(&ctx);
            dock.desk.home.english = false;
            dock.desk.home.sources.push(SavedSource {
                name: "Une liste avec un titre très long ".repeat(4),
                id: "example".into(),
                titles: 325,
                provider: true,
            });
            dock.desk.person.active_source = "example".into();
            let draw = |dock: &mut Dock, events: Vec<Event>| {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 780.))),
                    events,
                    ..Default::default()
                };
                ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| dock.sources(ui));
                })
                .shapes
                .into_iter()
                .filter_map(|s| {
                    let Shape::Text(t) = s.shape else { return None };
                    Some((
                        t.galley.text().to_owned(),
                        Rect::from_min_size(t.pos, t.galley.size()),
                    ))
                })
                .collect::<std::collections::BTreeMap<_, _>>()
            };
            let mut labels = draw(&mut dock, vec![]);
            for action in [
                "ACTIVE",
                "Actualiser",
                "Modifier",
                "Supprimer",
                "Au démarrage",
                "Ajouter une source",
            ] {
                let r = labels[action];
                assert!(
                    r.left() >= 0. && r.right() <= width,
                    "{width} {action} {r:?}"
                );
            }
            assert!(
                labels["Actualiser"].top() >= labels["ACTIVE"].bottom()
                    || labels["Actualiser"].left() >= labels["ACTIVE"].right()
            );
            for action in ["Supprimer", "Annuler", "Ajouter une source"] {
                let pos = labels[action].center();
                for pressed in [true, false] {
                    draw(
                        &mut dock,
                        vec![
                            Event::PointerMoved(pos),
                            Event::PointerButton {
                                pos,
                                button: egui::PointerButton::Primary,
                                pressed,
                                modifiers: Default::default(),
                            },
                        ],
                    );
                }
                labels = draw(&mut dock, vec![]);
                assert_eq!(dock.desk.pending_delete.is_some(), action == "Supprimer");
            }
            assert!(dock.loading_form);
            assert_eq!(dock.desk.home.sources.len(), 1);
        }
    }
}
