use super::*;
use crate::epg::grid::{Action, Grid};
impl App {
    pub(super) fn open_grid(&mut self) {
        if self.selection.deck == Deck::Hidden || self.browser.episodes {
            return;
        }
        let now = epoch() as i64;
        if self.source.is_none() || self.view.web.as_ref().is_none_or(|w| w.broken.get()) {
            self.guide();
            return;
        }
        let Some(grid) = Grid::new(&self.browser, now, web::midnights(now)) else {
            self.guide();
            return;
        };
        self.menu.clear();
        self.grid = Some(grid);
        self.guide_tick = now;
        self.timer_mode();
    }
    pub(super) fn grid_key(&mut self, env: &mut JNIEnv, key: i32) -> Result<()> {
        let Some(mut grid) = self.grid.take() else {
            return Ok(());
        };
        let now = epoch() as i64;
        let action = grid.key(&self.browser, &self.guide, now, key);
        match action {
            Action::Draw => self.grid = Some(grid),
            Action::Close => {}
            Action::Details | Action::Watch(_) => {
                self.browser.selected = grid.channels[grid.slot];
                let Some(channel) = self.browser.current().cloned() else {
                    return Ok(());
                };
                if channel.kind != Kind::Live || !self.house.current.visible(&channel, &self.scope)
                {
                    return Ok(());
                }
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
                    return self.start(env, channel, false);
                } else {
                    return self.start(env, channel, false);
                }
            }
        }
        self.timer_mode();
        self.draw(env)
    }
}
