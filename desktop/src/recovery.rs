//! PlaybackController.playFallback and PlayerSurface's failure actions.
//! A different cut of a film must never inherit a position before its
//! decoder reports the duration. Its own bookmark always takes priority.
use super::*;

#[derive(Default)]
pub(super) struct Recovery {
    pub tried: BTreeSet<String>,
    pub reference: Option<u64>,
    pub focus: usize,
    pub replay: Option<usize>,
    #[cfg(target_os = "macos")]
    pub external: Option<Receiver<bool>>,
}
impl Recovery {
    pub fn compatible(reference: u64, candidate: u64) -> bool {
        reference > 0
            && candidate > 0
            && reference.abs_diff(candidate) <= (reference / 1000).clamp(2000, 10000)
    }

    pub fn resume(&mut self, at: &mut u64, duration: u64) {
        if duration > 0
            && self
                .reference
                .take()
                .is_some_and(|reference| !Self::compatible(reference, duration))
        {
            *at = 0;
        }
    }

    pub fn position(
        &mut self,
        lib: &Library,
        old: &Item,
        next: &Item,
        ms: u64,
        duration: u64,
    ) -> u64 {
        self.tried.extend([old.id.clone(), next.id.clone()]);
        self.focus = 0;
        let pending = self.reference.take();
        if lib.history.contains_key(&next.id) {
            return lib.resume(&next.id);
        }
        // The intermediate edition may have failed before the decoder
        // supplied a length. Keep the original duration check in that case.
        if let Some(reference) = pending {
            self.reference = Some(reference);
            return ms;
        }
        if duration > 0 && ms > 0 {
            self.reference = Some(duration);
            return ms;
        }
        if let Some(last) = lib.history.get(&old.id) {
            self.reference = Some(last.length);
            return lib.resume(&old.id);
        }
        0
    }

    pub fn options(
        &self,
        catalog: &Catalog,
        versions: &dock_core::versions::Versions,
        current: &Item,
        person: &personal::Person,
    ) -> Vec<usize> {
        if self.replay.is_some() || current.kind != Kind::Movie || !person.permits(current) {
            return vec![];
        }
        let Some(index) = catalog
            .items
            .iter()
            .position(|it| it.kind == Kind::Movie && it.id == current.id)
        else {
            return vec![];
        };
        let mut ids = BTreeSet::new();
        versions
            .others(index)
            .filter(|&i| {
                catalog.items.get(i).is_some_and(|it| {
                    it.kind == Kind::Movie
                        && !it.id.is_empty()
                        && it.id != current.id
                        && !it.url.is_empty()
                        && it.url != current.url
                        && person.permits(it)
                        && !self.tried.contains(&it.id)
                        && ids.insert(it.id.as_str())
                })
            })
            .collect()
    }
}

// Replays are created in the guide with the selected live item and its
// start timestamp. Reject regular movie IDs and inaccessible channels.
pub(super) fn origin(catalog: &Catalog, item: &Item, person: &personal::Person) -> Option<usize> {
    if item.kind != Kind::Movie || item.catchup.is_none() {
        return None;
    }
    let (id, stamp) = item.id.rsplit_once('-')?;
    if id.is_empty()
        || stamp.parse::<u64>().is_err()
        || catalog.items.iter().any(|it| it.id == item.id)
    {
        return None;
    }
    catalog.items.iter().position(|it| {
        it.kind == Kind::Live && it.id == id && it.catchup.is_some() && person.permits(it)
    })
}

pub(super) fn failure(
    ctx: &Context,
    focus: &mut usize,
    options: &[usize],
    catalog: &Catalog,
    english: bool,
    session: (&str, bool),
    external: &[(&str, String)],
) -> Option<usize> {
    let (reason, live) = session;
    let last = options.len() + external.len();
    let delta = ctx
        .input(|i| i.key_pressed(Key::ArrowDown) as isize - i.key_pressed(Key::ArrowUp) as isize);
    *focus = focus.saturating_add_signed(delta).min(last);
    let mut chosen = ctx.input(|i| i.key_pressed(Key::Enter)).then_some(*focus);
    let u = chrome::unit(ctx.screen_rect().size());
    let t = |a, b| if english { b } else { a };
    egui::Window::new("Playback failure")
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(
            egui::Frame::NONE
                .inner_margin((22. * u) as i8)
                .corner_radius(22. * u)
                .fill(Color::from_rgba_unmultiplied(19, 22, 32, 246))
                .stroke(egui::Stroke::new(1., Color::from_white_alpha(49))),
        )
        .show(ctx, |ui| {
            ui.set_width((450. * u).min(ctx.screen_rect().width() * 0.8));
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(if live {
                        t("Chaîne indisponible", "Channel unavailable")
                    } else {
                        t("Impossible de lire ce flux", "Unable to play this stream")
                    })
                    .font(chrome::bold(23. * u)),
                );
                if !reason.is_empty() {
                    ui.label(
                        RichText::new(reason)
                            .size(16. * u)
                            .color(Color::from_gray(188)),
                    );
                }
                ui.add_space(12. * u);
                egui::ScrollArea::vertical()
                    .max_height(ctx.screen_rect().height() * 0.37)
                    .show(ui, |ui| {
                        for j in 0..=last {
                            let text = if j == 0 {
                                t("Réessayer", "Retry").to_string()
                            } else if j > options.len() {
                                external[j - options.len() - 1].1.clone()
                            } else {
                                format!(
                                    "{} {}",
                                    t("Essayer", "Try"),
                                    catalog.items[options[j - 1]].title
                                )
                            };
                            let button = ui.add_sized(
                                [ui.available_width(), 45. * u],
                                egui::Button::new(RichText::new(text).size(18. * u))
                                    .selected(*focus == j)
                                    .corner_radius(22. * u)
                                    .truncate(),
                            );
                            if *focus == j && delta != 0 {
                                button.scroll_to_me(None);
                            }
                            if button.clicked() {
                                chosen = Some(j);
                            }
                        }
                    });
            });
        });
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;
    fn film(id: &str, title: &str) -> Item {
        Item {
            kind: Kind::Movie,
            id: id.into(),
            title: title.into(),
            url: format!("https://example.invalid/{id}"),
            ..Default::default()
        }
    }
    #[test]
    fn fallback_only_lists_permitted_untried_alternatives_of_the_same_movie() {
        let mut c = Catalog::default();
        for (i, s) in [
            "Film 2000 HD",
            "Film 2000 UHD",
            "Film 2000 4K",
            "Film 1980",
            "Film 2000 extended",
            "Film 2000 SD",
        ]
        .iter()
        .enumerate()
        {
            c.items.push(film(&i.to_string(), s));
        }
        c.items.push(c.items[2].clone());
        let index = dock_core::versions::Versions::new(&c);
        let mut person = personal::Person::default();
        person.hidden.insert("5".into());
        let mut r = Recovery::default();
        assert_eq!(r.options(&c, &index, &c.items[0], &person), [1, 2]);
        r.position(&Library::default(), &c.items[0], &c.items[1], 0, 0);
        assert_eq!(r.options(&c, &index, &c.items[1], &person), [2]);
        r.position(&Library::default(), &c.items[1], &c.items[2], 0, 0);
        assert!(r.options(&c, &index, &c.items[2], &person).is_empty());
    }
    #[test]
    fn compatibility_matches_on_demand_recovery_in_milliseconds() {
        for (duration, tolerance) in [(60_000, 2000), (7_200_000, 7200), (14_400_000, 10_000)] {
            assert!(Recovery::compatible(duration, duration + tolerance));
            assert!(!Recovery::compatible(duration, duration + tolerance + 1));
        }
        assert!(!Recovery::compatible(0, 0));
    }
    #[test]
    fn a_different_cut_defers_seeking_and_does_not_overwrite_the_original_history() {
        let mut r = Recovery::default();
        let mut lib = Library::default();
        let a = film("a", "Film 2000 HD");
        let b = film("b", "Film 2000 4K");
        lib.record("a", 12_000, 90_000, 1);
        let mut at = r.position(&lib, &a, &b, 0, 0);
        r.resume(&mut at, 0);
        assert_eq!(at, 12_000);
        r.resume(&mut at, 125_000);
        assert_eq!(at, 0);
        assert_eq!(lib.resume("a"), 12_000);
        lib.record("b", 22_000, 125_000, 2);
        let mut at = r.position(&lib, &a, &b, 60_000, 90_000);
        r.resume(&mut at, 125_000);
        assert_eq!(at, 22_000);
    }
    #[test]
    fn another_failure_before_the_first_frame_preserves_the_duration_guard() {
        let mut r = Recovery::default();
        let mut lib = Library::default();
        let a = film("a", "Film 2000 HD");
        let b = film("b", "Film 2000 4K");
        let c = film("c", "Film 2000 SD");
        lib.record("a", 12_000, 90_000, 1);
        let pending = r.position(&lib, &a, &b, 0, 90_000);
        assert_eq!(pending, 12_000);
        let mut at = r.position(&lib, &b, &c, pending, 0);
        assert_eq!(at, 12_000);
        r.resume(&mut at, 120_000);
        assert_eq!(at, 0);
    }
    #[test]
    fn replay_returns_to_the_selected_stream_only_while_allowed() {
        let station = Item {
            id: "tv-news-hd".into(),
            catchup: Some(Default::default()),
            ..Default::default()
        };
        let replay = Item {
            id: "tv-news-hd-1234567".into(),
            kind: Kind::Movie,
            ..station.clone()
        };
        let mut c = Catalog {
            items: vec![station],
            ..Default::default()
        };
        let mut person = personal::Person::default();
        assert_eq!(origin(&c, &replay, &person), Some(0));
        person.hidden.insert("tv-news-hd".into());
        assert_eq!(origin(&c, &replay, &person), None);
        c.items.push(replay.clone());
        assert_eq!(origin(&c, &replay, &Default::default()), None);
    }
}
