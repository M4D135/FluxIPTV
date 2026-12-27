use crate::apple::*;
use dock_core::Source;
use dock_tv::{catalog_cache, Library};
use serde::{Deserialize, Serialize};

#[link(name = "Security", kind = "framework")]
extern "C" {
    static kSecClass: Obj;
    static kSecClassGenericPassword: Obj;
    static kSecAttrService: Obj;
    static kSecAttrAccount: Obj;
    static kSecAttrAccessible: Obj;
    static kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly: Obj;
    static kSecValueData: Obj;
    static kSecReturnData: Obj;
    fn SecItemAdd(q: Obj, data: *mut Obj) -> i32;
    fn SecItemCopyMatching(q: Obj, data: *mut Obj) -> i32;
    fn SecItemUpdate(q: Obj, changes: Obj) -> i32;
    fn SecItemDelete(q: Obj) -> i32;
}

fn query(key: &str) -> Obj {
    let q = o!(class("NSMutableDictionary"), "dictionary");
    unsafe {
        put(q, kSecClass, kSecClassGenericPassword);
        let service = "com.m4d135.FluxIPTV.RustTV";
        #[cfg(target_abi = "sim")]
        let service = if super::arg("--test-cache-session") {
            if isolated_bundle().ends_with(".SuiteMedia") {
                "com.m4d135.FluxIPTV.RustTV.SuiteMedia.catalog"
            } else {
                "com.m4d135.FluxIPTV.RustTV.SuiteTest.catalog"
            }
        } else {
            service
        };
        put(q, kSecAttrService, string(service));
        put(q, kSecAttrAccount, string(key));
    }
    q
}

fn put(q: Obj, key: Obj, value: Obj) {
    v!(q,"setObject:forKey:",Obj=>value,Obj=>key);
}

fn write(key: &str, source: &impl Serialize) -> bool {
    let Ok(data) = serde_json::to_vec(source) else {
        return false;
    };
    let value =
        o!(class("NSData"),"dataWithBytes:length:",*const u8=>data.as_ptr(),usize=>data.len());
    let q = query(key);
    let changes = o!(class("NSMutableDictionary"), "dictionary");
    unsafe {
        put(changes, kSecValueData, value);
        put(
            changes,
            kSecAttrAccessible,
            kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
        );
        match SecItemUpdate(q, changes) {
            0 => true,
            -25300 => {
                v!(q,"addEntriesFromDictionary:",Obj=>changes);
                SecItemAdd(q, std::ptr::null_mut()) == 0
            }
            _ => false,
        }
    }
}

fn read<T: serde::de::DeserializeOwned>(key: &str) -> Option<T> {
    let mut value = NIL;
    let q = query(key);
    unsafe {
        let yes = o!(class("NSNumber"),"numberWithBool:",bool=>true);
        put(q, kSecReturnData, yes);
        if SecItemCopyMatching(q, &mut value) != 0 || value.is_null() {
            return None;
        }
        let count = send!(value,"length";usize);
        let bytes = send!(value,"bytes";*const u8);
        let out = if bytes.is_null() || count > 128 * 1024 {
            None
        } else {
            serde_json::from_slice(std::slice::from_raw_parts(bytes, count)).ok()
        };
        v!(value, "release");
        out
    }
}

fn delete(key: &str) -> bool {
    matches!(unsafe { SecItemDelete(query(key)) }, 0 | -25300)
}

// The source directory, URL overrides and parental code stay in the app's keychain.
// NSUserDefaults contains profile names, opaque identifiers and UI preferences only.
#[derive(Clone, Serialize, Deserialize)]
pub struct Saved {
    pub name: String,
    pub source: Source,
    pub guide: Option<String>,
    #[serde(default)]
    pub legacy: Option<String>,
    #[serde(default)]
    pub stable: bool,
    #[serde(default)]
    secret: Option<catalog_cache::Secret>,
}
impl Saved {
    pub fn new(name: String, source: Source, guide: Option<String>) -> Self {
        Self {
            name,
            source,
            guide,
            legacy: None,
            stable: true,
            secret: None,
        }
    }
    pub fn cache(&self) -> Option<catalog_cache::Cache> {
        let home = std::env::var_os("HOME")?;
        let root = std::path::PathBuf::from(home).join("Library/Caches/DockIPTV/Catalog");
        catalog_cache::Cache::new(&root, &self.source, self.secret.as_ref()?)
    }
    pub fn migrate(&mut self) {
        if !self.stable {
            self.legacy = dock_tv::prior_namespace(&self.source);
            self.stable = true;
        }
    }
}
#[derive(Default, Serialize, Deserialize)]
pub struct Directory {
    pub entries: Vec<Saved>,
    pub selected: usize,
}
impl Directory {
    pub fn load() -> Self {
        if let Some(mut v) = read::<Directory>("sources.v2") {
            for row in &mut v.entries {
                row.migrate()
            }
            return v;
        }
        if let Some(source) = read::<Source>("playlist") {
            return Self {
                entries: vec![Saved {
                    name: "Ma liste".into(),
                    legacy: dock_tv::prior_namespace(&source),
                    source,
                    guide: None,
                    stable: true,
                    secret: None,
                }],
                selected: 0,
            };
        }
        Self::default()
    }
    pub fn active(&self) -> Option<&Saved> {
        self.entries.get(self.selected)
    }
    pub fn upsert(&mut self, mut entry: Saved, replace: Option<usize>) -> bool {
        let id = entry.source.id();
        let mut next = Self {
            entries: self.entries.clone(),
            selected: self.selected,
        };
        let index = replace
            .filter(|i| *i < next.entries.len())
            .or_else(|| next.entries.iter().position(|v| v.source.id() == id));
        if entry.secret.is_none() {
            entry.secret = catalog_cache::key();
        }
        if let Some(i) = index {
            if self
                .entries
                .iter()
                .enumerate()
                .any(|(n, row)| n != i && row.source.id() == id)
            {
                return false;
            }
            next.entries[i] = entry;
            next.selected = i
        } else {
            if next.entries.len() >= 16 {
                return false;
            }
            next.selected = next.entries.len();
            next.entries.push(entry)
        }
        if !write("sources.v2", &next) {
            return false;
        }
        if let Some(old) = index.and_then(|i| self.entries.get(i)) {
            if Some(old.secret) != next.active().map(|n| n.secret) || old.source.id() != id {
                if let Some(cache) = old.cache() {
                    cache.remove();
                }
            }
        }
        *self = next;
        delete("playlist");
        true
    }
    pub fn forget(&mut self, n: usize) -> bool {
        if n >= self.entries.len() {
            return true;
        }
        let mut next = Self {
            entries: self.entries.clone(),
            selected: self.selected,
        };
        next.entries.remove(n);
        if n <= self.selected {
            next.selected = next.selected.saturating_sub(1)
        }
        if !write("sources.v2", &next) {
            return false;
        }
        if let Some(cache) = self.entries[n].cache() {
            cache.remove();
        }
        *self = next;
        delete("playlist");
        true
    }
}
pub fn pin_set() -> bool {
    read::<String>("parent.v1").is_some()
}
pub fn pin_matches(code: &str) -> bool {
    read::<String>("parent.v1").is_some_and(|pin| pin == code)
}
pub fn set_pin(code: &str) -> bool {
    (4..=8).contains(&code.len())
        && code.bytes().all(|c| c.is_ascii_digit())
        && write("parent.v1", &code)
}
pub fn defaults(key: &str) -> Option<Library> {
    Library::from_json(&raw(key))
}
pub fn persist(key: &str, value: &Library) -> bool {
    let Ok(s) = serde_json::to_string(value) else {
        return false;
    };
    store(key, &s)
}
const QUOTA: usize = 850_000;
fn value(key: &str) -> Obj {
    let d = o!(class("NSUserDefaults"), "standardUserDefaults");
    o!(d,"objectForKey:",Obj=>string(key))
}
fn binary(data: Obj) -> bool {
    !data.is_null() && send!(data,"isKindOfClass:",Obj=>class("NSData");bool)
}
fn size(key: &str) -> usize {
    let data = value(key);
    if binary(data) {
        send!(data,"length";usize)
    } else if send!(data,"isKindOfClass:",Obj=>class("NSString");bool) {
        send!(data,"lengthOfBytesUsingEncoding:",usize=>4;usize)
    } else {
        0
    }
}
pub fn raw(key: &str) -> String {
    let data = value(key);
    if !binary(data) {
        return if send!(data,"isKindOfClass:",Obj=>class("NSString");bool) {
            rust_string(data)
        } else {
            String::new()
        };
    }
    let count = send!(data,"length";usize);
    let bytes = send!(data,"bytes";*const u8);
    if bytes.is_null() || count > QUOTA {
        return String::new();
    }
    dock_tv::backup::unpack(unsafe { std::slice::from_raw_parts(bytes, count) }).unwrap_or_default()
}
pub fn store(key: &str, s: &str) -> bool {
    let used: usize = ["library.v1", "snapshot.v1", "portable.v1"]
        .into_iter()
        .filter(|&k| k != key)
        .map(size)
        .sum();
    let free = QUOTA.saturating_sub(used);
    let object = if key == "library.v1" && s.len() <= free {
        string(s)
    } else {
        let Some(data) = dock_tv::backup::pack(s).filter(|b| b.len() <= free) else {
            return false;
        };
        o!(class("NSData"),"dataWithBytes:length:",*const u8=>data.as_ptr(),usize=>data.len())
    };
    if object.is_null() {
        return false;
    }
    let d = o!(class("NSUserDefaults"), "standardUserDefaults");
    v!(d,"setObject:forKey:",Obj=>object,Obj=>string(key));
    true
}
#[cfg(target_abi = "sim")]
pub fn isolated_bundle() -> String {
    let bundle = o!(class("NSBundle"), "mainBundle");
    let id = rust_string(o!(bundle, "bundleIdentifier"));
    assert!(matches!(
        id.as_str(),
        "com.m4d135.FluxIPTV.RustTV.SuiteTest" | "com.m4d135.FluxIPTV.RustTV.SuiteMedia"
    ));
    id
}
#[cfg(target_abi = "sim")]
pub fn check_backups(app: &mut super::Tv) {
    isolated_bundle();
    let id = app.index.keys[0].clone();
    if super::arg("--seed") {
        app.library.settings.loupe = 4;
        app.library.data.favorite(&id);
        app.library.record(&id, 86., 1200., 1700000000);
        let text = dock_tv::backup::export(
            &app.library,
            None,
            &app.catalog,
            &app.source_id,
            &app.index,
            1700000000,
        )
        .unwrap();
        let mut old = serde_json::to_value(&app.library).unwrap();
        old["settings"]["liquid_glass"] = true.into();
        assert!(
            store("library.v1", &old.to_string())
                && store("snapshot.v1", &old.to_string())
                && store("portable.v1", &text)
        );
        assert!(binary(value("snapshot.v1")) && binary(value("portable.v1")));
        eprintln!(
            "PASS sauvegardes des profils, instantané et v1, tailles {} / {} / {} octets",
            size("library.v1"),
            size("snapshot.v1"),
            size("portable.v1")
        );
    } else {
        let snapshot = defaults("snapshot.v1").unwrap();
        let data = raw("portable.v1");
        let (lib, missing) = dock_tv::backup::restore(
            data.as_bytes(),
            None,
            &app.catalog,
            &app.source_id,
            &app.index,
        )
        .unwrap();
        assert_eq!(missing, 0);
        assert_eq!(snapshot.settings.loupe, 4);
        for copy in [&snapshot, &defaults("library.v1").unwrap()] {
            assert!(!serde_json::to_string(copy)
                .unwrap()
                .contains("liquid_glass"));
        }
        eprintln!("PASS retrait de l’ancien réglage au démarrage et dans la restauration locale");
        for copy in [&snapshot, &lib] {
            assert!(copy.data.favorites.contains(&id));
            assert_eq!(copy.data.resume(&id), 86000);
        }
        let d = o!(class("NSUserDefaults"), "standardUserDefaults");
        for key in ["library.v1", "snapshot.v1", "portable.v1"] {
            v!(d,"removeObjectForKey:",Obj=>string(key));
        }
        app.library = snapshot;
        app.switch(14);
        eprintln!("PASS restauration après arrêt, sauvegardes locale et portable, favori et reprise à 86 secondes");
    }
}
pub trait Persist {
    fn save(&self) -> bool;
}
impl Persist for Library {
    fn save(&self) -> bool {
        persist("library.v1", self)
    }
}
