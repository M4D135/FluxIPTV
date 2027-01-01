//! Show the authenticated offline list first. A failed refresh never dates it anew.
use super::*;
use serde::{Deserialize, Serialize};

const HOUR: u64 = 3600;
const DAY: u64 = HOUR * 24;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub(super) enum Interval {
    #[serde(rename = "launch")]
    Launch,
    #[serde(rename = "3")]
    ThreeDays,
    #[serde(rename = "manual")]
    Manual,
    #[default]
    #[serde(rename = "1", other)]
    Daily,
}

impl Interval {
    fn due(self, fetched: u64, current: u64, opening: bool) -> bool {
        match self {
            Self::Launch => opening,
            Self::Manual => false,
            Self::Daily | Self::ThreeDays => {
                let limit = if self == Self::Daily { DAY } else { DAY * 3 };
                fetched > current.saturating_add(60) || current.saturating_sub(fetched) >= limit
            }
        }
    }
}

fn provider(s: &Source) -> bool {
    match s {
        Source::Xtream { .. } => true,
        Source::Playlist(path) => url::Url::parse(path).is_ok_and(|u| {
            matches!(u.scheme(), "http" | "https") && !dock_core::media::video_name(u.path())
        }),
    }
}

#[derive(Default)]
pub(super) struct Refresh {
    // Metadata belongs to the same worker as the import, including cancellation.
    opening: Option<Receiver<Option<u64>>>,
    fetched: Option<u64>,
    just_opened: bool,
    saved: bool,
    retry: Option<Instant>,
    automatic: bool,
    pub(super) updating_saved: bool,
}

impl Refresh {
    pub(super) fn cancel(&mut self) {
        self.opening = None;
        self.automatic = false;
    }

    fn attempted(&mut self) {
        self.just_opened = false;
        self.retry = Some(Instant::now() + Duration::from_secs(HOUR));
    }
}

impl Dock {
    pub(super) fn open_saved(&mut self, ctx: &Context, id: String) {
        let (tx, rx) = channel();
        self.refresh.opening = Some(rx);
        self.import = Some(task(ctx, move || {
            let (source, catalog, date) = storage::load(&id)?;
            let _ = tx.send(date);
            Ok((source, catalog))
        }));
    }

    pub(super) fn poll_import(&mut self) -> Option<Result<(Source, Catalog), String>> {
        if self.refresh.automatic && self.selected.is_some() {
            return None;
        }
        let result = finished(&mut self.import)?;
        let checked = self.check_refresh(result);
        if checked.is_err() && !self.loading_form {
            self.desk.remember = false;
        }
        Some(checked)
    }

    fn check_refresh(
        &mut self,
        result: Result<(Source, Catalog), String>,
    ) -> Result<(Source, Catalog), String> {
        let opened = self.refresh.opening.take().and_then(|r| r.try_recv().ok());
        self.refresh.automatic = false;
        let (source, catalog) = result?;
        if catalog.items.is_empty() {
            return Err("Liste vide. Le catalogue précédent reste disponible.".into());
        }
        // Xtream can return a successful subset when one of the three requests fails.
        if opened.is_none()
            && !self.loading_form
            && matches!(source, Source::Xtream { .. })
            && self.source.as_ref().is_some_and(|s| s.id() == source.id())
            && [Kind::Live, Kind::Movie, Kind::Series].iter().any(|kind| {
                self.catalog.items.iter().any(|i| i.kind == *kind)
                    && !catalog.items.iter().any(|i| i.kind == *kind)
            })
        {
            self.refresh.retry = Some(Instant::now() + Duration::from_secs(6 * HOUR));
            return Err("Réponse incomplète. Le catalogue précédent reste disponible.".into());
        }
        if opened == Some(None) {
            // No usable cache was found. Keep the newly fetched one on this device.
            self.desk.remember = true;
        }
        let id = source.id();
        self.refresh.updating_saved = self.desk.remember
            && !self.loading_form
            && self.desk.home.sources.iter().any(|s| s.id == id);
        self.refresh.fetched = provider(&source).then(|| opened.flatten().unwrap_or_else(now));
        self.refresh.just_opened = opened.flatten().is_some();
        self.refresh.saved = opened.is_some() || self.desk.remember;
        self.refresh.retry = None;
        Ok((source, catalog))
    }

    pub(super) fn poll_refresh(&mut self, ctx: &Context) {
        let Some(fetched) = self.refresh.fetched else {
            return;
        };
        let interval = self.desk.home.list_refresh;
        if !self.refresh.saved
            || self.import.is_some()
            || self.desk.store.is_some()
            || self.loading_form
            || self.desk.transient
            || self.desk.person.child
            || self.selected.is_some()
            || self.session.is_some()
            || self.desk.pending_delete.is_some()
            || interval == Interval::Manual
            || (interval == Interval::Launch && !self.refresh.just_opened)
        {
            return;
        }
        if let Some(wait) = self
            .refresh
            .retry
            .and_then(|retry| retry.checked_duration_since(Instant::now()))
        {
            ctx.request_repaint_after(wait);
            return;
        }
        let current = now();
        if !interval.due(fetched, current, self.refresh.just_opened) {
            self.refresh.just_opened = false;
            ctx.request_repaint_after(Duration::from_secs(HOUR));
            return;
        }
        let Some(src) = self.source.as_ref() else {
            return;
        };
        if !self
            .desk
            .home
            .sources
            .iter()
            .any(|s| s.id == self.desk.person.active_source)
        {
            return;
        }
        let src = src.clone();
        self.refresh.attempted();
        self.refresh.automatic = true;
        self.desk.remember = true;
        // An unattended refresh cannot approve a change of provider.
        self.import = Some(task(ctx, move || dock_core::load(&src).map(|c| (src, c))));
    }

    pub(super) fn refresh_active(&mut self, ctx: &Context) {
        if self.desk.person.child
            || self.loading_form
            || self.import.is_some()
            || self.desk.store.is_some()
        {
            return;
        }
        let Some(src) = self.source.clone() else {
            return;
        };
        if matches!(&src, Source::Playlist(p) if p == "demo") {
            self.demo(ctx);
            return;
        }
        self.refresh.attempted();
        let id = src.id();
        self.desk.remember = self.desk.home.sources.iter().any(|s| s.id == id);
        self.begin(ctx, src);
    }

    pub(super) fn refresh_card(&mut self, ui: &mut Ui) {
        if self.desk.person.child || !self.source.as_ref().is_some_and(provider) {
            return;
        }
        let en = self.desk.home.english;
        let t = |fr, english| if en { english } else { fr };
        let busy = self.import.is_some() || self.desk.store.is_some();
        let explanation = t(
            "La liste enregistrée s’ouvre immédiatement, même hors ligne. Vibe Player interroge ensuite le fournisseur selon la fréquence choisie.",
            "Saved playlists open immediately, even offline. Vibe Player then checks your provider at the selected interval.",
        );
        let slot = ui.painter().add(egui::Shape::Noop);
        let surface = egui::Frame::NONE
            .inner_margin(16)
            .corner_radius(19.)
            .fill(Color::from_black_alpha(65))
            .stroke(egui::Stroke::new(
                1.,
                Color::from_rgba_unmultiplied(165, 190, 218, 58),
            ))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = Vec2::new(8., 8.);
                ui.label(
                    RichText::new(t("Mise à jour de la liste", "Playlist updates"))
                        .font(chrome::bold(18.)),
                );
                ui.label(RichText::new(explanation).size(15.).color(MUTED));
                ui.horizontal_wrapped(|ui| {
                    ui.label(t("Fréquence", "Frequency"));
                    for (value, label) in [
                        (Interval::Launch, t("À chaque démarrage", "At launch")),
                        (Interval::Daily, t("1 jour", "1 day")),
                        (Interval::ThreeDays, t("3 jours", "3 days")),
                        (Interval::Manual, t("Manuelle", "Manual")),
                    ] {
                        if pill(ui, label, self.desk.home.list_refresh == value) {
                            self.desk.home.list_refresh = value;
                            self.refresh.just_opened = false;
                            self.desk.changed = true;
                        }
                    }
                });
                if let Some(date) = self
                    .refresh
                    .fetched
                    .filter(|v| *v != 0)
                    .and_then(|v| chrono::DateTime::from_timestamp(v as i64, 0))
                {
                    let local = date.with_timezone(&chrono::Local);
                    let label = if en {
                        format!("Last updated {}", local.format("%Y-%m-%d · %H:%M"))
                    } else {
                        format!(
                            "Dernière mise à jour le {}",
                            local.format("%d/%m/%Y à %H:%M")
                        )
                    };
                    ui.label(RichText::new(label).size(14.).color(MUTED));
                }
                let title = RichText::new(t("Mettre à jour maintenant", "Update now"))
                    .font(chrome::bold(14.))
                    .color(Color::from_rgb(103, 226, 252));
                let button = egui::Button::new(title)
                    .min_size(Vec2::new(76., 33.))
                    .corner_radius(15.);
                if ui.add_enabled(!busy, button).clicked() {
                    self.refresh_active(ui.ctx());
                }
            });
        self.settings_glass(ui, slot, surface.response.rect, 19.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_preferences_default_to_daily_and_choices_round_trip() {
        for (raw, expected) in [
            ("launch", Interval::Launch),
            ("1", Interval::Daily),
            ("3", Interval::ThreeDays),
            ("manual", Interval::Manual),
        ] {
            let home: personal::Home =
                serde_json::from_value(serde_json::json!({"list_refresh":raw})).unwrap();
            assert_eq!(home.list_refresh, expected);
            assert_eq!(serde_json::to_value(home).unwrap()["list_refresh"], raw);
        }
        for raw in [r#"{}"#, r#"{"list_refresh":"invalid"}"#] {
            assert_eq!(
                serde_json::from_str::<personal::Home>(raw)
                    .unwrap()
                    .list_refresh,
                Interval::Daily
            );
        }
        assert!(Interval::Launch.due(12, 12, true));
        assert!(!Interval::Launch.due(12, 5 * DAY, false));
        assert!(!Interval::Manual.due(12, 5 * DAY, true));
        for (choice, delay) in [(Interval::Daily, DAY), (Interval::ThreeDays, 3 * DAY)] {
            assert!(!choice.due(100, 99 + delay, true));
            assert!(choice.due(100, 100 + delay, false));
            assert!(!choice.due(100, 40, true));
            assert!(choice.due(100, 39, true));
        }
    }

    fn sample(kind: Kind) -> Catalog {
        Catalog {
            items: vec![Item {
                kind,
                title: "Test".into(),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn cache_is_shown_before_work_and_failures_keep_the_date_and_previous_list() {
        let mut d = Dock::default();
        let source = Source::Xtream {
            server: "https://example.invalid".into(),
            username: "user".into(),
            password: String::new(),
        };
        let (tx, rx) = channel();
        d.refresh.opening = Some(rx);
        tx.send(Some(77)).unwrap();
        let (s, c) = d
            .check_refresh(Ok((source.clone(), sample(Kind::Series))))
            .ok()
            .unwrap();
        d.source = Some(s);
        d.catalog = c;
        assert!(!d.desk.remember);
        assert!(d.refresh.just_opened);
        d.desk.home.remember(&source, "Ma liste", 1);
        d.desk.person.active_source = source.id();
        for response in [
            Err("Indisponible".into()),
            Ok((source.clone(), Catalog::default())),
            Ok((source.clone(), sample(Kind::Movie))),
        ] {
            d.refresh.attempted();
            d.refresh.automatic = true;
            let (tx, rx) = channel();
            d.import = Some(rx);
            assert!(tx.send(response).is_ok());
            let ctx = Context::default();
            d.poll(&ctx);
            d.poll(&ctx);
            assert!(d.import.is_none() && d.desk.store.is_none());
            assert_eq!(d.catalog.items[0].kind, Kind::Series);
            assert_eq!(d.refresh.fetched, Some(77));
            assert!(!d.refresh.just_opened);
        }
    }

    #[test]
    fn a_recovered_cache_does_not_change_the_name_or_startup_source() {
        let mut d = Dock::default();
        let source = Source::Playlist("https://example.invalid/test.m3u".into());
        d.desk.home.remember(&source, "Sélection", 1);
        d.desk.home.startup = "another".into();
        let (tx, rx) = channel();
        d.refresh.opening = Some(rx);
        tx.send(None).unwrap();
        assert!(d
            .check_refresh(Ok((source.clone(), sample(Kind::Live))))
            .is_ok());
        assert!(d.desk.remember && d.refresh.updating_saved);
        assert!(!d.refresh.just_opened);
        d.desk.home.stored(&source, "", 2, true);
        assert_eq!(d.desk.home.sources[0].titles, 2);
        assert_eq!(d.desk.home.sources[0].name, "Sélection");
        assert_eq!(d.desk.home.startup, "another");
    }

    #[test]
    fn manual_refresh_reopens_a_local_playlist_even_in_manual_mode() {
        let path = std::env::temp_dir().join(format!(
            "dock-actualisation étoile {}.m3u",
            std::process::id()
        ));
        std::fs::write(
            &path,
            "#EXTM3U\n#EXTINF:-1,Actualisée\nhttps://media.invalid/live\n",
        )
        .unwrap();
        let source = Source::Playlist(path.to_string_lossy().into());
        assert!(!provider(&source));
        assert!(!provider(&Source::Playlist(
            "https://example.invalid/movie.mkv".into()
        )));
        let mut d = Dock {
            source: Some(source),
            ..Default::default()
        };
        d.desk.home.list_refresh = Interval::Manual;
        d.refresh_active(&Context::default());
        let (_, catalog) = d
            .import
            .take()
            .unwrap()
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(catalog.items[0].title, "Actualisée");
    }

    #[test]
    fn refresh_card_shows_the_cached_date_changes_frequency_and_runs_the_action() {
        use egui::{Event, Pos2, Rect, Shape};
        let ctx = Context::default();
        // An empty server is rejected locally, before transport.
        let mut d = Dock {
            source: Some(Source::Xtream {
                server: String::new(),
                username: String::new(),
                password: String::new(),
            }),
            ..Default::default()
        };
        d.refresh.fetched = Some(1_750_000_000);
        let draw = |dock: &mut Dock, events| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(390., 640.))),
                events,
                ..Default::default()
            };
            ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| dock.refresh_card(ui));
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
        let labels = draw(&mut d, vec![]);
        assert!(labels
            .keys()
            .any(|s| s.starts_with("Dernière mise à jour le")));
        for action in ["Manuelle", "Mettre à jour maintenant"] {
            let r = labels[action];
            assert!(r.left() >= 0. && r.right() <= 390.);
            let pos = r.center();
            for pressed in [true, false] {
                draw(
                    &mut d,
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
        }
        assert_eq!(d.desk.home.list_refresh, Interval::Manual);
        assert!(d.desk.changed);
        assert!(d
            .import
            .take()
            .unwrap()
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .is_err());
    }

    #[test]
    fn cached_launch_waits_for_details_then_tries_only_once() {
        let mut d = Dock::default();
        let ctx = Context::default();
        let src = Source::Xtream {
            server: String::new(),
            username: String::new(),
            password: String::new(),
        };
        d.desk.home.remember(&src, "Test", 1);
        d.desk.person.active_source = src.id();
        d.desk.home.list_refresh = Interval::Launch;
        d.source = Some(src);
        d.refresh.fetched = Some(now());
        d.refresh.saved = true;
        d.refresh.just_opened = true;
        d.selected = Some(0);
        d.poll_refresh(&ctx);
        assert!(d.import.is_none());
        d.selected = None;
        d.poll_refresh(&ctx);
        assert!(d.refresh.automatic);
        let result = d
            .import
            .take()
            .unwrap()
            .recv_timeout(Duration::from_secs(5))
            .unwrap();
        assert!(d.check_refresh(result).is_err());
        d.refresh.retry = None;
        d.poll_refresh(&ctx);
        assert!(d.import.is_none());
    }
}
