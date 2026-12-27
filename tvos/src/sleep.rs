//! Session-only stop policy. Time still elapses during pause, episode
//! counts advance only after an observed natural end in the current series.
pub const MINUTES: [u16; 10] = [5, 10, 15, 20, 30, 45, 60, 90, 120, 180];
#[derive(Default)]
pub struct Timer {
    pub deadline: Option<i64>,
    pub remaining: Option<u8>,
    last: Option<String>,
}
impl Timer {
    pub fn minutes(&mut self, minutes: u16, now: i64) {
        *self = Self::default();
        self.deadline = (minutes > 0).then(|| now.saturating_add(i64::from(minutes.min(480)) * 60))
    }
    pub fn episodes(&mut self, count: u8) {
        *self = Self::default();
        self.remaining = (count > 0).then_some(count.min(20))
    }
    pub fn tick(&mut self, now: i64) -> bool {
        if self.deadline.is_some_and(|end| now >= end) {
            *self = Self::default();
            true
        } else {
            false
        }
    }
    pub fn natural_end(&mut self, id: &str) -> bool {
        let Some(count) = self.remaining else {
            return false;
        };
        if self.last.as_deref() == Some(id) {
            return false;
        }
        self.last = Some(id.to_owned());
        if count <= 1 {
            *self = Self::default();
            true
        } else {
            self.remaining = Some(count - 1);
            false
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wall_clock_advances_while_paused_and_fires_once() {
        let mut timer = Timer::default();
        timer.minutes(5, 1000);
        assert!(!timer.tick(1299));
        assert!(timer.tick(1300));
        assert!(!timer.tick(1301));
        timer.minutes(600, 0);
        assert!(timer.tick(480 * 60));
    }
    #[test]
    fn episode_limit_ignores_duplicate_end_and_replaces_clock() {
        let mut timer = Timer::default();
        timer.minutes(5, 1000);
        timer.episodes(2);
        assert!(!timer.tick(9000));
        assert!(!timer.natural_end("one"));
        assert!(!timer.natural_end("one"));
        assert!(timer.natural_end("two"));
        assert!(!timer.natural_end("two"));
    }
}
