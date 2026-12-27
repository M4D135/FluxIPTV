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
        self.draw_player_guide();
    }
}
