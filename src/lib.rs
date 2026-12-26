//! Shared API for clients that need a catalogue, playback and household profiles.
pub use dock_core as catalog;
pub use dock_playback as playback;
use playback::Library;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Serialize)]
pub struct Profiles {
    active: String,
    entries: BTreeMap<String, Library>,
}

fn empty_library() -> Library {
    Library {
        volume: 75,
        ..Default::default()
    }
}

impl Default for Profiles {
    fn default() -> Self {
        Self::from(empty_library())
    }
}

impl From<Library> for Profiles {
    fn from(library: Library) -> Self {
        Self {
            active: "Principal".into(),
            entries: BTreeMap::from([("Principal".into(), library)]),
        }
    }
}
fn valid(name: &str) -> bool {
    name.chars().count() <= 32
        && !name.is_empty()
        && name == name.trim()
        && !name.chars().any(char::is_control)
}
impl Profiles {
    pub fn current(&self) -> &str {
        &self.active
    }
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }
    pub fn library(&self) -> &Library {
        &self.entries[&self.active]
    }
    pub fn update(&mut self, data: &Library) {
        self.entries.insert(self.active.clone(), data.clone());
    }
    pub fn select(&mut self, name: &str) -> Result<(), &'static str> {
        let name = name.trim();
        if !valid(name) {
            return Err("Choisissez un nom de 1 à 32 caractères.");
        }
        if !self.entries.contains_key(name) && self.entries.len() >= 12 {
            return Err("Limite de douze profils atteinte.");
        }
        self.entries
            .entry(name.to_string())
            .or_insert_with(empty_library);
        self.active = name.to_string();
        Ok(())
    }
    pub fn encode(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(self)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let invalid = "Sauvegarde des profils invalide.";
        #[derive(Deserialize)]
        struct Stored {
            active: String,
            entries: BTreeMap<String, Library>,
        }
        let Stored { active, entries } = serde_json::from_slice(bytes).map_err(|_| invalid)?;
        let p = Self { active, entries };
        if p.entries.len() > 12
            || !p.entries.contains_key(&p.active)
            || p.entries.keys().any(|name| !valid(name))
            || p.entries.values().any(|library| {
                library.volume > 100
                    || !(-3000..=3000).contains(&library.delay_ms)
                    || library
                        .history
                        .values()
                        .any(|b| b.at > b.length || b.length > i64::MAX as u64)
            })
        {
            return Err(invalid);
        }
        Ok(p)
    }
}

impl Profiles {
    pub fn get(&self, name: &str) -> Option<&Library> {
        self.entries.get(name)
    }
    pub fn remove(&mut self, name: &str) -> bool {
        self.active != name && self.entries.remove(name).is_some()
    }
    pub fn rename(&mut self, name: &str) -> Result<(), &'static str> {
        let name = name.trim();
        if !valid(name) || self.entries.contains_key(name) {
            return Err("Nom de profil invalide ou déjà utilisé.");
        }
        let previous = self.entries.remove(&self.active).unwrap();
        self.active = name.to_owned();
        self.entries.insert(self.active.clone(), previous);
        Ok(())
    }
}
