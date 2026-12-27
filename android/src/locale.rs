//! Use the original French -> English bundle. Labels are resolved before
//! inserting user/provider text; dynamic titles and addresses are never keys.
use std::sync::OnceLock;
static SYSTEM: OnceLock<bool> = OnceLock::new();
pub fn system(language: &str) {
    let _ = SYSTEM.set(!language.eq_ignore_ascii_case("fr"));
}
pub fn english(choice: u8) -> bool {
    match choice {
        1 => true,
        2 => false,
        _ => SYSTEM.get().copied().unwrap_or(false),
    }
}
pub fn translate(text: &str) -> &str {
    static TABLE: OnceLock<std::collections::HashMap<String, String>> = OnceLock::new();
    let t = TABLE.get_or_init(|| {
        serde_json::from_str(include_str!("../../web/assets/en.json")).unwrap_or_default()
    });
    t.get(text).map(String::as_str).unwrap_or(text)
}
pub fn label(choice: u8, text: &str) -> &str {
    if english(choice) {
        translate(text)
    } else {
        text
    }
}
pub fn control(choice: u8, text: &str) -> String {
    if !english(choice) {
        return text.into();
    }
    if let Some((key, value)) = text.split_once("    •    ") {
        return format!("{}    •    {}", translate(key), translate(value));
    }
    translate(text).into()
}
/// For static sections such as the welcome page and appearance controls.
/// HTML structure, URLs and icon paths are kept byte-identical.
pub fn static_labels(html: &str) -> String {
    let mut translated = String::with_capacity(html.len());
    let mut input = html;
    while let Some((before, rest)) = input.split_once('<') {
        let key = before.trim();
        if key.is_empty() {
            translated.push_str(before)
        } else {
            translated.push_str(&before.replacen(key, &crate::scene::escape(translate(key)), 1))
        }
        let Some((tag, after)) = rest.split_once('>') else {
            return html.into();
        };
        translated.push('<');
        let mut tag = tag.to_string();
        for attr in ["aria-label='", "placeholder='"] {
            if let Some((_, tail)) = tag.split_once(attr) {
                if let Some((key, _)) = tail.split_once('\'') {
                    let text = translate(key);
                    if text != key {
                        tag = tag.replacen(key, &crate::scene::escape(text), 1)
                    }
                }
            }
        }
        translated.push_str(&tag);
        translated.push('>');
        input = after;
    }
    translated.push_str(input);
    translated
}
