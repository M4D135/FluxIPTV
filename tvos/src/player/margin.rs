//! Only a previously unclaimed VLC video layer may take a small margin.
//! Keep the host clock at rate 1 and never touch audio, media PTS or seeks.
use super::{CFRelease, Time};
use crate::apple::*;
use dock_tv::quality::LiveMargin;

#[link(name = "CoreMedia", kind = "framework")]
extern "C" {
    fn CMClockGetHostTimeClock() -> Obj;
    fn CMClockGetTime(clock: Obj) -> Time;
    fn CMTimeSubtract(t: Time, delta: Time) -> Time;
    fn CMTimebaseCreateWithSourceClock(allocator: Obj, source: Obj, out: *mut Obj) -> i32;
    fn CMTimebaseSetRateAndAnchorTime(tb: Obj, rate: f64, anchor: Time, at: Time) -> i32;
}

#[derive(Default)]
pub(super) struct Margin {
    state: LiveMargin,
    clock: Obj,
}

impl Margin {
    pub(super) fn active(&self) -> bool {
        !self.clock.is_null()
    }

    pub(super) fn update(&mut self, layer: Obj, sample: Option<(u64, u64)>, enabled: bool) {
        let active = o!(layer, "controlTimebase");
        if active != self.clock {
            // VLC may reset the same layer or supply its own timebase.
            *self = Self::default();
            if !active.is_null() {
                return;
            }
        }
        if !enabled {
            if !self.clock.is_null() {
                v!(layer,"setControlTimebase:",Obj=>NIL);
                *self = Self::default();
            }
            return;
        }
        let change = if self.clock.is_null() {
            self.state.prime()
        } else {
            sample.and_then(|(frames, drops)| self.state.observe(frames, drops))
        };
        let Some(ms) = change else {
            return;
        };
        unsafe {
            let host = CMClockGetHostTimeClock();
            if self.clock.is_null()
                && CMTimebaseCreateWithSourceClock(NIL, host, &mut self.clock) != 0
            {
                *self = Self::default();
                return;
            }
            let t = CMClockGetTime(host);
            let delay = Time {
                value: i64::from(ms),
                scale: 1000,
                flags: 1,
                epoch: 0,
            };
            if CMTimebaseSetRateAndAnchorTime(self.clock, 1., CMTimeSubtract(t, delay), t) != 0 {
                if active.is_null() {
                    *self = Self::default();
                }
                return;
            }
        }
        if active.is_null() {
            v!(layer,"setControlTimebase:",Obj=>self.clock);
        }
    }
}

impl Drop for Margin {
    fn drop(&mut self) {
        if !self.clock.is_null() {
            unsafe { CFRelease(self.clock) }
        }
    }
}
