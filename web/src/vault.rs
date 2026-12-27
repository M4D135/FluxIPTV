//! Optional local cache using the browser's non-exportable keys and IndexedDB.
//! Chunks are authenticated in order and the full batch is committed atomically.
use crate::{model::scope, window};
use dock_core::{Catalog, Source};
use js_sys::{Array, Object, Reflect, Uint8Array};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::rc::Rc;
use subtle::ConstantTimeEq;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{CryptoKey, Event, EventTarget, IdbDatabase, IdbTransactionMode};

pub const UNAVAILABLE: &str = "Le stockage privé de ce navigateur est indisponible.";
const SAVED: &str = "catalogues";
const CHUNK: usize = 4000;
const CAP: usize = 64 * 1024 * 1024;
type Result<T> = std::result::Result<T, JsValue>;

fn get(o: &JsValue, k: &str) -> Result<JsValue> {
    Reflect::get(o, &k.into())
}
fn set(o: &JsValue, k: &str, v: &JsValue) -> Result<()> {
    if !Reflect::set(o, &k.into(), v)? {
        return Err(UNAVAILABLE.into());
    }
    Ok(())
}
fn options(name: &str) -> Result<Object> {
    let obj = Object::new();
    set(&obj, "name", &name.into())?;
    Ok(obj)
}
pub fn random<const N: usize>() -> Result<[u8; N]> {
    let mut v = [0u8; N];
    window().crypto()?.get_random_values_with_u8_array(&mut v)?;
    Ok(v)
}
pub fn uid() -> String {
    match random::<16>() {
        Ok(bytes) => format!("w{:032x}", u128::from_be_bytes(bytes)),
        Err(_) => format!("w{}", js_sys::Date::now() as u64),
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    salt: [u8; 16],
    hash: [u8; 32],
    pub failures: u32,
    pub blocked_until: i64,
}
impl Pin {
    async fn derive(code: &str, salt: &[u8; 16]) -> Result<[u8; 32]> {
        if !(4..=12).contains(&code.len()) || !code.bytes().all(|b| b.is_ascii_digit()) {
            return Err("Code invalide".into());
        }
        let api = window().crypto()?.subtle();
        let bytes = Uint8Array::from(code.as_bytes());
        let key = JsFuture::from(api.import_key_with_str(
            "raw",
            &bytes,
            "PBKDF2",
            false,
            &Array::of1(&"deriveBits".into()),
        )?)
        .await?
        .dyn_into::<CryptoKey>()?;
        let algo = options("PBKDF2")?;
        set(&algo, "salt", &Uint8Array::from(&salt[..]))?;
        set(&algo, "hash", &"SHA-256".into())?;
        set(&algo, "iterations", &210000u32.into())?;
        let result = JsFuture::from(api.derive_bits_with_object(&algo, &key, 256)?).await?;
        Uint8Array::new(&result)
            .to_vec()
            .try_into()
            .map_err(|_| UNAVAILABLE.into())
    }
    pub async fn make(code: &str) -> Result<Self> {
        let salt = random()?;
        Ok(Self {
            salt,
            hash: Self::derive(code, &salt).await?,
            failures: 0,
            blocked_until: 0,
        })
    }
    pub async fn check(&mut self, code: &str, now: i64) -> bool {
        if self.blocked_until > now {
            return false;
        }
        let ok = Self::derive(code, &self.salt)
            .await
            .is_ok_and(|hash| bool::from(hash.ct_eq(&self.hash)));
        if ok {
            self.failures = 0;
            self.blocked_until = 0
        } else {
            self.failures = self.failures.saturating_add(1);
            if self.failures >= 5 {
                self.blocked_until = now + 30000;
            }
        }
        ok
    }
}

async fn wait(target: &EventTarget, ok: &str) -> Result<()> {
    let (send, recv) = futures_channel::oneshot::channel();
    let once = Rc::new(RefCell::new(Some(send)));
    let callbacks = [ok, "error", "abort"].map(|evt| {
        let once = once.clone();
        let success = evt == ok;
        let f = Closure::<dyn FnMut(Event)>::new(move |_| {
            if let Some(send) = once.borrow_mut().take() {
                let _ = send.send(success);
            }
        });
        (evt, f)
    });
    for (evt, f) in &callbacks {
        target.add_event_listener_with_callback(evt, f.as_ref().unchecked_ref())?;
    }
    let passed = recv.await.unwrap_or(false);
    for (evt, f) in callbacks {
        let _ = target.remove_event_listener_with_callback(evt, f.as_ref().unchecked_ref());
    }
    if passed {
        Ok(())
    } else {
        Err(UNAVAILABLE.into())
    }
}
async fn database() -> Result<IdbDatabase> {
    let db = window().indexed_db()?.ok_or(UNAVAILABLE)?;
    let req = db.open_with_u32("dock.rust.private.v1", 1)?;
    let u = req.clone();
    let create = Closure::<dyn FnMut(Event)>::new(move |_| {
        if let Ok(v) = u.result() {
            if let Ok(db) = v.dyn_into::<IdbDatabase>() {
                let _ = db.create_object_store(SAVED);
            }
        }
    });
    req.set_onupgradeneeded(Some(create.as_ref().unchecked_ref()));
    let result = wait(&req, "success").await;
    req.set_onupgradeneeded(None);
    result?;
    req.result()?.dyn_into()
}
async fn entry(slot: &str, value: Option<JsValue>) -> Result<JsValue> {
    let db = database().await?;
    let tx = db.transaction_with_str_and_mode(
        SAVED,
        if value.is_some() {
            IdbTransactionMode::Readwrite
        } else {
            IdbTransactionMode::Readonly
        },
    )?;
    let bucket = tx.object_store(SAVED)?;
    let id = slot.into();
    let req = match value {
        None => bucket.get(&id)?,
        Some(v) if v.is_null() => bucket.delete(&id)?,
        Some(v) => bucket.put_with_key(&v, &id)?,
    };
    let outcome = wait(&tx, "complete").await;
    db.close();
    outcome?;
    req.result()
}
pub async fn forget(slot: &str) -> Result<()> {
    entry(slot, Some(JsValue::NULL)).await?;
    Ok(())
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Header {
    pub source: Source,
    pub alias: String,
    pub guide: Option<String>,
    pub saved_at: f64,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub ts: bool,
    #[serde(default)]
    pub partial: bool,
}
impl Header {
    pub fn new(source: Source, guide: Option<String>) -> Self {
        Self {
            alias: scope(&source),
            source,
            guide,
            saved_at: js_sys::Date::now(),
            label: String::new(),
            ts: false,
            partial: false,
        }
    }
}
fn params(slot: &str, index: usize, count: usize, iv: &JsValue) -> Result<Object> {
    let algo = options("AES-GCM")?;
    set(&algo, "iv", iv)?;
    set(
        &algo,
        "additionalData",
        &Uint8Array::from(format!("v1:{slot}:{index}/{count}").as_bytes()),
    )?;
    Ok(algo)
}
pub async fn save(
    slot: &str,
    head: &Header,
    catalog: &Catalog,
    current: impl Fn() -> bool,
) -> Result<()> {
    let crypto = window().crypto()?.subtle();
    let aes = options("AES-GCM")?;
    set(&aes, "length", &256u32.into())?;
    let key = JsFuture::from(crypto.generate_key_with_object(
        &aes,
        false,
        &Array::of2(&"encrypt".into(), &"decrypt".into()),
    )?)
    .await?
    .dyn_into::<CryptoKey>()?;
    let record = Object::new();
    set(&record, "key", &key)?;
    let parts = Array::new();
    let count = catalog.items.len().div_ceil(CHUNK) + 1;
    let mut size = 0;
    for i in 0..count {
        if !current() {
            return Err("Annulé".into());
        }
        let bytes = if i == 0 {
            serde_json::to_vec(head)
        } else {
            serde_json::to_vec(
                &catalog.items[(i - 1) * CHUNK..(i * CHUNK).min(catalog.items.len())],
            )
        }
        .map_err(|_| UNAVAILABLE)?;
        size += bytes.len() + 28;
        if size > CAP {
            return Err("Catalogue trop volumineux.".into());
        }
        let iv = Uint8Array::from(&random::<12>()?[..]);
        let cipher = JsFuture::from(crypto.encrypt_with_object_and_u8_array(
            &params(slot, i, count, &iv)?,
            &key,
            &bytes,
        )?)
        .await?;
        parts.push(&Array::of2(&iv, &cipher));
    }
    set(&record, "parts", &parts)?;
    if !current() {
        return Err("Annulé".into());
    }
    entry(slot, Some(record.into())).await?;
    Ok(())
}
pub async fn restore(slot: &str) -> Result<Option<(Header, Catalog)>> {
    load(slot, false).await
}
pub async fn saved_alias(slot: &str) -> Option<String> {
    load(slot, true).await.ok().flatten().map(|(h, _)| h.alias)
}
async fn load(slot: &str, header_only: bool) -> Result<Option<(Header, Catalog)>> {
    let record = entry(slot, None).await?;
    if record.is_undefined() {
        return Ok(None);
    }
    let key = get(&record, "key")?.dyn_into::<CryptoKey>()?;
    let parts = get(&record, "parts")?.dyn_into::<Array>()?;
    let count = parts.length() as usize;
    if !(2..=1025).contains(&count) {
        return Err(UNAVAILABLE.into());
    }
    let crypto = window().crypto()?.subtle();
    let mut head = None;
    let mut catalog = Catalog::default();
    let mut total = 0;
    for i in 0..count {
        let part = parts.get(i as u32).dyn_into::<Array>()?;
        let data = Uint8Array::new(&part.get(1));
        total += data.length() as usize;
        if total > CAP {
            return Err(UNAVAILABLE.into());
        }
        let raw = JsFuture::from(crypto.decrypt_with_object_and_u8_array(
            &params(slot, i, count, &part.get(0))?,
            &key,
            &data.to_vec(),
        )?)
        .await?;
        let bytes = Uint8Array::new(&raw).to_vec();
        if i == 0 {
            head = Some(serde_json::from_slice::<Header>(&bytes).map_err(|_| UNAVAILABLE)?);
            if header_only {
                break;
            }
        } else {
            let mut rows: Vec<dock_core::Item> =
                serde_json::from_slice(&bytes).map_err(|_| UNAVAILABLE)?;
            if rows.is_empty() || rows.len() > CHUNK {
                return Err(UNAVAILABLE.into());
            }
            catalog.items.append(&mut rows);
        }
    }
    let head = head.ok_or(UNAVAILABLE)?;
    catalog.guide_url = head.guide.clone();
    Ok(Some((head, catalog)))
}
