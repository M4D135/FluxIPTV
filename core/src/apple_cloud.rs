//! Optional, explicit iCloud copy. Only a signed build with the common KVS
//! entitlement may touch the store. A successful call means queued locally.
use crate::portable;
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};

const CAP: usize = 900 * 1024;
const INVALID: &str = "Copie iCloud absente ou invalide.";
const BIG: &str = "Copie trop volumineuse pour iCloud. Utilisez le transfert local.";
pub const UNAVAILABLE: &str =
    "iCloud indisponible avec cette signature. La sauvegarde locale reste disponible.";
#[cfg(any(target_os = "macos", target_os = "tvos"))]
const KEY: &str = "dock.library.v1";

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Appearance {
    pub edge: usize,
    pub recent: bool,
    pub autoplay: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Payload {
    version: u8,
    appearance: Appearance,
    library: serde_json::Value,
}
fn pack(bytes: &[u8], appearance: Appearance) -> Result<Vec<u8>, String> {
    let library = portable::preview(bytes)?;
    if appearance.edge > 4 {
        return Err(INVALID.into());
    }
    let mut enc = GzEncoder::new(Vec::new(), Compression::fast());
    let json = serde_json::to_vec(&Payload {
        version: 1,
        appearance,
        library,
    })
    .map_err(|_| INVALID)?;
    if json.len() > portable::LIMIT + 512 {
        return Err(BIG.into());
    }
    enc.write_all(&json).map_err(|_| INVALID)?;
    let blob = enc.finish().map_err(|_| INVALID)?;
    if blob.len() > CAP {
        return Err(BIG.into());
    }
    Ok(blob)
}
fn unpack(blob: &[u8]) -> Result<(Vec<u8>, Appearance), String> {
    if blob.len() > CAP {
        return Err(BIG.into());
    }
    let mut buf = Vec::new();
    GzDecoder::new(blob)
        .take(portable::LIMIT as u64 + 513)
        .read_to_end(&mut buf)
        .map_err(|_| INVALID)?;
    if buf.len() > portable::LIMIT + 512 {
        return Err(BIG.into());
    }
    let data: Payload = serde_json::from_slice(&buf).map_err(|_| INVALID)?;
    if data.version != 1 || data.appearance.edge > 4 {
        return Err(INVALID.into());
    }
    let bytes = serde_json::to_vec(&data.library).map_err(|_| INVALID)?;
    portable::preview(&bytes)?;
    Ok((bytes, data.appearance))
}

pub fn enabled() -> bool {
    option_env!("DOCK_SIGNED_ICLOUD_KVS") == Some("1")
        && cfg!(any(target_os = "macos", target_os = "tvos"))
}
#[cfg(any(target_os = "macos", target_os = "tvos"))]
mod apple {
    use super::*;
    use objc2_foundation::{NSData, NSFileManager, NSString, NSUbiquitousKeyValueStore as Store};
    fn connected() -> Result<(), String> {
        if !enabled() {
            return Err(UNAVAILABLE.into());
        }
        if NSFileManager::defaultManager()
            .ubiquityIdentityToken()
            .is_none()
        {
            return Err("Connectez cet appareil à iCloud.".into());
        }
        Ok(())
    }
    pub fn save(bytes: &[u8], appearance: Appearance) -> Result<(), String> {
        connected()?;
        let data = pack(bytes, appearance)?;
        let store = Store::defaultStore();
        store.setData_forKey(Some(&NSData::with_bytes(&data)), &NSString::from_str(KEY));
        if !store.synchronize() {
            return Err("Synchronisation iCloud en attente. Réessayez plus tard.".into());
        }
        Ok(())
    }
    pub fn read() -> Result<(Vec<u8>, Appearance), String> {
        connected()?;
        let store = Store::defaultStore();
        if !store.synchronize() {
            return Err("iCloud indisponible pour le moment.".into());
        }
        let data = store.dataForKey(&NSString::from_str(KEY)).ok_or(INVALID)?;
        if data.len() > CAP {
            return Err(BIG.into());
        }
        unpack(&data.to_vec())
    }
}
#[cfg(any(target_os = "macos", target_os = "tvos"))]
pub use apple::{read, save};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_credentials_unrecognised_versions_and_unbounded_input() {
        let a = Appearance {
            edge: 2,
            recent: true,
            autoplay: false,
        };
        let sample = serde_json::json!({"format":portable::FORMAT,"schemaVersion":1,"exportedAt":"2026-12-29T13:05:00Z","profiles":[portable::empty_profile("p","Famille")]});
        let raw = serde_json::to_vec(&sample).unwrap();
        let blob = pack(&raw, a).unwrap();
        let (bytes, seen) = unpack(&blob).unwrap();
        assert_eq!(seen, a);
        assert_eq!(portable::preview(&bytes).unwrap(), sample);
        assert!(pack(br#"{"password":"sample"}"#, a).is_err());
        assert!(unpack(&vec![0; CAP + 1]).is_err());
        assert!(unpack(b"invalid").is_err());
        let mut gz = GzEncoder::new(Vec::new(), Compression::fast());
        gz.write_all(&vec![b' '; portable::LIMIT + 514]).unwrap();
        assert_eq!(unpack(&gz.finish().unwrap()).unwrap_err(), BIG);
    }
}
