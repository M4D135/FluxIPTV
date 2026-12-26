//! Optional channel fallback. Do not query for a whole catalogue or a private URL.
use super::*;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};
fn place(s: &str) -> Option<(&'static str, &'static str)> {
    Some(match s {
        "fr" => ("france", "fr"),
        "uk" => ("united-kingdom", "uk"),
        "gb" => ("united-kingdom", "uk"),
        "us" => ("united-states", "us"),
        "ca" => ("canada", "ca"),
        "de" => ("germany", "de"),
        "it" => ("italy", "it"),
        "es" => ("spain", "es"),
        "pt" => ("portugal", "pt"),
        "nl" => ("netherlands", "nl"),
        "be" => ("belgium", "be"),
        "ch" => ("switzerland", "ch"),
        "at" => ("austria", "at"),
        "pl" => ("poland", "pl"),
        "cz" => ("czech-republic", "cz"),
        "sk" => ("slovakia", "sk"),
        "hu" => ("hungary", "hu"),
        "ro" => ("romania", "ro"),
        "bg" => ("bulgaria", "bg"),
        "gr" => ("greece", "gr"),
        "tr" => ("turkey", "tr"),
        "ru" => ("russia", "ru"),
        "ua" => ("ukraine", "ua"),
        "hr" => ("croatia", "hr"),
        "rs" => ("serbia", "rs"),
        "al" => ("albania", "al"),
        "ie" => ("ireland", "ie"),
        "no" => ("nordic", "nordic"),
        "dk" => ("nordic", "nordic"),
        "fi" => ("nordic", "nordic"),
        "se" => ("nordic", "nordic"),
        "is" => ("nordic", "nordic"),
        "mx" => ("mexico", "mx"),
        "br" => ("brazil", "br"),
        "ar" => ("argentina", "ar"),
        "cl" => ("chile", "cl"),
        "au" => ("australia", "au"),
        "nz" => ("new-zealand", "nz"),
        "in" => ("india", "in"),
        "id" => ("indonesia", "id"),
        "my" => ("malaysia", "my"),
        "sg" => ("singapore", "sg"),
        "ph" => ("philippines", "ph"),
        "hk" => ("hong-kong", "hk"),
        "az" => ("azerbaijan", "az"),
        "za" => ("south-africa", "za"),
        "ae" => ("united-arab-emirates", "ae"),
        "lb" => ("lebanon", "lb"),
        "il" => ("israel", "il"),
        "lt" => ("lithuania", "lt"),
        "lu" => ("luxembourg", "lu"),
        "mt" => ("malta", "mt"),
        "cr" => ("costa-rica", "cr"),
        "int" => ("international", "int"),
        _ => return None,
    })
}
#[test]
fn historical_logos() {
    for (source, expected) in [
        ("FR: TF1 FHD", "tf1"),
        ("|FR| TF1 HEVC", "tf1"),
        ("TF1 4K", "tf1"),
        ("TF1 +1", "tf1-plus"),
        ("TMC +1", "tmc-plus"),
        ("ITV 1 +1", "itv-1-plus"),
        ("🇫🇷 M6", "m6"),
        ("France 2", "france-2"),
        ("France 3 HD", "france-3"),
        ("M6", "m6"),
        ("M6 Music", "m6-music"),
        ("6ter", "6ter"),
        ("C8", "c8"),
        ("CNews", "c-news"),
        ("CStar", "c-star"),
        ("CNews Prime", "c-news-prime"),
        ("W9", "w9"),
        ("LCI", "lci"),
        ("Gulli", "gulli"),
        ("HD1", "hd1"),
        ("Téva", "teva"),
        ("Chérie 25", "cherie-25"),
        ("TF1 Séries Films", "tf1-series-films"),
        ("Ciné+ Classic", "cine-plus-classic"),
        ("Canal+ Sport", "canal-plus-sport"),
        ("Canal+ Sport 2", "canal-plus-sport-2"),
        ("Canal+ Top 14 Rugby", "canal-plus-top-14-rugby"),
        ("Paramount Channel Décalé", "paramount-channel-decale"),
        ("Public Sénat", "public-senat"),
        ("13ème Rue", "13eme-rue"),
        ("BFM TV", "bfm-tv"),
        ("TV5Monde", "tv5-monde"),
        ("Nickelodeon Junior", "nickelodeon-junior"),
        ("Serie Club", "serie-club"),
        ("BBC One", "bbc-one"),
        ("Channel 4", "channel-4"),
        ("Film4", "film-4"),
        ("ITV3", "itv-3"),
        ("Sky One", "sky-one"),
        ("3SAT", "3sat"),
        ("NRK 1", "nrk-1"),
        ("ABC Spark HD", "abc-spark"),
        ("CNN", "cnn"),
    ] {
        let (_, name) = country(source).unwrap_or_else(|| (String::new(), source));
        assert_eq!(slug(name, "").as_deref(), Some(expected), "{source}")
    }
}

fn country(s: &str) -> Option<(String, &str)> {
    let head = s.trim_start_matches(|c: char| !c.is_alphanumeric() && !('🇦'..='🇿').contains(&c));
    let flag = head
        .chars()
        .take(2)
        .filter(|c| ('🇦'..='🇿').contains(c))
        .map(|c| char::from_u32(u32::from(c) - u32::from('🇦') + u32::from('a')).unwrap())
        .collect::<String>();
    if flag.len() == 2 && place(&flag).is_some() {
        return Some((flag, &head[8..]));
    }
    if let Some(prefix) = head
        .get(..2)
        .map(str::to_ascii_lowercase)
        .filter(|c| place(c).is_some())
    {
        if !head[2..].starts_with(char::is_alphanumeric) {
            return Some((prefix, &head[2..]));
        }
    }
    let tail = s.trim_end();
    let clean = tail.strip_suffix([')', '|']).unwrap_or(tail).trim_end();
    let (name, code) = clean.rsplit_once(['(', '|', ':'])?;
    let code = code.trim().to_ascii_lowercase();
    (code.len() == 2 && place(&code).is_some()).then_some((code, name))
}
fn slug(name: &str, and: &str) -> Option<String> {
    if name.len() > 180 || name.contains(['@', '/', '\\', '?', '=', '#']) {
        return None;
    }
    let clean = name
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect::<String>()
        .replace('+', " plus ")
        .replace('&', &format!(" {and} "));
    let mut words = Vec::new();
    for part in clean
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
    {
        let b = part.as_bytes();
        let mut start = 0;
        for i in 1..=b.len() {
            let prev = b[i - 1];
            let split = i == b.len()
                || b[i].is_ascii_uppercase()
                    && (prev.is_ascii_lowercase()
                        || b.get(i + 1).is_some_and(u8::is_ascii_lowercase))
                || b[i].is_ascii_digit()
                    && i - start >= 3
                    && b[i - 3..i].iter().all(u8::is_ascii_alphabetic);
            if !split {
                continue;
            }
            let word = part[start..i].to_ascii_lowercase();
            start = i;
            if matches!(
                word.as_str(),
                "hd" | "fhd"
                    | "sd"
                    | "uhd"
                    | "2k"
                    | "4k"
                    | "8k"
                    | "qhd"
                    | "hevc"
                    | "h264"
                    | "h265"
                    | "avc"
                    | "x264"
                    | "x265"
                    | "mpeg"
            ) || word == "1" && words.last().is_some_and(|s| s == "plus")
            {
                continue;
            }
            words.push(word);
        }
    }
    let result = words.join("-");
    (!result.is_empty() && words.len() <= 8 && result.len() <= 64).then_some(result)
}
pub fn address(it: &Item) -> Option<String> {
    if it.kind != Kind::Live {
        return None;
    }
    let (code, name) = it
        .guide_id
        .trim()
        .split_once('.')
        .filter(|(s, c)| {
            s.len() <= 40
                && !s.is_empty()
                && !s.contains(char::is_whitespace)
                && c.len() == 2
                && c.is_ascii()
        })
        .map(|(s, c)| (c.to_ascii_lowercase(), s))
        .or_else(|| country(&it.title))
        .unwrap_or_else(|| (dock_core::country(it).to_ascii_lowercase(), &it.title));
    let (folder, suffix) = place(&code)?;
    let stem = slug(
        name,
        match code.as_str() {
            "fr" => "et",
            "uk" | "us" | "gb" => "and",
            _ => "",
        },
    )?;
    Some(format!("https://raw.githubusercontent.com/tv-logo/tv-logos/main/countries/{folder}/{stem}-{suffix}.png"))
}
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
thread_local! {static MISSING:RefCell<VecDeque<[u8;32]>>=const{RefCell::new(VecDeque::new())};}
fn miss(address: &str) {
    let digest = Sha256::digest(address.as_bytes()).into();
    MISSING.with_borrow_mut(|q| {
        if q.contains(&digest) {
            return;
        }
        if q.len() >= 300 {
            q.pop_front();
        }
        q.push_back(digest)
    });
}
pub fn available(address: &str) -> bool {
    if !provider::remote(address) {
        return false;
    }
    let digest = Sha256::digest(address.as_bytes()).into();
    !MISSING.with_borrow(|q| q.contains(&digest))
}
pub fn install() {
    let callback = Closure::<dyn Fn(Event)>::new(move |event: Event| {
        let Some(image) = event
            .target()
            .and_then(|el| el.dyn_into::<web_sys::HtmlImageElement>().ok())
        else {
            return;
        };
        if !image.is_connected() {
            return;
        }
        miss(&image.src());
        if let Some(next) = image
            .get_attribute("data-alternative")
            .filter(|url| available(url))
        {
            let _ = image.remove_attribute("data-alternative");
            image.set_src(&next);
        } else {
            if let Some(frame) = image.parent_element() {
                let _ = frame.class_list().remove_1("pictured");
            }
            image.remove();
        }
    });
    doc()
        .add_event_listener_with_callback_and_bool("error", callback.as_ref().unchecked_ref(), true)
        .unwrap();
    callback.forget();
}
#[test]
fn miss_and_channel_safety() {
    assert_eq!(
        slug("Chasse & Pêche", "et").as_deref(),
        Some("chasse-et-peche")
    );
    assert_eq!(
        slug("Canal+ Sport +24", "").as_deref(),
        Some("canal-plus-sport-plus-24")
    );
    let mut it = Item {
        title: "FR: ITV 1".into(),
        kind: Kind::Live,
        guide_id: "ITV1Plus.uk".into(),
        ..Default::default()
    };
    assert!(address(&it)
        .unwrap()
        .ends_with("/united-kingdom/itv-1-plus-uk.png"));
    it.guide_id = "Ashaar.ma".into();
    assert!(address(&it).is_none());
    for v in [
        "",
        "HD",
        "FHD 4K",
        "secret@domain",
        "https://ip.example",
        "?u=secret",
        "un deux trois quatre cinq six sept huit neuf",
    ] {
        assert_eq!(slug(v, ""), None)
    }
    let first = "https://logos.invalid/logo.png";
    miss(first);
    assert!(!available(first));
    for i in 0..300 {
        miss(&format!("https://logos.invalid/{i}.png"))
    }
    assert!(available(first))
}
