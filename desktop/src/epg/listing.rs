//! ProgrammeGuideView presents listings, never a cached playback URL.
//! Resolve the item and its archive rights again on every confirmation.
use super::*;
use dock_core::discovery::fold;
use egui::{vec2, Frame, Modal, RichText, ScrollArea, Stroke};

const PAGE: usize = 80;
const SHOWS: usize = 128;
const LIMIT: usize = 100;

#[derive(Clone, Debug)]
pub(super) struct Listing {
    index: usize,
    channel: String,
    title: String,
    start: i64,
    end: i64,
    at: i64,
}

impl Listing {
    pub(super) fn new(index: usize, item: &Item, p: &Programme, at: i64) -> Self {
        Self {
            index,
            channel: item.id.clone(),
            title: p.title.clone(),
            start: p.start,
            end: p.end,
            at,
        }
    }

    fn resolve<'a>(&self, app: &'a Dock, playing: bool) -> Option<(&'a Item, &'a Programme)> {
        let it = app.catalog.items.get(self.index)?;
        if it.id != self.channel
            || it.kind != Kind::Live
            || !app.desk.person.permits(it)
            || !channels(app, playing).contains(&self.index)
        {
            return None;
        }
        let rows = app.epg.rows(app.guide.as_ref(), it);
        let first = rows.partition_point(|p| p.start < self.start);
        let p = rows[first..]
            .iter()
            .take_while(|p| p.start == self.start)
            .find(|p| p.end == self.end && p.title == self.title)?;
        Some((it, p))
    }
}

fn channels(app: &Dock, playing: bool) -> &[usize] {
    if playing {
        &app.desk.playing_group
    } else {
        &app.results
    }
}

fn window(len: usize, row: usize) -> std::ops::Range<usize> {
    let first = row.saturating_sub(PAGE / 2).min(len.saturating_sub(PAGE));
    first..(first + PAGE).min(len)
}

fn matches_terms(it: &Item, p: &Programme, terms: &[&str]) -> bool {
    if terms.is_empty() {
        return false;
    }
    let text = fold(&format!(
        "{} {} {} {}",
        p.title, p.description, p.category, it.title
    ));
    terms.iter().all(|word| text.contains(word))
}

#[derive(Default)]
pub(super) struct Search {
    query: String,
    count: usize,
    cursor: usize,
    results: Vec<Listing>,
    focus: bool,
    start: i64,
}
impl Search {
    fn new(start: i64, query: &str) -> Self {
        Self {
            start,
            query: query.to_owned(),
            focus: true,
            ..Default::default()
        }
    }

    fn update(&mut self, app: &Dock, playing: bool) {
        self.cursor = 0;
        self.results.clear();
        let text = fold(&self.query);
        let words: Vec<_> = text.split_whitespace().collect();
        let list = channels(app, playing);
        let page = &list[window(list.len(), app.desk.cursor)];
        self.count = page.len();
        if words.is_empty() {
            return;
        }
        for &i in page {
            let Some(it) = app
                .catalog
                .items
                .get(i)
                .filter(|it| it.kind == Kind::Live && app.desk.person.permits(it))
            else {
                continue;
            };
            let rows = app.epg.rows(app.guide.as_ref(), it);
            // Do not list the same film twice when it resumes after a news bulletin.
            let mut seen = std::collections::BTreeSet::new();
            for (n, at, _) in dock_core::programme_spans(rows, self.start, super::grid::SPAN) {
                if !seen.insert(n) {
                    continue;
                }
                if seen.len() > SHOWS {
                    break;
                }
                let p = &rows[n];
                if matches_terms(it, p, &words) {
                    self.results.push(Listing::new(i, it, p, at));
                    if self.results.len() > LIMIT {
                        return;
                    }
                }
            }
        }
    }

    fn show(&mut self, ui: &mut Ui, app: &Dock, playing: bool, u: f32) -> Action {
        let en = app.desk.home.english;
        let t = |a, b| if en { b } else { a };
        let clock = super::grid::clock;
        ui.label(
            RichText::new(t("Rechercher un programme", "Search programmes"))
                .font(chrome::bold(28. * u)),
        );
        ui.label(format!(
            "{} – {}",
            clock(self.start),
            clock(self.start + super::grid::SPAN)
        ));
        let escape = ui.input(|i| i.key_pressed(Key::Escape));
        let input = ui.add(
            egui::TextEdit::singleline(&mut self.query)
                .id_salt("guide-search-query")
                .desired_width(f32::INFINITY)
                .char_limit(192)
                .hint_text(t("Titre, chaîne ou résumé", "Title, channel or summary"))
                .font(egui::FontId::proportional(21. * u)),
        );
        if self.focus || input.changed() {
            self.update(app, playing);
        }
        if self.focus {
            input.request_focus();
            self.focus = false;
        }
        ui.label(
            RichText::new(if en {
                format!(
                    "Partial guide · {} channels on this page, loaded listings only.",
                    self.count
                )
            } else {
                format!(
                    "Guide partiel · {} chaînes de cette page, programmes déjà chargés.",
                    self.count
                )
            })
            .color(MUTED),
        );
        let mut action = Action::Stay;
        let (delta, enter) = ui.input(|i| {
            (
                i.key_pressed(Key::ArrowDown) as isize - i.key_pressed(Key::ArrowUp) as isize,
                i.key_pressed(Key::Enter),
            )
        });
        self.cursor = self
            .cursor
            .saturating_add_signed(delta)
            .min(self.results.len().min(LIMIT).saturating_sub(1));
        ScrollArea::vertical()
            .id_salt("guide-search-list")
            .auto_shrink([false, false])
            .max_height((ui.ctx().screen_rect().height() * 0.39).min(388. * u))
            .show(ui, |ui| {
                if self.results.is_empty() && !self.query.trim().is_empty() {
                    ui.label(t("Aucun programme trouvé", "No programmes found"));
                }
                for (pos, row) in self.results.iter().take(LIMIT).enumerate() {
                    let Some(it) = app
                        .catalog
                        .items
                        .get(row.index)
                        .filter(|it| it.id == row.channel && app.desk.person.permits(it))
                    else {
                        continue;
                    };
                    let selected = pos == self.cursor;
                    let (r, b) = ui.allocate_exact_size(
                        vec2(ui.available_width(), 60. * u),
                        egui::Sense::click(),
                    );
                    let line = format!("{} · {}", it.title, clock(row.start));
                    b.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Button,
                            true,
                            format!("{} · {}", row.title, line),
                        )
                    });
                    let p = ui.painter_at(r);
                    p.rect_filled(
                        r,
                        12. * u,
                        if selected {
                            Color::from_rgb(25, 94, 93)
                        } else {
                            Color::WHITE.gamma_multiply(if b.hovered() { 0.18 } else { 0.075 })
                        },
                    );
                    if selected {
                        p.rect_stroke(
                            r,
                            12. * u,
                            Stroke::new(1.5 * u, Color::from_rgb(73, 222, 244)),
                            egui::StrokeKind::Inside,
                        );
                    }
                    for (title, font, offset, ink) in [
                        (row.title.as_str(), chrome::bold(19. * u), 6., Color::WHITE),
                        (
                            line.as_str(),
                            egui::FontId::proportional(16. * u),
                            32.,
                            Color::from_gray(215),
                        ),
                    ] {
                        let mut job = egui::text::LayoutJob::simple(
                            title.to_owned(),
                            font,
                            ink,
                            (r.width() - 26. * u).max(1.),
                        );
                        job.wrap.max_rows = 1;
                        p.galley(r.min + vec2(13., offset) * u, p.layout_job(job), ink);
                    }
                    if selected && delta != 0 {
                        b.scroll_to_me(None);
                    }
                    if b.clicked() || (enter && selected) {
                        action = Action::Open(row.clone());
                    }
                }
                if self.results.len() > LIMIT {
                    ui.label(t(
                        "Affinez la recherche pour voir d’autres programmes.",
                        "Refine your search to see more programmes.",
                    ));
                }
            });
        if ui
            .button(t("‹  Retour au guide", "‹  Back to guide"))
            .clicked()
            || escape
        {
            return Action::Close;
        }
        action
    }
}

pub(super) enum Panel {
    Search(Search),
    Detail(Listing, usize),
}
enum Action {
    Stay,
    Close,
    Open(Listing),
    Watch(usize),
    Replay(Box<Item>),
}

fn detail(
    ui: &mut Ui,
    app: &mut Dock,
    row: &Listing,
    choice: &mut usize,
    playing: bool,
    u: f32,
) -> Action {
    let en = app.desk.home.english;
    let t = |a, b| if en { b } else { a };
    let now = now() as i64;
    let Some((it, _)) = row.resolve(app, playing) else {
        return Action::Close;
    };
    let logo = it.logo.clone();
    let texture = app.desk.art.get(ui.ctx(), &logo);
    let Some((it, p)) = row.resolve(app, playing) else {
        return Action::Close;
    };
    let clock = super::grid::clock;
    let accent = Color::from_rgb(73, 222, 244);
    ui.horizontal(|ui| {
        if let Some(texture) = texture {
            let (r, _) = ui.allocate_exact_size(vec2(58., 40.) * u, egui::Sense::hover());
            art::paint(ui.painter(), r, texture, false);
        }
        ui.vertical(|ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(&it.title)
                        .font(chrome::bold(21. * u))
                        .color(accent),
                )
                .truncate(),
            );
            if !it.group.is_empty() {
                ui.add(
                    egui::Label::new(RichText::new(&it.group).size(16. * u).color(MUTED))
                        .truncate(),
                );
            }
        });
    });
    ScrollArea::vertical()
        .id_salt("guide-detail-description")
        .max_height(ui.ctx().screen_rect().height() * 0.48)
        .show(ui, |ui| {
            ui.label(
                RichText::new(&p.title)
                    .font(chrome::bold(29. * u))
                    .color(Color::WHITE),
            );
            ui.horizontal_wrapped(|ui| {
                if let Some(day) = chrono::DateTime::from_timestamp(p.start, 0) {
                    ui.label(
                        day.with_timezone(&chrono::Local)
                            .format(if en { "%m/%d/%Y" } else { "%d/%m/%Y" })
                            .to_string(),
                    );
                }
                ui.label(format!("·  {} – {}", clock(p.start), clock(p.end)));
                if (p.start..p.end).contains(&now) {
                    ui.colored_label(accent, t("En direct", "Live"));
                }
                if !p.category.is_empty() {
                    ui.label(RichText::new(format!("·  {}", p.category)).color(MUTED));
                }
            });
            let summary = if p.description.trim().is_empty() {
                t(
                    "Aucune description disponible.",
                    "No description available.",
                )
            } else {
                &p.description
            };
            ui.add_space(6. * u);
            ui.label(
                RichText::new(summary)
                    .size(20. * u)
                    .color(Color::from_gray(226)),
            );
        });
    let replay = app
        .source
        .as_ref()
        .and_then(|s| dock_core::replay_url(s, it, p, now));
    let buttons = [
        t("Regarder la chaîne", "Watch channel"),
        t("Revoir", "Replay"),
        t("Retour au guide", "Back to guide"),
    ];
    let (dx, enter, space) = ui.input(|i| {
        (
            i.key_pressed(Key::ArrowRight) as isize - i.key_pressed(Key::ArrowLeft) as isize,
            i.key_pressed(Key::Enter),
            i.key_pressed(Key::Space),
        )
    });
    let keys: &[usize] = if replay.is_some() {
        &[0, 1, 2]
    } else {
        &[0, 2]
    };
    let index = keys.iter().position(|k| k == choice).unwrap_or(0);
    *choice = keys[index.saturating_add_signed(dx).min(keys.len() - 1)];
    let mut command = if space {
        Some(0)
    } else {
        enter.then_some(*choice)
    };
    ui.add_space(8. * u);
    ui.horizontal_wrapped(|ui| {
        for &n in keys {
            let b = egui::Button::new(RichText::new(buttons[n]).font(chrome::bold(18. * u)))
                .min_size(vec2(94., 42.) * u)
                .corner_radius(22. * u)
                .selected(*choice == n);
            let response = ui.add(b);
            if response.clicked() {
                command = Some(n)
            }
        }
    });
    match command {
        Some(0) => Action::Watch(row.index),
        Some(1) => replay.map_or(Action::Stay, |url| {
            Action::Replay(Box::new(Item {
                title: p.title.clone(),
                url,
                kind: Kind::Movie,
                id: format!("{}-{}", it.id, p.start),
                ..it.clone()
            }))
        }),
        Some(2) => Action::Close,
        _ => Action::Stay,
    }
}

impl Dock {
    pub(super) fn listing_panel(
        &mut self,
        ctx: &Context,
        playing: bool,
        u: f32,
    ) -> (Option<usize>, Option<Item>) {
        let Some(mut panel) = self.epg.panel.take() else {
            return (None, None);
        };
        let frame = Frame::NONE
            .inner_margin((24. * u) as i8)
            .corner_radius(23. * u)
            .fill(Color::from_rgb(23, 26, 34))
            .stroke(Stroke::new(1., Color::from_white_alpha(57)));
        let response = Modal::new(egui::Id::new(("programme-card", playing)))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width((690. * u).min(ui.ctx().screen_rect().width() * 0.84));
                ui.spacing_mut().item_spacing = Vec2::splat(11. * u);
                match &mut panel {
                    Panel::Search(search) => search.show(ui, self, playing, u),
                    Panel::Detail(row, choice) => detail(ui, self, row, choice, playing, u),
                }
            });
        if !response.should_close() {
            match response.inner {
                Action::Open(row) if row.resolve(self, playing).is_some() => {
                    self.desk.cursor = channels(self, playing)
                        .iter()
                        .position(|&i| i == row.index)
                        .unwrap_or(self.desk.cursor);
                    self.desk.jump = true;
                    self.desk.guide_search.clear();
                    self.epg.selected = Some((row.index, row.at));
                    self.epg.panel = Some(Panel::Detail(row, 0));
                }
                Action::Stay => self.epg.panel = Some(panel),
                Action::Watch(i) => return (Some(i), None),
                Action::Replay(item) => return (None, Some(*item)),
                _ => {}
            }
        }
        (None, None)
    }
}
impl Schedules {
    pub(crate) fn panel_open(&self) -> bool {
        self.panel.is_some()
    }
    pub(crate) fn close_panel(&mut self) {
        self.panel = None;
    }
    pub(super) fn find_show(&mut self, start: i64, query: &str) {
        self.panel = Some(Panel::Search(Search::new(start, query)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_page_has_eighty_channels_even_at_the_end() {
        assert_eq!(window(24, 7), 0..24);
        assert_eq!(window(24665, 24664), 24585..24665);
        assert_eq!(window(24665, 100), 60..140);
        assert_eq!(window(0, 0), 0..0);
    }
    #[test]
    fn multiword_search_includes_the_station_description_and_category() {
        let it = Item {
            title: "France 4".into(),
            ..Default::default()
        };
        let p = Programme {
            title: "Émission".into(),
            description: "Îles et océans".into(),
            category: "Évasion".into(),
            ..Default::default()
        };
        for (query, expected) in [
            ("4 emission oceans", true),
            ("evasion france", true),
            ("ile canal", false),
            (" ", false),
        ] {
            let lower = fold(query);
            assert_eq!(
                matches_terms(&it, &p, &lower.split_whitespace().collect::<Vec<_>>()),
                expected
            );
        }
    }
}

#[cfg(test)]
mod interaction {
    use super::*;
    fn fixture() -> Dock {
        let mut d = Dock::default();
        d.catalog.items.push(Item {
            id: "one".into(),
            title: "France 4".into(),
            guide_id: "four".into(),
            url: "https://media.invalid/tv".into(),
            catchup: Some(dock_core::Catchup {
                mode: "append".into(),
                template: "?start={utc}".into(),
                days: 1,
                ..Default::default()
            }),
            ..Default::default()
        });
        d.source = Some(Source::Playlist("https://media.invalid/index".into()));
        let mut g = Guide::default();
        let base = now() as i64 - 180;
        g.schedules.insert(
            "four".into(),
            vec![
                Programme {
                    start: base,
                    end: base + 7200,
                    title: "Les îles".into(),
                    ..Default::default()
                },
                Programme {
                    start: base + 60,
                    end: base + 120,
                    title: "Flash Météo".into(),
                    ..Default::default()
                },
            ],
        );
        d.guide = Some(g);
        d.results = vec![0];
        d.desk.playing_group = vec![0];
        d.desk.space = 7;
        d
    }
    fn panel_key(
        ctx: &Context,
        app: &mut Dock,
        key: Key,
        playing: bool,
    ) -> (Option<usize>, Option<Item>) {
        let mut raw = egui::RawInput::default();
        raw.events.push(egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        });
        let mut out = None;
        let _ = ctx.run(raw, |ctx| {
            if out.is_none() {
                out = Some(app.listing_panel(ctx, playing, 1.));
            }
        });
        out.unwrap()
    }
    #[test]
    fn programme_search_deduplicates_an_interrupted_show_and_revalidates_its_permissions() {
        let mut d = fixture();
        let mut s = Search::new(now() as i64 - 240, "france");
        s.update(&d, false);
        assert_eq!(s.results.len(), 2);
        let flash = &s.results[1];
        assert!(flash.resolve(&d, false).is_some());
        d.desk.playing_group.clear();
        assert!(flash.resolve(&d, true).is_none());
        d.desk.person.hidden.insert("one".into());
        assert!(flash.resolve(&d, false).is_none());
        d.desk.person.hidden.clear();
        d.guide.as_mut().unwrap().schedules.get_mut("four").unwrap()[1].title = "Autre".into();
        assert!(flash.resolve(&d, false).is_none());
    }
    #[test]
    fn keyboard_search_opens_card_before_playback_and_replay_stays_on_requested_station() {
        let ctx = Context::default();
        let mut d = fixture();
        d.epg.find_show(now() as i64 - 240, "meteo 4");
        let (live, replay) = panel_key(&ctx, &mut d, Key::Enter, true);
        assert!(live.is_none() && replay.is_none());
        assert!(matches!(d.epg.panel, Some(Panel::Detail(_, 0))));
        let (_, next) = panel_key(&ctx, &mut d, Key::ArrowRight, true);
        assert!(next.is_none());
        let (live, next) = panel_key(&ctx, &mut d, Key::Enter, true);
        assert!(live.is_none());
        let next = next.unwrap();
        assert_eq!(next.title, "Flash Météo");
        assert!(next.url.starts_with("https://media.invalid/tv?start="));
        assert!(!d.epg.panel_open());
    }
    #[test]
    fn card_space_tunes_live_and_back_does_not_change_the_channel() {
        for playing in [true, false] {
            for key in [Key::Escape, Key::Space] {
                let mut d = fixture();
                let ctx = Context::default();
                d.epg.find_show(now() as i64 - 240, "flash");
                panel_key(&ctx, &mut d, Key::Enter, playing);
                let before = d.epg.selected;
                assert!(before.is_some());
                let (tuned, replay) = panel_key(&ctx, &mut d, key, playing);
                assert_eq!(tuned, (key == Key::Space).then_some(0));
                assert!(replay.is_none() && !d.epg.panel_open());
                assert_eq!(d.epg.selected, before);
            }
        }
    }
    #[test]
    fn programme_results_have_a_limit_and_never_request_new_schedules() {
        let mut d = fixture();
        let base = now() as i64;
        d.guide.as_mut().unwrap().schedules.insert(
            "four".into(),
            (0..200)
                .map(|i| Programme {
                    start: base + i * 30,
                    end: base + i * 30 + 30,
                    title: format!("Bulletin {i}"),
                    ..Default::default()
                })
                .collect(),
        );
        let mut search = Search::new(base, "bulletin");
        search.update(&d, false);
        assert_eq!(search.results.len(), LIMIT + 1);
        search.query = "Bulletin 129".into();
        search.update(&d, false);
        assert!(search.results.is_empty() && d.epg.active.is_empty());
    }
}
