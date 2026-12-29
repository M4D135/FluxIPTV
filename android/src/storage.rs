//! Only a user-granted document tree and its display preferences are local.
//! Never cache a NAS index, raw files, a password or a storage grant in backups.
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Origin {
    Local,
    Usb,
    Network,
}
impl Origin {
    pub fn label(self) -> &'static str {
        match self {
            Self::Local => "Sur cet appareil",
            Self::Usb => "Disque USB",
            Self::Network => "Réseau local",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Class {
    Movies,
    Series,
    Videos,
}
impl Class {
    pub const ALL: [Self; 3] = [Self::Movies, Self::Series, Self::Videos];
    pub fn label(self) -> &'static str {
        match self {
            Self::Movies => "Films",
            Self::Series => "Séries",
            Self::Videos => "Vidéos personnelles",
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Location {
    pub tree: String,
    pub title: String,
    pub origin: Origin,
    pub class: Class,
    pub recursive: bool,
}
impl Location {
    pub fn attach(&self, roots: &mut Vec<Self>) -> Result<usize, String> {
        if !self.tree.starts_with("content://")
            || self.tree.len() > 8192
            || self.title.is_empty()
            || self.title.chars().count() > 120
        {
            return Err("Dossier invalide.".into());
        }
        if let Some(i) = roots.iter().position(|v| v.tree == self.tree) {
            roots[i] = self.clone();
            Ok(i)
        } else if roots.len() < 32 {
            roots.push(self.clone());
            Ok(roots.len() - 1)
        } else {
            Err("Retirez un dossier avant d’en ajouter un autre.".into())
        }
    }
}
pub struct Video {
    pub title: String,
    pub uri: String,
    pub nested: bool,
}
pub struct Scan {
    pub root: Location,
    pub videos: Vec<Video>,
}
impl Scan {
    pub fn visible(&self) -> impl Iterator<Item = (usize, &Video)> {
        self.videos
            .iter()
            .enumerate()
            .filter(|(_, v)| self.root.recursive || !v.nested)
    }
}
pub fn video(mime: &str, name: &str) -> bool {
    mime.starts_with("video/")
        || name.rsplit_once('.').is_some_and(|(_, v)| {
            matches!(
                v.to_ascii_lowercase().as_str(),
                "mp4"
                    | "m4v"
                    | "mkv"
                    | "avi"
                    | "mov"
                    | "ts"
                    | "m2ts"
                    | "webm"
                    | "mpeg"
                    | "mpg"
                    | "flv"
                    | "wmv"
                    | "3gp"
                    | "ogv"
            )
        })
}
#[cfg(test)]
#[path = "../tests/unit/storage.rs"]
mod tests;
