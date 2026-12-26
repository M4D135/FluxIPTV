//! Optional, disposable catalogue in the tvOS cache directory. A catalogue
//! includes stream addresses. Seal before writing even a temporary file.
//! Key material belongs to the source entry in Keychain, never to defaults.
use dock_core::{Catalog, Source};
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use ring::{
    aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM},
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

const MAX_DISK: usize = 32 << 20;
const MAX_PLAIN: usize = 192 << 20;
const DAY: i64 = 86_400;
const PREFIX: &[u8] = b"DTV1";
pub type Secret = [u8; 32];

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Frequency {
    Launch,
    #[default]
    Daily,
    ThreeDays,
    Manual,
}
impl Frequency {
    pub fn next(self) -> Self {
        match self {
            Self::Launch => Self::Daily,
            Self::Daily => Self::ThreeDays,
            Self::ThreeDays => Self::Manual,
            Self::Manual => Self::Launch,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Launch => "À chaque démarrage",
            Self::Daily => "Tous les jours",
            Self::ThreeDays => "Tous les trois jours",
            Self::Manual => "Sur demande",
        }
    }
    pub fn due(self, saved: i64, now: i64, launch: bool) -> bool {
        if saved <= 0 || saved > now {
            return true;
        }
        match self {
            Self::Launch => launch,
            Self::Daily => now - saved >= DAY,
            Self::ThreeDays => now - saved >= 3 * DAY,
            Self::Manual => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Provider,
    Kept,
    Offline,
}
pub struct List {
    pub catalog: Catalog,
    pub saved: i64,
    pub origin: Origin,
}
pub fn load(
    cache: Option<&Cache>,
    frequency: Frequency,
    force: bool,
    now: i64,
    fetch: impl FnOnce() -> Result<Catalog, String>,
) -> Result<List, String> {
    let mut previous = if force {
        None
    } else {
        cache.and_then(Cache::read)
    };
    if previous
        .as_ref()
        .is_some_and(|v| !frequency.due(v.saved, now, true))
    {
        return Ok(previous.take().unwrap());
    }
    let fresh = fetch().and_then(|c| {
        if c.items.is_empty() {
            Err("Liste vide.".to_string())
        } else {
            Ok(c)
        }
    });
    match fresh {
        Ok(catalog) => Ok(List {
            catalog,
            saved: now,
            origin: Origin::Provider,
        }),
        Err(e) => {
            let mut list = previous
                .or_else(|| {
                    if force {
                        cache.and_then(Cache::read)
                    } else {
                        None
                    }
                })
                .ok_or(e)?;
            list.origin = Origin::Offline;
            Ok(list)
        }
    }
}
pub fn key() -> Option<Secret> {
    let mut secret = [0; 32];
    SystemRandom::new().fill(&mut secret).ok()?;
    Some(secret)
}

pub struct Cache {
    path: PathBuf,
    binding: String,
    key: LessSafeKey,
}
/// The worker writes a private stage file. Only the UI can publish it,
/// after verifying that the source has not been removed or replaced.
pub struct Staged {
    stage: PathBuf,
    destination: PathBuf,
}
impl Staged {
    pub fn commit(self) -> io::Result<()> {
        fs::rename(&self.stage, &self.destination)
    }
}
impl Drop for Staged {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.stage);
    }
}
struct Capped<W> {
    writer: W,
    remaining: usize,
}
impl<W: Write> Write for Capped<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() > self.remaining {
            return Err(io::Error::other("Liste trop volumineuse."));
        }
        let n = self.writer.write(bytes)?;
        self.remaining -= n;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.writer.flush()
    }
}
impl Cache {
    pub fn new(folder: &Path, source: &Source, secret: &Secret) -> Option<Self> {
        let binding = super::prior_namespace(source)?;
        let path = folder.join(format!("{}.dtv", source.id()));
        let key = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, secret).ok()?);
        Some(Self { path, binding, key })
    }
    pub fn remove(&self) {
        let _ = fs::remove_file(&self.path);
    }
    pub fn stage(&self, catalog: &Catalog, saved: i64) -> Option<Staged> {
        if catalog.items.is_empty() || saved <= 0 {
            return None;
        }
        let mut nonce = [0u8; 12];
        SystemRandom::new().fill(&mut nonce).ok()?;
        let capped = Capped {
            writer: Vec::new(),
            remaining: MAX_DISK - 32,
        };
        let zipped = GzEncoder::new(capped, Compression::fast());
        let mut plain = Capped {
            writer: zipped,
            remaining: MAX_PLAIN,
        };
        serde_json::to_writer(&mut plain, &(saved, catalog)).ok()?;
        let mut bytes = plain.writer.finish().ok()?.writer;
        self.key
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(self.binding.as_bytes()),
                &mut bytes,
            )
            .ok()?;
        fs::create_dir_all(self.path.parent()?).ok()?;
        let stage = self.path.with_extension(format!(
            "{:024x}.part",
            u128::from_be_bytes({
                let mut id = [0; 16];
                id[4..].copy_from_slice(&nonce);
                id
            })
        ));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&stage)
            .ok()?;
        let staged = Staged {
            stage,
            destination: self.path.clone(),
        };
        file.write_all(PREFIX).ok()?;
        file.write_all(&nonce).ok()?;
        file.write_all(&bytes).ok()?;
        file.sync_all().ok()?;
        Some(staged)
    }
    fn read(&self) -> Option<List> {
        let mut file = File::open(&self.path).ok()?;
        let len = usize::try_from(file.metadata().ok()?.len()).ok()?;
        if !(33..=MAX_DISK).contains(&len) {
            return None;
        }
        let mut header = [0; 16];
        file.read_exact(&mut header).ok()?;
        if &header[..4] != PREFIX {
            return None;
        }
        let mut bytes = vec![0; len - 16];
        file.read_exact(&mut bytes).ok()?;
        let zipped = self
            .key
            .open_in_place(
                Nonce::try_assume_unique_for_key(&header[4..]).ok()?,
                Aad::from(self.binding.as_bytes()),
                &mut bytes,
            )
            .ok()?;
        let reader = GzDecoder::new(&*zipped).take((MAX_PLAIN + 1) as u64);
        let (saved, catalog): (i64, Catalog) =
            serde_json::from_reader(io::BufReader::new(reader)).ok()?;
        if saved <= 0 || catalog.items.is_empty() {
            return None;
        }
        Some(List {
            catalog,
            saved,
            origin: Origin::Kept,
        })
    }
}
#[cfg(test)]
#[path = "../tests/unit/catalog_cache.rs"]
mod tests;
