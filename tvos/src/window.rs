//! Continuous strip-aligned catalogue window (checked and adapted from Spark grille033).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub cols: usize,
    pub rows: usize,
    pub horizontal: bool,
    pub len: usize,
    pub first: usize,
}

impl Window {
    pub fn reveal(&self, index: usize) -> (usize, usize) {
        if self.cols == 0 || self.rows == 0 || self.len == 0 {
            return (0, 0);
        }
        let cap = self.cols.saturating_mul(self.rows);
        if cap == 0 {
            return (0, 0);
        }
        let idx = index.min(self.len - 1);
        let (stride, visible) = if self.horizontal {
            (self.rows, self.cols)
        } else {
            (self.cols, self.rows)
        };
        let target_strip = idx / stride;
        let mut first_strip = self.first / stride;
        if target_strip < first_strip {
            first_strip = target_strip;
        } else if target_strip >= first_strip.saturating_add(visible) {
            first_strip = target_strip + 1 - visible;
        }
        let max_first_strip = self.len.div_ceil(stride).saturating_sub(visible);
        if first_strip > max_first_strip {
            first_strip = max_first_strip;
        }
        let first = first_strip * stride;
        (first, idx - first)
    }

    pub fn step(&self, slot: usize, direction: usize) -> Option<(usize, usize)> {
        if self.cols == 0 || self.rows == 0 || self.len == 0 || self.first >= self.len {
            return None;
        }
        let cap = self.cols.saturating_mul(self.rows);
        if slot >= cap {
            return None;
        }
        let remaining = self.len - self.first;
        if slot >= remaining {
            return None;
        }
        let abs = self.first + slot;
        if self.horizontal {
            let c = slot / self.rows;
            let r = slot % self.rows;
            match direction {
                1 => {
                    if r > 0 {
                        Some((self.first, slot - 1))
                    } else {
                        None
                    }
                }
                2 => {
                    if r + 1 < self.rows && slot + 1 < remaining {
                        Some((self.first, slot + 1))
                    } else {
                        None
                    }
                }
                4 => {
                    if c > 0 {
                        Some((self.first, slot - self.rows))
                    } else if self.first >= self.rows {
                        Some((self.first - self.rows, slot))
                    } else {
                        None
                    }
                }
                8 => {
                    if c + 1 < self.cols {
                        let target = slot + self.rows;
                        if target < remaining {
                            Some((self.first, target))
                        } else if (c + 1) * self.rows < remaining {
                            Some((self.first, remaining - 1))
                        } else {
                            None
                        }
                    } else if self.first.saturating_add(cap) < self.len {
                        let next_first = self.first + self.rows;
                        if abs + self.rows < self.len {
                            Some((next_first, slot))
                        } else {
                            Some((next_first, self.len - 1 - next_first))
                        }
                    } else {
                        None
                    }
                }
                _ => None,
            }
        } else {
            let r = slot / self.cols;
            let c = slot % self.cols;
            match direction {
                1 => {
                    if r > 0 {
                        Some((self.first, slot - self.cols))
                    } else if self.first >= self.cols {
                        Some((self.first - self.cols, slot))
                    } else {
                        None
                    }
                }
                2 => {
                    if r + 1 < self.rows {
                        let target = slot + self.cols;
                        if target < remaining {
                            Some((self.first, target))
                        } else if (r + 1) * self.cols < remaining {
                            Some((self.first, remaining - 1))
                        } else {
                            None
                        }
                    } else if self.first.saturating_add(cap) < self.len {
                        let next_first = self.first + self.cols;
                        if abs + self.cols < self.len {
                            Some((next_first, slot))
                        } else {
                            Some((next_first, self.len - 1 - next_first))
                        }
                    } else {
                        None
                    }
                }
                4 => {
                    if c > 0 {
                        Some((self.first, slot - 1))
                    } else {
                        None
                    }
                }
                8 => {
                    if slot + 1 < cap {
                        if slot + 1 < remaining {
                            Some((self.first, slot + 1))
                        } else {
                            None
                        }
                    } else if self.first.saturating_add(cap) < self.len {
                        Some((self.first + self.cols, (self.rows - 1) * self.cols))
                    } else {
                        None
                    }
                }
                _ => None,
            }
        }
    }
}

/// A held direction belongs to the item where the physical press began.
/// Slots and button addresses can both be recycled while tvOS repeats a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DockHold {
    pub first: usize,
    pub slot: usize,
    pub heading: usize,
}

impl DockHold {
    pub fn begin(edge: usize, key: usize, first: usize, slot: usize) -> Option<Self> {
        // UIPressType (up, down, left, right) and UIFocusHeading use different values.
        let outward = *[1, 0, 2, 3, 1].get(edge)?;
        (key == outward).then(|| Self {
            first,
            slot,
            heading: 1 << key,
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum DockStep {
    Icon(usize),
    Search,
    Return,
}

/// Resolve a UIKit heading in the *displayed* order, including pinned items.
/// A held direction stops at an end. Only a separate press can wrap around.
pub fn dock_step(
    edge: usize,
    heading: usize,
    index: usize,
    count: usize,
    fresh: bool,
) -> Option<DockStep> {
    let (inward, outward) = *[(1, 2), (2, 1), (8, 4), (4, 8)].get(edge)?;
    if index >= count {
        return None;
    }
    let (prev, next) = if edge < 2 { (4, 8) } else { (1, 2) };
    match heading {
        h if h == inward => Some(DockStep::Return),
        h if h == outward && fresh => Some(DockStep::Search),
        h if h == prev && index > 0 => Some(DockStep::Icon(index - 1)),
        h if h == next && index + 1 < count => Some(DockStep::Icon(index + 1)),
        h if h == prev && fresh && count > 1 => Some(DockStep::Icon(count - 1)),
        h if h == next && fresh && count > 1 => Some(DockStep::Icon(0)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hold_tracks_the_original_window_only_toward_the_configured_edge() {
        for (edge, outward) in [1, 0, 2, 3, 1].into_iter().enumerate() {
            for key in 0..=6 {
                let origin = DockHold::begin(edge, key, 7000, 9);
                assert_eq!(origin.is_some(), key == outward);
                if let Some(p) = origin {
                    assert_eq!((p.first + p.slot, p.heading), (7009, 1 << outward));
                }
            }
        }
        assert_eq!(DockHold::begin(5, 1, 0, 0), None);
    }

    #[test]
    fn dock_remembers_entry_and_crosses_to_search_on_a_separate_press() {
        for (edge, inward, outward) in [(0, 1, 2), (1, 2, 1), (2, 8, 4), (3, 4, 8)] {
            assert_eq!(dock_step(edge, inward, 0, 1, false), Some(DockStep::Return));
            assert_eq!(dock_step(edge, outward, 0, 1, true), Some(DockStep::Search));
            assert_eq!(dock_step(edge, outward, 0, 1, false), None);
        }
    }

    #[test]
    fn dock_wrap_uses_both_ends_of_the_current_order() {
        for (edge, prev, next) in [(0, 4, 8), (1, 4, 8), (2, 1, 2), (3, 1, 2)] {
            for n in 2..=12 {
                assert_eq!(
                    dock_step(edge, prev, 0, n, true),
                    Some(DockStep::Icon(n - 1))
                );
                assert_eq!(
                    dock_step(edge, next, n - 1, n, true),
                    Some(DockStep::Icon(0))
                );
                assert_eq!(dock_step(edge, next, 0, n, false), Some(DockStep::Icon(1)));
                assert_eq!(dock_step(edge, prev, 1, n, false), Some(DockStep::Icon(0)));
                assert_eq!(dock_step(edge, next, n - 1, n, false), None);
                assert_eq!(dock_step(edge, prev, 0, n, false), None);
            }
        }
        assert_eq!(dock_step(0, 8, 0, 0, true), None);
        assert_eq!(dock_step(0, 8, 0, 1, true), None);
        assert_eq!(dock_step(4, 8, 0, 6, true), None);
    }

    fn w(cols: usize, rows: usize, horizontal: bool, len: usize, first: usize) -> Window {
        Window {
            cols,
            rows,
            horizontal,
            len,
            first,
        }
    }

    #[test]
    fn reveal_vertical_minimum() {
        let x = w(4, 3, false, 58_772, 0);
        assert_eq!(x.reveal(0), (0, 0));
        assert_eq!(x.reveal(11), (0, 11));
        assert_eq!(x.reveal(12), (4, 8));
        assert_eq!(x.reveal(15), (4, 11));
        assert_eq!(x.reveal(16), (8, 8));
        let y = w(4, 3, false, 58_772, 8);
        assert_eq!(y.reveal(7), (4, 3));
        assert_eq!(y.reveal(3), (0, 3));
        assert_eq!(y.reveal(8), (8, 0));
    }

    #[test]
    fn reveal_fills_at_end_and_keeps_strip_alignment_across_axis_change() {
        let x = w(4, 3, false, 58_772, 0);
        assert_eq!(x.reveal(58_771), (58_760, 11));
        let h = w(5, 3, true, 58_772, 0);
        assert_eq!(h.reveal(58_771), (58_758, 13));
        assert_eq!(58_758 % 3, 0);
        let h2 = w(5, 3, true, 58_772, 58_760);
        assert_eq!(h2.reveal(58_771), (58_758, 13));
        let unaligned = w(5, 3, true, 58_772, 7);
        let (first, slot) = unaligned.reveal(8);
        assert_eq!(first % 3, 0);
        assert_eq!(first + slot, 8);
        assert_eq!(w(4, 3, false, 20, 0).reveal(19), (8, 11));
        assert_eq!(w(4, 3, false, 21, 0).reveal(20), (12, 8));
        assert_eq!(w(4, 3, false, 10, 0).reveal(9), (0, 9));
    }

    #[test]
    fn reveal_horizontal() {
        let x = w(3, 3, true, 20, 0);
        assert_eq!(x.reveal(8), (0, 8));
        assert_eq!(x.reveal(9), (3, 6));
        let y = w(3, 3, true, 20, 6);
        assert_eq!(y.reveal(4), (3, 1));
        assert_eq!(y.reveal(2), (0, 2));
    }

    #[test]
    fn step_vertical_basic_and_scroll() {
        let x = w(4, 3, false, 100, 0);
        assert_eq!(x.step(5, 1), Some((0, 1)));
        assert_eq!(x.step(5, 2), Some((0, 9)));
        assert_eq!(x.step(5, 4), Some((0, 4)));
        assert_eq!(x.step(5, 8), Some((0, 6)));
        assert_eq!(x.step(0, 1), None);
        assert_eq!(x.step(0, 4), None);
        assert_eq!(x.step(4, 4), None);
        assert_eq!(x.step(3, 8), Some((0, 4)));
        assert_eq!(x.step(11, 8), Some((4, 8)));
        assert_eq!(x.step(11, 2), Some((4, 11)));
        assert_eq!(x.step(8, 2), Some((4, 8)));
        let y = w(4, 3, false, 100, 4);
        assert_eq!(y.step(0, 1), Some((0, 0)));
        assert_eq!(y.step(0, 2), Some((4, 4)));
    }

    #[test]
    fn step_vertical_incomplete_and_end_reaches_back_to_zero() {
        let x = w(4, 3, false, 10, 0);
        assert_eq!(x.step(4, 2), Some((0, 8)));
        assert_eq!(x.step(6, 2), Some((0, 9)));
        assert_eq!(x.step(7, 2), Some((0, 9)));
        assert_eq!(x.step(9, 2), None);
        assert_eq!(x.step(9, 8), None);
        assert_eq!(x.step(8, 8), Some((0, 9)));
        let y = w(4, 3, false, 21, 8);
        assert_eq!(y.step(11, 2), Some((12, 8)));
        assert_eq!(y.step(10, 2), Some((12, 8)));
        assert_eq!(y.step(11, 8), Some((12, 8)));
        let (mut first, mut slot) = w(4, 3, false, 21, 0).reveal(20);
        while let Some((nf, ns)) = w(4, 3, false, 21, first).step(slot, 1) {
            assert_eq!(nf % 4, 0);
            first = nf;
            slot = ns;
        }
        assert_eq!((first, slot), (0, 0));
        let z = w(4, 3, false, 100, 88);
        assert_eq!(z.step(11, 2), None);
        assert_eq!(z.step(11, 8), None);
        assert_eq!(z.step(11, 1), Some((88, 7)));
    }

    #[test]
    fn step_horizontal_basic_and_scroll() {
        let x = w(3, 3, true, 100, 0);
        assert_eq!(x.step(0, 1), None);
        assert_eq!(x.step(0, 4), None);
        assert_eq!(x.step(0, 2), Some((0, 1)));
        assert_eq!(x.step(0, 8), Some((0, 3)));
        assert_eq!(x.step(2, 2), None);
        assert_eq!(x.step(3, 4), Some((0, 0)));
        assert_eq!(x.step(3, 8), Some((0, 6)));
        assert_eq!(x.step(8, 8), Some((3, 8)));
        assert_eq!(x.step(8, 2), None);
        assert_eq!(x.step(8, 4), Some((0, 5)));
        let y = w(3, 3, true, 100, 3);
        assert_eq!(y.step(0, 4), Some((0, 0)));
        assert_eq!(y.step(3, 4), Some((3, 0)));
    }

    #[test]
    fn step_horizontal_incomplete_and_end() {
        let x = w(3, 3, true, 7, 0);
        assert_eq!(x.step(3, 8), Some((0, 6)));
        assert_eq!(x.step(4, 8), Some((0, 6)));
        assert_eq!(x.step(5, 8), Some((0, 6)));
        assert_eq!(x.step(6, 2), None);
        assert_eq!(x.step(6, 1), None);
        assert_eq!(x.step(6, 4), Some((0, 3)));
        let y = w(3, 3, true, 11, 0);
        assert_eq!(y.step(8, 8), Some((3, 7)));
        assert_eq!(y.step(6, 8), Some((3, 6)));
        let z = w(5, 3, true, 58_772, 58_758);
        assert_eq!(z.step(13, 8), None);
        assert_eq!(z.step(13, 2), None);
    }

    #[test]
    fn step_invalid() {
        let x = w(4, 3, false, 100, 0);
        assert_eq!(x.step(0, 3), None);
        assert_eq!(x.step(12, 2), None);
        assert_eq!(w(4, 3, false, 10, 0).step(10, 1), None);
        assert_eq!(w(0, 3, false, 10, 0).reveal(4), (0, 0));
    }
}
