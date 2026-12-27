//! D-pad movement follows the displayed order, including choices whose saved
//! values are not in display order. OK always advances to the next value.
use super::Settings;
pub const LANGUAGES: [&str; 10] = ["auto", "fr", "en", "de", "es", "it", "pt", "ar", "nl", "tr"];
pub const CACHE: [u32; 6] = [500, 1000, 1500, 2500, 4000, 8000];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Previous,
    Next,
}
impl Direction {
    pub fn from_key(key: i32) -> Option<Self> {
        match key {
            21 => Some(Self::Previous),
            22 => Some(Self::Next),
            _ => None,
        }
    }

    pub fn pick<T: Copy + PartialEq>(self, current: T, values: &[T]) -> T {
        if values.is_empty() {
            return current;
        }
        let Some(at) = values.iter().position(|v| *v == current) else {
            // Recover invalid or obsolete settings without indexing past the list.
            return values[0];
        };
        match self {
            Self::Previous => values[at.checked_sub(1).unwrap_or(values.len() - 1)],
            Self::Next => values[(at + 1) % values.len()],
        }
    }
}

impl Settings {
    pub fn position(&self) -> &'static str {
        match self.dock_side {
            1 => "leading",
            2 => "trailing",
            _ if self.dock_top => "top",
            _ => "bottom",
        }
    }

    pub fn move_position(&mut self, direction: Direction) {
        if !self.dock_visible {
            return;
        }
        let position = direction.pick(self.position(), &["bottom", "top", "leading", "trailing"]);
        self.dock_side = match position {
            "leading" => 1,
            "trailing" => 2,
            _ => 0,
        };
        self.dock_top = position == "top";
    }

    pub fn move_interval(&mut self, direction: Direction) {
        self.preview_interval = direction.pick(self.interval(), &[1, 3, 5, 10]);
        if self.preview_delay != 0 {
            self.preview_delay = self.preview_interval;
        }
    }

    // The disabled position fieldset in the original is not a focus stop.
    pub fn dock_row(&self, index: usize, delta: isize) -> usize {
        if !self.dock_visible && index == 1 {
            if delta < 0 {
                0
            } else {
                2
            }
        } else {
            index
        }
    }
}
#[cfg(test)]
mod tests {
    use super::{Direction::*, *};
    #[test]
    fn left_and_right_follow_display_order_without_changing_rows() {
        let n = Direction::from_key(22).unwrap();
        let p = Direction::from_key(21).unwrap();
        assert!(Direction::from_key(23).is_none());
        for options in [
            &[3, 2, 1, 0][..],
            &[1, 0, 2],
            &crate::quality::TIMEOUTS,
            &[1, 3, 5, 10],
        ] {
            for &at in options {
                assert_eq!(p.pick(n.pick(at, options), options), at);
                assert_eq!(n.pick(p.pick(at, options), options), at);
            }
            assert_eq!(p.pick(options[0], options), *options.last().unwrap());
            assert_eq!(n.pick(255, options), options[0]);
        }
        let mut s = Settings::default();
        s.enable_preview(false);
        s.preview_interval = 1;
        s.move_interval(Previous);
        assert_eq!((s.preview_interval, s.preview_delay), (10, 0));
        s.enable_preview(true);
        s.move_interval(Next);
        assert_eq!((s.preview_interval, s.preview_delay), (1, 1));
    }

    #[test]
    fn disabled_dock_position_is_skipped_and_its_value_survives() {
        let mut s = Settings::default();
        s.dock_top = true;
        assert_eq!(s.dock_row(1, 1), 2);
        assert_eq!(s.dock_row(1, -1), 0);
        s.move_position(Next);
        assert_eq!(s.position(), "top");
        s.dock_visible = true;
        assert_eq!(s.dock_row(1, -1), 1);
        for expected in ["leading", "trailing", "bottom", "top"] {
            s.move_position(Next);
            assert_eq!(s.position(), expected);
        }
        s.move_position(Previous);
        s.move_position(Previous);
        let restored: Settings = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(restored.position(), "trailing");
        assert!(!restored.dock_top);
    }
}
