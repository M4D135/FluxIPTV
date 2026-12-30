//! Text and colours used by the native clients when a cover is missing.
use super::Item;

// CatalogSleeveArtwork / TitleFacts.printed: the provider's language prefix
// and final year are separate from the title used for the printer's ink.
pub fn printed_name(name: &str) -> (&str, Option<&str>) {
    let mut name = name.trim();
    if let Some(prefix) = crate::title_label(name) {
        let marker = Item {
            group: prefix.to_owned(),
            ..Default::default()
        };
        if crate::language(&marker) != "unclassified" {
            let tail = name[prefix.len()..]
                .trim_start()
                .trim_start_matches(['-', '|', ':', '–', '—'])
                .trim();
            if !tail.is_empty() {
                name = tail;
            }
        }
    }
    if let Some((title, year)) = name.strip_suffix(')').and_then(|s| s.rsplit_once('(')) {
        if year.len() == 4
            && year
                .parse::<u16>()
                .is_ok_and(|n| (1880..=2100).contains(&n))
            && !title.trim().is_empty()
        {
            return (title.trim_end(), Some(year));
        }
    }
    (name, None)
}

// Keep the provider's date when a profile has renamed a title. The original
// name still carries the release year on playlists without a separate field.
pub fn release_year(item: &Item) -> Option<u16> {
    item.year
        .filter(|n| (1800..2200).contains(n))
        .or_else(|| printed_name(&item.title).1?.parse().ok())
}

pub fn ink(title: &str) -> usize {
    title
        .to_lowercase()
        .chars()
        .fold(2_166_136_261_u32, |hash, c| {
            (hash ^ c as u32).wrapping_mul(16_777_619)
        }) as usize
        % INKS.len()
}

pub const INKS: [(u32, u32); 8] = [
    (0x296b78, 0x0d2933),
    (0x4d458f, 0x1a143d),
    (0x853d66, 0x331229),
    (0x995430, 0x3b1a0f),
    (0x617038, 0x1f2912),
    (0x3d5c8f, 0x121f3d),
    (0x8c3338, 0x360f14),
    (0x545c6b, 0x1a1c24),
];
