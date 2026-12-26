use crate::apple::*;
use dock_core::Source;
use std::time::{SystemTime, UNIX_EPOCH};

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

fn query() -> Obj {
    let q = o!(class("NSMutableDictionary"), "dictionary");
    unsafe {
        put(q, kSecClass, kSecClassGenericPassword);
        put(q, kSecAttrService, string("com.m4d135.FluxIPTV.RustTV"));
        put(q, kSecAttrAccount, string("playlist"));
    }
    q
}

fn put(q: Obj, key: Obj, value: Obj) {
    v!(q,"setObject:forKey:",Obj=>value,Obj=>key);
}

pub fn remember(source: &Source) -> bool {
    let Ok(data) = serde_json::to_vec(source) else {
        return false;
    };
    let value =
        o!(class("NSData"),"dataWithBytes:length:",*const u8=>data.as_ptr(),usize=>data.len());
    let q = query();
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

pub fn saved() -> Option<Source> {
    let mut value = NIL;
    let q = query();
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

pub fn forget() -> bool {
    matches!(unsafe { SecItemDelete(query()) }, 0 | -25300)
}

// Store only opaque source-relative identities. Credentials and media URLs never enter preferences.
pub fn digest(text: &str) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Library {
    pub data: dock_playback::Library,
    pub recent: Vec<String>,
    pub engine: usize,
}

impl Library {
    pub fn load() -> Self {
        let defaults = o!(class("NSUserDefaults"), "standardUserDefaults");
        let text = rust_string(o!(defaults,"stringForKey:",Obj=>string("library.v1")));
        serde_json::from_str(&text).unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(encoded) = serde_json::to_string(self) {
            let defaults = o!(class("NSUserDefaults"), "standardUserDefaults");
            v!(defaults,"setObject:forKey:",Obj=>string(&encoded),Obj=>string("library.v1"));
        }
    }

    pub fn played(&mut self, id: &str, position: f64, duration: f64) {
        self.recent.retain(|entry| entry != id);
        self.recent.insert(0, id.into());
        self.recent.truncate(100);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.data.record(
            id,
            (position * 1000.) as u64,
            (duration * 1000.) as u64,
            now,
        );
        self.save();
    }
}
