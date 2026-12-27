//! Remote focus above the live player. Cursor time is independent from the
//! decoder position and survives sparse rows and late EPG responses.
use crate::epg::{spans, ROWS, WINDOW};
use dock_core::Programme;

#[derive(Default)]
pub struct GuideCursor {
    pub row: usize,
    pub start: i64,
    pub toolbar: Option<usize>,
    at: i64,
    channel: bool,
}

impl GuideCursor {
    pub fn new(row: usize, now: i64) -> Self {
        Self {
            row,
            at: now,
            start: now.div_euclid(1800) * 1800,
            ..Default::default()
        }
    }

    pub fn first(&self, len: usize) -> usize {
        self.row
            .saturating_sub(ROWS / 2)
            .min(len.saturating_sub(ROWS))
    }

    pub fn move_row(&mut self, down: bool, len: usize) {
        if down {
            self.row = (self.row + 1).min(len.saturating_sub(1));
        } else if self.row > 0 {
            self.row -= 1;
        } else {
            self.toolbar = Some(3);
        }
    }

    pub fn window(&mut self, start: i64) {
        self.at = start + (self.at - self.start);
        self.start = start;
        self.channel = false;
    }

    // One long programme can be split into several disjoint cells by short
    // nested entries. Identify the cell by both programme and left edge.
    fn locate(&self, cells: &[(usize, i64, i64)]) -> Option<usize> {
        if self.channel || cells.is_empty() {
            return None;
        }
        Some(
            cells
                .partition_point(|&(_, _, end)| end <= self.at)
                .min(cells.len() - 1),
        )
    }

    pub fn cell(&self, rows: &[Programme]) -> Option<(usize, i64)> {
        let cells = spans(rows, self.start);
        let (index, left, _) = cells[self.locate(&cells)?];
        Some((index, left))
    }

    pub fn horizontal(&mut self, rows: &[Programme], right: bool) {
        let cells = spans(rows, self.start);
        let Some(position) = self.locate(&cells) else {
            if right {
                self.channel = false;
                if cells.is_empty() {
                    if let Some(next) = rows.iter().find(|p| p.start >= self.start + WINDOW) {
                        *self = Self::new(self.row, next.start);
                    }
                }
            }
            return;
        };
        if !right && position == 0 {
            self.channel = true;
        } else if right && position + 1 == cells.len() {
            let next_window = self.start + WINDOW;
            let at = rows
                .iter()
                .find(|p| p.end > next_window)
                .map_or(next_window, |p| p.start.max(next_window));
            *self = Self::new(self.row, at);
        } else {
            self.at = cells[if right { position + 1 } else { position - 1 }].1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(start: i64, end: i64) -> Programme {
        Programme {
            start,
            end,
            title: String::new(),
            category: String::new(),
            description: String::new(),
        }
    }

    #[test]
    fn nested_cells_can_be_traversed_and_focus_returns_from_channel_label() {
        let rows = [row(0, 900), row(150, 300)];
        let mut focus = GuideCursor::new(0, 144);
        for (right, expected) in [
            (true, Some((1, 150))),
            (true, Some((0, 300))),
            (false, Some((1, 150))),
            (false, Some((0, 0))),
            (false, None),
            (true, Some((0, 0))),
        ] {
            focus.horizontal(&rows, right);
            assert_eq!(focus.cell(&rows), expected);
        }
    }
    #[test]
    fn crossing_midnight_gaps_and_empty_channels_preserves_the_anchor() {
        let mut focus = GuideCursor::new(1, 86000);
        let rows = [row(85800, 86400), row(86400, 88100), row(180120, 182020)];
        focus.horizontal(&rows, true);
        assert_eq!(focus.cell(&rows), Some((1, 86400)));
        focus.move_row(true, 3);
        assert_eq!(focus.cell(&[]), None);
        focus.move_row(false, 3);
        assert_eq!(focus.cell(&rows), Some((1, 86400)));
        focus.horizontal(&rows, true);
        assert_eq!(focus.start, 180000);
        assert_eq!(focus.cell(&rows), Some((2, 180120)));
        focus.window(84600);
        assert_eq!(focus.cell(&rows), Some((0, 85800)));
    }
    #[test]
    fn seven_visible_rows_stay_inside_the_filtered_list() {
        for len in 1..25 {
            let mut cursor = GuideCursor::new(0, 0);
            cursor.move_row(false, len);
            assert_eq!(cursor.toolbar, Some(3));
            for n in 0..=len {
                assert_eq!(cursor.row, n.min(len - 1));
                let first = cursor.first(len);
                assert!(first <= cursor.row && cursor.row < first + ROWS);
                assert!(first + len.min(ROWS) <= len);
                cursor.move_row(true, len);
            }
        }
    }
}
