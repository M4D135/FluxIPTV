//! Same bounded moves as web/continuous-grid.mjs. Logical order follows the
//! chosen axis. Keep the viewport, touch targets and video overlay in sync.
use crate::browse::Browser;
#[derive(Clone, Copy)]
pub struct Grid {
    columns: usize,
    rows: usize,
    horizontal: bool,
}
impl Grid {
    pub fn new(b: &Browser, horizontal: bool) -> Self {
        let columns = crate::scene::lanes(b);
        let rows = match columns {
            5 if crate::scene::room(b) == 0 => 4,
            5 => 3,
            _ => 2,
        };
        Self {
            columns,
            rows,
            horizontal,
        }
    }
    /// Side docks leave room for five portrait covers at their original
    /// aspect ratio. Keep the same page size in browser, cache and renderer.
    pub fn for_settings(b: &Browser, settings: &crate::house::Settings) -> Self {
        let mut grid = Self::new(b, settings.horizontal);
        if grid.columns == 7 && settings.dock_visible && matches!(settings.dock_side, 1 | 2) {
            grid.columns = 5;
        } else if grid.columns == 7
            && settings.dock_side == 0
            && !settings.dock_top
            && b.query.is_empty()
        {
            // The new bottom layout reserves two caption lines per poster.
            grid.columns = 6;
        }
        grid
    }
    pub fn columns(self) -> usize {
        self.columns
    }
    pub fn count(self) -> usize {
        self.columns * self.rows
    }
    pub fn cell(self, index: usize) -> usize {
        let i = index % self.count();
        if self.horizontal {
            i % self.rows * self.columns + i / self.rows
        } else {
            i
        }
    }
    pub fn index(self, cell: usize, selected: usize) -> usize {
        selected / self.count() * self.count()
            + if self.horizontal {
                cell % self.columns * self.rows + cell / self.columns
            } else {
                cell
            }
    }
    pub fn neighbour(self, selected: usize, count: usize, key: i32) -> Option<usize> {
        if selected >= count {
            return None;
        }
        let (lanes, prev, next, back, ahead) = if self.horizontal {
            (self.rows, 19, 20, 21, 22)
        } else {
            (self.columns, 21, 22, 19, 20)
        };
        if key == prev && selected % lanes > 0 {
            Some(selected - 1)
        } else if key == next && selected % lanes + 1 < lanes && selected + 1 < count {
            Some(selected + 1)
        } else if key == back {
            selected.checked_sub(lanes)
        } else if key == ahead && selected + lanes < count {
            Some(selected + lanes)
        } else {
            None
        }
    }
    pub fn edge(self, side: u8, top: bool, key: i32, n: usize, count: usize) -> bool {
        let toward = match side {
            1 => 21,
            2 => 22,
            _ if top => 19,
            _ => 20,
        };
        key == toward && self.neighbour(n, count, key).is_none()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn side_dock_uses_the_same_poster_page_for_navigation_and_artwork() {
        let mut b = Browser::new(crate::browse::showroom(), false);
        let mut s = crate::house::Member::new("Maison", false).settings;
        b.filter = 2;
        for side in [1, 2] {
            s.dock_side = side;
            s.dock_visible = false;
            assert_eq!(Grid::for_settings(&b, &s).count(), 14);
            s.dock_visible = true;
            for horizontal in [false, true] {
                s.horizontal = horizontal;
                let g = Grid::for_settings(&b, &s);
                assert_eq!((g.columns(), g.count()), (5, 10));
                assert_eq!(g.neighbour(0, 12, 22), Some(if horizontal { 2 } else { 1 }));
                for n in 0..12 {
                    assert_eq!(g.index(g.cell(n), n), n);
                }
            }
        }
        b.filter = 1;
        assert_eq!(Grid::for_settings(&b, &s).count(), 20);
    }
    #[test]
    fn neighbour_never_wraps_lanes_or_the_partial_last_strip() {
        let mut b = Browser::new(crate::browse::showroom(), false);
        b.filter = 1;
        let g = Grid::new(&b, false);
        assert_eq!(g.neighbour(4, 23, 22), None);
        assert_eq!(g.neighbour(5, 23, 21), None);
        assert_eq!(g.neighbour(18, 23, 20), None);
        assert_eq!(g.neighbour(17, 23, 20), Some(22));
        let g = Grid::new(&b, true);
        assert_eq!(g.neighbour(3, 23, 20), None);
        assert_eq!(g.neighbour(19, 23, 22), None);
        assert_eq!(g.neighbour(18, 23, 22), Some(22));
        assert_eq!(g.neighbour(4, 23, 21), Some(0));
        assert!(g.edge(2, false, 22, 19, 23));
        for n in 0..165000 {
            assert_eq!(g.index(g.cell(n), n), n)
        }
    }
}
