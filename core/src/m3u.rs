use super::*;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
struct Info<'a> {
    title: &'a str,
    fields: HashMap<String, &'a str>,
}

impl<'a> Info<'a> {
    // Commas inside quoted attribute values are part of the value. The first
    // comma outside quotes starts the title, whose remaining commas belong to it.
    fn parse(mut line: &'a str) -> Self {
        let mut info = Self::default();
        while !line.is_empty() {
            line = line.trim_start();
            if let Some(title) = line.strip_prefix(',') {
                info.title = title.trim();
                break;
            }
            let n = line
                .find(|c: char| c.is_whitespace() || c == ',' || c == '=')
                .unwrap_or(line.len());
            let name = &line[..n];
            line = line[n..].trim_start();
            let Some(rest) = line.strip_prefix('=') else {
                continue;
            };
            line = rest.trim_start();
            let (value, remaining) = if let Some(quote @ ('\'' | '"')) = line.chars().next() {
                let body = &line[1..];
                if let Some(stop) = body.find(quote) {
                    (&body[..stop], &body[stop + 1..])
                } else {
                    (body, "")
                }
            } else {
                line.split_at(
                    line.find(|c: char| c.is_whitespace() || c == ',')
                        .unwrap_or(line.len()),
                )
            };
            if !name.is_empty() {
                info.fields.insert(name.to_ascii_lowercase(), value.trim());
            }
            line = remaining;
        }
        info
    }
    fn get(&self, key: &str) -> Option<&'a str> {
        self.fields.get(key).copied().filter(|v| !v.is_empty())
    }
    fn catchup(&self, header: &Self) -> Option<Catchup> {
        let own = self
            .get("catchup")
            .or_else(|| self.get("catchup-source"))
            .or_else(|| self.get("timeshift"))
            .is_some();
        let inherited = if own { self } else { header };
        let days = self
            .get("catchup-days")
            .or_else(|| self.get("timeshift"))
            .or_else(|| header.get("catchup-days"))
            .or_else(|| inherited.get("timeshift"))?
            .parse()
            .ok()?;
        let source = inherited.get("catchup-source");
        let mode = inherited
            .get("catchup")
            .unwrap_or(
                if source.is_none() && inherited.get("timeshift").is_some() {
                    "shift"
                } else {
                    "default"
                },
            )
            .to_ascii_lowercase();
        let template = source.unwrap_or(if mode == "shift" {
            "?utc={utc}&lutc={lutc}"
        } else {
            ""
        });
        let correction = self
            .get("catchup-correction")
            .or_else(|| header.get("catchup-correction"))
            .unwrap_or("0")
            .parse::<f64>()
            .ok()?
            * 3600.;
        if days == 0 || !correction.is_finite() || correction.abs() > 86400. {
            return None;
        }
        if mode != "xc"
            && (!matches!(mode.as_str(), "append" | "shift" | "default")
                || !template.contains('{')
                || template.len() > 8192)
        {
            return None;
        }
        Some(Catchup {
            days,
            mode,
            template: template.to_owned(),
            correction_seconds: correction as i64,
            ..Default::default()
        })
    }
}

fn classify(raw: &str) -> Option<Kind> {
    match fold(raw.trim()).as_str() {
        "live" | "tv" | "direct" | "chaines tv" => Some(Kind::Live),
        "movie" | "movies" | "film" | "films" | "vod" => Some(Kind::Movie),
        "serie" | "series" | "tv shows" | "tv show" | "episode" | "episodes" => Some(Kind::Series),
        _ => None,
    }
}

fn resolve(text: &str, base: Option<&Url>) -> Option<Url> {
    if text.is_empty()
        || text.contains(['<', '>'])
        || text.len() > 32768
        || text.chars().any(char::is_control)
    {
        return None;
    }
    Url::options()
        .base_url(base)
        .parse(text)
        .ok()
        .filter(approved)
}

pub fn parse_m3u(text: &str, base_url: &str) -> Result<Catalog, String> {
    if text.len() > MAX_LIST {
        return Err("Liste trop volumineuse.".into());
    }
    let base = remote(base_url).ok();
    let mut list = Catalog::default();
    let mut pending = None;
    let mut header = Info::default();
    let mut group = None;
    let mut seen = HashSet::new();
    let mut categories = HashMap::new();
    for line in text.split([
        '\r', '\n', '\u{000b}', '\u{000c}', '\u{0085}', '\u{2028}', '\u{2029}',
    ]) {
        let line = line.trim().trim_start_matches('\u{FEFF}').trim_start();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('#') {
            let tag = line.get(..8).unwrap_or("");
            if tag.eq_ignore_ascii_case("#EXTINF:") {
                pending = Some(Info::parse(&line[8..]));
            } else if tag.eq_ignore_ascii_case("#EXTGRP:") {
                group = Some(line[8..].trim()).filter(|s| !s.is_empty());
            } else if line
                .get(..7)
                .is_some_and(|s| s.eq_ignore_ascii_case("#EXTM3U"))
                && list.items.is_empty()
            {
                header = Info::parse(&line[7..]);
                list.guide_url = header
                    .get("url-tvg")
                    .or_else(|| header.get("x-tvg-url"))
                    .and_then(|s| {
                        s.split(|c: char| c.is_whitespace() || c == ',')
                            .find_map(|s| resolve(s, base.as_ref()))
                            .map(Into::into)
                    });
            } else if line.split(':').next().is_some_and(|tag| {
                [
                    "#EXT-X-TARGETDURATION",
                    "#EXT-X-STREAM-INF",
                    "#EXT-X-MEDIA-SEQUENCE",
                    "#EXT-X-ENDLIST",
                ]
                .iter()
                .any(|key| tag.eq_ignore_ascii_case(key))
            }) {
                // A media playlist points to variant/segment files. Play the containing HLS manifest.
                if let Some(base) = base {
                    let mut item = Item {
                        id: stable_id(base.as_str()),
                        title: "Flux HLS".into(),
                        group: "Direct".into(),
                        url: base.into(),
                        ..Default::default()
                    };
                    if text.contains("#EXT-X-ENDLIST") {
                        item.kind = Kind::Movie;
                    }
                    return Ok(Catalog {
                        items: vec![item],
                        guide_url: None,
                    });
                }
                return Err("Cette liste HLS requiert une adresse HTTP ou HTTPS.".into());
            }
            continue;
        }
        let has_info = pending.is_some();
        let info = pending.take().unwrap_or_default();
        let category = info
            .get("group-title")
            .or(group.take())
            .unwrap_or("Sans catégorie");
        let Some(url) = resolve(line, if has_info { base.as_ref() } else { None }) else {
            continue;
        };
        let id = stable_id(url.as_str());
        if !seen.insert(id.clone()) {
            continue;
        }
        let title = info
            .get("tvg-name")
            .or_else(|| (!info.title.is_empty()).then_some(info.title))
            .or_else(|| url.path_segments()?.next_back().filter(|x| !x.is_empty()))
            .unwrap_or("Flux IPTV")
            .to_owned();
        let kind = info
            .get("type")
            .or_else(|| info.get("tvg-type"))
            .and_then(classify)
            .or_else(|| url.path_segments()?.nth_back(3).and_then(classify))
            .unwrap_or_else(|| {
                *categories.entry(category).or_insert_with(|| {
                    category
                        .replace(" - ", "|")
                        .split(['|', ':', '/', '»'])
                        .filter_map(classify)
                        .find(|kind| *kind != Kind::Live)
                        .unwrap_or(Kind::Live)
                })
            });
        list.items.push(Item {
            backdrop: None,
            runtime: None,
            id,
            title,
            kind,
            group: category.into(),
            logo: info
                .get("tvg-logo")
                .and_then(|s| resolve(s, base.as_ref()))
                .map(Into::into)
                .unwrap_or_default(),
            url: url.into(),
            guide_id: info.get("tvg-id").unwrap_or("").into(),
            added_on: None,
            year: None,
            rating_milli: None,
            genre: info
                .get("tvg-genre")
                .or_else(|| info.get("genre"))
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.chars().take(512).collect::<String>().into()),
            guide_timezone: String::new(),
            channel_number: info
                .get("tvg-chno")
                .or_else(|| info.get("channel-number"))
                .and_then(|n| channel_number(kind, n)),
            description: info
                .get("tvg-description")
                .or_else(|| info.get("description"))
                .unwrap_or("")
                .into(),
            catchup: if kind == Kind::Live {
                info.catchup(&header)
            } else {
                None
            },
        });
    }
    if list.items.is_empty() {
        Err("Aucun flux exploitable dans cette liste.".into())
    } else {
        Ok(list)
    }
}
