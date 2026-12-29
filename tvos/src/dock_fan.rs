//! Dock fan geometry on the tvOS 1920 × 1080 canvas. Positions refer to
//! upright thumbnails, not rotated buttons. The first entry is nearest
//! the anchor. The last always opens the complete collection.
pub const SLOTS: usize = 8;
pub const FIRST: isize = 2400;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Entry {
    Parent,
    Folder(usize),
    Title(usize),
    All,
}

#[derive(Clone, Copy)]
pub struct Fan {
    pub edge: usize,
    /// Position along the dock and inside edge of its plate.
    pub anchor: f64,
    pub boundary: f64,
}

pub struct Cell {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub icon_x: f64,
    pub icon_y: f64,
    pub side: f64,
    pub caption_x: f64,
    pub caption_y: f64,
    pub caption_w: f64,
}

impl Fan {
    pub fn horizontal(self) -> bool {
        matches!(self.edge, 2 | 3)
    }

    /// The motion vector and focus direction share the very same axis.
    pub fn direction(self) -> f64 {
        if matches!(self.edge, 1 | 2) {
            1.
        } else {
            -1.
        }
    }

    /// UIFocusHeading: up, down, left, right. Stay inside the open folder,
    /// including at its end; Menu returns to the previous level.
    pub fn next(self, index: usize, count: usize, heading: usize) -> usize {
        let step = match heading {
            4 if self.horizontal() => -1,
            8 if self.horizontal() => 1,
            1 if !self.horizontal() => -1,
            2 if !self.horizontal() => 1,
            _ => 0,
        };
        index
            .saturating_add_signed(step * self.direction() as isize)
            .min(count.saturating_sub(1))
    }

    pub fn cell(self, index: usize) -> Cell {
        let n = index as f64;
        if self.horizontal() {
            let (w, h, side) = (172., 176., 102.);
            let center = self.anchor.clamp(99., 981.);
            let above = center + 120. > 1038.;
            let icon_y = if above { 74. } else { 0. };
            Cell {
                x: self.boundary + self.direction() * (121. + n * 191.) - w / 2.,
                y: center - side / 2. - icon_y,
                w,
                h,
                icon_x: (w - side) / 2.,
                icon_y,
                side,
                caption_x: 0.,
                caption_y: if above { 0. } else { 114. },
                caption_w: w,
            }
        } else {
            let (w, h, side) = (402., 76., 76.);
            let right = self.anchor < 450.;
            let icon_x = if right { 0. } else { w - side };
            let curve = (n * n * 1.6).min(35.) * if self.anchor > 960. { -1. } else { 1. };
            Cell {
                x: (self.anchor + curve - icon_x - side / 2.).clamp(42., 1920. - 42. - w),
                y: self.boundary + self.direction() * (74. + n * 93.) - side / 2.,
                w,
                h,
                side,
                icon_x,
                icon_y: 0.,
                caption_x: if right { side + 16. } else { 0. },
                caption_y: 7.,
                caption_w: w - side - 16.,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn side_docks_expand_inwards_and_keep_the_icon_at_folder_height() {
        for (edge, boundary) in [(2, 170.), (3, 1750.)] {
            for y in [0., 100., 200., 540., 787., 930., 1080.] {
                let fan = Fan {
                    edge,
                    boundary,
                    anchor: y,
                };
                for i in 0..SLOTS {
                    let c = fan.cell(i);
                    assert!(c.x >= 193. && c.x + c.w <= 1727.);
                    assert!(c.y >= 40. && c.y + c.h <= 1040.);
                    assert_eq!(c.y + c.icon_y + c.side / 2., y.clamp(99., 981.));
                    assert_eq!(c.caption_y < c.icon_y, y >= 930.);
                    if i > 0 {
                        let prev = fan.cell(i - 1);
                        if edge == 2 {
                            assert!(c.x > prev.x + prev.w + 15.);
                        } else {
                            assert!(c.x + c.w + 15. < prev.x);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn home_top_and_bottom_keep_their_vertical_fans() {
        for (edge, boundary) in [(0, 824.), (0, 915.), (1, 165.)] {
            for x in [80., 218., 960., 1700., 1840.] {
                let fan = Fan {
                    edge,
                    boundary,
                    anchor: x,
                };
                for i in 0..SLOTS {
                    let c = fan.cell(i);
                    assert!(c.x >= 42. && c.x + c.w <= 1878.);
                    assert!(c.y >= 40. && c.y + c.h <= 1040.);
                    if i > 0 {
                        let prev = fan.cell(i - 1);
                        if edge == 1 {
                            assert!(prev.y + prev.h < c.y);
                        } else {
                            assert!(c.y + c.h < prev.y);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn arrows_follow_the_visual_order_and_stop_at_both_ends() {
        for (edge, forward, back) in [(0, 1, 2), (1, 2, 1), (2, 8, 4), (3, 4, 8)] {
            let fan = Fan {
                edge,
                boundary: 0.,
                anchor: 0.,
            };
            for count in 1..=SLOTS {
                let mut selected = 0;
                for i in 0..count {
                    assert_eq!(selected, i);
                    assert_eq!(fan.next(i, count, if edge >= 2 { 1 } else { 4 }), i);
                    selected = fan.next(selected, count, forward);
                }
                assert_eq!(selected, count - 1);
                for i in (0..count).rev() {
                    assert_eq!(selected, i);
                    selected = fan.next(selected, count, back);
                }
                assert_eq!(selected, 0);
            }
        }
    }
}
