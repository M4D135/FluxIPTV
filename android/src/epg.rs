//! EPG belongs to the source, not to the playlist import. Demand-loading a
//! single channel must never tie up the player or trigger a catalogue refresh.
pub mod grid;
use dock_core::{Guide, Item, Kind, Programme, Source};
use std::collections::VecDeque;

pub enum Data {
    Xml(Guide),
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
pub fn read(
    source: &Source,
    channel: &Item,
    manual: bool,
    xml_url: Option<&str>,
    now: i64,
    mut get_api: impl FnMut(&str) -> Result<(String, Vec<u8>), String>,
    mut get_xml: impl FnMut(&str) -> Result<Vec<u8>, String>,
) -> Result<Download, String> {
    let mut xml = || -> Result<Data, String> {
        let url = xml_url.ok_or("Aucun guide. Configurez XMLTV dans Sources.")?;
        let guide =
            dock_core::parse_xmltv(&get_xml(url)?).map_err(|_| "Guide XMLTV indisponible.")?;
        if !matches!(source, Source::Playlist(_)) && guide.schedule(channel).is_empty() {
            return Err("Aucun programme pour cette chaîne.".into());
        }
        Ok(Data::Xml(guide))
    };
    let mut api = || -> Result<Data, String> {
        let rows = dock_core::channel_programmes_with(source, channel, &mut get_api)?;
        let recent = i64::from(channel.catchup.as_ref().map_or(0, |v| v.days.min(90))) * 86400;
        if !rows
            .iter()
            .any(|r| r.end > now || r.start >= now.saturating_sub(recent))
        {
            return Err("Aucun programme pour cette chaîne.".into());
        }
        Ok(Data::Channel(rows))
    };
    let data = match source {
        Source::Playlist(_) => xml()?,
        Source::Xtream { .. } if manual => {
            xml().or_else(|error| if throttled(&error) { Err(error) } else { api() })?
        }
        Source::Xtream { .. } if xml_url.is_some() => {
            api().or_else(|error| if throttled(&error) { Err(error) } else { xml() })?
        }
        _ => api()?,
    };
    Ok(Download {
        id: channel.id.clone(),
        data,
    })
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
        if let Some((_, _, rows)) = self
            .channels
            .iter()
            .rev()
            .find(|(id, until, _)| id == &channel.id && (!fresh || *until > now))
        {
            return Some(rows);
        }
        self.xml
            .as_ref()
            .filter(|(until, _)| !fresh || *until > now)
            .map(|(_, g)| g.schedule(channel))
            .filter(|rows| !rows.is_empty())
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
