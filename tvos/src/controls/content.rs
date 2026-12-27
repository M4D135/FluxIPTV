//! Open guide and episode choices above the actual video surface. Keep
//! decoder identity and playback intact until a different title is accepted.
use super::*;

impl Tv {
    pub fn replay_item(&self, n: usize) -> Option<Item> {
        let item = self.catalog.items.get(self.selection)?;
        let p = self.schedule().get(n)?;
        let url = dock_core::replay_url(self.source.as_ref()?, item, p, now())?;
        Some(Item {
            url,
            kind: Kind::Movie,
            id: format!("{}-archive-{}", item.id, p.start),
            title: p.title.clone(),
            description: p.description.clone(),
            logo: item.logo.clone(),
            group: item.title.clone(),
            ..Default::default()
        })
    }
    fn player_now(&self) -> usize {
        let t = now();
        epg::cursor(self.schedule(), t)
    }
    pub(super) fn open_player_guide(&mut self, details: bool) {
        if !self.fresh_guide() && !self.guide.resting(now()) && self.cinema.guide_task.is_none() {
            self.cinema.guide_task = Some((self.selection, self.guide_task()));
        }
        let current = self.player_now();
        let hud = &mut self.cinema.controls;
        hud.mode = if details { 8 } else { 6 };
        hud.at = current;
        hud.page = 0;
        self.draw_controls();
    }
    pub(super) fn player_guide_tick(&mut self) {
        let Some((channel, rx)) = &self.cinema.guide_task else {
            return;
        };
        if *channel != self.selection {
            self.cinema.guide_task = None;
            return;
        }
        match rx.try_recv() {
            Err(TryRecvError::Empty) => return,
            Ok(Reply::Guide(Err(error))) if epg::asks_to_wait(&error) => self.guide.refused(now()),
            Ok(Reply::Guide(Ok(g))) => {
                self.guide.install_xml(g, now());
            }
            Ok(Reply::Channel(rows)) => {
                self.guide.install_channel(channel.to_owned(), rows, now());
            }
            _ => {}
        }
        self.cinema.guide_task = None;
        if !self.cinema.list && self.cinema.visible_until > now() {
            self.banner(false);
        }
        if matches!(self.cinema.controls.mode, 6 | 8) {
            self.cinema.controls.at = self.player_now();
            self.draw_controls();
        }
    }
    pub(super) fn play_episode_in_place(&mut self, n: usize) {
        if n >= self.episodes.len() || Some(n) == self.episode {
            return self.close_controls();
        }
        self.save_video();
        if let Some(player) = self.player.take() {
            player.dismiss();
        }
        self.select_clip(n);
        self.start_video(false);
    }
    fn return_to_bar(&mut self, action: usize) {
        self.controls_open();
        self.cinema.controls.at = action;
        self.draw_controls();
    }
    pub(super) fn playback_content_key(&mut self, key: isize) {
        let mode = self.cinema.controls.mode;
        let n = self.cinema.controls.at;
        if mode == 7 {
            let count = self.episodes.len();
            if count == 0 || key == 5 {
                return self.return_to_bar(6);
            }
            if key == 4 {
                return self.play_episode_in_place(n);
            }
            self.cinema.controls.at = match key {
                2 => n.saturating_sub(1),
                3 => (n + 1).min(count - 1),
                0 | 1 => episode_start(&self.episodes, n, key == 1).unwrap_or(n),
                _ => n,
            };
        } else {
            let count = self.schedule().len();
            if key == 5 && mode == 8 {
                self.cinema.controls.mode = 6;
            } else if key == 5 {
                return self.return_to_bar(7);
            } else if key == 6 {
                return;
            } else if count == 0 {
                if key == 4 {
                    return self.open_player_guide(false);
                }
                return;
            } else if mode == 6 {
                let t = self.schedule()[n].start;
                self.cinema.controls.at = match key {
                    0 => n.saturating_sub(1),
                    1 => (n + 1).min(count - 1),
                    2 | 3 => self
                        .schedule()
                        .partition_point(|r| {
                            r.start <= day_offset(t, if key == 2 { -1 } else { 1 })
                        })
                        .saturating_sub(1),
                    4 => {
                        self.cinema.controls.mode = 8;
                        self.cinema.controls.page = 0;
                        n
                    }
                    _ => n,
                };
            } else if key == 4 {
                if let Some(item) = self.replay_item(n) {
                    self.save_video();
                    if let Some(p) = self.player.take() {
                        p.dismiss();
                    }
                    self.replay = Some(item);
                    self.cinema.return_channel = true;
                    self.start_video(false);
                    return;
                }
                self.cinema.controls.mode = 6;
            } else if key == 1 {
                self.cinema.controls.mode = 6;
            } else if key == 0 {
                if let Some(p) = self.player.as_mut() {
                    p.move_live(0);
                }
                return self.close_controls();
            } else if key == 2 || key == 3 {
                let last = pages(&self.schedule()[n].description, 470)
                    .len()
                    .saturating_sub(1);
                let page = self.cinema.controls.page;
                self.cinema.controls.page = if key == 2 {
                    page.saturating_sub(1)
                } else {
                    (page + 1).min(last)
                };
            }
        }
        self.draw_controls();
    }
    pub(super) fn draw_playback_content(&self) {
        let p = self.player.as_ref().unwrap();
        let hud = &self.cinema.controls;
        let n = hud.at;
        let col = settings::COLORS[self.library.settings.color % 8].1;
        if hud.mode == 7 {
            let Some(chosen) = self.episodes.get(n) else {
                return;
            };
            let card = glass(
                p.tray,
                rect(69., 652., 1782., 362.),
                0x0e1119,
                0.82,
                34.,
                !is_hd(),
            );
            stroke(card, INK, 0.18, 1.4);
            let season = self
                .desk
                .seasons
                .iter()
                .find(|r| r.contains(&n))
                .cloned()
                .unwrap_or(0..self.episodes.len());
            let first = strip_first(n, season.start, season.end, 5);
            lines(
                card,
                rect(39., 15., 1680., 58.),
                &format!(
                    "{}    ·    Épisode {}    ·    {}",
                    chosen.group,
                    n - season.start + 1,
                    chosen.title
                ),
                31.,
                0.53,
                INK,
                1,
            );
            lines(
                card,
                rect(39., 74., 1690., 38.),
                &chosen.description,
                21.,
                0.10,
                MUTE,
                1,
            );
            for (i, item) in self
                .episodes
                .iter()
                .enumerate()
                .take(season.end)
                .skip(first)
                .take(5)
            {
                let selected = i == n;
                let active = self.episode == Some(i);
                let tile = panel(
                    card,
                    rect(38. + 343. * (i - first) as f64, 134., 327., 149.),
                    if active { TEAL } else { INK },
                    if selected || active { 0.18 } else { 0.08 },
                    17.,
                );
                if selected {
                    stroke(tile, col, 1., 4.);
                }
                let state = if active { "    ·    En cours" } else { "" };
                lines(
                    tile,
                    rect(16., 10., 297., 43.),
                    &format!("Épisode {}{state}", i + 1 - season.start),
                    22.,
                    0.45,
                    if active { TEAL } else { MUTE },
                    1,
                );
                lines(
                    tile,
                    rect(16., 53., 297., 79.),
                    &item.title,
                    23.,
                    0.34,
                    INK,
                    2,
                );
            }
            lines(card,rect(38.,299.,1704.,41.),"Gauche, droite    ·    Épisode          Haut, bas    ·    Saison          OK    ·    Regarder          Retour    ·    Commandes",20.,0.14,MUTE,1);
            return;
        }
        let rows = self.schedule();
        let boxview = glass(
            p.tray,
            rect(89., 120., 1082., 846.),
            0x0f151c,
            0.83,
            33.,
            !is_hd(),
        );
        stroke(boxview, INK, 0.17, 1.5);
        let channel = &self.catalog.items[self.selection];
        lines(
            boxview,
            rect(39., 24., 1006., 55.),
            &format!("Guide TV    ·    {}", channel.title),
            31.,
            0.52,
            INK,
            1,
        );
        let Some(current) = rows.get(n) else {
            let text = if self.cinema.guide_task.is_some() {
                "Chargement des programmes…"
            } else {
                "Guide indisponible. OK pour réessayer ou Retour pour voir la chaîne."
            };
            lines(
                boxview,
                rect(40., 105., 999., 130.),
                text,
                27.,
                0.22,
                INK,
                3,
            );
            return;
        };
        let t = now();
        lines(
            boxview,
            rect(40., 83., 994., 43.),
            &local_day(current.start),
            24.,
            0.26,
            TEAL,
            1,
        );
        if hud.mode == 6 {
            let first = strip_first(n, 0, rows.len(), 8);
            for (i, item) in rows.iter().enumerate().skip(first).take(8) {
                let active = (item.start..item.end).contains(&t);
                let row = panel(
                    boxview,
                    rect(36., 143. + i.saturating_sub(first) as f64 * 77., 1010., 66.),
                    if active { TEAL } else { INK },
                    if i == n || active { 0.18 } else { 0.06 },
                    14.,
                );
                if n == i {
                    stroke(row, col, 1., 4.);
                }
                lines(
                    row,
                    rect(17., 0., 150., 66.),
                    &local_time(item.start),
                    22.,
                    0.34,
                    if active { TEAL } else { MUTE },
                    1,
                );
                lines(
                    row,
                    rect(175., 0., 660., 66.),
                    &item.title,
                    25.,
                    0.3,
                    INK,
                    1,
                );
                if active || self.replay_item(i).is_some() {
                    lines(
                        row,
                        rect(850., 0., 147., 66.),
                        if active { "EN DIRECT" } else { "REPLAY" },
                        18.,
                        0.44,
                        TEAL,
                        1,
                    );
                }
            }
            lines(boxview,rect(39.,777.,1000.,45.),"Haut, bas    ·    Programme        Gauche, droite    ·    Jour        OK    ·    Détails",21.,0.17,MUTE,1);
        } else {
            lines(
                boxview,
                rect(40., 139., 999., 57.),
                &format!(
                    "{} – {}{}",
                    local_time(current.start),
                    local_time(current.end),
                    if current.category.is_empty() {
                        String::new()
                    } else {
                        format!("    ·    {}", current.category)
                    }
                ),
                26.,
                0.32,
                MUTE,
                1,
            );
            lines(
                boxview,
                rect(40., 210., 999., 126.),
                &current.title,
                40.,
                0.54,
                INK,
                2,
            );
            let notes = pages(&current.description, 470);
            lines(
                boxview,
                rect(40., 347., 999., 321.),
                notes
                    .get(hud.page)
                    .map_or("Aucun résumé transmis.", String::as_str),
                25.,
                0.14,
                INK,
                10,
            );
            let action = if self.replay_item(n).is_some() {
                "Revoir en replay"
            } else {
                "Guide TV"
            };
            if notes.len() > 1 {
                lines(
                    boxview,
                    rect(39., 665., 1000., 45.),
                    &format!("Résumé     ‹   {} / {}   ›", hud.page + 1, notes.len()),
                    22.,
                    0.2,
                    MUTE,
                    1,
                );
            }
            lines(boxview,rect(39.,746.,1000.,60.),&format!("OK    ·    {action}       Haut    ·    Retour au direct       Bas    ·    Guide TV"),22.,0.28,TEAL,1);
        }
    }
}
