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

impl CatalogLook {
    pub const ALL: [Self; 4] = [Self::Sleeves, Self::Large, Self::Wide, Self::List];

    pub fn grid(self, edge: usize, expanded: bool) -> (usize, usize) {
        let (cols, rows) = match self {
            Self::Sleeves => (if matches!(edge, 2 | 3) { 6 } else { 7 }, 2),
            Self::Large => (4, 1),
            Self::Wide => (3, 2),
            Self::List => (2, 5),
        };
        (cols, if expanded { 1 } else { rows })
    }

    /// Compact layouts in the original add a column and an extra row.
    /// Keep a single row when the full synopsis is open.
    pub fn grid_with_spacing(self, edge: usize, expanded: bool, spacing: usize) -> (usize, usize) {
        let (cols, rows) = self.grid(edge, expanded);
        if spacing.is_multiple_of(3) && matches!(self, Self::List | Self::Wide) {
            (cols + 1, rows + usize::from(!expanded))
        } else {
            (cols, rows)
        }
    }

    pub fn gap(self, spacing: usize) -> f64 {
        (match self {
            Self::Sleeves | Self::Large => [2., 9., 21.],
            Self::Wide | Self::List => [14., 24., 44.],
        })[spacing % 3]
    }

    pub fn scale(self) -> f64 {
        match self {
            Self::Sleeves => 1.18,
            Self::Large => 1.08,
            Self::Wide | Self::List => 1.04,
        }
    }

    /// Available width and pitch already exclude the dock, paging and banner.
    /// Keep a full caption inside the button and focus ring.
    pub fn size(self, width: f64, pitch: f64, names: bool) -> (f64, f64, f64) {
        let height = (pitch - 7.).max(1.);
        match self {
            Self::Sleeves | Self::Large => {
                let caption = if names { 27. } else { 0. };
                let h = (width * 1.5).min(height - caption);
                (width.min(h / 1.5), h, caption)
            }
            Self::Wide => {
                let h = (width * 9. / 16.).min(height);
                (width.min(h * 16. / 9.), h, 0.)
            }
            Self::List => (width, height.min(112.), 0.),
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
        assert!(!settings.sleeve_names);
        assert_eq!(settings.cache, 427);
    }

    #[test]
    fn large_and_wide_follow_the_original_catalogue_counts() {
        for edge in 0..5 {
            assert_eq!(CatalogLook::Large.grid(edge, false), (4, 1));
            assert_eq!(CatalogLook::Wide.grid(edge, false), (3, 2));
            assert_eq!(CatalogLook::Wide.grid(edge, true), (3, 1));
            assert_eq!(CatalogLook::List.grid(edge, false), (2, 5));
            assert_eq!(CatalogLook::List.grid_with_spacing(edge, false, 0), (3, 6));
            assert_eq!(CatalogLook::Wide.grid_with_spacing(edge, false, 0), (4, 3));
            assert_eq!(CatalogLook::Wide.grid_with_spacing(edge, true, 0), (4, 1));
        }
    }

    #[test]
    fn cards_fit_their_page_with_full_focus_targets() {
        for (look, count) in CatalogLook::ALL.into_iter().zip([2, 1, 2, 5]) {
            for edge in 0..5 {
                for spacing in 0..3 {
                    for expanded in [false, true] {
                        let (cols, rows) = look.grid(edge, expanded);
                        assert_eq!(rows, if expanded { 1 } else { count });
                        assert!(cols * rows <= 40);
                        let gap = look.gap(spacing);
                        let slot = (1300. - (cols - 1) as f64 * gap) / cols as f64;
                        let pitch = (if expanded { 260. } else { 380. }) / rows as f64;
                        let (w, h, c) = look.size(slot, pitch, true);
                        assert!(w > 0. && w <= slot && h + c < pitch);
                        match look {
                            CatalogLook::Sleeves | CatalogLook::Large => {
                                assert_eq!(c, 27.);
                                assert!((h / w - 1.5).abs() < 1e-8);
                            }
                            CatalogLook::Wide => assert!((h / w - 9. / 16.).abs() < 1e-8),
                            CatalogLook::List => {
                                assert_eq!(h, if expanded { 112. } else { 69. });
                                assert!(h >= 64., "title and facts must fit on separate lines");
                            }
                        }
                    }
                }
            }
        }
    }
}
