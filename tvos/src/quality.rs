//! Playback profile and VLC filter budget. Times use milliseconds unless indicated.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Profile {
    pub monitor_hd: bool,
    pub vivid: bool,
    pub audio_delay_us: isize,
}
impl Profile {
    pub fn new(monitor_hd: bool, vivid: bool, delay_ms: i32) -> Self {
        Self {
            monitor_hd,
            vivid,
            audio_delay_us: delay_ms.clamp(-3000, 3000) as isize * 1000,
        }
    }
}

#[derive(Clone, Copy)]
struct Reading {
    clock: u64,
    position: u64,
    shown: u64,
    lost: u64,
}

/// The first three seconds after an interruption are never scored. Require
/// two consecutive two-second windows of sustained drops to disable a filter.
#[derive(Default)]
pub struct FilterGuard {
    previous: Option<Reading>,
    window: Option<Reading>,
    warm_until: u64,
    poor: bool,
}

impl FilterGuard {
    pub fn interrupt(&mut self) {
        *self = Self::default();
    }

    /// Report a transition only once. The caller removes the guard along with
    /// the optional filter and leaves the saved preference intact.
    pub fn should_disable(
        &mut self,
        playing: bool,
        clock: u64,
        position: u64,
        shown: u64,
        lost: u64,
    ) -> bool {
        if !playing {
            self.interrupt();
            return false;
        }
        let current = Reading {
            clock,
            position,
            shown,
            lost,
        };
        let previous = self.previous.replace(current);
        if previous.is_none_or(|p| {
            clock <= p.clock
                || clock - p.clock > 2000
                || position < p.position
                || (position - p.position).abs_diff(clock - p.clock) > 1000
                || shown < p.shown
                || lost < p.lost
        }) {
            self.warm_until = clock.saturating_add(3000);
            self.window = None;
            self.poor = false;
        }
        if clock < self.warm_until {
            return false;
        }
        let start = *self.window.get_or_insert(current);
        if clock - start.clock < 2000 {
            return false;
        }
        self.window = Some(current);
        let dropped = lost - start.lost;
        let displayed = shown - start.shown;
        // At least 20% lost, with a six-frame floor to ignore isolated drops.
        let poor = position - start.position >= 1200
            && dropped >= 6
            && dropped.saturating_mul(4) >= displayed;
        std::mem::replace(&mut self.poor, poor) && poor
    }
}

#[cfg(test)]
#[path = "../tests/unit/quality.rs"]
mod tests;
