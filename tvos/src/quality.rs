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
        self.sustained(
            playing,
            Reading {
                clock,
                position,
                shown,
                lost,
            },
            3000,
            2000,
            6,
        )
    }
    /// Repeated hardware decoder losses are distinct from an expensive
    /// optional filter. Count decoded blocks, as vout can repeat pictures.
    pub fn hardware_starved(
        &mut self,
        playing: bool,
        clock: u64,
        position: u64,
        decoded: u64,
        lost: u64,
    ) -> bool {
        self.sustained(
            playing,
            Reading {
                clock,
                position,
                shown: decoded.saturating_sub(lost),
                lost,
            },
            900,
            900,
            3,
        )
    }
    fn sustained(
        &mut self,
        playing: bool,
        current: Reading,
        warmup: u64,
        window: u64,
        min_lost: u64,
    ) -> bool {
        if !playing {
            self.interrupt();
            return false;
        }
        let Reading {
            clock,
            position,
            shown,
            lost,
        } = current;
        let previous = self.previous.replace(current);
        if previous.is_none_or(|p| {
            clock <= p.clock
                || clock - p.clock > 2000
                || position < p.position
                || (position - p.position).abs_diff(clock - p.clock) > 1000
                || shown < p.shown
                || lost < p.lost
        }) {
            self.warm_until = clock.saturating_add(warmup);
            self.window = None;
            self.poor = false;
        }
        if clock < self.warm_until {
            return false;
        }
        let start = *self.window.get_or_insert(current);
        if clock - start.clock < window {
            return false;
        }
        self.window = Some(current);
        let dropped = lost - start.lost;
        let displayed = shown - start.shown;
        // At least 20% lost, with a frame floor to ignore isolated drops.
        let poor = position - start.position >= window * 3 / 5
            && dropped >= min_lost
            && dropped.saturating_mul(4) >= displayed;
        std::mem::replace(&mut self.poor, poor) && poor
    }
}

/// Avoid forcing a high-resolution title into a software decoder on an A8.
pub fn software_candidate(width: f64, height: f64, hd: bool) -> bool {
    let (long, short) = if hd { (1280., 720.) } else { (1920., 1080.) };
    width > 0. && height > 0. && width.max(height) <= long && width.min(height) <= short
}

#[cfg(test)]
#[path = "../tests/unit/quality.rs"]
mod tests;
