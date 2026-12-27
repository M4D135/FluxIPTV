use super::*;
use crate::epg::grid::{Action, Grid};
impl App {
    pub(super) fn open_grid(&mut self, env: &mut JNIEnv) -> Result<()> {
        if self.selection.deck == Deck::Hidden || self.browser.episodes {
            return Ok(());
        }
        let now = epoch() as i64;
        let web = self.view.web.as_ref().is_some_and(|w| !w.broken.get());
        if let Some(grid) = (self.source.is_some() && web)
            .then(|| Grid::new(&self.browser, now, web::midnights(now)))
            .flatten()
        {
            // Keep the live decoder attached under the WebView. A delayed
            // channel switch must not fire behind the guide.
            self.recent_zap = None;
            self.digits = Digits::default();
            self.menu.clear();
            self.grid = Some(grid);
            self.guide_tick = now;
            self.timer_mode();
        } else {
            if self.play.is_some() && self.source.is_some() {
                self.stop(env)?;
            }
            self.guide();
        }
        Ok(())
    }
    pub(super) fn open_archive(&mut self, from_player: bool) {
        let (Some(grid), Some(play)) = (&mut self.grid, &self.play) else {
            return;
        };
        if play.item.kind != Kind::Live {
            return;
        }
        if from_player {
            let Some(slot) = (0..grid.channels.len()).find(|&n| {
                grid.item(&self.browser, n)
                    .is_some_and(|it| it.id == play.item.id)
            }) else {
                return;
            };
            grid.slot = slot;
        }
        grid.details(
            &self.browser,
            &self.guide,
            &play.item,
            epoch() as i64,
            from_player,
        );
        self.poll_programmes();
    }
    pub(super) fn grid_key(&mut self, env: &mut JNIEnv, key: i32) -> Result<()> {
        let Some(mut grid) = self.grid.take() else {
            return Ok(());
        };
        let now = epoch() as i64;
        if let Some(mut detail) = grid.archive.take() {
            if key == 4 {
                if !detail.from_player {
                    self.grid = Some(grid);
                }
                self.timer_mode();
                return self.draw(env);
            }
            if matches!(key, 23 | 66 | 85 | 126) {
                let (Some(source), Some(play), Some(channel)) = (
                    self.source.as_deref(),
                    self.play.as_ref(),
                    grid.item(&self.browser, grid.slot),
                ) else {
                    return self.draw(env);
                };
                match detail.confirm(
                    source,
                    channel,
                    &play.item,
                    &self.house.current,
                    &self.scope,
                    now,
                ) {
                    Ok(item) if !local(&item.url) && !provider::remote(&item.url) => {
                        self.note = "Replay indisponible".into();
                    }
                    Ok(item) => {
                        self.browser.selected = grid.channels[grid.slot];
                        if item.kind == Kind::Live {
                            return self.tune_from_grid(env, item);
                        }
                        return self.start(env, item, true);
                    }
                    Err(message) => self.note = message.into(),
                }
            } else {
                detail.navigate(key, now, web::day);
            }
            grid.archive = Some(detail);
            self.grid = Some(grid);
            return self.draw(env);
        }
        let action = grid.key(&self.browser, &self.guide, now, key);
        match action {
            Action::Draw => self.grid = Some(grid),
            Action::Close => {}
            Action::Details | Action::Watch(_) => {
                let Some(channel) = grid.item(&self.browser, grid.slot).cloned() else {
                    return self.draw(env);
                };
                if channel.kind != Kind::Live || !self.house.current.visible(&channel, &self.scope)
                {
                    return self.draw(env);
                }
                if action == Action::Details && self.play.is_some() {
                    self.grid = Some(grid);
                    self.open_archive(false);
                    return self.draw(env);
                }
                self.browser.selected = grid.channels[grid.slot];
                if action == Action::Details {
                    self.guide()
                } else if let Action::Watch(Some(stamp)) = action {
                    if self.show_guide(&channel, now) {
                        if let Some(index) = self
                            .browser
                            .broadcasts
                            .iter()
                            .position(|&(a, _)| a == stamp)
                        {
                            self.browser.selected = index;
                            if let Some(it) = self
                                .browser
                                .current()
                                .filter(|it| !it.url.is_empty())
                                .cloned()
                            {
                                return self.start(env, it, true);
                            }
                        }
                        self.leave_details();
                    }
                    // Without replay the original TV guide tunes the channel.
                    return self.tune_from_grid(env, channel);
                } else {
                    return self.tune_from_grid(env, channel);
                }
            }
        }
        self.timer_mode();
        self.draw(env)
    }

    fn tune_from_grid(&mut self, env: &mut JNIEnv, channel: Item) -> Result<()> {
        if self
            .play
            .as_ref()
            .is_some_and(|p| p.item.kind == Kind::Live && p.item.id == channel.id)
        {
            return self.draw(env);
        }
        self.start(env, channel, false)
    }
}
