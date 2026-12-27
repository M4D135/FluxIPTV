//! Schedule-only alternatives for national simulcasts. Never infer a
//! station from a substring, an episode title or an XMLTV display name.
use super::{country, fold, Item, Kind};
use std::collections::HashSet;

/// Deliberately narrow. Keep regional, international, shifted and themed
/// editions separate even if a provider has reused a guide identifier.
pub fn national_station(item: &Item) -> Option<&'static str> {
    if item.kind != Kind::Live || item.title.len() > 128 || item.group.len() > 160 {
        return None;
    }
    let title = fold(&item.title);
    if !title.contains('4') && !title.contains('1') {
        return None;
    }
    if title.contains(['+', '＋']) || item.group.contains(['+', '＋']) || country(item) != "FR" {
        return None;
    }
    let split = |c: char| !c.is_alphanumeric();
    if fold(&item.group).split(split).any(|s| {
        matches!(
            s,
            "suisse"
                | "belgique"
                | "afrique"
                | "canada"
                | "decale"
                | "differe"
                | "replay"
                | "belgium"
                | "ch"
                | "be"
                | "ca"
                | "international"
                | "outre"
                | "dom"
                | "timeshift"
        )
    }) {
        return None;
    }
    let mut parts = title.split(split).filter(|s| !s.is_empty()).peekable();
    if matches!(parts.peek(), Some(&"fr" | &"fra")) {
        parts.next();
    }
    let station = match parts.next()? {
        "tf1" => "TF1",
        "tf" if parts.next()? == "1" => "TF1",
        "france4" => "France 4",
        "france" if parts.next()? == "4" => "France 4",
        _ => return None,
    };
    parts
        .all(|part| {
            matches!(
                part,
                "hd" | "sd"
                    | "fhd"
                    | "uhd"
                    | "hdr"
                    | "4k"
                    | "1080p"
                    | "720p"
                    | "2160p"
                    | "50fps"
                    | "25fps"
                    | "50"
                    | "hevc"
                    | "h264"
                    | "h265"
                    | "x264"
                    | "x265"
                    | "vip"
                    | "premium"
                    | "backup"
                    | "secours"
                    | "raw"
                    | "fr"
                    | "tnt"
                    | "full"
                    | "ultra"
            )
        })
        .then_some(station)
}

fn scope(item: &Item) -> Option<&str> {
    let (source, stream) = item.id.split_once(":live:")?;
    (!source.is_empty() && !stream.is_empty() && stream.bytes().all(|c| c.is_ascii_digit()))
        .then_some(source)
}

/// Run once per cache miss, with the current profile's real visibility
/// filter. The caller must keep using the requested item for playback.
pub fn guide_variants(
    items: &[Item],
    channel: &Item,
    permits: impl Fn(&Item) -> bool,
) -> Vec<Item> {
    let (Some(station), Some(account)) = (national_station(channel), scope(channel)) else {
        return vec![];
    };
    if !permits(channel) {
        return vec![];
    }
    // Some portals assign the same placeholder to unrelated empty stations.
    // Evidence has to come from this same account and visible catalogue.
    let mut seen = HashSet::new();
    let mut foreign_keys = HashSet::new();
    let mut candidates = Vec::new();
    for it in items {
        if it.kind != Kind::Live
            || it.id == channel.id
            || it.schedule_zone() != channel.schedule_zone()
            || !it.id.starts_with(account)
            || scope(it) != Some(account)
        {
            continue;
        }
        let Some(other) = national_station(it) else {
            continue;
        };
        if !permits(it) || !seen.insert(&it.id) {
            continue;
        }
        if other == station {
            candidates.push(it);
        } else if !it.guide_id.is_empty() {
            foreign_keys.insert(it.guide_id.as_str());
        }
    }
    let reliable = |key: &str| !key.is_empty() && !foreign_keys.contains(key);
    let known = reliable(&channel.guide_id);
    let mut identity = known.then_some(channel.guide_id.as_str());
    for candidate in &candidates {
        if !known && reliable(&candidate.guide_id) {
            if identity.is_some_and(|id| id != candidate.guide_id) {
                return vec![];
            }
            identity = Some(&candidate.guide_id);
        }
    }
    // Never use a key known to collide, or bypass a unique explicit
    // declaration by guessing another station from its name.
    candidates.retain(|it| {
        !foreign_keys.contains(it.guide_id.as_str())
            && (it.guide_id.is_empty() || Some(it.guide_id.as_str()) == identity)
    });
    candidates.sort_by_key(|it| (it.guide_id.is_empty(), it.title.len()));
    candidates.into_iter().take(2).cloned().collect()
}

/// Only accept simulcasts preselected by guide_variants. Guide identity
/// collisions can only be evaluated on the *full* permitted catalogue.
pub(super) fn same_station(channel: &Item, other: &Item) -> bool {
    channel.id != other.id
        && channel.schedule_zone() == other.schedule_zone()
        && scope(channel).is_some_and(|owner| Some(owner) == scope(other))
        && national_station(channel).is_some_and(|name| Some(name) == national_station(other))
}
