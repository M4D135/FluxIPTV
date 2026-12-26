use crate::apple::*;
use dock_core::Source;
use dock_tv::Library;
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
        put(q, kSecAttrService, string("com.m4d135.FluxIPTV.RustTV"));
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
}
impl Saved {
    pub fn new(name: String, source: Source, guide: Option<String>) -> Self {
        Self {
            name,
            source,
            guide,
            legacy: None,
            stable: true,
        }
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
                }],
                selected: 0,
            };
        }
        Self::default()
    }
    pub fn active(&self) -> Option<&Saved> {
        self.entries.get(self.selected)
    }
    pub fn upsert(&mut self, entry: Saved, replace: Option<usize>) -> bool {
        let id = entry.source.id();
        let mut next = Self {
            entries: self.entries.clone(),
            selected: self.selected,
        };
        let index = replace
            .filter(|i| *i < next.entries.len())
            .or_else(|| next.entries.iter().position(|v| v.source.id() == id));
        if let Some(i) = index {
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
    let d = o!(class("NSUserDefaults"), "standardUserDefaults");
    Library::from_json(&rust_string(o!(d,"stringForKey:",Obj=>string(key))))
}
pub fn persist(key: &str, value: &Library) -> bool {
    let Ok(s) = serde_json::to_string(value) else {
        return false;
    };
    store(key, &s)
}
pub fn raw(key: &str) -> String {
    let d = o!(class("NSUserDefaults"), "standardUserDefaults");
    rust_string(o!(d,"stringForKey:",Obj=>string(key)))
}
pub fn store(key: &str, s: &str) -> bool {
    let others: usize = ["library.v1", "snapshot.v1", "portable.v1"]
        .into_iter()
        .filter(|&k| k != key)
        .map(|k| raw(k).len())
        .sum();
    if s.len().saturating_add(others) > 850_000 {
        return false;
    }
    let d = o!(class("NSUserDefaults"), "standardUserDefaults");
    v!(d,"setObject:forKey:",Obj=>string(s),Obj=>string(key));
    true
}
pub trait Persist {
    fn save(&self) -> bool;
}
impl Persist for Library {
    fn save(&self) -> bool {
        persist("library.v1", self)
    }
}
