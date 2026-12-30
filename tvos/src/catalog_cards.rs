//! Shapes from FluxIPTVCore/CatalogLook.swift. Live channels keep their own grid.
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CatalogLook {
    #[default]
    Sleeves,
    Large,
    Wide,
    List,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CatalogPlan {
    pub cols: usize,
    pub rows: usize,
    pub width: f64,
    pub height: f64,
    pub caption: f64,
    pub col_gap: f64,
    pub row_gap: f64,
    pub inset: f64,
    pub banner: f64,
}

/// Shortest complete heading (category, title, facts, two lines of synopsis).
pub const COMPACT_BANNER: f64 = 132.;

impl CatalogLook {
    pub const ALL: [Self; 4] = [Self::Sleeves, Self::Large, Self::Wide, Self::List];

    pub fn is_sleeve(self) -> bool {
        matches!(self, Self::Sleeves | Self::Large)
    }

    pub fn banner_floor(self, expanded: bool, roomy: bool) -> f64 {
        if expanded {
            348.
        } else if roomy {
            218.
        } else if self == Self::List {
            206.
        } else {
            COMPACT_BANNER
        }
    }

    pub fn least_rows(self) -> usize {
        match self {
            Self::Sleeves | Self::Wide => 2,
            Self::Large => 1,
            Self::List => 3,
        }
    }

    pub fn aim(self, compact: bool) -> f64 {
        match self {
            Self::Sleeves => {
                if compact {
                    210.
                } else {
                    240.
                }
            }
            Self::Large => {
                if compact {
                    300.
                } else {
                    340.
                }
            }
            Self::Wide => {
                if compact {
                    345.
                } else {
                    440.
                }
            }
            Self::List => {
                if compact {
                    450.
                } else {
                    620.
                }
            }
        }
    }

    pub fn gaps(self, spacing: usize) -> (f64, f64) {
        match (self.is_sleeve(), spacing % 3) {
            (true, 0) => (2., 8.),
            (true, 1) => (18., 22.),
            (true, _) => (42., 44.),
            (false, 0) => (14., 14.),
            (false, 1) if self == Self::List => (16., 16.),
            (false, 1) => (24., 24.),
            (false, _) => (44., 40.),
        }
    }

    pub fn scale(self) -> f64 {
        match self {
            Self::Sleeves => 1.08,
            Self::Large => 1.06,
            Self::Wide | Self::List => 1.04,
        }
    }

    /// Faithful port of `CatalogCells` + `underBanner` from `CatalogLook.swift`.
    /// Every cell fills its column width edge-to-edge so tight spacing stands
    /// 2 pt apart with no dead horizontal margin, and only whole rows stand.
    pub fn plan(
        self,
        width: f64,
        area_height: f64,
        banner_floor: f64,
        spacing: usize,
        expanded: bool,
        names: bool,
    ) -> CatalogPlan {
        let banner_gap = 8.;
        let spread = spacing % 3;
        let compact = spread == 0;
        let (col_gap, row_gap) = self.gaps(spread);
        let inset = 8.;
        let outer = 6.;
        let usable_w = (width - 2. * inset).max(1.);
        let caption = if self.is_sleeve() && names { 46. } else { 0. };
        let aim = self.aim(compact);
        let room = (area_height - banner_floor - banner_gap).max(120.);
        let estimated =
            (((usable_w + col_gap) / (aim + col_gap) + 0.02).floor() as usize).clamp(2, 10);
        let cols = if self == Self::List {
            estimated
        } else {
            let least = if expanded { 1 } else { self.least_rows() };
            let ratio = if self == Self::Wide { 9. / 16. } else { 1.5 };
            let tallest = (room - 2. * outer - (least - 1) as f64 * row_gap) / least as f64;
            let widest = (tallest - caption) / ratio;
            let needed = if widest > 60. {
                ((usable_w + col_gap) / (widest + col_gap)).ceil() as usize
            } else {
                10
            };
            estimated.max(needed).clamp(2, 12)
        };
        let cell_w = ((usable_w - col_gap * (cols - 1) as f64) / cols as f64).max(1.);
        let cell_h = match self {
            Self::Sleeves | Self::Large => cell_w * 1.5,
            Self::Wide => cell_w * 9. / 16.,
            Self::List => {
                if compact {
                    80.
                } else {
                    96.
                }
            }
        };
        let tile_h = cell_h + caption;
        let fit_rows = if room - 2. * outer >= tile_h - 0.01 {
            (((room - 2. * outer + row_gap + 0.01) / (tile_h + row_gap)).floor() as usize).max(1)
        } else {
            1
        };
        let rows = if expanded { 1 } else { fit_rows };
        let grid_h = rows as f64 * tile_h + rows.saturating_sub(1) as f64 * row_gap + 2. * outer;
        let banner = (area_height - grid_h - banner_gap).max(banner_floor);
        CatalogPlan {
            cols,
            rows,
            width: cell_w,
            height: cell_h,
            caption,
            col_gap,
            row_gap,
            inset,
            banner,
        }
    }
}

/// Keep direct shortcuts focusable even with the loupe at its largest.
/// A magnified item borrows space from the two neighbouring slots.
pub fn home_dock_sizes(width: f64, count: usize) -> (f64, f64) {
    let slots = count as f64 + 1.35 * (0.41 + 2. * 0.30);
    let cell = ((width - 27.) / slots - 6.).min(166.);
    (cell, (cell * 0.79).min(117.))
}

// HomePicks.ofTheDay in HomeShelf.swift. Jump through the entire library
// rather than reshuffling a prefix whenever the remote crosses a button.
pub fn discover(count: usize, day: i64) -> impl Iterator<Item = usize> {
    let len = count.max(1);
    let offset = day.rem_euclid(len as i64) as usize * 7 % len;
    let limit = 16 * 6;
    let step = (count / limit).max(1);
    (0..count.min(limit)).map(move |turn| (offset + turn * step) % len)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Options;

    #[test]
    fn discovery_changes_once_a_day_and_samples_the_whole_list() {
        assert_eq!(discover(0, 0).next(), None);
        assert_eq!(
            discover(12, 1).collect::<Vec<_>>(),
            [7, 8, 9, 10, 11, 0, 1, 2, 3, 4, 5, 6]
        );
        assert_eq!(discover(12, -1).next(), Some(5));
        assert_eq!(discover(960, 0).last(), Some(950));
        for count in 0..400 {
            let ids: std::collections::BTreeSet<_> = discover(count, 19_700).collect();
            assert_eq!(ids.len(), count.min(96));
            assert!(ids.into_iter().all(|i| i < count));
        }
    }

    #[test]
    fn pinned_shortcuts_keep_separate_targets_at_maximum_zoom() {
        for count in 6..=12 {
            let width = (1248. + (count as f64 - 6.) * 154.).min(1760.);
            let (cell, icon) = home_dock_sizes(width, count);
            let unit = (width - 27.) / (count as f64 + 1.35 * (0.41 + 0.30 + 0.30));
            assert!(cell + 6. <= unit + 0.001 && icon <= cell);
            assert!(icon >= 90. && cell >= 120.);
            let enlarged = 1. + 1.35 * 0.41;
            let nearby = 1. + 1.35 * 0.30;
            assert!(icon * (enlarged + nearby) + 12. <= unit * (enlarged + nearby));
        }
    }

    #[test]
    fn migrate_and_reset_appearance_without_changing_playback() {
        let mut settings: Options = serde_json::from_str(r#"{"cache":427}"#).unwrap();
        assert_eq!(settings.look, CatalogLook::Sleeves);
        assert_eq!(settings.spacing, 0);
        assert!(!settings.sleeve_names);
        for look in CatalogLook::ALL {
            settings.look = look;
            settings.sleeve_names = true;
            let stored: Options =
                serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();
            assert!(stored.sleeve_names);
            assert_eq!(stored.look, look);
        }
        settings.reset_appearance();
        assert_eq!(settings.look, CatalogLook::Sleeves);
        assert_eq!(settings.spacing, 0);
        assert!(!settings.sleeve_names);
        assert_eq!(settings.cache, 427);
    }

    #[test]
    fn mac_catalogue_layouts_fit_the_bottom_dock_at_1080p() {
        use CatalogLook::*;
        for (look, spacing, names, expected) in [
            (Sleeves, 0, false, (7, 2)),
            (Sleeves, 1, false, (7, 2)),
            (Sleeves, 2, false, (7, 2)),
            (Sleeves, 0, true, (9, 2)),
            (Large, 0, false, (4, 1)),
            (Wide, 1, false, (3, 2)),
            (Wide, 0, false, (4, 3)),
            (List, 1, false, (2, 5)),
            (List, 0, false, (3, 6)),
        ] {
            let p = look.plan(
                1487.,
                786.,
                look.banner_floor(false, false),
                spacing,
                false,
                names,
            );
            assert_eq!((p.cols, p.rows), expected, "{look:?} / {spacing} / {names}");
            let cell = p.height + p.caption;
            let zoom = cell * (look.scale() - 1.) / 2.;
            let first = 106. + p.banner + if p.banner < 206. { 18. } else { 14. };
            let bottom = first + p.rows as f64 * cell + (p.rows - 1) as f64 * p.row_gap;
            assert!(bottom + zoom + 4. < 915.);
            assert!(first - zoom - 4. >= 106. + COMPACT_BANNER);
        }
    }

    #[test]
    fn tight_sleeves_and_four_styles_fill_columns_with_whole_rows() {
        for look in CatalogLook::ALL {
            for area_h in [774., 790., 944.] {
                for width in [1339., 1487., 1746.] {
                    for spacing in 0..3 {
                        for names in [false, true] {
                            let folded = look.plan(width, area_h, 218., spacing, false, names);
                            let unfolded = look.plan(width, area_h, 348., spacing, true, names);
                            for plan in [folded, unfolded] {
                                let bottom = plan.banner
                                    + 8.
                                    + 12.
                                    + (plan.height + plan.caption) * plan.rows as f64
                                    + (plan.rows - 1) as f64 * plan.row_gap;
                                assert!(bottom <= area_h + 0.01, "{look:?} {plan:?} - {area_h}");
                            }
                            assert_eq!(unfolded.rows, 1);
                            assert!(folded.cols * folded.rows <= 60);
                            if spacing == 0 && look.is_sleeve() {
                                assert_eq!(folded.col_gap, 2.);
                                assert_eq!(folded.row_gap, 8.);
                            }
                            let span = 2. * folded.inset
                                + folded.cols as f64 * folded.width
                                + (folded.cols - 1) as f64 * folded.col_gap;
                            assert!((span - width).abs() < 1e-6);
                            match look {
                                CatalogLook::Sleeves => {
                                    assert!(folded.rows >= 2);
                                    assert!((folded.height / folded.width - 1.5).abs() < 1e-8);
                                }
                                CatalogLook::Large => {
                                    assert!(folded.rows >= 1);
                                    assert!(folded.width > 240.);
                                    assert!((folded.height / folded.width - 1.5).abs() < 1e-8);
                                }
                                CatalogLook::Wide => {
                                    assert!(folded.rows >= 2);
                                    assert!((folded.width / folded.height - 16. / 9.).abs() < 1e-8);
                                }
                                CatalogLook::List => {
                                    assert_eq!(folded.height, if spacing == 0 { 80. } else { 96. });
                                    assert!(folded.width > folded.height * 3.);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
