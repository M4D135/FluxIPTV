//! Geometry and navigation of the video box, independent of SceneKit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Dvd,
    Vhs,
}
impl Format {
    pub fn from_year(raw: &str) -> Self {
        Self::resolve(raw, None)
    }

    /// Release metadata wins. A title such as “1984” is not a release year.
    pub fn resolve(raw: &str, catalogue_year: Option<u16>) -> Self {
        let year = raw
            .split(|c: char| !c.is_ascii_digit())
            .filter(|s| s.len() == 4)
            .filter_map(|s| s.parse::<u16>().ok())
            .find(|n| (1800..=2199).contains(n))
            .or_else(|| catalogue_year.filter(|y| (1800..=2199).contains(y)));
        if year.is_some_and(|n| n < 2000) {
            Self::Vhs
        } else {
            Self::Dvd
        }
    }
    pub fn sleeve(self, height: f64) -> SleeveSize {
        let shape = self.shape(false);
        let width = height * shape.width / shape.height;
        let tape = self == Self::Vhs;
        SleeveSize {
            width,
            spine: (width * if tape { 0.115 } else { 0.075 }).max(6.),
            inset: if tape { 4. } else { 6. },
            radius: (width * 0.018).max(3.),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Dvd => "DVD",
            Self::Vhs => "VHS",
        }
    }
    pub fn shape(self, collector: bool) -> Shape {
        match self {
            Self::Dvd => Shape {
                width: 2.14,
                height: 3.,
                depth: if collector { 0.40 } else { 0.22 },
                bevel: 0.035,
                radius: 0.055,
            },
            Self::Vhs => Shape {
                width: 1.86,
                height: 3.,
                depth: if collector { 0.68 } else { 0.44 },
                bevel: 0.055,
                radius: 0.085,
            },
        }
    }
}
pub struct SleeveSize {
    pub width: f64,
    pub spine: f64,
    pub inset: f64,
    pub radius: f64,
}
pub struct Shape {
    pub width: f64,
    pub height: f64,
    pub depth: f64,
    pub bevel: f64,
    pub radius: f64,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose {
    pub yaw: f64,
    pub pitch: f64,
}
impl Default for Pose {
    fn default() -> Self {
        Self {
            yaw: 19.,
            pitch: -5.,
        }
    }
}
impl Pose {
    pub fn facing_back(self, was_back: bool) -> bool {
        let scalar = -self.yaw.to_radians().cos() * self.pitch.to_radians().cos();
        scalar >= 0.06 || was_back && scalar > 0.
    }
    pub fn flip(&mut self) {
        self.yaw = (((self.yaw / 180.).round() + 1.) * 180.).rem_euclid(360.);
        self.pitch = 0.;
    }
}
#[derive(Default)]
pub struct Inspector {
    pub pose: Pose,
    origin: Pose,
    previous: f64,
    dx: f64,
    dy: f64,
    last_dx: f64,
    pressed: Option<(i8, u64)>,
    pub collector: bool,
    pub back: bool,
}
impl Inspector {
    pub fn begin(&mut self) {
        self.origin = self.pose;
        self.previous = 0.;
        self.dx = 0.;
        self.dy = 0.;
        self.last_dx = 0.;
    }
    /// tvOS reports the whole swipe in screen points. A stroke can span
    /// most of the TV even when the finger barely crosses the clickpad.
    pub fn remote_drag(&mut self, x: f64, y: f64) {
        if x.is_finite() && y.is_finite() {
            let half = 180. / 1.35;
            self.drag((x / 6.).clamp(-half, half), y / 6.);
        }
    }
    pub fn drag(&mut self, x: f64, y: f64) {
        if !(x.is_finite() && y.is_finite()) {
            return;
        }
        self.dx = x.clamp(-32_000., 32_000.);
        self.dy = y.clamp(-32_000., 32_000.);
        if self.dx != self.previous {
            self.last_dx = self.dx - self.previous;
            self.previous = self.dx;
        }
        self.pose.yaw = self.origin.yaw + self.dx * 1.35;
        self.pose.pitch = (self.origin.pitch + self.dy * 0.62).clamp(-75., 75.);
    }
    pub fn cancel(&mut self) {
        self.pose = self.origin;
    }
    pub fn finish(&mut self, reduce_motion: bool) {
        if self.dx.abs() < 9. || self.dx.abs() < self.dy.abs() * 0.65 {
            return;
        }
        let momentum = if reduce_motion {
            0.
        } else {
            (self.last_dx * 2.2).clamp(-24., 24.)
        };
        let bias = if self.dx.abs() >= 35. {
            self.dx.signum() * 30.
        } else {
            0.
        };
        self.pose.yaw = ((self.pose.yaw + momentum + bias) / 180.).round() * 180.;
        self.pose.pitch = 0.;
    }
    /// Two intentional presses move to the neighbouring package. A long hold
    /// keeps turning the current one.
    pub fn turn(&mut self, step: i8, clock: u64, repeating: bool) -> bool {
        let same = self
            .pressed
            .take()
            .is_some_and(|(k, t)| k == step && (80..=300).contains(&clock.saturating_sub(t)));
        if !repeating {
            if same {
                return true;
            }
            self.pressed = Some((step, clock));
        }
        self.pose.yaw += 25. * step as f64;
        false
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_formats_match_the_static_spine_and_three_dimensional_package() {
        assert_eq!(Format::resolve("2021-01-01", Some(1990)), Format::Dvd);
        assert_eq!(Format::resolve("0", Some(1999)), Format::Vhs);
        assert_eq!(Format::resolve("", Some(1650)), Format::Dvd);
        assert_eq!(Format::resolve("", None), Format::Dvd);
        let dvd = Format::Dvd.sleeve(600.);
        let tape = Format::Vhs.sleeve(600.);
        assert_eq!((dvd.width, tape.width), (428., 372.));
        assert_eq!((dvd.inset, tape.inset), (6., 4.));
        assert!(tape.spine > dvd.spine && dvd.radius > tape.radius);
    }
    #[test]
    fn archive_dates_and_box_dimensions() {
        assert_eq!(Format::from_year("v.1999 restaurée en 2025"), Format::Vhs);
        for value in ["2000", "saison 1", "1231999", "janvier 2024", "1799", ""] {
            assert_eq!(Format::from_year(value), Format::Dvd);
        }
        for f in [Format::Dvd, Format::Vhs] {
            let a = f.shape(false);
            let b = f.shape(true);
            assert!(a.width > 2. * a.radius && a.radius > a.bevel && a.depth > 2. * a.bevel);
            assert!(b.depth > a.depth && b.height == a.height);
        }
    }
    #[test]
    fn clickpad_is_precise_and_cannot_spin_multiple_times() {
        let mut i = Inspector::default();
        i.begin();
        i.remote_drag(30., 0.);
        i.finish(false);
        assert!((i.pose.yaw - 25.75).abs() < 0.001);
        i.cancel();
        for sign in [-1., 1.] {
            i.begin();
            i.remote_drag(sign * 1920., 0.);
            assert!((i.pose.yaw - 19. - sign * 180.).abs() < 0.001);
            i.finish(false);
            assert_eq!(i.pose.yaw, sign * 180.);
            i.cancel();
        }
    }
    #[test]
    fn drag_inertia_and_accessibility() {
        let mut i = Inspector::default();
        i.begin();
        i.drag(31., -300.);
        assert_eq!(i.pose.pitch, -75.);
        i.drag(f64::NAN, f64::INFINITY);
        assert_eq!(i.pose.pitch, -75.);
        i.cancel();
        assert_eq!(i.pose, Pose::default());
        i.begin();
        i.drag(35., 0.);
        i.finish(true);
        assert_eq!(i.pose.yaw, 180.);
        i.pose = Pose {
            yaw: 32.,
            pitch: 0.,
        };
        i.begin();
        i.drag(30., 0.);
        i.finish(false);
        assert_eq!(i.pose.yaw, 180.);
        i.pose = Pose {
            yaw: 32.,
            pitch: 0.,
        };
        i.begin();
        i.drag(30., 0.);
        i.finish(true);
        assert_eq!(i.pose.yaw, 0.);
    }
    #[test]
    fn facing_hysteresis_and_neighbors() {
        let mut i = Inspector::default();
        assert!(!i.pose.facing_back(false));
        i.pose.yaw = 91.;
        assert!(!i.pose.facing_back(false));
        assert!(i.pose.facing_back(true));
        i.pose.yaw = 98.;
        assert!(i.pose.facing_back(false));
        i.pose.yaw = 89.;
        assert!(!i.pose.facing_back(true));
        assert!(!i.turn(1, 100, false));
        assert!(i.turn(1, 240, false));
        assert!(!i.turn(1, 300, false));
        assert!(!i.turn(-1, 500, false));
        assert!(!i.turn(-1, 700, true));
    }
}
