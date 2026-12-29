//! Preserve the action identifiers while the live buffer becomes seekable.
//! Both focus traversal and drawing use this order.

/// The transport buttons are drawn, not focusable UIKit controls. Convert a
/// continuous Siri Remote pan into a single UIPress direction, including for
/// slow drags that would not qualify as a flick.
#[derive(Default)]
pub struct Pad {
    tracking: bool,
}
impl Pad {
    pub fn pan(&mut self, state: isize, x: f64, y: f64) -> Option<isize> {
        match state {
            1 => self.tracking = true,   // began
            2 | 3 if self.tracking => {} // changed or ended
            _ => {
                self.tracking = false;
                return None;
            }
        }
        // A click can slightly move the finger. Wait for a deliberate axis.
        let (major, minor) = (x.abs().max(y.abs()), x.abs().min(y.abs()));
        if major < 28. || major < minor * 1.2 {
            self.tracking = state != 3;
            return None;
        }
        self.tracking = false;
        Some(if x.abs() > y.abs() {
            if x < 0. {
                2
            } else {
                3
            }
        } else if y < 0. {
            0
        } else {
            1
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bar {
    Movie,
    Episodes,
    Live,
    Delayed,
}
impl Bar {
    pub fn new(live: bool, episodes: bool, delayed: bool) -> Self {
        if live {
            if delayed {
                Self::Delayed
            } else {
                Self::Live
            }
        } else if episodes {
            Self::Episodes
        } else {
            Self::Movie
        }
    }
    pub fn buttons(self) -> &'static [(usize, f64)] {
        match self {
            Self::Movie => &[
                (0, 115.),
                (1, 223.),
                (2, 331.),
                (3, 470.),
                (4, 578.),
                (5, 686.),
            ],
            Self::Live => &[
                (6, 73.),
                (7, 181.),
                (0, 320.),
                (1, 430.),
                (2, 538.),
                (3, 675.),
                (4, 783.),
                (5, 891.),
            ],
            Self::Delayed => &[
                (6, 73.),
                (7, 181.),
                (0, 320.),
                (10, 428.),
                (1, 536.),
                (11, 644.),
                (2, 752.),
                (3, 891.),
                (4, 999.),
                (5, 1107.),
            ],
            Self::Episodes => &[
                (6, 73.),
                (8, 212.),
                (0, 320.),
                (1, 428.),
                (2, 536.),
                (9, 644.),
                (3, 783.),
                (4, 891.),
                (5, 999.),
            ],
        }
    }
    pub fn width(self) -> f64 {
        match self {
            Self::Movie => 800.,
            Self::Live => 964.,
            Self::Delayed => 1180.,
            Self::Episodes => 1072.,
        }
    }
    pub fn adjacent(self, selected: usize, forward: bool) -> usize {
        let row = self.buttons();
        let at = row
            .iter()
            .position(|v| v.0 == selected)
            .unwrap_or_else(|| row.iter().position(|v| v.0 == 1).unwrap());
        row[(at + if forward { 1 } else { row.len() - 1 }) % row.len()].0
    }
    pub fn separators(self) -> &'static [f64] {
        match self {
            Self::Movie => &[400.],
            Self::Live => &[249., 607.],
            Self::Delayed => &[249., 822.],
            Self::Episodes => &[142., 714.],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_single_drag_leaves_pause_once_on_every_transport() {
        for bar in [Bar::Movie, Bar::Live, Bar::Delayed, Bar::Episodes] {
            for (sign, expected) in [(-1., 2), (1., 3)] {
                let mut pad = Pad::default();
                let mut at = 1;
                let mut moves = Vec::new();
                for (state, x) in [(1, 4.), (2, 15.), (2, 40.), (2, 160.), (3, 270.)] {
                    if let Some(key) = pad.pan(state, sign * x, 3.) {
                        moves.push(key);
                        at = bar.adjacent(at, key == 3);
                    }
                }
                assert_eq!(moves, [expected]);
                assert_eq!(at, bar.adjacent(1, sign > 0.));
                assert_ne!(at, 1);
            }
        }
    }
    #[test]
    fn click_drift_diagonals_and_cancelled_pans_do_not_select_a_button() {
        let mut pad = Pad::default();
        assert_eq!(pad.pan(1, 5., -4.), None);
        assert_eq!(pad.pan(3, 17., -8.), None);
        assert_eq!(pad.pan(1, 34., 35.), None);
        assert_eq!(pad.pan(4, 85., 3.), None);
        assert_eq!(pad.pan(3, 85., 3.), None);
        assert_eq!(pad.pan(1, 0., -50.), Some(0));
        assert_eq!(pad.pan(1, 0., 10.), None);
        assert_eq!(pad.pan(3, 0., 40.), Some(1));
    }
    #[test]
    fn left_and_right_follow_every_visible_button_exactly_once() {
        for bar in [Bar::Movie, Bar::Live, Bar::Delayed, Bar::Episodes] {
            let buttons = bar.buttons();
            for (i, &(command, x)) in buttons.iter().enumerate() {
                let next = buttons[(i + 1) % buttons.len()].0;
                assert_eq!(bar.adjacent(command, true), next);
                assert_eq!(bar.adjacent(next, false), command);
                assert!(x >= 42. && x <= bar.width() - 42.);
                if i > 0 {
                    assert!(x - buttons[i - 1].1 > 84.);
                }
            }
        }
        assert_eq!(Bar::Live.adjacent(0, false), 7);
        assert_eq!(Bar::Delayed.adjacent(1, false), 10);
        assert_eq!(Bar::Delayed.adjacent(1, true), 11);
        assert_eq!(Bar::Episodes.adjacent(0, false), 8);
        assert_eq!(Bar::Episodes.adjacent(2, true), 9);
    }
}
