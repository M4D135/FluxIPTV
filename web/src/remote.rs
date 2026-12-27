//! Browser and HbbTV key normalization. Escape and Back always work.
use super::*;

pub fn token(key: &str, code: u32) -> Option<String> {
    let name = match key {
        "" | "Unidentified" => match code {
            13 => "Enter",
            19 => "MediaPause",
            27 => "Escape",
            32 => "Space",
            37 => "ArrowLeft",
            38 => "ArrowUp",
            39 => "ArrowRight",
            40 => "ArrowDown",
            179 => "MediaPlayPause",
            403 => "ColorF0Red",
            404 => "ColorF1Green",
            405 => "ColorF2Yellow",
            406 => "ColorF3Blue",
            412 => "MediaRewind",
            413 => "MediaStop",
            415 => "MediaPlay",
            417 => "MediaFastForward",
            461 => "BrowserBack",
            0 | 9 | 16..=18 | 20 | 91 | 92 | 116 | 122 | 123 | 144 | 173..=175 | 229 | 65536.. => {
                return None
            }
            n => return Some(format!("Code:{n}")),
        },
        " " | "Spacebar" => "Space",
        "Esc" => "Escape",
        "GoBack" | "Back" => "BrowserBack",
        "NumpadEnter" | "Select" | "Accept" => "Enter",
        "Dead" | "Process" | "Tab" | "Control" | "Meta" | "Alt" | "AltGraph" | "Shift"
        | "CapsLock" | "NumLock" | "Fn" | "FnLock" | "F5" | "F11" | "F12" | "Power"
        | "PowerOff" | "Standby" | "WakeUp" | "Sleep" | "BrowserHome" | "AudioVolumeUp"
        | "AudioVolumeDown" | "AudioVolumeMute" | "VolumeUp" | "VolumeDown" | "VolumeMute" => {
            return None
        }
        key if key.len() == 1 && key.as_bytes()[0].is_ascii_alphabetic() => {
            return Some(format!("Letter:{}", key.to_ascii_lowercase()))
        }
        key if key.chars().count() == 1 && !key.chars().any(char::is_control) => {
            return Some(format!("Character:{key}"))
        }
        key if key.len() <= 40
            && key.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
            && key.bytes().all(|b| b.is_ascii_alphanumeric()) =>
        {
            key
        }
        _ => return None,
    };
    Some(name.into())
}
pub fn raw(token: &str) -> &str {
    if token == "BrowserBack" {
        "Escape"
    } else {
        token
            .strip_prefix("Letter:")
            .or_else(|| token.strip_prefix("Character:"))
            .unwrap_or(token)
    }
}
fn default_key(profile: &str, action: &str) -> &'static str {
    match action {
        "up" => "ArrowUp",
        "down" => "ArrowDown",
        "left" => "ArrowLeft",
        "right" => "ArrowRight",
        "select" => "Enter",
        "back" => "Escape",
        "playPause" if profile != "android-basic" => "MediaPlayPause",
        _ if profile != "keyboard" => "",
        "zones" => "Letter:z",
        "home" => "Letter:h",
        "live" => "Letter:t",
        "films" => "Letter:f",
        "series" => "Letter:s",
        "stars" => "Letter:v",
        "all" => "Character:/",
        "settings" => "Letter:r",
        "dock" => "Letter:d",
        _ => "",
    }
}
pub fn label(token: &str) -> String {
    if let Some(n) = token.strip_prefix("Code:") {
        return format!("#{n}");
    }
    if let Some(key) = token.strip_prefix("Letter:") {
        return key.to_uppercase();
    }
    if let Some(key) = token.strip_prefix("Character:") {
        return key.into();
    }
    tr(match token {
        "ArrowUp" => "Flèche haut",
        "ArrowDown" => "Flèche bas",
        "ArrowLeft" => "Flèche gauche",
        "ArrowRight" => "Flèche droite",
        "Enter" => "OK / Entrée",
        "Escape" => "Échap",
        "BrowserBack" => "Retour de la télécommande",
        "MediaPlayPause" => "Lecture / pause",
        "Space" => "Espace",
        "" => "…",
        k => k,
    })
}
pub fn effective<'a>(p: &'a Appearance, action: &str) -> &'a str {
    let prefix = format!("{}:", p.device);
    if let Some(k) = p
        .bindings
        .iter()
        .find_map(|(k, a)| (a == action).then(|| k.strip_prefix(&prefix)).flatten())
    {
        return k;
    }
    let key = default_key(&p.device, action);
    if p.bindings.contains_key(&format!("{}:{key}", p.device)) {
        ""
    } else {
        key
    }
}
pub fn custom<'a>(p: &'a Appearance, key: &str) -> Option<&'a str> {
    p.bindings
        .get(&format!("{}:{key}", p.device))
        .or_else(|| p.bindings.get(&format!("{}:{}", p.device, raw(key))))
        .map(String::as_str)
}
pub fn conflict(p: &Appearance, token: &str, action: &str) -> bool {
    if let Some(bound) = custom(p, token) {
        return !bound.is_empty() && bound != action;
    }
    if action != "playPause"
        && ((p.device != "android-basic" && matches!(token, "MediaPause" | "MediaPlay"))
            || (p.device == "keyboard" && token == "Space"))
    {
        return true;
    }
    events::ACTIONS
        .iter()
        .any(|(id, _)| *id != action && default_key(&p.device, id) == token)
}
pub fn clear_key(p: &mut Appearance, action: &str) {
    if action == "back" {
        return;
    }
    let prefix = format!("{}:", p.device);
    p.bindings
        .retain(|k, v| !k.starts_with(&prefix) || v != action);
    let default = default_key(&p.device, action);
    if !default.is_empty() {
        p.bindings.entry(format!("{prefix}{default}")).or_default();
    }
}
pub fn assign(p: &mut Appearance, action: &str, key: &str) -> bool {
    if !events::ACTIONS.iter().any(|(id, _)| *id == action)
        || matches!(key, "Escape" | "BrowserBack")
        || (!key.starts_with("Code:") && token(raw(key), 0).is_none())
    {
        return false;
    }
    let prefix = format!("{}:", p.device);
    p.bindings
        .retain(|k, v| !k.starts_with(&prefix) || v != action);
    let old = default_key(&p.device, action);
    if !old.is_empty() && old != "Escape" && old != key {
        p.bindings.entry(format!("{prefix}{old}")).or_default();
    }
    p.bindings.insert(format!("{prefix}{key}"), action.into());
    true
}
