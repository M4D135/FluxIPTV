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
fn translated(s: &str) -> Cow<'_, str> {
    if let Some(t) = dictionary().get(s) {
        return Cow::Borrowed(t);
    }
    if s.len() > 350 {
        return Cow::Borrowed(s);
    }
    if s.contains('·') {
        return Cow::Owned(
            s.split('·')
                .map(|part| {
                    let word = part.trim();
                    part.replacen(word, &translated(word), 1)
                })
                .collect::<Vec<_>>()
                .join("·"),
        );
    }
    if let Some(value) = s.strip_prefix("Arrêt après ") {
        if let Some(n) = value
            .strip_suffix(" épisode(s)")
            .or_else(|| value.strip_suffix(" ép."))
        {
            return Cow::Owned(format!(
                "Stop after {n} {}",
                if n == "1" { "episode" } else { "episodes" }
            ));
        }
    }
    if let Some(n) = s
        .strip_prefix("Arrêter après  ‹  ")
        .and_then(|v| v.strip_suffix("  ›  épisode(s)"))
    {
        return Cow::Owned(format!(
            "Stop after  ‹  {n}  ›  {}",
            if n == "1" { "episode" } else { "episodes" }
        ));
    }
    if let Some((count, noun)) = s.split_once(' ') {
        if let (Ok(n), Some(translation)) = (count.parse::<u32>(), dictionary().get(noun)) {
            let unit = match (n, noun) {
                (1, "films") => "movie",
                (1, "chaînes") => "channel",
                (1, "épisodes") => "episode",
                (1, "saisons") => "season",
                (1, "images affichées par VLC") => "frame displayed by VLC",
                (1, "recalages") => "resync",
                (1, "éléments") => "item",
                _ => translation.as_str(),
            };
            return Cow::Owned(format!("{count} {unit}"));
        }
    }
    for (fr, en) in [
        ("Reprendre à ", "Resume at "),
        ("Minuterie ", "Sleep timer "),
        ("Arrêt dans ", "Stopping in "),
        ("EN DIRECT   N° ", "LIVE   #"),
        ("Avancer ", "Forward "),
        ("Reculer ", "Rewind "),
        ("Passer à ", "Switch to "),
        ("Son VLC ", "VLC audio "),
        ("Saison ", "Season "),
        ("SAISON ", "SEASON "),
        ("Épisode ", "Episode "),
        ("ÉPISODE ", "EPISODE "),
        ("Ouvrir ", "Open "),
        ("Réalisation    ", "Directed by    "),
        ("Réalisation : ", "Directed by "),
        ("Avec ", "With "),
        ("Note ", "Rating "),
    ] {
        if let Some(value) = s.strip_prefix(fr) {
            return Cow::Owned(format!("{en}{value}"));
        }
    }
    Cow::Borrowed(s)
}
pub fn caption(s: &str) -> Cow<'_, str> {
    if english() {
        translated(s)
    } else {
        Cow::Borrowed(s)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn studio_settings_and_player_timers_use_english() {
        for (_, title, _) in crate::slides::ART {
            assert_ne!(translated(title), title);
        }
        assert_eq!(translated("Acteurs suivants"), "Next actors");
        assert_eq!(translated("Minuterie 1:15:17"), "Sleep timer 1:15:17");
        assert_eq!(translated("Arrêt dans 00:25"), "Stopping in 00:25");
        assert_eq!(
            translated("Arrêt après 1 épisode(s)"),
            "Stop after 1 episode"
        );
        assert_eq!(translated("Arrêt après 2 ép."), "Stop after 2 episodes");
        assert_eq!(
            translated("Arrêter après  ‹  3  ›  épisode(s)"),
            "Stop after  ‹  3  ›  episodes"
        );
        assert_eq!(
            translated("Passer à Apple AVPlayer"),
            "Switch to Apple AVPlayer"
        );
        assert_eq!(
            translated("EN DIRECT   N° 4   ·   Reculer 15 s"),
            "LIVE   #4   ·   Rewind 15 s"
        );
        assert_eq!(
            translated("24 images affichées par VLC · 0 perdues · 1 recalages"),
            "24 frames displayed by VLC · 0 lost · 1 resync"
        );
        assert_eq!(
            translated("2 saisons · Épisode 10"),
            "2 seasons · Episode 10"
        );
    }
    #[test]
    fn programme_controls_and_dynamic_counts() {
        assert_eq!(
            translated("Guide TV  ·  17 chaînes  ·  1 films"),
            "TV Guide  ·  17 channels  ·  1 movie"
        );
        assert_eq!(translated("Jour précédent"), "Previous day");
        assert_eq!(translated("Reprendre à 1:15:17"), "Resume at 1:15:17");
        assert_eq!(translated("Rechercher un programme"), "Search programs");
        assert_eq!(translated("Réalisation    Denis"), "Directed by    Denis");
        assert_eq!(translated("Améliorer l’image"), "Enhance picture");
    }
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
