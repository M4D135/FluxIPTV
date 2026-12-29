//! One live preview slot. A presentation redraw does not restart its timer.
//! The player is either transferred to full screen or released before the
//! next stream opens. Failed or dismissed previews wait for a new selection.
use std::time::{Duration, Instant};
#[derive(Default, Debug)]
pub enum Preview {
    #[default]
    Idle,
    Waiting(usize, Instant),
    Running(usize, Instant),
    Blocked(usize),
}
#[derive(Debug, PartialEq, Eq)]
pub enum Take {
    None,
    Release,
    Promote,
}
impl Preview {
    pub fn timed(&self) -> bool {
        matches!(self, Self::Waiting(..) | Self::Running(..))
    }
    pub fn focus(&mut self, slot: Option<usize>, delay: u8, now: Instant) -> bool {
        let slot = slot.filter(|_| delay != 0);
        let old = match self {
            Self::Idle => None,
            Self::Waiting(i, _) | Self::Running(i, _) | Self::Blocked(i) => Some(*i),
        };
        if old == slot {
            return false;
        }
        let release = matches!(self, Self::Running(..));
        *self = match slot {
            Some(i) => Self::Waiting(i, now + Duration::from_secs(u64::from(delay.min(10)))),
            None => Self::Idle,
        };
        release
    }
    pub fn begin(&mut self, now: Instant, closing: bool) -> bool {
        if let Self::Waiting(i, until) = *self {
            if !closing && now >= until {
                *self = Self::Running(i, now);
                return true;
            }
        }
        false
    }
    pub fn take(&mut self, slot: Option<usize>) -> Take {
        match std::mem::take(self) {
            Self::Running(i, _) if slot == Some(i) => Take::Promote,
            Self::Running(..) => Take::Release,
            _ => Take::None,
        }
    }
    pub fn block(&mut self) {
        if let Self::Running(i, _) = *self {
            *self = Self::Blocked(i)
        }
    }
}
// Inset the image into the highlighted 16:9 channel cover. Coordinates are
// relative to the root view, not physical display pixels or Android density.
pub fn rectangle(selected: usize, width: i32, height: i32) -> (i32, i32, i32, i32) {
    // The unobstructed five-column grid starts at 20.5% and steps by
    // 15.42%. Inset the video inside the sleeve, above the two captions.
    let x = 2100 + 1542 * (selected % 5) as i32;
    let y = 1040 + 2160 * ((selected / 5) % 4) as i32;
    (
        width * x / 10000,
        height * y / 10000,
        width * 14 / 100,
        height * 14 / 100,
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn image_redraw_does_not_restart_the_countdown_or_open_another_stream() {
        let mut p = Preview::Idle;
        let t = Instant::now();
        assert!(!p.focus(Some(4), 1, t));
        assert!(!p.begin(t, false));
        assert!(!p.focus(Some(4), 1, t + Duration::from_millis(900)));
        let now = t + Duration::from_secs(1);
        assert!(p.begin(now, false));
        assert!(!p.focus(Some(4), 1, now));
        assert!(!p.begin(now, false));
        assert_eq!(p.take(Some(4)), Take::Promote);
        assert_eq!(p.take(Some(4)), Take::None);
    }
    #[test]
    fn zapping_release_precedes_open_and_faults_are_not_retried() {
        let mut p = Preview::Idle;
        let t = Instant::now();
        let now = t + Duration::from_secs(10);
        p.focus(Some(1), 1, t);
        p.focus(Some(2), 5, t);
        assert!(!p.begin(t + Duration::from_secs(1), false));
        assert!(p.begin(now, false));
        assert!(p.focus(Some(8), 1, now));
        let now = now + Duration::from_secs(2);
        assert!(!p.begin(now, true));
        assert!(p.begin(now, false));
        p.block();
        assert!(!p.focus(Some(8), 1, now));
        assert!(!p.begin(now + Duration::from_secs(99), false));
        assert!(!p.timed());
        p.focus(Some(9), 1, now);
        assert!(p.begin(now + Duration::from_secs(1), false));
        assert_eq!(p.take(Some(10)), Take::Release);
        p.focus(Some(9), 0, now);
        assert!(!p.timed());
    }
    #[test]
    fn inset_covers_match_the_first_and_last_cell_at_tv_resolutions() {
        for w in [960, 1280, 1600, 1920, 3840] {
            let h = w * 9 / 16;
            for i in 0..20 {
                let (x, y, a, b) = rectangle(i, w, h);
                assert!(x > 0 && y > 0 && x + a < w && y + b < h);
                assert_eq!(rectangle(i + 20, w, h), (x, y, a, b));
                assert!((a * 9 - b * 16).abs() < 16);
                if i % 5 != 4 {
                    assert!(x + a < rectangle(i + 1, w, h).0);
                }
                if i < 15 {
                    assert!(y + b < rectangle(i + 5, w, h).1);
                }
            }
        }
    }
}
