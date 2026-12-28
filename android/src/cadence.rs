//! A display hint is independent of the VLC clock and of the loss counters.
//! Keep the track's rational frame rate, including NTSC video.
pub fn frame_rate(numerator: i32, denominator: i32, speed: f32) -> Option<f32> {
    if numerator <= 0 || denominator <= 0 || !(0.5..=2.).contains(&speed) {
        return None;
    }
    let fps = numerator as f32 / denominator as f32 * speed;
    (1.0..=240.0).contains(&fps).then_some(fps)
}

#[derive(Default)]
pub struct Cadence {
    applied: f32,
    reapply: bool,
    probe_at: u64,
}

impl Cadence {
    pub fn due(&self, clock: u64, playing: bool) -> bool {
        if playing {
            clock >= self.probe_at
        } else {
            self.applied != 0. || self.probe_at != 0
        }
    }

    pub fn refresh(&mut self) {
        // A resized Surface may be a new consumer even when the track
        // rate is unchanged. Retain the old vote so pause can clear it.
        self.reapply = self.applied != 0.;
        self.probe_at = 0;
    }

    // Re-check after stream changes, but never call setFrameRate on every tick.
    // Do not remember a request if the SurfaceHolder is still waiting for a surface.
    pub fn request(&mut self, clock: u64, playing: bool, fps: Option<f32>) -> Option<f32> {
        self.probe_at = match (playing, fps) {
            (false, _) => 0,
            (true, None) => clock.saturating_add(500),
            (true, Some(_)) => clock.saturating_add(5_000),
        };
        let target = if playing { fps.unwrap_or_default() } else { 0. };
        (self.reapply || self.applied != target).then_some(target)
    }

    pub fn applied(&mut self, fps: f32) {
        self.applied = fps;
        self.reapply = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_follow_track_and_playback_speed_without_rounding() {
        assert_eq!(frame_rate(50_000, 1000, 1.), Some(50.));
        assert_eq!(frame_rate(25, 1, 1.5), Some(37.5));
        assert!((frame_rate(24_000, 1001, 1.).unwrap() - 23.976).abs() < 0.001);
        assert!((frame_rate(60_000, 1001, 1.).unwrap() - 59.940).abs() < 0.001);
        for (n, d, s) in [
            (0, 1, 1.),
            (1, 0, 1.),
            (-1, -1, 1.),
            (25, 1, f32::NAN),
            (90000, 1, 1.),
        ] {
            assert_eq!(frame_rate(n, d, s), None);
        }
    }

    #[test]
    fn recreated_surface_reapplies_the_same_rate_once_and_pause_can_clear_it() {
        let mut c = Cadence::default();
        c.applied(50.);
        c.refresh();
        assert_eq!(c.request(800, true, Some(50.)), Some(50.));
        c.applied(50.);
        assert_eq!(c.request(5800, true, Some(50.)), None);
        c.refresh();
        assert_eq!(c.request(5900, false, None), Some(0.));
    }

    #[test]
    fn late_track_or_surface_then_pause_resume_and_source_change() {
        let mut c = Cadence::default();
        assert!(c.due(100, true));
        assert_eq!(c.request(100, true, None), None);
        assert!(!c.due(101, true));
        assert!(c.due(600, true));
        assert_eq!(c.request(600, true, Some(50.)), Some(50.));
        c.refresh(); // surface was not ready
        assert!(c.due(700, true));
        assert_eq!(c.request(700, true, Some(50.)), Some(50.));
        c.applied(50.);
        assert!(!c.due(800, true));
        assert!(c.due(5700, true));
        assert_eq!(c.request(5700, true, Some(50.)), None);
        assert!(c.due(5800, false));
        assert_eq!(c.request(5800, false, None), Some(0.));
        c.applied(0.);
        assert!(!c.due(5900, false));
        assert!(c.due(5900, true));
        assert_eq!(c.request(5900, true, Some(50.)), Some(50.));
        c.applied(50.);
        assert_eq!(c.request(11000, true, Some(25.)), Some(25.));
    }
}
