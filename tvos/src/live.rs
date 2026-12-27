//! Seek only over media received during this visit. A provider can expose
//! disjoint, expired or much older ranges, none of which imply an open DVR.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Range {
    pub start: f64,
    pub end: f64,
}
impl Range {
    pub fn duration(self) -> f64 {
        (self.end - self.start).max(0.)
    }
    pub fn target(self, fraction: f64) -> Option<f64> {
        (fraction.is_finite() && self.duration() > 0.)
            .then(|| self.start + fraction.clamp(0., 1.) * self.duration())
    }
    pub fn fraction(self, clock: f64) -> f64 {
        ((clock - self.start) / self.duration().max(0.001)).clamp(0., 1.)
    }
}
pub const MIN_HISTORY: f64 = 30.;
#[derive(Default)]
pub struct Window {
    arrival: Option<(f64, f64)>,
    pub range: Range,
}
impl Window {
    pub fn ready(&self) -> bool {
        self.range.duration() >= MIN_HISTORY
    }
    pub fn update(
        &mut self,
        clock: f64,
        playing: bool,
        elapsed: f64,
        available: &[Range],
        unlimited: bool,
    ) {
        self.range = Range::default();
        if !clock.is_finite() || clock < 0. || !elapsed.is_finite() {
            return;
        }
        let Some(range) = available.iter().find(|r| {
            r.start.is_finite()
                && r.end.is_finite()
                && r.start < r.end
                && r.start - 0.5 <= clock
                && clock <= r.end + 0.5
        }) else {
            return;
        };
        if self.arrival.is_none_or(|(media, _)| range.end < media) {
            if !playing || clock <= 0. {
                return;
            }
            self.arrival = Some((clock, elapsed));
        }
        let (media, at) = self.arrival.unwrap();
        let end = range.end.min(clock.max(media + (elapsed - at).max(0.)));
        let start = media
            .max(range.start)
            .max(if unlimited { 0. } else { end - 900. });
        if end > start {
            self.range = Range { start, end };
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_observed_live_history_can_be_reached() {
        let mut w = Window::default();
        let all = [Range {
            start: 0.,
            end: 4000.,
        }];
        w.update(500., true, 1., &all, false);
        w.update(520., true, 21., &all, false);
        assert!(!w.ready());
        w.update(520., false, 31., &all, false);
        assert!(w.ready());
        assert_eq!(
            w.range,
            Range {
                start: 500.,
                end: 530.
            }
        );
        assert_eq!(w.range.target(-1.), Some(500.));
        assert_eq!(w.range.target(1.5), Some(530.));
        assert_eq!(w.range.target(f64::NAN), None);
        w.update(2000., true, 1501., &all, false);
        assert_eq!(w.range.start, 1100.);
        w.update(2000., true, 1501., &all, true);
        assert_eq!(w.range.start, 500.);
    }
    #[test]
    fn a_gap_can_never_be_crossed_by_the_slider() {
        let mut w = Window::default();
        let ranges = [
            Range {
                start: 10.,
                end: 47.,
            },
            Range {
                start: 77.,
                end: 200.,
            },
        ];
        w.update(10., true, 1., &ranges, false);
        w.update(60., true, 51., &ranges, false);
        assert_eq!(w.range.duration(), 0.);
        w.update(90., true, 81., &ranges, false);
        assert_eq!(
            w.range,
            Range {
                start: 77.,
                end: 90.
            }
        );
        w.update(3., true, 82., &[Range { start: 0., end: 4. }], false);
        assert!(!w.ready());
        w.update(9., true, 88., &[], false);
        assert_eq!(w.range.duration(), 0.);
    }
}
