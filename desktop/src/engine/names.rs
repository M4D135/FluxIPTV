//! Track lists as libVLC 3 presents them. Saved choices and language
//! preferences then keep working whichever engine plays the media.
use sillage_lecteur::{Player, TrackInfo, TrackKind};

/// ISO 639-1, 639-2/B and 639-2/T codes with their English name.
const LANGUAGES: &str = include_str!("languages.txt");

fn language(code: &str) -> &str {
    let find = |column: usize| {
        LANGUAGES.lines().find_map(|line| {
            let mut fields = line.splitn(4, ' ');
            let codes = [fields.next()?, fields.next()?, fields.next()?];
            let name = fields.next()?;
            codes[column].eq_ignore_ascii_case(code).then_some(name)
        })
    };
    match code.len() {
        2 => find(0),
        3 => find(1).or_else(|| find(2)),
        _ => None,
    }
    .unwrap_or(code)
}

/// VLC can translate the language it appends, depending on the host locale.
/// Keep the title verbatim, including earlier brackets and accessibility tags.
pub fn normalize_vlc(name: &mut String) {
    let Some((title, suffix)) = name.strip_suffix(']').and_then(|s| s.rsplit_once(" - [")) else {
        return;
    };
    if title.is_empty() {
        return;
    }
    let folded = dock_core::discovery::fold(suffix);
    if let Some(code) = crate::session::tracks::language_name(&folded) {
        let canonical = language(code);
        if canonical != suffix {
            name.replace_range(name.len() - suffix.len() - 1..name.len() - 1, canonical);
        }
    }
}

/// `rank` starts at one within the audio or subtitle list.
fn label(track: &TrackInfo, rank: usize) -> String {
    let name = match &track.name {
        Some(name) if !name.is_empty() => name.clone(),
        _ => format!("Track {rank}"),
    };
    match track.language.as_deref() {
        Some(code) if !code.is_empty() && code != "und" => format!("{name} - [{}]", language(code)),
        _ => name,
    }
}

/// VLC number, container number and label of each selectable track.
fn listed(all: &[TrackInfo], captions: bool, live: bool, sub: bool) -> Vec<(i32, u32, String)> {
    let kind = if sub {
        TrackKind::Subtitle
    } else {
        TrackKind::Audio
    };
    let mut list = Vec::new();
    for (index, track) in all.iter().enumerate().filter(|(_, t)| t.kind == kind) {
        // VLC numbers the tracks of a file in creation order, and keeps the
        // PID of a transport stream.
        let id = if live { track.id as i32 } else { index as i32 };
        list.push((id, track.id, label(track, list.len() + 1)));
    }
    if sub && captions {
        list.push((all.len() as i32, u32::MAX, "Closed captions 1".into()));
    }
    list
}

pub fn tracks(player: &Player, live: bool, sub: bool) -> Vec<(i32, String, bool)> {
    let list = listed(&player.tracks(), player.captions(), live, sub);
    if list.is_empty() {
        return vec![];
    }
    // Sillage shows no subtitles. Their selection always starts disabled.
    let current = player.audio().filter(|_| !sub);
    let mut choices = vec![(-1, "Désactiver".to_string(), current.is_none())];
    choices.extend(
        list.into_iter()
            .map(|(id, own, name)| (id, name, Some(own) == current)),
    );
    choices
}

/// Container number of a track named by its VLC number.
pub fn find(player: &Player, live: bool, sub: bool, id: i32) -> Option<u32> {
    listed(&player.tracks(), player.captions(), live, sub)
        .into_iter()
        .find_map(|(number, own, _)| (number == id).then_some(own))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: u32, kind: TrackKind, name: Option<&str>, language: Option<&str>) -> TrackInfo {
        TrackInfo {
            id,
            kind,
            name: name.map(Into::into),
            language: language.map(Into::into),
            priority: Some(0),
            designated: false,
            refusal: None,
        }
    }

    #[test]
    fn localized_vlc_languages_match_without_losing_the_title() {
        for (title, localized, code) in [
            ("Français (malentendants)", "Français", "fre"),
            ("Anglais (version originale)", "Anglais", "eng"),
            ("Espagnol - [SDH]", "Espagnol", "spa"),
        ] {
            let mut vlc = format!("{title} - [{localized}]");
            let own = track(2, TrackKind::Audio, Some(title), Some(code));
            normalize_vlc(&mut vlc);
            assert_eq!(vlc, label(&own, 1));
            normalize_vlc(&mut vlc);
            assert_eq!(vlc, label(&own, 1));
        }
        for raw in [
            "Désactiver",
            "Anglais",
            "VO - [VFQ]",
            "Voix - [TrueFrench]",
            "Piste - [Français forcé]",
            "Piste - [Français] SDH",
            "Piste - [Original audio]",
            "Piste - [Anglais",
            "Piste - [Greek]",
        ] {
            let mut name = raw.to_owned();
            normalize_vlc(&mut name);
            assert_eq!(name, raw);
        }
    }

    #[test]
    fn labels_follow_vlc() {
        for (code, name) in [
            ("fr", "French"),
            ("fre", "French"),
            ("FRA", "French"),
            ("ger", "German"),
            ("deu", "German"),
            ("chi", "Chinese"),
            ("qaa", "Original audio"),
            ("mul", "mul"),
            ("fr-CA", "fr-CA"),
        ] {
            assert_eq!(language(code), name);
        }
        let all = [
            track(1, TrackKind::Video, None, Some("fre")),
            track(2, TrackKind::Audio, Some("Voix"), Some("fre")),
            track(3, TrackKind::Subtitle, Some("Complet"), None),
            track(9, TrackKind::Audio, None, Some("eng")),
            track(10, TrackKind::Audio, None, Some("und")),
        ];
        let audio = listed(&all, true, false, false);
        assert_eq!(
            audio,
            [
                (1, 2, "Voix - [French]".into()),
                (3, 9, "Track 2 - [English]".into()),
                (4, 10, "Track 3".into()),
            ]
        );
        let subs = listed(&all, true, true, true);
        assert_eq!(subs[0], (3, 3, "Complet".into()));
        assert_eq!(subs[1], (5, u32::MAX, "Closed captions 1".into()));
        assert!(listed(&all[..1], false, false, true).is_empty());
    }
}
