//! Programme data for the visible channels. Pending replies and cached rows
//! belong to one loaded source. Dropping this state disconnects old replies.
use super::*;
use std::collections::HashMap;
use std::io::Read;

mod disk;
mod grid;
mod listing;
const MAX_CHANNELS: usize = 500;
const MAX_ACTIVE: usize = 3;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Schedule {
    #[serde(skip)]
    used: i64,
    rows: Vec<Programme>,
    retry: i64,
    failed: bool,
}
type Request = Receiver<Result<Vec<Programme>, String>>;

#[derive(Default)]
pub(super) struct Schedules {
    pub expanded: bool,
    pub preview_time: Option<i64>,
    active: HashMap<String, Request>,
    cache: HashMap<String, Schedule>,
    disk: disk::Cache,
    rest_until: i64,
    refusals: u8,
    pub player_cursor: Option<usize>,
    pub start: Option<i64>,
    pub search: bool,
    panel: Option<listing::Panel>,
    pub selected: Option<(usize, i64)>,
    pub xml_error: bool,
    pub xml_language: bool,
    pub manual: Option<String>,
}

fn deadline(now: i64, rows: &[Programme]) -> i64 {
    rows.iter().map(|p| p.end).max().map_or(now + 1800, |end| {
        end.saturating_sub(1800).clamp(now + 300, now + 14400)
    })
}
impl Schedules {
    /// A change of viewing rights invalidates an in-flight reply too. Keep
    /// guide settings, provider cooldown and unrelated channel caches intact.
    pub fn permissions_changed(&mut self, catalog: &Catalog) {
        self.close_panel();
        self.selected = None;
        self.player_cursor = None;
        for it in &catalog.items {
            if (self.active.contains_key(&it.id) || self.cache.contains_key(&it.id))
                && dock_core::national_station(it).is_some()
            {
                self.active.remove(&it.id);
                self.cache.remove(&it.id);
            }
        }
    }

    pub fn rows<'a>(&'a self, xml: Option<&'a Guide>, it: &Item) -> &'a [Programme] {
        let list = xml.map(|g| g.schedule(it)).unwrap_or_default();
        if !list.is_empty() {
            return list;
        }
        self.cache
            .get(&it.id)
            .map(|s| s.rows.as_slice())
            .unwrap_or_default()
    }

    pub fn loading(&self, it: &Item) -> bool {
        self.active.contains_key(&it.id)
    }

    fn waiting(&self, source: Option<&Source>, it: &Item, time: i64) -> bool {
        matches!(source, Some(Source::Xtream { .. }))
            && self.refusals <= 4
            && self.cache.get(&it.id).is_none_or(|s| s.retry <= time)
    }

    pub fn request(
        &mut self,
        ctx: &Context,
        source: Option<&Source>,
        xml: Option<&Guide>,
        it: &Item,
        items: &[Item],
        person: &personal::Person,
    ) {
        let Some(src @ Source::Xtream { .. }) = source else {
            return;
        };
        let time = now() as i64;
        if let Some(row) = self.cache.get_mut(&it.id) {
            row.used = time;
        }
        if self.disk.reading(time)
            || time < self.rest_until
            || it.kind != Kind::Live
            || xml.is_some_and(|g| !g.schedule(it).is_empty())
            || self.loading(it)
            || self.active.len() >= MAX_ACTIVE
            || self.cache.get(&it.id).is_some_and(|s| s.retry > time)
        {
            return;
        }
        if !person.permits(it) {
            return;
        }
        let alternatives =
            dock_core::guide_variants(items, it, |candidate| person.permits(candidate));
        let src = src.clone();
        let item = it.clone();
        self.active.insert(
            it.id.clone(),
            task(ctx, move || {
                dock_core::channel_programmes_or_variants(&src, &item, &alternatives)
            }),
        );
    }

    fn poll(&mut self, ctx: &Context, time: i64) {
        let mut earliest = i64::MAX;
        let mut busy = false;
        let mut answered = false;
        self.active.retain(|id, rx| {
            let result = match rx.try_recv() {
                Err(std::sync::mpsc::TryRecvError::Empty) => return true,
                Err(_) => Err(String::new()),
                Ok(data) => data,
            };
            let cached = self.cache.entry(id.clone()).or_insert_with(|| Schedule {
                used: time,
                rows: vec![],
                retry: 0,
                failed: false,
            });
            match result {
                Ok(list) => {
                    answered = true;
                    self.disk.changed = true;
                    cached.retry = deadline(time, &list);
                    cached.failed = false;
                    if !list.is_empty() || !cached.rows.iter().any(|p| p.end > time) {
                        cached.rows = list;
                    }
                }
                Err(error) if error.contains("HTTP 429") => {
                    busy = true;
                    cached.failed = self.refusals >= 4;
                    cached.retry = time;
                    return false;
                }
                Err(_) => {
                    cached.failed = true;
                    cached.retry = time + 120;
                }
            }
            earliest = earliest.min(cached.retry);
            false
        });
        // One refusal pauses all channel requests, including simultaneous
        // failures. Four rests of 20, 40, 80 and 160 s, then a cooldown.
        if busy && time >= self.rest_until {
            if self.refusals >= 4 {
                self.refusals = 5;
                self.rest_until = time + 120;
            } else {
                self.rest_until = time + (20 << self.refusals);
                self.refusals += 1;
            }
            earliest = earliest.min(self.rest_until);
        } else if answered && !busy && time >= self.rest_until {
            self.refusals = 0;
        }
        while self.cache.len() > MAX_CHANNELS {
            let Some(old) = self
                .cache
                .iter()
                .min_by_key(|(_, s)| s.used)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            self.cache.remove(&old);
        }
        if earliest != i64::MAX {
            ctx.request_repaint_after(Duration::from_secs((earliest - time).max(1) as u64));
        }
    }
    pub fn current<'a>(
        &'a self,
        xml: Option<&'a Guide>,
        it: &Item,
        time: i64,
    ) -> Option<&'a Programme> {
        let rows = self.rows(xml, it);
        let last = rows.partition_point(|p| p.start <= time);
        rows[..last].iter().rev().find(|p| p.end > time)
    }
}

fn read_xml(address: &str, manual: bool, en: bool) -> Result<Guide, String> {
    // Only the explicit local file field can open a path. Never treat a
    // remote playlist's guide declaration as a filesystem path.
    let g = if manual && !address.contains("://") {
        let mut bytes = Vec::new();
        let file = std::fs::File::open(address).map_err(|_| "Fichier XMLTV illisible.")?;
        if !file.metadata().is_ok_and(|m| m.is_file()) {
            return Err("Fichier XMLTV invalide.".into());
        }
        file.take(64 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "Lecture XMLTV interrompue.")?;
        if bytes.len() > 64 * 1024 * 1024 {
            return Err("Guide XMLTV trop volumineux.".into());
        }
        dock_core::parse_xmltv_language(&bytes, en)?
    } else {
        dock_core::load_guide_language(address, en)?
    };
    if g.schedules.is_empty() {
        return Err("Guide sans programmes.".into());
    }
    Ok(g)
}

impl Dock {
    pub(super) fn reload_xml(&mut self, ctx: &Context) {
        let manual = self.epg.manual.is_some();
        let en = self.desk.home.english;
        self.epg.xml_language = en;
        self.epg.xml_error = false;
        let endpoint = self.epg.manual.clone().or_else(|| {
            if matches!(self.source, Some(Source::Playlist(_))) {
                self.catalog.guide_url.clone()
            } else {
                None
            }
        });
        self.schedule = endpoint.map(|url| task(ctx, move || read_xml(url.trim(), manual, en)));
    }
    pub(super) fn poll_guide(&mut self, ctx: &Context) {
        if self.epg.xml_language != self.desk.home.english {
            self.reload_xml(ctx);
        }
        if let Some(result) = finished(&mut self.schedule) {
            match result {
                Ok(g) if !g.schedules.is_empty() => {
                    self.guide = Some(g);
                    self.epg.xml_error = false;
                }
                _ => self.epg.xml_error = true,
            }
        }
        let time = now() as i64;
        self.epg.poll(ctx, time);
        if !self.desk.transient
            && self.desk.store.is_none()
            && matches!(self.source, Some(Source::Xtream { .. }))
            && self
                .desk
                .home
                .sources
                .iter()
                .any(|s| s.id == self.desk.person.active_source)
        {
            self.epg.disk.sync(
                ctx,
                &self.desk.person.active_source,
                &self.catalog,
                &mut self.epg.cache,
                time,
            );
        }
        let current = self
            .session
            .as_ref()
            .map(|s| &s.item)
            .or_else(|| self.selected.and_then(|i| self.catalog.items.get(i)));
        if let Some(it) = current.filter(|it| it.kind == Kind::Live && self.desk.person.permits(it))
        {
            self.epg.request(
                ctx,
                self.source.as_ref(),
                self.guide.as_ref(),
                it,
                &self.catalog.items,
                &self.desk.person,
            );
        }
    }
}

// Used only by the existing isolated --preview renderer, never as a provider fallback.
pub(super) fn sample(catalog: &Catalog) -> Guide {
    let mut guide = Guide::default();
    let base = (now() as i64 / 1800) * 1800;
    for (n, item) in catalog
        .items
        .iter()
        .filter(|it| it.kind == Kind::Live)
        .enumerate()
    {
        let labels = match n % 6 {
            0 => [
                "Le journal",
                "Édition spéciale",
                "Météo",
                "Le grand entretien",
            ],
            1 => [
                "Cinéma, les métiers de l’image",
                "Première séance",
                "Coulisses",
                "La sélection",
            ],
            2 => [
                "À travers les Alpes",
                "Au fil de l’eau",
                "Voyages",
                "La Terre vue du ciel",
            ],
            3 => [
                "Les explorateurs",
                "Planète sciences",
                "L’atelier",
                "Le petit monde",
            ],
            4 => ["Concert du jour", "En studio", "Sessions", "Rencontre"],
            _ => [
                "Le magazine des sports",
                "Tennis en direct",
                "L’affiche",
                "Les résultats",
            ],
        };
        let duration = [1800, 3600, 2700, 1800, 5400, 3600][n % 6];
        let key = n.to_string();
        guide
            .names
            .insert(dock_core::discovery::fold(&item.title), Some(key.clone()));
        guide.schedules.insert(
            key,
            (-8..60)
                .map(|k: i64| {
                    let start = base + k * duration - (n as i64 % 3) * 600;
                    Programme {
                        start,
                        end: start + duration,
                        title: labels[k.rem_euclid(4) as usize].into(),
                        category: item.group.clone(),
                        ..Default::default()
                    }
                })
                .collect(),
        );
    }
    guide
}

#[cfg(test)]
#[path = "../tests/unit/epg.rs"]
mod tests;

// CatalogUISmoke uses two distinct six-channel listings. Keep the final
// channel empty so navigation also exercises the missing programme state.
impl Dock {
    pub(super) fn preview_guide(&mut self, mode: &str) {
        use chrono::{Local, TimeZone};
        let now = Local
            .from_local_datetime(&Local::now().date_naive().and_hms_opt(8, 42, 0).unwrap())
            .earliest()
            .unwrap_or_else(Local::now)
            .timestamp();
        self.epg.preview_time = Some(now);
        self.epg.expanded = matches!(mode, "normal" | "guide-ondemand");
        let requested = matches!(
            mode,
            "guide-ondemand" | "guide-room-neon" | "guide-room-default"
        );
        if mode == "guide-room-neon" {
            self.desk.home.theme = 3;
        }
        let schedules: [&[(&str, i64, i64)]; 5] = [
            &[
                ("Édition spéciale", -45, -10),
                ("Les gardiens du phare", -10, 35),
                ("Météo côtière", 35, 45),
                ("Cinéma d’été · L’œil du crépuscule", 45, 180),
            ],
            &[
                ("Les Enfants du Paradis", -30, 110),
                ("Court-métrage · Le quai", 110, 125),
            ],
            &[
                ("Flash éco", -5, 7),
                ("Journal télévisé", 7, 37),
                ("Débat d’été", 37, 82),
            ],
            &[
                ("Avant-match", -25, -5),
                ("Tournoi d’été — Finale", -5, 130),
            ],
            &[("À l’affiche", -15, 25), ("Théâtre d’aujourd’hui", 25, 125)],
        ];
        let titles = [
            [
                "Le large",
                "Les gardiens du phare",
                "Traversée de nuit",
                "Carnet des îles",
            ],
            [
                "Travelling",
                "Le grand atelier",
                "Première séance",
                "La relève",
            ],
            [
                "Panorama matin",
                "Le journal",
                "Regards croisés",
                "Le grand reportage",
            ],
            ["Avant-match", "En piste", "Chrono", "Retour au stade"],
            [
                "À l’affiche",
                "Sessions acoustiques",
                "Jazz en scène",
                "Ondes de nuit",
            ],
        ];
        let mut guide = Guide::default();
        for (i, it) in self
            .catalog
            .items
            .iter()
            .filter(|it| it.kind == Kind::Live)
            .take(5)
            .enumerate()
        {
            let id = i.to_string();
            let offsets = [-66, -8, 24 + i as i64 * 3, 73 + i as i64, 143];
            let programme = |name: &str, a: i64, b: i64| {
                Programme{
                title:name.into(),start:now+a*60,end:now+b*60,category:it.group.clone(),
                description:if i==0 {"Sur le littoral, une équipe veille sur le phare et accompagne les navires au passage de la marée."} else {"Une émission de démonstration du guide FLUX."}.into(),
            }
            };
            let rows = if requested {
                schedules[i]
                    .iter()
                    .map(|&(name, a, b)| programme(name, a, b))
                    .collect()
            } else {
                titles[i]
                    .iter()
                    .enumerate()
                    .map(|(n, name)| programme(name, offsets[n], offsets[n + 1]))
                    .collect()
            };
            guide
                .names
                .insert(dock_core::discovery::fold(&it.title), Some(id.clone()));
            guide.schedules.insert(id, rows);
        }
        self.guide = Some(guide);
    }
}
