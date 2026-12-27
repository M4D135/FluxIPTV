//! ProgrammeGuideView in player mode. Browsing, changing days, opening
//! details and loading other channels must not touch the current decoder.
use super::*;
use dock_tv::epg_cursor::GuideCursor;
use epg::{ROWS, WINDOW};

impl Tv {
    fn highlighted_channel(&self) -> usize {
        self.cinema
            .channels
            .ids()
            .get(self.cinema.controls.guide.row)
            .copied()
            .unwrap_or(self.selection)
    }
    pub(super) fn open_player_guide(&mut self, details: bool) {
        self.cinema.channels.locate(self.selection);
        let row = self.cinema.channels.row;
        let hud = &mut self.cinema.controls;
        hud.guide = GuideCursor::new(row, now());
        hud.at = 0;
        hud.page = 0;
        hud.mode = if details { 8 } else { 6 };
        if !self.fresh_guide() {
            self.reload_player_schedule(self.selection);
        }
        self.draw_controls();
    }
    fn reload_player_schedule(&mut self, id: usize) {
        if testing() || self.guide.resting(now()) || self.cinema.guide_task.is_some() {
            return;
        }
        self.cinema.controls.attempted.insert(id);
        self.cinema.guide_task = Some((id, self.guide_task_for(id)));
    }
    fn prefetch_player_schedule(&mut self) {
        if testing()
            || self.guide_override.is_some()
            || self.guide.resting(now())
            || !self.guide.retry_visible()
            || self.cinema.controls.mode != 6
        {
            return;
        }
        let Some(source @ Source::Xtream { .. }) = self.source.as_ref() else {
            return;
        };
        let ids = self.cinema.channels.ids();
        let first = self.cinema.controls.guide.first(ids.len());
        let candidate = std::iter::once(self.highlighted_channel())
            .chain(ids.iter().skip(first).take(ROWS).copied())
            .find(|&id| {
                !self.cinema.controls.attempted.contains(&id)
                    && !self.guide.fresh(id, &self.catalog.items[id], now())
            });
        if let Some(id) = candidate {
            let item = self.catalog.items[id].clone();
            let source = source.clone();
            self.cinema.controls.attempted.insert(id);
            self.cinema.guide_task = Some((
                id,
                task(
                    move || match dock_core::channel_programmes(&source, &item) {
                        Ok(rows) => Reply::Channel(rows),
                        Err(error) => Reply::Guide(Err(error)),
                    },
                ),
            ));
        }
    }
    pub(super) fn player_guide_tick(&mut self) {
        let Some((id, rx)) = &self.cinema.guide_task else {
            return self.prefetch_player_schedule();
        };
        let id = *id;
        match rx.try_recv() {
            Err(TryRecvError::Empty) => return,
            Ok(Reply::Guide(Err(error))) if epg::asks_to_wait(&error) => {
                self.guide.refused(now());
                self.cinema.controls.attempted.remove(&id);
            }
            Ok(Reply::Guide(Ok(g))) => self.guide.install_xml(g, now()),
            Ok(Reply::Channel(rows)) if !rows.is_empty() => {
                self.guide.install_channel(id, rows, now())
            }
            _ => {}
        }
        self.cinema.guide_task = None;
        if matches!(self.cinema.controls.mode, 6 | 8) {
            self.prefetch_player_schedule();
            self.draw_controls();
        } else if id == self.selection && !self.cinema.list && self.cinema.visible_until > now() {
            self.banner(false);
        }
    }
    fn watch_highlighted(&mut self) {
        let row = self.cinema.controls.guide.row;
        let id = self.highlighted_channel();
        self.close_controls();
        if id == self.selection {
            if let Some(p) = self.player.as_mut() {
                p.move_live(0);
            }
        } else {
            self.zap(row);
        }
    }
    fn player_detail_key(&mut self, key: isize, id: usize) {
        let hud = &self.cinema.controls;
        let rows = self.schedule_for(id);
        let n = hud.guide.cell(rows).map(|p| p.0);
        let replay = n.and_then(|n| self.replay_for(id, n));
        let last = n.map_or(0, |n| {
            pages(&rows[n].description, 470).len().saturating_sub(1)
        });
        let hud = &mut self.cinema.controls;
        match key {
            4 if hud.at == 0 => return self.watch_highlighted(),
            4 if hud.at == 1 && replay.is_some() => {
                self.save_video();
                if let Some(p) = self.player.take() {
                    p.dismiss();
                }
                self.replay = replay;
                self.cinema.return_channel = true;
                return self.start_video(false);
            }
            4..=6 => {
                hud.mode = 6;
                hud.at = 0;
                hud.page = 0;
            }
            2 => {
                hud.at = if hud.at == 2 && replay.is_some() {
                    1
                } else {
                    0
                }
            }
            3 => {
                hud.at = if hud.at == 0 && replay.is_some() {
                    1
                } else {
                    2
                }
            }
            0 => hud.page = hud.page.saturating_sub(1),
            1 => hud.page = (hud.page + 1).min(last),
            _ => return,
        }
        self.draw_controls();
    }
    pub(super) fn player_guide_key(&mut self, key: isize) {
        let id = self.highlighted_channel();
        if self.cinema.controls.mode == 8 {
            return self.player_detail_key(key, id);
        }
        if key == 5 {
            return self.close_controls();
        }
        let rows = self.guide.rows(id, &self.catalog.items[id]);
        let hud = &mut self.cinema.controls;
        let guide = &mut hud.guide;
        if let Some(button) = guide.toolbar {
            match key {
                1 | 6 => guide.toolbar = None,
                2 => guide.toolbar = Some(button.saturating_sub(1)),
                3 => guide.toolbar = Some((button + 1).min(7)),
                4 => {
                    let start = guide.start;
                    match button {
                        0 => return self.close_controls(),
                        1 => guide.window(day_offset(start, -1)),
                        2 => guide.window(start - WINDOW),
                        3 => {
                            *guide = GuideCursor::new(guide.row, now());
                            guide.toolbar = Some(3);
                        }
                        4 => guide.window(start + WINDOW),
                        5 => guide.window(day_offset(start, 1)),
                        6 => return self.open_guide_input(),
                        _ => self.reload_player_schedule(id),
                    }
                }
                _ => return,
            }
        } else {
            match key {
                0 | 1 => guide.move_row(key == 1, self.cinema.channels.ids().len()),
                2 | 3 => guide.horizontal(rows, key == 3),
                4 if guide.cell(rows).is_none() => return self.watch_highlighted(),
                4 => {
                    hud.mode = 8;
                    hud.at = 0;
                    hud.page = 0;
                }
                6 => guide.toolbar = Some(3),
                _ => return,
            }
        }
        self.draw_controls();
    }

    pub(super) fn draw_player_guide(&mut self) {
        let Some(p) = self.player.as_ref() else {
            return;
        };
        let c = p.tray;
        let hud = &self.cinema.controls;
        let col = settings::COLORS[self.library.settings.color % 8].1;
        let id = self.highlighted_channel();
        let toolbar = hud.guide.toolbar;
        let start = hud.guide.start;
        let ids = self.cinema.channels.ids();
        let first = hud.guide.first(ids.len());
        let visible = ids.iter().skip(first).take(ROWS).copied().collect();
        panel(c, rect(0., 0., 1920., 1080.), 0x020712, 0.64, 0.);
        for (x, button, symbol_name) in [
            (70., 0, "chevron.left"),
            (1694., 6, "magnifyingglass"),
            (1771., 7, "arrow.clockwise"),
        ] {
            let b = panel(c, rect(x, 54., 60., 60.), INK, 0.16, 30.);
            if toolbar == Some(button) {
                stroke(b, col, 1., 4.);
            }
            image(b, rect(15., 15., 30., 30.), symbol(symbol_name, INK), true);
        }
        lines(c, rect(145., 45., 380., 48.), "Guide TV", 32., 0.48, INK, 1);
        let subtitle = format!(
            "{}    ·    {} {}",
            self.source_name,
            ids.len(),
            language::text(if ids.len() == 1 {
                "chaîne"
            } else {
                "chaînes"
            })
        );
        lines(c, rect(145., 91., 640., 32.), &subtitle, 18., 0.1, MUTE, 1);
        center(lines(
            c,
            rect(780., 54., 512., 60.),
            &self.catalog.items[self.selection].title,
            25.,
            0.38,
            TEAL,
            1,
        ));
        let zones = if language::english() {
            "Play/Pause    ·    Grid / Dates"
        } else {
            "Lecture/pause    ·    Grille / Dates"
        };
        center(lines(
            c,
            rect(1290., 54., 388., 60.),
            zones,
            21.,
            0.22,
            INK,
            1,
        ));
        let shell = glass(
            c,
            rect(65., 146., 1790., 852.),
            0x09131f,
            if is_hd() { 0.93 } else { 0.52 },
            34.,
            !is_hd(),
        );
        stroke(shell, INK, 0.24, 1.3);
        let labels = self.timetable(c, start, first, visible, Some(id));
        let hud = &self.cinema.controls;
        let rows = self.schedule_for(id);
        let n = hud.guide.cell(rows).map(|(n, _)| n);
        self.preview_schedule(labels, id, n);
        if hud.mode != 8 {
            return;
        }
        panel(c, rect(65., 146., 1790., 852.), 0, 0.74, 34.);
        let card = glass(
            c,
            rect(105., 180., 1710., 766.),
            0x0f151c,
            0.86,
            33.,
            !is_hd(),
        );
        stroke(card, INK, 0.17, 1.5);
        let channel = &self.catalog.items[id];
        lines(
            card,
            rect(44., 31., 1622., 51.),
            &channel.title,
            30.,
            0.45,
            TEAL,
            1,
        );
        if let Some(current) = n.and_then(|i| rows.get(i)) {
            let meta = format!(
                "{}    ·    {} – {}    {}",
                local_day(current.start),
                local_time(current.start),
                local_time(current.end),
                current.category
            );
            lines(card, rect(44., 91., 1622., 44.), &meta, 25., 0.24, MUTE, 1);
            lines(
                card,
                rect(44., 149., 1622., 116.),
                &current.title,
                43.,
                0.54,
                INK,
                2,
            );
            let notes = pages(&current.description, 470);
            lines(
                card,
                rect(44., 285., 1622., 263.),
                notes
                    .get(hud.page)
                    .map_or("Aucun résumé transmis.", String::as_str),
                26.,
                0.14,
                INK,
                8,
            );
            if notes.len() > 1 {
                lines(
                    card,
                    rect(44., 560., 1622., 44.),
                    &format!("↑    {} / {}    ↓", hud.page + 1, notes.len()),
                    22.,
                    0.2,
                    MUTE,
                    1,
                );
            }
        } else {
            let msg = if self.cinema.guide_task.is_some() {
                "Chargement des programmes…"
            } else {
                "Aucun programme pour cette chaîne."
            };
            lines(card, rect(44., 160., 1622., 100.), msg, 27., 0.22, INK, 3);
        }
        let mut x = 44.;
        for (k, name) in ["Regarder en direct", "Revoir en replay", "Guide TV"]
            .into_iter()
            .enumerate()
        {
            if k == 1 && n.and_then(|n| self.replay_for(id, n)).is_none() {
                continue;
            }
            let b = panel(
                card,
                rect(x, 650., 330., 72.),
                if k == 0 { TEAL } else { INK },
                0.18,
                36.,
            );
            if hud.at == k {
                stroke(b, col, 1., 4.);
            }
            center(lines(b, rect(8., 0., 314., 72.), name, 24., 0.32, INK, 1));
            x += 362.;
        }
    }
}
