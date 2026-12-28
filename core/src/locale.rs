//! Provider classifications. Table from the original application, including CLDR
//! translations and playlist aliases. No system locale database is required.
use super::{Catalog, Item, Kind};
use serde::Deserialize;
use std::{collections::HashMap, sync::LazyLock};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

#[derive(Deserialize)]
struct Table {
    countries: Vec<(String, String)>,
    names: HashMap<String, String>,
    codes: HashMap<String, String>,
    country: HashMap<String, [String; 2]>,
    lang: HashMap<String, [String; 2]>,
}
static DATA: LazyLock<Table> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/locale.json")).expect("invalid region table")
});
fn normalized(s: &str) -> String {
    if s.is_ascii() {
        return s.to_ascii_uppercase();
    }
    s.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_uppercase)
        .collect()
}
pub fn country_name(code: &str) -> &str {
    match code {
        "" | "unclassified" => "Pays non identifié",
        _ => DATA.country.get(code).map_or(code, |a| &a[0]),
    }
}
pub fn country_name_en(code: &str) -> &str {
    match code {
        "" | "unclassified" => "Unknown country",
        _ => DATA.country.get(code).map_or(code, |a| &a[1]),
    }
}
pub fn language_name(code: &str) -> &str {
    match code {
        "" | "unclassified" => "Langue non identifiée",
        "vo" => "Version originale",
        "mul" => "Multilingue",
        _ => DATA.lang.get(code).map_or(code, |a| &a[0]),
    }
}
pub fn language_name_en(code: &str) -> &str {
    match code {
        "" | "unclassified" => "Unknown language",
        "vo" => "Original version",
        "mul" => "Multilingual",
        _ => DATA.lang.get(code).map_or(code, |a| &a[1]),
    }
}
fn region(t: &str) -> &'static str {
    DATA.country.get_key_value(t).map_or("", |(k, _)| k)
}
fn country_of(s: &str) -> &'static str {
    let flag = |c: char| ('🇦'..='🇿').contains(&c);
    let s = s.trim_start_matches(|c: char| !c.is_alphanumeric() && !flag(c));
    if s.starts_with(flag) {
        let pair: String = s
            .chars()
            .take(2)
            .take_while(|c| flag(*c))
            .map(|c| (b'A' + (c as u32 - '🇦' as u32) as u8) as char)
            .collect();
        return region(&pair);
    }
    let text = normalized(s);
    for (name, code) in &DATA.countries {
        if let Some(after) = text.strip_prefix(name) {
            if !after.starts_with(char::is_alphanumeric) {
                return code;
            }
        }
    }
    match text
        .split(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or("")
    {
        "TV" | "SD" => "",
        "UK" => "GB",
        "USA" => "US",
        code => region(code),
    }
}
pub fn country(item: &Item) -> &'static str {
    country_of(&item.group)
}

pub fn title_label(title: &str) -> Option<&str> {
    for (pos, (i, c)) in title.char_indices().take(17).enumerate() {
        if pos > 0
            && "-|:–—".contains(c)
            && title[..i].ends_with(' ')
            && title[i + c.len_utf8()..].starts_with(' ')
        {
            let label = title[..i].trim();
            return (1..=14).contains(&label.chars().count()).then_some(label);
        }
    }
    None
}
const IGNORED:&str="4K 8K 2K UHD FHD QHD HD SD HDR HDR10 DV HEVC H264 H265 X264 X265 3D 1080P 720P 2160P 480P 60FPS VIP NEW TOP VOD IPTV PPV RAW ULTRA PREMIUM PLUS AMAZON AMZ PRIME NETFLIX NF DISNEY DSNP APPLE ATVP HBO PARAMOUNT HULU CANAL OCS PEACOCK STARZ SHOWTIME SKY";
fn detect(s: &str) -> Option<&'static str> {
    let s = normalized(s);
    let mut rest = s.as_str();
    let mut words = Vec::new();
    let mut marked = false;
    while !rest.is_empty() && words.len() < 5 {
        rest = rest.trim_start_matches(|c: char| !c.is_alphanumeric());
        if rest.is_empty() {
            break;
        }
        let (word, tail) = rest.split_at(
            rest.find(|c: char| !c.is_alphanumeric())
                .unwrap_or(rest.len()),
        );
        if words.is_empty() {
            if IGNORED.split_whitespace().any(|w| w == word) || word.chars().all(char::is_numeric) {
                rest = tail;
                continue;
            }
            let after = tail.trim_start();
            marked = after.is_empty()
                || after.starts_with(|c| "-|:])/•·_,;".contains(c))
                || s[..s.len() - rest.len()].ends_with(['[', '(']);
        }
        words.push(word);
        rest = tail;
    }
    let word = *words.first()?;
    for n in (1..=words.len()).rev() {
        if let Some(v) = DATA.names.get(&words[..n].join(" ")) {
            return Some(v);
        }
    }
    if word.len() == 2
        && !marked
        && !"FR EN UK US DE ES IT PT NL TR AR RU PL GR AL RO BR DK FI JP KR CN"
            .split_whitespace()
            .any(|v| word == v)
    {
        return None;
    }
    DATA.codes.get(word).map(String::as_str)
}
pub fn language(item: &Item) -> &'static str {
    title_label(&item.title)
        .and_then(detect)
        .or_else(|| detect(&item.group))
        .unwrap_or("unclassified")
}
/// Index in catalogue order. Disregard isolated title prefixes and very rare
/// classifications, matching the native catalogue threshold per media type.
pub fn locale_index(c: &Catalog) -> Vec<&'static str> {
    let mut labels = HashMap::new();
    for item in c.items.iter().filter(|it| it.kind != Kind::Live) {
        if let Some(label) = title_label(&item.title) {
            *labels.entry(label).or_insert(0usize) += 1;
        }
    }
    let mut known = HashMap::new();
    let mut counts = HashMap::new();
    let mut result = Vec::with_capacity(c.items.len());
    for it in &c.items {
        let live = it.kind == Kind::Live;
        let key = if live {
            None
        } else {
            title_label(&it.title).filter(|label| labels[label] >= 3)
        };
        let by_label = key.and_then(|k| *known.entry((false, k)).or_insert_with(|| detect(k)));
        let code = by_label
            .or_else(|| {
                *known.entry((live, &it.group)).or_insert_with(|| {
                    if live {
                        Some(country(it))
                    } else {
                        detect(&it.group)
                    }
                })
            })
            .filter(|v| !v.is_empty())
            .unwrap_or("unclassified");
        *counts.entry((it.kind, code)).or_insert(0usize) += 1;
        result.push(code);
    }
    for (code, it) in result.iter_mut().zip(&c.items) {
        if it.kind != Kind::Live && counts[&(it.kind, *code)] < 3 {
            *code = "unclassified"
        }
    }
    result
}

#[test]
fn picker_labels_use_the_ui_language_without_changing_provider_codes() {
    assert_eq!(country_name("ES"), "Espagne");
    assert_eq!(country_name_en("ES"), "Spain");
    assert_eq!(language_name("fr"), "Français");
    assert_eq!(language_name_en("fr"), "French");
    assert_eq!(language_name_en("vo"), "Original version");
    assert_eq!(language_name_en("mul"), "Multilingual");
    assert_eq!(language_name_en("unclassified"), language_name_en(""));
    assert_eq!(country_name_en("unclassified"), country_name_en(""));
    assert_eq!(country_name_en("provider-code"), "provider-code");
}
