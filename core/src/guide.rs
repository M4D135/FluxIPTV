use super::*;
use chrono::{DateTime, Datelike, NaiveDate, TimeZone};
use flate2::read::MultiGzDecoder;
use quick_xml::{
    events::{BytesStart, Event},
    Reader,
};
use std::collections::HashMap;

const MAX_XML: usize = 96 * 1024 * 1024;
const INVALID: &str = "Guide XMLTV invalide.";
const LIMIT: &str = "Guide XMLTV trop volumineux.";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Programme {
    /// Unix timestamps in seconds, end excluded.
    pub start: i64,
    pub end: i64,
    pub title: String,
    pub description: String,
    pub category: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Guide {
    pub schedules: HashMap<String, Vec<Programme>>,
    /// None means an ambiguous name shared by multiple channels.
    pub names: HashMap<String, Option<String>>,
}

fn name_key(s: &str) -> String {
    fold(s).split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Guide {
    pub fn schedule(&self, item: &Item) -> &[Programme] {
        if item.kind != Kind::Live {
            return &[];
        }
        let key = if item.guide_id.is_empty() {
            let Some(Some(id)) = self.names.get(&name_key(&item.title)) else {
                return &[];
            };
            id
        } else {
            &item.guide_id
        };
        self.schedules
            .get(key)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    pub fn current(&self, item: &Item, now: i64) -> Option<&Programme> {
        let rows = self.schedule(item);
        let past = rows.partition_point(|p| p.start <= now);
        rows[..past].iter().rev().find(|p| p.end > now)
    }

    fn finish(mut self) -> Self {
        self.schedules.retain(|_, rows| {
            rows.sort_by_key(|row| (row.start, row.end == i64::MIN));
            rows.dedup_by_key(|row| row.start);
            let mut next = None;
            for row in rows.iter_mut().rev() {
                if row.end == i64::MIN {
                    row.end = next.unwrap_or(i64::MIN);
                }
                next = Some(row.start);
            }
            rows.retain(|r| r.start < r.end);
            !rows.is_empty()
        });
        self
    }
}

/// Last-starting entry takes priority on overlapping provider schedules.
/// All spans are clipped to the time axis, with half-open end dates.
pub fn programme_spans(rows: &[Programme], start: i64, duration: i64) -> Vec<(usize, i64, i64)> {
    let end = start.saturating_add(duration);
    // Split around shorter nested entries, then restore the long entry.
    // The highest active index is the most recently started programme.
    let mut edges = Vec::new();
    for (n, p) in rows.iter().enumerate().take_while(|(_, p)| p.start < end) {
        let left = p.start.max(start);
        let right = p.end.min(end);
        if left < right {
            edges.extend([(left, true, n), (right, false, n)]);
        }
    }
    edges.sort_unstable();
    let mut result: Vec<(usize, i64, i64)> = Vec::new();
    let mut active = std::collections::BTreeSet::new();
    let mut last = start;
    for (at, opening, n) in edges {
        if at > last {
            if let Some(&top) = active.last() {
                if let Some(entry) = result
                    .last_mut()
                    .filter(|entry| entry.0 == top && entry.2 == last)
                {
                    entry.2 = at;
                } else {
                    result.push((top, last, at));
                }
            }
        }
        if opening {
            active.insert(n);
        } else {
            active.remove(&n);
        }
        last = at;
    }
    result
}

#[derive(Clone, Copy)]
pub(super) enum ProviderZone {
    Named(chrono_tz::Tz),
    Fixed(i64),
}

impl ProviderZone {
    pub fn parse(zone: &str) -> Option<Self> {
        let zone = zone.trim();
        zone.parse()
            .map(Self::Named)
            .ok()
            .or_else(|| zone_seconds(zone).map(Self::Fixed))
    }

    pub fn timestamp(self, civil: chrono::NaiveDateTime) -> Option<i64> {
        match self {
            Self::Named(zone) => zone
                .from_local_datetime(&civil)
                .earliest()
                .map(|t| t.timestamp()),
            Self::Fixed(offset) => civil.and_utc().timestamp().checked_sub(offset),
        }
    }
}

pub(super) fn zone_seconds(zone: &str) -> Option<i64> {
    let hours = match zone.to_ascii_uppercase().as_str() {
        "UTC" | "GMT" | "Z" | "WET" => 0,
        "BST" | "WEST" | "CET" | "WAT" => 1,
        "CEST" | "EET" | "CAT" | "SAST" => 2,
        "EEST" | "MSK" | "TRT" | "EAT" => 3,
        "EST" | "CDT" => -5,
        "EDT" => -4,
        "CST" | "MDT" => -6,
        "MST" | "PDT" => -7,
        "PST" | "AKDT" => -8,
        "AKST" => -9,
        "HST" => -10,
        "BRT" | "ART" => -3,
        "WIB" | "ICT" => 7,
        "SGT" | "HKT" | "AWST" => 8,
        "JST" | "KST" => 9,
        "AEST" => 10,
        "AEDT" => 11,
        "NZST" => 12,
        "NZDT" => 13,
        _ => {
            let zone = match zone.get(..3) {
                Some(prefix)
                    if prefix.eq_ignore_ascii_case("UTC") || prefix.eq_ignore_ascii_case("GMT") =>
                {
                    &zone[3..]
                }
                _ => zone,
            };
            if !zone.is_ascii()
                || !matches!(zone.len(), 5 | 6)
                || (zone.len() == 6 && &zone[3..4] != ":")
            {
                return None;
            }
            let sign = match zone.as_bytes()[0] {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            let numeric = |s: &str| {
                if s.bytes().all(|c| c.is_ascii_digit()) {
                    s.parse::<i64>().ok()
                } else {
                    None
                }
            };
            let h = numeric(&zone[1..3])?;
            let m = numeric(&zone[zone.len() - 2..])?;
            return (h < 24 && m < 60).then_some(sign * (h * 3600 + m * 60));
        }
    };
    Some(hours * 3600)
}

fn moment(s: &str) -> Option<i64> {
    let mut fields = s.split_whitespace();
    let digits = fields.next()?;
    let zone = fields.next().unwrap_or("UTC");
    if fields.next().is_some()
        || !matches!(digits.len(), 4 | 6 | 8 | 10 | 12 | 14)
        || !digits.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let year = digits[..4].parse().ok()?;
    if year < 1 {
        return None;
    }
    let pair = |i: usize, default: u32| {
        digits
            .get(i..i + 2)
            .and_then(|s| s.parse().ok())
            .unwrap_or(default)
    };
    let at = NaiveDate::from_ymd_opt(year, pair(4, 1), pair(6, 1))?.and_hms_opt(
        pair(8, 0),
        pair(10, 0),
        pair(12, 0),
    )?;
    Some(at.and_utc().timestamp() - zone_seconds(zone)?)
}

fn attr(tag: &BytesStart<'_>, key: &[u8]) -> Option<String> {
    let a = tag.try_get_attribute(key).ok()??;
    Some(a.unescape_value().ok()?.trim().to_owned())
}

fn append(text: &mut String, value: &str, limit: &mut usize) {
    let mut len = value.len().min(limit.saturating_sub(text.len()));
    while !value.is_char_boundary(len) {
        len -= 1;
    }
    text.push_str(&value[..len]);
    if len < value.len() {
        *limit = text.len();
    }
}

pub fn parse_xmltv(data: &[u8]) -> Result<Guide, String> {
    parse_xmltv_language(data, false)
}

pub fn parse_xmltv_language(data: &[u8], english: bool) -> Result<Guide, String> {
    if data.len() > MAX_XML {
        return Err(LIMIT.into());
    }
    let expanded;
    let input = if data.starts_with(&[0x1f, 0x8b]) {
        expanded = bounded(MultiGzDecoder::new(data), MAX_XML)?;
        expanded.as_slice()
    } else {
        data
    };
    let mut reader = Reader::from_reader(input);
    reader.config_mut().expand_empty_elements = true;
    let mut guide = Guide::default();
    let mut depth = 0u32;
    let mut root = false;
    let mut events = 0;
    let mut count = 0;
    let mut id = String::new();
    let mut programme = None;
    let mut field = None;
    let mut text = String::new();
    let mut rank = 0;
    let mut ranks = [4; 3];
    let mut cap = 0;
    loop {
        events += 1;
        if events > 3_000_000 {
            return Err(LIMIT.into());
        }
        match reader.read_event().map_err(|_| INVALID)? {
            Event::Eof => break,
            Event::DocType(t) if t.contains(&b'[') => return Err(INVALID.into()),
            Event::Start(tag) => {
                depth += 1;
                if depth > 64 {
                    return Err(LIMIT.into());
                }
                let name = tag.name();
                match (depth, name.as_ref()) {
                    (1, b"tv") if !root => root = true,
                    (1, _) => return Err(INVALID.into()),
                    (2, b"channel") => {
                        id = attr(&tag, b"id")
                            .filter(|s| s.len() <= 512)
                            .unwrap_or_default();
                    }
                    (2, b"programme") => {
                        count += 1;
                        if count > 300_000 {
                            return Err(LIMIT.into());
                        }
                        let Some(start) = attr(&tag, b"start").as_deref().and_then(moment) else {
                            continue;
                        };
                        let end = if let Some(stop) = attr(&tag, b"stop") {
                            let Some(end) = moment(&stop).filter(|end| *end > start) else {
                                continue;
                            };
                            end
                        } else {
                            i64::MIN
                        };
                        id = attr(&tag, b"channel")
                            .filter(|s| s.len() <= 512)
                            .unwrap_or_default();
                        programme = Some(Programme {
                            start,
                            end,
                            ..Default::default()
                        });
                        ranks = [4; 3];
                    }
                    (3, tag_name) if !id.is_empty() => {
                        field = match (programme.is_some(), tag_name) {
                            (true, b"title") => Some(0),
                            (true, b"desc") => Some(1),
                            (true, b"category") => Some(2),
                            (false, b"display-name") => Some(3),
                            _ => None,
                        };
                        rank = match attr(&tag, b"lang")
                            .unwrap_or_default()
                            .to_ascii_lowercase()
                            .split(['-', '_'])
                            .next()
                            .unwrap_or("")
                        {
                            "fr" => u8::from(english),
                            "en" => u8::from(!english),
                            "" => 2,
                            _ => 3,
                        };
                        cap = if field == Some(1) { 8192 } else { 1024 };
                        text.clear();
                    }
                    _ => {}
                }
            }
            Event::Text(t) if depth == 0 && !t.iter().all(u8::is_ascii_whitespace) => {
                return Err(INVALID.into())
            }
            Event::GeneralRef(_) | Event::CData(_) if depth == 0 => return Err(INVALID.into()),
            Event::Text(t) if field.is_some() => {
                append(&mut text, &t.xml_content().map_err(|_| INVALID)?, &mut cap)
            }
            Event::CData(t) if field.is_some() => {
                append(&mut text, &t.xml_content().map_err(|_| INVALID)?, &mut cap)
            }
            Event::GeneralRef(reference) if field.is_some() => {
                let name = reference.decode().map_err(|_| INVALID)?;
                let entity = quick_xml::escape::unescape(&format!("&{name};"))
                    .map_err(|_| INVALID)?
                    .into_owned();
                append(&mut text, &entity, &mut cap);
            }
            Event::End(_) => {
                if depth == 3 {
                    let value = text.trim();
                    if let Some(key) = field.take().filter(|_| !value.is_empty()) {
                        if key == 3 {
                            guide
                                .names
                                .entry(name_key(value))
                                .and_modify(|previous| {
                                    if previous.as_deref() != Some(&id) {
                                        *previous = None;
                                    }
                                })
                                .or_insert_with(|| Some(id.clone()));
                        } else if rank < ranks[key] {
                            ranks[key] = rank;
                            if let Some(ref mut row) = programme {
                                match key {
                                    0 => row.title = value.into(),
                                    1 => row.description = value.into(),
                                    _ => row.category = value.into(),
                                }
                            }
                        }
                    }
                } else if depth == 2 {
                    if let Some(row) = programme
                        .take()
                        .filter(|row| !row.title.is_empty() && !id.is_empty())
                    {
                        guide
                            .schedules
                            .entry(std::mem::take(&mut id))
                            .or_default()
                            .push(row);
                    }
                    id.clear();
                }
                depth = depth.checked_sub(1).ok_or(INVALID)?;
            }
            _ => {}
        }
    }
    if !root || depth != 0 {
        return Err(INVALID.into());
    }
    Ok(guide.finish())
}

pub fn load_guide(url: &str) -> Result<Guide, String> {
    load_guide_language(url, false)
}
pub fn load_guide_language(url: &str, english: bool) -> Result<Guide, String> {
    #[cfg(feature = "network")]
    {
        let (_, body) = fetch(&client()?, url, 64 * 1024 * 1024)?;
        parse_xmltv_language(&body, english)
    }
    #[cfg(not(feature = "network"))]
    {
        let _ = (url, english);
        Err("Le transport réseau doit être fourni par l’application.".into())
    }
}

pub fn replay_url(
    source: &Source,
    channel: &Item,
    programme: &Programme,
    now: i64,
) -> Option<String> {
    let replay = channel.catchup.as_ref()?;
    let start = programme.start;
    if channel.kind != Kind::Live
        || replay.days == 0
        || start >= now
        || start < now.saturating_sub(i64::from(replay.days) * 86400)
        || !(1..=86400).contains(&programme.end.checked_sub(start)?)
        || !(-86400..=86400).contains(&replay.correction_seconds)
    {
        return None;
    }
    let duration = programme.end.min(now) - start;
    let start = start.checked_add(replay.correction_seconds)?;
    let end = start.checked_add(duration)?;
    let utc = DateTime::from_timestamp(start, 0)?;
    if !(1..=9999).contains(&utc.year()) {
        return None;
    }
    let local = if replay.timezone.is_empty() {
        utc.naive_utc()
    } else {
        match ProviderZone::parse(&replay.timezone)? {
            ProviderZone::Named(zone) => {
                let civil = utc.with_timezone(&zone).naive_local();
                zone.from_local_datetime(&civil).single()?;
                civil
            }
            ProviderZone::Fixed(offset) => utc
                .naive_utc()
                .checked_add_signed(chrono::TimeDelta::seconds(offset))?,
        }
    };
    let mut live = remote(&channel.url).ok()?;
    if replay.mode == "xc" {
        let path: Vec<_> = live.path().trim_start_matches('/').split('/').collect();
        let [base @ .., "live", user, password, file] = path.as_slice() else {
            return None;
        };
        let id = file.split('.').next()?;
        if user.is_empty()
            || password.is_empty()
            || id.is_empty()
            || !id.bytes().all(|c| c.is_ascii_digit())
        {
            return None;
        }
        if matches!(source, Source::Xtream { .. })
            && !xtream::matches_channel(source, channel, id, &live)
        {
            return None;
        }
        let stamp = local.format("%Y-%m-%d:%H-%M");
        let archive = format!(
            "{}timeshift/{user}/{password}/{}/{stamp}/{id}.ts",
            if base.is_empty() {
                String::new()
            } else {
                format!("{}/", base.join("/"))
            },
            (duration + 59) / 60
        );
        live.set_path(&archive);
        live.set_query(None);
        live.set_fragment(None);
        return Some(live.into());
    }
    let template = &replay.template;
    if template.len() > 8192 || !template.contains('{') || template.contains(['\n', '\r']) {
        return None;
    }
    let mut result = String::new();
    let mut rest = template.as_str();
    while let Some((head, variable)) = rest.split_once('{') {
        if head.contains('}') {
            return None;
        }
        result.push_str(head.strip_suffix('$').unwrap_or(head));
        let (token, tail) = variable.split_once('}')?;
        let value = match token {
            "utc" | "start" => start.to_string(),
            "utcend" | "end" => end.to_string(),
            "lutc" | "now" | "timestamp" => now.to_string(),
            "duration" => duration.to_string(),
            "Y" | "m" | "d" | "H" | "M" | "S" => local.format(&format!("%{token}")).to_string(),
            _ => {
                let d = token.strip_prefix("duration:")?;
                if d.len() > 6 || d.starts_with('0') || !d.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                let divisor = d.parse::<i64>().ok()?;
                ((duration + divisor - 1) / divisor).to_string()
            }
        };
        result.push_str(&value);
        rest = tail;
    }
    if rest.contains('}') {
        return None;
    }
    result.push_str(rest);
    match replay.mode.as_str() {
        "append" | "shift" if result.starts_with(['?', '&']) => {
            live.set_fragment(None);
            let separator = if live.query().is_some() { '&' } else { '?' };
            remote(&format!("{live}{separator}{}", &result[1..]))
                .ok()
                .map(Into::into)
        }
        "default" => remote(&result).ok().map(Into::into),
        _ => None,
    }
}
