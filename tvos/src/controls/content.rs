//! Open guide and episode choices above the actual video surface. Keep
//! decoder identity and playback intact until a different title is accepted.
use super::*;

impl Tv {
    pub fn replay_item(&self, n: usize) -> Option<Item> {
        self.replay_for(self.selection, n)
    }
    pub(super) fn replay_for(&self, id: usize, n: usize) -> Option<Item> {
        let item = self.catalog.items.get(id)?;
        let p = self.schedule_for(id).get(n)?;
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
            return self.player_guide_key(key);
        }
        self.draw_controls();
    }
    pub(super) fn draw_playback_content(&mut self) {
        let p = self.player.as_ref().unwrap();
        let hud = &self.cinema.controls;
        let n = hud.at;
        let col = settings::COLORS[self.library.settings.color % 8].1;
        if hud.mode == 7 {
            if n >= self.episodes.len() {
                return;
            }
            let card = playback_glass(p.tray, rect(60., 707., 1800., 331.), 0x060609, 0.43, 27.);
            let seasons = &self.desk.seasons;
            let index = seasons
                .iter()
                .position(|r| r.contains(&n))
                .unwrap_or_default();
            let season = seasons
                .get(index)
                .cloned()
                .unwrap_or(0..self.episodes.len());
            let start = strip_first(index, 0, seasons.len(), episodes::SEASON_SLOTS);
            for (column, range) in seasons
                .iter()
                .skip(start)
                .take(episodes::SEASON_SLOTS)
                .enumerate()
            {
                let name = self.episodes[range.start]
                    .group
                    .rsplit(" · ")
                    .next()
                    .unwrap_or_default();
                let selected = range.contains(&n);
                let tab = chrome(
                    card,
                    rect(7. + column as f64 * 193., 6., 184., 43.),
                    if selected { 0x8e78c3 } else { 0x191319 },
                    if selected { 0.72 } else { 0.41 },
                    21.5,
                    !is_hd(),
                );
                stroke(tab, INK, if selected { 0.50 } else { 0.09 }, 1.);
                literal_lines(tab, rect(14., 0., 108., 43.), name, 21., 0.33, INK, 1);
                panel(tab, rect(122., 9., 51., 25.), INK, 0.14, 12.5);
                center(label(
                    tab,
                    rect(122., 9., 51., 25.),
                    &range.len().to_string(),
                    16.,
                    0.32,
                    INK,
                ));
            }
            panel(card, rect(1754., 8., 38., 38.), INK, 0.13, 19.);
            image(card, rect(1764., 18., 18., 18.), symbol("xmark", INK), true);
            let first = strip_first(n, season.start, season.end, 5);
            let series = &self.catalog.items[self.selection];
            for (i, item) in self
                .episodes
                .iter()
                .enumerate()
                .take(season.end)
                .skip(first)
                .take(5)
            {
                let number = i + 1 - season.start;
                let active = self.episode == Some(i);
                let tile = panel(
                    card,
                    rect(22. + 355. * (i - first) as f64, 66., 336., 257.),
                    0,
                    0.51,
                    16.,
                );
                let clip = episodes::episode_still(
                    tile,
                    &mut self.cinema.logos,
                    if item.logo.is_empty() {
                        &series.logo
                    } else {
                        &item.logo
                    },
                    self.library.settings.artwork,
                    (item.url == "demo").then_some(index + 1 + number),
                );
                if active {
                    panel(clip, rect(8., 8., 33., 33.), 0, 0.65, 16.5);
                    image(
                        clip,
                        rect(15., 15., 19., 19.),
                        symbol("play.fill", INK),
                        true,
                    );
                }
                let key = item_key(&self.source_id, item);
                if let Some(b) = self.library.data.history.get(&key).filter(|b| b.length > 0) {
                    panel(
                        clip,
                        rect(
                            0.,
                            184.,
                            336. * (b.at as f64 / b.length as f64).clamp(0., 1.),
                            5.,
                        ),
                        TEAL,
                        1.,
                        2.,
                    );
                }
                let title = episodes::episode_name(&item.title, number);
                let subtitle = if active {
                    "En cours"
                } else if title.is_empty() {
                    &item.description
                } else {
                    &title
                };
                label(
                    tile,
                    rect(10., 193., 316., 31.),
                    &format!("Épisode {number}"),
                    22.,
                    0.45,
                    INK,
                );
                literal_lines(
                    tile,
                    rect(10., 225., 316., 28.),
                    subtitle,
                    18.,
                    0.14,
                    if active { TEAL } else { MUTE },
                    1,
                );
                if i == n {
                    stroke(tile, col, 1., 4.);
                }
            }
            return;
        }
        self.draw_player_guide();
    }
}
