use super::{art, chrome, Color, Context, Dock, Duration, Instant, Key};
use eframe::egui;

impl Dock {
    pub(super) fn set_sleep_minutes(&mut self, minutes: u64) {
        self.cancel_sleep();
        if minutes > 0 {
            self.sleep_minutes = minutes.min(180);
            self.timer = Some(Instant::now() + Duration::from_secs(60 * self.sleep_minutes));
        }
    }

    pub(super) fn set_sleep_episodes(&mut self, count: usize) {
        if self.playing_episode.is_some() && (1..=20).contains(&count) {
            self.timer = None;
            self.sleep_episodes = count;
            self.remaining_episodes = Some(count);
        }
    }

    pub(super) fn cancel_sleep(&mut self) {
        self.timer = None;
        self.remaining_episodes = None;
    }

    // Only the natural end of an episode spends an episode. Retrying, seeking
    // and choosing another episode in the same series do not.
    pub(super) fn sleep_due(&mut self, now: Instant, finished_episode: bool) -> bool {
        if self.timer.is_some_and(|end| now >= end) {
            return true;
        }
        if finished_episode {
            if let Some(left) = &mut self.remaining_episodes {
                *left = left.saturating_sub(1);
                return *left == 0;
            }
        }
        false
    }

    pub(super) fn switch_episode(&mut self, ctx: &Context, n: usize) {
        let limits = (self.timer, self.remaining_episodes);
        self.close_video(ctx);
        self.episode(ctx, n);
        if self.session.is_some() || self.resume.is_some() {
            (self.timer, self.remaining_episodes) = limits;
        }
    }

    pub(super) fn playback_settings(&mut self, ctx: &Context) {
        let screen = ctx.screen_rect();
        let u = chrome::unit(screen.size());
        let bounds = egui::Rect::from_center_size(
            screen.center(),
            egui::vec2(
                (screen.width() - 64.8 * u).min(1528.2 * u).max(1.),
                (screen.height() - 118.8 * u).min(1053. * u).max(1.),
            ),
        );
        let previous = self.desk.catalog_bounds.replace(bounds);
        let bar = std::mem::take(&mut self.desk.bar);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let paint = ui.painter();
                paint.rect_filled(screen, 0., Color::BLACK);
                if let Some(s) = &self.session {
                    if let Some(tex) = &s.texture {
                        let theatre = s.item.id.starts_with("demo-") && s.item.url.ends_with("mkv");
                        art::paint(paint, screen, (tex.id(), tex.size_vec2()), theatre);
                    }
                }
                paint.rect_filled(screen, 0., Color::from_black_alpha(77));
                self.settings(ui);
            });
        self.desk.catalog_bounds = previous;
        self.desk.bar = bar;
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.player_settings = false;
        }
        if !self.player_settings {
            self.desk.stay = Some(Instant::now());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn countdown_uses_elapsed_time_and_cannot_restart_at_the_boundary() {
        let mut d = Dock::default();
        d.set_sleep_minutes(45);
        let end = d.timer.unwrap();
        assert!(!d.sleep_due(end - Duration::from_millis(1), false));
        assert!(d.sleep_due(end, false));
        d.cancel_sleep();
        assert!(!d.sleep_due(end + Duration::from_secs(1), true));
    }

    #[test]
    fn only_natural_ends_spend_the_budget_and_time_modes_are_exclusive() {
        let mut d = Dock::default();
        d.set_sleep_minutes(30);
        d.set_sleep_episodes(2);
        assert!(d.timer.is_some());
        d.playing_episode = Some(3);
        d.set_sleep_episodes(2);
        assert!(d.timer.is_none());
        let now = Instant::now();
        assert!(!d.sleep_due(now, false));
        assert_eq!(d.remaining_episodes, Some(2));
        assert!(!d.sleep_due(now, true));
        assert!(d.sleep_due(now, true));
        d.set_sleep_minutes(5);
        assert!(d.remaining_episodes.is_none());
        d.set_sleep_minutes(0);
        assert!(d.timer.is_none());
    }
}
