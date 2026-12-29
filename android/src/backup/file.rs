//! Optional Android envelope. The inner library is always validated as portable v1.
//! Only individual, bounded display preferences leave the device, never Settings.
use super::*;
use crate::scene::{studio::Look, ROOMS, THEMES};
use serde::{Deserialize, Serialize};
const ANDROID: &str = "dock-player-android";
const BAD: &str = "Sauvegarde Android invalide ou incompatible.";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct File {
    format: String,
    schema_version: u8,
    library: Value,
    appearance: Vec<Appearance>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Appearance {
    id: String,
    rooms: Vec<usize>,
    visible: bool,
    top: bool,
    side: u8,
    style: u8,
    resume: bool,
    recent: u8,
    theme: u8,
    art: u8,
    selection: u8,
    magnify: u8,
    looks: [Look; 8],
    glass: bool,
    visuals: bool,
    horizontal: bool,
    language: u8,
    autoplay: bool,
    offer_resume: bool,
    private: bool,
}
impl Appearance {
    fn new(index: usize, m: &Member) -> Self {
        let s = &m.settings;
        Self {
            id: format!("tv-{index}"),
            rooms: m.dock.rooms(),
            visible: s.dock_visible,
            top: s.dock_top,
            side: s.dock_side,
            style: s.dock_look,
            resume: s.dock_resume,
            recent: s.dock_recent,
            theme: s.theme,
            art: s.art,
            selection: s.selection,
            magnify: s.magnify,
            looks: s.looks.clone(),
            glass: s.glass,
            visuals: s.visuals,
            horizontal: s.horizontal,
            language: s.language,
            autoplay: s.autoplay,
            offer_resume: s.offer_resume,
            private: s.private,
        }
    }
    fn valid(&self, profile: &Value) -> bool {
        self.id == value(&profile["id"])
            && self.rooms.len() == ROOMS.len()
            && (0..ROOMS.len()).all(|i| self.rooms.contains(&i))
            && self.side <= 2
            && self.style <= 2
            && matches!(self.recent, 0 | 3 | 5 | 8 | 12)
            && usize::from(self.theme) < THEMES.len()
            && self.art <= 28
            && self.selection <= 7
            && self.magnify <= 4
            && self.language <= 2
            && self.looks.iter().all(Look::valid_transfer)
    }
    fn apply(&self, m: &mut Member) {
        let s = &mut m.settings;
        m.dock.order.clone_from(&self.rooms);
        s.dock_visible = self.visible;
        s.dock_top = self.top;
        s.dock_side = self.side;
        s.dock_look = self.style;
        s.dock_resume = self.resume;
        s.dock_recent = self.recent;
        s.theme = self.theme;
        s.art = self.art;
        s.selection = self.selection;
        s.magnify = self.magnify;
        s.looks.clone_from(&self.looks);
        s.glass = self.glass;
        s.visuals = self.visuals;
        s.horizontal = self.horizontal;
        s.language = self.language;
        s.autoplay = self.autoplay;
        s.offer_resume = self.offer_resume;
        s.private = self.private;
    }
}
pub fn drive_file(
    house: &House,
    source: &Source,
    catalog: &Catalog,
    now: u64,
) -> Result<String, String> {
    let raw = export(house, source, catalog, now)?;
    let data = File {
        format: ANDROID.into(),
        schema_version: 1,
        library: serde_json::from_str(&raw).map_err(|_| BAD)?,
        appearance: std::iter::once(&house.current)
            .chain(&house.others)
            .enumerate()
            .map(|(i, m)| Appearance::new(i, m))
            .collect(),
    };
    let bytes = serde_json::to_string(&data).map_err(|_| BAD)?;
    Preview::parse(bytes.as_bytes())?;
    Ok(bytes)
}
pub struct Preview {
    pub library: Value,
    appearance: Vec<Appearance>,
}
impl Preview {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > wire::LIMIT {
            return Err("Sauvegarde supérieure à 2 Mio.".into());
        }
        let raw: Value = serde_json::from_slice(bytes).map_err(|_| BAD)?;
        if raw["format"] != ANDROID {
            return Ok(Self {
                library: wire::preview(bytes)?,
                appearance: vec![],
            });
        }
        let data: File = serde_json::from_slice(bytes).map_err(|_| BAD)?;
        // Nested Look is intentionally permissive in local storage, strict on interchange.
        if data.schema_version != 1 || serde_json::to_value(&data).map_err(|_| BAD)? != raw {
            return Err(BAD.into());
        }
        let library = wire::preview(&serde_json::to_vec(&data.library).map_err(|_| BAD)?)?;
        let profiles = list(&library["profiles"]);
        if profiles.len() != data.appearance.len()
            || !data
                .appearance
                .iter()
                .zip(profiles)
                .all(|(a, p)| a.valid(p))
        {
            return Err(BAD.into());
        }
        Ok(Self {
            library,
            appearance: data.appearance,
        })
    }
    pub fn summaries(&self) -> Vec<(String, usize, usize, usize)> {
        list(&self.library["profiles"])
            .iter()
            .map(|p| {
                let state = &p["portableState"];
                let rows = list(&state["favoriteLists"]);
                let favorites = rows
                    .iter()
                    .filter(|r| r["isDefault"] == true)
                    .map(|r| list(&r["itemIDs"]).len())
                    .sum();
                let folders = rows.iter().filter(|r| r["isDefault"] != true).count()
                    + list(&p["collections"]).len()
                    + list(&state["dockSections"]).len();
                let progress = list(&state["history"])
                    .iter()
                    .filter(|r| {
                        r["resumeAt"].as_f64().unwrap_or_default() > 0.
                            || (r["completed"] != true
                                && r["seconds"].as_f64().unwrap_or_default() > 0.)
                    })
                    .count();
                (value(&p["name"]).to_string(), favorites, folders, progress)
            })
            .collect()
    }
    pub fn add(
        &self,
        house: &mut House,
        src: &Source,
        c: &Catalog,
        alias: &str,
    ) -> Result<usize, String> {
        let start = house.others.len();
        let n = append(house, src, c, &self.library, alias)?;
        for (profile, appearance) in house.others[start..].iter_mut().zip(&self.appearance) {
            appearance.apply(profile)
        }
        for i in start..house.others.len() {
            let name = &house.others[i].name;
            let mut unique = name.clone();
            let mut version = 2;
            while std::iter::once(&house.current)
                .chain(&house.others[..i])
                .any(|m| m.name.to_lowercase() == unique.to_lowercase())
            {
                unique = format!("{} ({version})", name.chars().take(24).collect::<String>());
                version += 1;
            }
            house.others[i].name = unique;
        }
        Ok(n)
    }
}
