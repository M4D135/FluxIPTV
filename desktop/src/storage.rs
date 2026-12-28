use super::*;
use ring::{
    aead::{self, Aad, LessSafeKey, Nonce, UnboundKey},
    rand::{SecureRandom, SystemRandom},
};
#[cfg(target_os = "macos")]
use security_framework::passwords as keychain;
use std::io::Read;
const VAULT: &str = "fr.estrasse.flux.mac.rust.sources";
const LIMIT: u64 = 384 * 1024 * 1024;
const INVALID: &str = "Catalogue hors ligne endommagé ou inaccessible.";
const UNAVAILABLE: &str = "Le coffre de cet appareil n’est pas disponible.";
pub fn replace(file: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(tmp, file)
}
fn cipher(key: &[u8]) -> Result<LessSafeKey, String> {
    Ok(LessSafeKey::new(
        UnboundKey::new(&aead::AES_256_GCM, key).map_err(|_| INVALID)?,
    ))
}
fn seal(c: &impl serde::Serialize, id: &str, key: &[u8]) -> Result<Vec<u8>, String> {
    let mut compressed = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
    serde_json::to_writer(&mut compressed, c).map_err(|_| INVALID)?;
    let mut body = compressed.finish().map_err(|_| INVALID)?;
    let mut nonce = [0; 12];
    SystemRandom::new()
        .fill(&mut nonce)
        .map_err(|_| UNAVAILABLE)?;
    cipher(key)?
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(id.as_bytes()),
            &mut body,
        )
        .map_err(|_| INVALID)?;
    body.extend(nonce);
    Ok(body)
}
fn open(bytes: Vec<u8>, id: &str, key: &[u8]) -> Result<Catalog, String> {
    unseal(bytes, id, key, LIMIT)
}
fn unseal<T: serde::de::DeserializeOwned>(
    mut bytes: Vec<u8>,
    id: &str,
    key: &[u8],
    limit: u64,
) -> Result<T, String> {
    let split = bytes.len().checked_sub(12).ok_or(INVALID)?;
    let (body, nonce) = bytes.split_at_mut(split);
    let plain = cipher(key)?
        .open_in_place(
            Nonce::try_assume_unique_for_key(nonce).map_err(|_| INVALID)?,
            Aad::from(id.as_bytes()),
            body,
        )
        .map_err(|_| INVALID)?;
    let gz = flate2::read::GzDecoder::new(&*plain);
    serde_json::from_reader(gz.take(limit)).map_err(|_| INVALID.into())
}
fn location(id: &str) -> Result<PathBuf, String> {
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(INVALID.into());
    }
    Ok(root().join(format!("list-{id}.bin")))
}
#[cfg(target_os = "macos")]
mod vault {
    use super::*;
    pub(super) fn read(id: &str) -> Result<Vec<u8>, String> {
        keychain::get_generic_password(VAULT, id).map_err(|_| UNAVAILABLE.into())
    }
    pub(super) fn write(id: &str, data: &[u8]) -> Result<(), String> {
        keychain::set_generic_password(VAULT, id, data).map_err(|_| UNAVAILABLE.into())
    }
    pub(super) fn remove(id: &str) -> Result<(), String> {
        match keychain::delete_generic_password(VAULT, id) {
            Err(e) if e.code() != -25300 => Err(UNAVAILABLE.into()),
            _ => Ok(()),
        }
    }
}
#[cfg(windows)]
#[path = "storage/windows.rs"]
mod vault;
#[cfg(target_os = "linux")]
#[path = "storage/linux.rs"]
mod vault;
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod vault {
    use super::*;
    pub(super) fn read(_id: &str) -> Result<Vec<u8>, String> {
        Err(UNAVAILABLE.into())
    }
    pub(super) fn write(_id: &str, _buf: &[u8]) -> Result<(), String> {
        Err(UNAVAILABLE.into())
    }
    pub(super) fn remove(_id: &str) -> Result<(), String> {
        Err(UNAVAILABLE.into())
    }
}
fn unlock(id: &str) -> Result<(Source, [u8; 32]), String> {
    location(id)?;
    let data = vault::read(id)?;
    let record: (Source, [u8; 32]) = serde_json::from_slice(&data).map_err(|_| INVALID)?;
    if record.0.id() != id {
        return Err(INVALID.into());
    }
    Ok(record)
}
pub fn save(s: &Source, c: &Catalog) -> Result<(), String> {
    let id = s.id();
    let mut key = [0; 32];
    SystemRandom::new()
        .fill(&mut key)
        .map_err(|_| UNAVAILABLE)?;
    let bytes = seal(c, &id, &key)?;
    let file = location(&id)?;
    let pending = file.with_extension("pending");
    replace(&pending, &bytes).map_err(|_| INVALID)?;
    if let Err(e) = vault::write(&id, &serde_json::to_vec(&(s, key)).map_err(|_| INVALID)?) {
        let _ = std::fs::remove_file(pending);
        return Err(e);
    }
    std::fs::rename(pending, file).map_err(|_| INVALID.into())
}
// A list refresh leaves the vault and the offline guide untouched.
pub fn update(s: &Source, c: &Catalog) -> Result<(), String> {
    let id = s.id();
    let file = location(&id)?;
    let (_, key) = unlock(&id)?;
    let bytes = seal(c, &id, &key)?;
    if c.items.is_empty() || bytes.len() as u64 > LIMIT {
        return Err(INVALID.into());
    }
    replace(&file, &bytes).map_err(|_| INVALID)?;
    let _ = std::fs::remove_file(file.with_extension("pending"));
    Ok(())
}
type Cached = (Catalog, u64);
fn cached(id: &str) -> Result<(Source, Option<Cached>), String> {
    let file = location(id)?;
    let (source, key) = unlock(id)?;
    if source.id() != id {
        return Err(INVALID.into());
    }
    // If the process ended between keychain update and rename, only the
    // pending file authenticates with the current key.
    let pending = file.with_extension("pending");
    let cached = [file, pending]
        .into_iter()
        .find_map(|path| {
            let mut bytes = Vec::new();
            let file = std::fs::File::open(path).ok()?;
            let modified = file
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            file.take(LIMIT).read_to_end(&mut bytes).ok()?;
            let cat = open(bytes, id, &key).ok().filter(|c| !c.items.is_empty())?;
            Some((cat, modified))
        });
    Ok((source, cached))
}
pub fn offline(id: &str) -> Result<(Source, Catalog), String> {
    let (s, c) = cached(id)?;
    Ok((
        s,
        c.ok_or("Catalogue hors ligne indisponible. Actualisez la source puis réessayez.")?
            .0,
    ))
}
pub fn load(id: &str) -> Result<(Source, Catalog, Option<u64>), String> {
    let (s, c) = cached(id)?;
    let cat = match c {
        Some((c, date)) => return Ok((s, c, Some(date))),
        None => crate::media::selected(&s).unwrap_or_else(|| dock_core::load(&s))?,
    };
    Ok((s, cat, None))
}
// A guide can be discarded independently of the offline catalogue. The
// record uses the same vault key with a distinct authenticated purpose.
static GUIDE_IO: std::sync::Mutex<()> = std::sync::Mutex::new(());
pub(super) struct GuideFile {
    id: String,
    key: [u8; 32],
    path: PathBuf,
}
impl GuideFile {
    pub fn unlock_for(id: String) -> Result<Self, String> {
        let (_, key) = unlock(&id)?;
        let path = location(&id)?.with_extension("epg");
        Ok(Self {
            id: format!("guide-v1:{id}"),
            key,
            path,
        })
    }
    pub fn read<T: serde::de::DeserializeOwned + Default>(&self) -> T {
        let read = || {
            let mut bytes = Vec::new();
            std::fs::File::open(&self.path)
                .ok()?
                .take(8 * 1024 * 1024)
                .read_to_end(&mut bytes)
                .ok()?;
            unseal(bytes, &self.id, &self.key, 32 * 1024 * 1024).ok()
        };
        read().unwrap_or_default()
    }
    pub fn write(&self, data: &impl serde::Serialize) -> Result<(), String> {
        let bytes = seal(data, &self.id, &self.key)?;
        let _guard = GUIDE_IO.lock().map_err(|_| INVALID)?;
        if bytes.len() > 8 * 1024 * 1024 || !self.path.with_extension("bin").is_file() {
            return Err(INVALID.into());
        }
        let tmp = self.path.with_extension("epg.new");
        std::fs::write(&tmp, bytes)
            .and_then(|_| std::fs::rename(&tmp, &self.path))
            .map_err(|_| INVALID.into())
    }
}
pub fn forget(id: &str) -> Result<(), String> {
    let path = location(id)?;
    vault::remove(id)?;
    let _guard = GUIDE_IO.lock().map_err(|_| INVALID)?;
    for p in [
        path.with_extension("pending"),
        path.with_extension("epg"),
        path.with_extension("epg.new"),
        path,
    ] {
        if let Err(e) = std::fs::remove_file(p) {
            if e.kind() != std::io::ErrorKind::NotFound {
                return Err(INVALID.into());
            }
        }
    }
    Ok(())
}
pub fn edit(id: &str) -> Result<Source, String> {
    unlock(id).map(|p| p.0)
}

#[cfg(test)]
#[path = "../tests/unit/storage.rs"]
mod tests;

pub fn household() -> Result<(Profiles, personal::Home), &'static str> {
    let file = root().join("household.json");
    let err = "Profils locaux illisibles.";
    match std::fs::read(file) {
        Ok(b) => {
            let (profiles, home): (serde_json::Value, personal::Home) =
                serde_json::from_slice(&b).map_err(|_| err)?;
            let p = Profiles::decode(&serde_json::to_vec(&profiles).map_err(|_| err)?)?;
            if !p.names().all(|n| home.people.contains_key(n))
                || home.lock.is_none() && home.people.values().any(|v| v.child)
            {
                return Err(err);
            }
            Ok((p, home))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let p = match std::fs::read(root().join("profiles.json")) {
                Ok(raw) => Profiles::decode(&raw)?,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    std::fs::read(root().join("library.json"))
                        .ok()
                        .and_then(|b| serde_json::from_slice::<Library>(&b).ok())
                        .map(Profiles::from)
                        .unwrap_or_default()
                }
                _ => return Err(err),
            };
            let mut home = personal::Home::default();
            for name in p.names() {
                home.people.insert(name.into(), personal::Person::default());
            }
            Ok((p, home))
        }
        _ => Err(err),
    }
}
pub fn persist(p: &Profiles, h: &personal::Home) -> std::io::Result<()> {
    replace(
        &root().join("household.json"),
        &serde_json::to_vec(&(p, h))?,
    )
}

const TMDB_SLOT: &str = "tmdb-v3";
pub use dock_core::online::valid_tmdb;
pub fn read_tmdb() -> Option<String> {
    let s = String::from_utf8(vault::read(TMDB_SLOT).ok()?).ok()?;
    valid_tmdb(s.trim()).then(|| s.trim().into())
}
pub fn save_tmdb(value: Option<&str>) -> Result<(), String> {
    match value {
        Some(s) if valid_tmdb(s.trim()) => vault::write(TMDB_SLOT, s.trim().as_bytes()),
        Some(_) => Err("Format de clé TMDB incorrect.".into()),
        None => vault::remove(TMDB_SLOT),
    }
}
