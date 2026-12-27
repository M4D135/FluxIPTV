//! The shared French/English catalogue was used by both native clients.
//! The language choice is device-wide, independent of subtitle and track languages.
use std::{
    borrow::Cow,
    collections::HashMap,
    sync::{
        atomic::{AtomicU8, Ordering},
        OnceLock,
    },
};
pub const MODES: [&str; 3] = ["system", "en", "fr"];
static MODE: AtomicU8 = AtomicU8::new(0);
static EN: AtomicU8 = AtomicU8::new(0);
pub fn mode() -> usize {
    MODE.load(Ordering::Relaxed) as usize
}
pub fn english() -> bool {
    EN.load(Ordering::Relaxed) != 0
}
pub fn configure(preference: &str, languages: &[String]) {
    let k = MODES
        .iter()
        .position(|v| *v == preference)
        .unwrap_or_default();
    MODE.store(k as u8, Ordering::Relaxed);
    EN.store(resolve(k, languages) as u8, Ordering::Relaxed);
}
fn resolve(mode: usize, languages: &[String]) -> bool {
    match mode {
        1 => true,
        2 => false,
        _ => languages
            .iter()
            .find_map(
                |s| match s.split(['-', '_']).next()?.to_ascii_lowercase().as_str() {
                    "en" => Some(true),
                    "fr" => Some(false),
                    _ => None,
                },
            )
            .unwrap_or(true),
    }
}
fn dictionary() -> &'static HashMap<String, String> {
    static WORDS: OnceLock<HashMap<String, String>> = OnceLock::new();
    WORDS.get_or_init(|| serde_json::from_str(include_str!("en.json")).expect("English captions"))
}
pub fn text(s: &str) -> &str {
    if english() {
        dictionary().get(s).map_or(s, String::as_str)
    } else {
        s
    }
}
pub fn caption(s: &str) -> Cow<'_, str> {
    if !english() {
        return Cow::Borrowed(s);
    }
    if let Some(t) = dictionary().get(s) {
        return Cow::Borrowed(t);
    }
    if !s.contains('·') || s.len() > 350 {
        return Cow::Borrowed(s);
    }
    Cow::Owned(
        s.split('·')
            .map(|v| v.replacen(v.trim(), text(v.trim()), 1))
            .collect::<Vec<_>>()
            .join("·"),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_language_preference_and_common_apple_catalogue() {
        let fr = vec!["it-IT".into(), "fr_CA".into(), "en-US".into()];
        assert!(!resolve(0, &fr));
        assert!(resolve(1, &fr));
        assert!(!resolve(2, &[]));
        assert!(resolve(0, &["ja-JP".into()]));
        assert_eq!(dictionary()["Langue de l’appareil"], "Device language");
        assert_eq!(dictionary()["Rechercher un film"], "Search for a movie");
        assert_eq!(dictionary()["Réglages"], "Settings");
    }
}
