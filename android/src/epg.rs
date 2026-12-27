//! EPG belongs to the source, not to the playlist import. Demand-loading a
//! single channel must never tie up the player or trigger a catalogue refresh.
pub mod archive;
pub mod grid;
pub mod native;
use dock_core::{Guide, Item, Kind, Programme, Source};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

pub enum Data {
    Xml(Guide),
    Partial(Guide, Vec<Programme>),
    Channel(Vec<Programme>),
}
pub struct Download {
    pub id: String,
    pub data: Data,
}
pub fn throttled(error: &str) -> bool {
    error
        .split_once("HTTP ")
        .is_some_and(|(_, code)| code.split(|c: char| !c.is_ascii_digit()).next() == Some("429"))
}
pub struct Xml<'a> {
    pub manual: bool,
    pub url: Option<&'a str>,
    pub english: bool,
}
/// Build the station index on the catalogue worker, not on the input
/// thread each time a user zaps. Include all national stations, including
/// those that may reveal an ambiguous EPG identifier. Permissions are
/// evaluated later for the current profile. No playback addresses are copied.
pub fn station_index(items: &[Item]) -> Vec<Item> {
    items
        .iter()
        .filter(|it| {
            it.kind == Kind::Live
                && it.id.contains(":live:")
                && dock_core::national_station(it).is_some()
        })
        .map(|it| Item {
            id: it.id.clone(),
            kind: it.kind,
            title: it.title.clone(),
            group: it.group.clone(),
            guide_id: it.guide_id.clone(),
            guide_timezone: it.schedule_zone().to_owned(),
            ..Default::default()
        })
        .collect()
}

pub fn alternatives(
    source: &Source,
    channel: &Item,
    items: &[Item],
    member: &crate::house::Member,
    scope: &str,
) -> Vec<Item> {
    if !matches!(source, Source::Xtream { .. }) {
        return Vec::new();
    }
    dock_core::guide_variants(items, channel, |it| member.visible(it, scope))
}
pub fn read(
    source: &Source,
    channel: &Item,
    alternatives: &[Item],
    offer: Xml<'_>,
    now: i64,
    mut get_api: impl FnMut(&str) -> Result<(String, Vec<u8>), String>,
    mut get_xml: impl FnMut(&str) -> Result<Vec<u8>, String>,
) -> Result<Download, String> {
    let mut xml = || -> Result<Guide, String> {
        let url = offer
            .url
            .ok_or("Aucun guide. Configurez XMLTV dans Sources.")?;
        dock_core::parse_xmltv_language(&get_xml(url)?, offer.english)
            .map_err(|_| "Guide XMLTV indisponible.".into())
    };
    let mut api = || -> Result<Vec<Programme>, String> {
        let rows =
            dock_core::channel_guide_or_variants_with(source, channel, alternatives, &mut get_api)?;
        let recent = i64::from(channel.catchup.as_ref().map_or(0, |v| v.days.min(90))) * 86400;
        if !rows
            .iter()
            .any(|r| r.end > now || r.start >= now.saturating_sub(recent))
        {
            return Err("Aucun programme pour cette chaîne.".into());
        }
        Ok(rows)
    };
    // A programme can be missing on the chosen channel while the same
    // XMLTV file still covers every other visible row. Keep that file.
    let data = match source {
        Source::Playlist(_) => Data::Xml(xml()?),
        Source::Xtream { .. } if offer.manual && offer.url.is_some() => match xml() {
            Ok(guide) if !guide.schedule(channel).is_empty() => Data::Xml(guide),
            Ok(guide) => match api() {
                Err(e) if throttled(&e) => return Err(e),
                rows => Data::Partial(guide, rows.unwrap_or_default()),
            },
            Err(e) if throttled(&e) => return Err(e),
            Err(_) => Data::Channel(api()?),
        },
        _ => match api() {
            Ok(rows) => Data::Channel(rows),
            Err(e) if throttled(&e) || offer.url.is_none() => return Err(e),
            Err(_) => {
                let guide = xml()?;
                if guide.schedule(channel).is_empty() {
                    Data::Partial(guide, Vec::new())
                } else {
                    Data::Xml(guide)
                }
            }
        },
    };
    Ok(Download {
        id: channel.id.clone(),
        data,
    })
}

/// One failed channel must not delay the other rows. A 429 or an
/// unavailable shared M3U guide, however, blocks the entire source.
#[derive(Default)]
pub struct Retries(VecDeque<(Option<String>, Instant, u64)>);
impl Retries {
    pub fn failed(&mut self, channel: Option<&str>, now: Instant) {
        let delay = self
            .0
            .iter()
            .position(|(id, _, _)| id.as_deref() == channel)
            .and_then(|i| self.0.remove(i))
            .map_or(120, |(_, _, previous)| (previous * 2).min(1800));
        if self.0.len() >= 128 {
            self.0.pop_front();
        }
        self.0.push_back((
            channel.map(str::to_owned),
            now + Duration::from_secs(delay),
            delay,
        ));
    }
    pub fn succeeded(&mut self, id: &str, now: Instant) {
        self.0.retain(|(source, until, _)| match source {
            Some(name) => name != id,
            None => *until > now,
        });
    }
    pub fn blocked(&self, id: &str, now: Instant) -> bool {
        self.0.iter().any(|(channel, until, _)| {
            *until > now && channel.as_deref().is_none_or(|key| key == id)
        })
    }
}

#[derive(Default)]
pub struct Cache {
    xml: Option<(i64, Guide)>,
    channels: VecDeque<(String, i64, Vec<Programme>)>,
}
pub fn now_next(rows: &[Programme], now: i64) -> (Option<&Programme>, Option<&Programme>) {
    let elapsed = rows.partition_point(|p| p.start <= now);
    let current = rows[..elapsed].iter().rev().find(|p| p.end > now);
    let boundary = current.map_or(now, |p| p.end);
    let next = rows.get(rows.partition_point(|p| p.start < boundary));
    (current, next)
}
impl Cache {
    pub fn fresh_xml(&self, now: i64) -> bool {
        self.xml.as_ref().is_some_and(|(expiry, _)| *expiry > now)
    }
    pub fn remember(&mut self, response: Download, now: i64) {
        match response.data {
            Data::Xml(g) => {
                self.channels
                    .retain(|(id, until, _)| id != &response.id && *until > now);
                self.xml = Some((now.saturating_add(3600), g));
            }
            Data::Partial(guide, rows) => {
                self.xml = Some((now.saturating_add(3600), guide));
                self.remember(
                    Download {
                        id: response.id,
                        data: Data::Channel(rows),
                    },
                    now,
                );
            }
            Data::Channel(rows) => {
                let (current, next) = now_next(&rows, now);
                let boundary = current
                    .map(|p| p.end)
                    .or_else(|| next.map(|p| p.start))
                    .unwrap_or_else(|| now.saturating_add(900));
                let until = boundary
                    .saturating_add(2)
                    .clamp(now.saturating_add(30), now.saturating_add(3600));
                self.channels.retain(|(id, _, _)| id != &response.id);
                self.channels.push_back((response.id, until, rows));
                // Bound both the number of loaded channels and total programmes.
                let mut count: usize = self.channels.iter().map(|(_, _, rows)| rows.len()).sum();
                while (self.channels.len() > 128 || count > 16_384) && self.channels.len() > 1 {
                    if let Some((_, _, expired)) = self.channels.pop_front() {
                        count -= expired.len()
                    }
                }
            }
        }
    }
    pub fn rows(&self, channel: &Item, now: i64, fresh: bool) -> Option<&[Programme]> {
        if channel.kind != Kind::Live {
            return None;
        }
        let station = self
            .channels
            .iter()
            .rev()
            .find(|(id, _, _)| id == &channel.id);
        let xml = || {
            self.xml.as_ref().and_then(|(until, g)| {
                let rows = g.schedule(channel);
                (!rows.is_empty()).then_some((*until, rows))
            })
        };
        if let Some((_, until, rows)) = station {
            if *until > now && !rows.is_empty() {
                return Some(rows);
            }
        }
        // A newly downloaded full XMLTV can fill an empty cached Xtream
        // reply, or replace a stale schedule while viewing another channel.
        let shared = xml();
        if let Some((until, rows)) = shared {
            if until > now {
                return Some(rows);
            }
        }
        if fresh {
            return station
                .filter(|(_, until, _)| *until > now)
                .map(|(_, _, rows)| rows.as_slice());
        }
        station
            .filter(|(_, _, rows)| !rows.is_empty())
            .map(|(_, _, rows)| rows.as_slice())
            .or_else(|| shared.map(|(_, rows)| rows))
            .or_else(|| station.map(|(_, _, rows)| rows.as_slice()))
    }
    pub fn current(&self, channel: &Item, now: i64) -> Option<&Programme> {
        now_next(self.rows(channel, now, false)?, now).0
    }
    pub fn next_pair(&self, channel: &Item, now: i64) -> (Option<&Programme>, Option<&Programme>) {
        now_next(self.rows(channel, now, false).unwrap_or_default(), now)
    }
}
#[cfg(test)]
#[path = "../tests/unit/epg.rs"]
mod tests;
