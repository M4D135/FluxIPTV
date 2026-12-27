//! Mac-only, explicit session handoff. No background import, keychain
//! mutation or copying the credential into the Rust account store.
use super::*;
use objc2::{class, msg_send, msg_send_id, rc::Retained, runtime::AnyObject};
use objc2_foundation::{NSData, NSString};
use serde::Deserialize;

const UNAVAILABLE: &str = "Connexion de l’ancienne application introuvable.";
const SERVICE: &str = "com.m4d135.FluxIPTV.sources";
const PREFERENCES: &str = "com.m4d135.FluxIPTV";

#[derive(Deserialize)]
struct Entry {
    kind: String,
    id: String,
    #[serde(rename = "credentialStorage")]
    storage: Option<String>,
}
#[derive(Deserialize)]
struct Login {
    endpoint: String,
    username: String,
    password: String,
}

fn unique(bytes: &[u8]) -> Result<String, &'static str> {
    let accounts: Vec<Entry> = serde_json::from_slice(bytes).map_err(|_| UNAVAILABLE)?;
    let mut list = accounts.into_iter().filter(|e| e.kind == "xtream");
    let account = list.next().ok_or(UNAVAILABLE)?;
    if list.next().is_some() {
        return Err("Plusieurs comptes Xtream. Sélectionnez votre source manuellement.");
    }
    if account.storage.as_deref().is_some_and(|s| s != "keychain") {
        return Err("Cette source n’utilise pas le Trousseau.");
    }
    let id = account.id;
    if id.len() != 36
        || !id.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
    {
        return Err(UNAVAILABLE);
    }
    Ok(id.to_ascii_uppercase())
}

fn account() -> Result<String, &'static str> {
    // Ask Foundation for the same Data record that Swift UserDefaults writes.
    // Validate its class before using the NSData byte slice.
    objc2::rc::autoreleasepool(|_| unsafe {
        let defaults: Retained<AnyObject> =
            msg_send_id![class!(NSUserDefaults), standardUserDefaults];
        let domain: Option<Retained<AnyObject>> =
            msg_send_id![&*defaults,persistentDomainForName:&*NSString::from_str(PREFERENCES)];
        let domain = domain.ok_or(UNAVAILABLE)?;
        let record: Option<Retained<AnyObject>> =
            msg_send_id![&*domain,objectForKey:&*NSString::from_str("fluxiptv.savedSources.v1")];
        let record = record.ok_or(UNAVAILABLE)?;
        let data: bool = msg_send![&*record,isKindOfClass:class!(NSData)];
        if !data {
            return Err(UNAVAILABLE);
        }
        let data: Retained<NSData> = Retained::cast(record);
        unique(data.bytes())
    })
}

fn available() -> bool {
    static HAS: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| account().is_ok());
    *HAS
}
fn connect() -> Result<Source, String> {
    let id = account()?;
    eprintln!("Ouverture de la source Xtream avec le Trousseau macOS…");
    let mut saved = security_framework::passwords::get_generic_password(SERVICE, &id)
        .map_err(|e| format!("Accès au Trousseau indisponible (macOS {}).", e.code()))?;
    let decoded = serde_json::from_slice::<Login>(&saved);
    saved.fill(0);
    let login = decoded.map_err(|_| UNAVAILABLE)?;
    Ok(Source::Xtream {
        server: login.endpoint,
        username: login.username,
        password: login.password,
    })
}

impl Dock {
    pub(super) fn original_source_button(&mut self, ui: &mut Ui) {
        if self.desk.transient
            || self.desk.person.child
            || self.import.is_some()
            || self.desk.store.is_some()
            || !available()
        {
            return;
        }
        let label = if self.desk.home.english {
            "Open the original Mac account for this session"
        } else {
            "Ouvrir le compte de l’ancienne app Mac pour cette session"
        };
        if ui.button(label).clicked() {
            self.desk.remember = false;
            self.desk.updating = None;
            self.begin_with(ui.ctx(), connect);
        }
    }
}

// Limit automatic checks to a handful of public French stations. Never
// request playback, download artwork or save a source/account identifier.
const STATIONS: [&str; 7] = [
    "France 2", "France 3", "France 5", "France 4", "TF1", "Arte", "M6",
];
fn station<'a>(list: &'a Catalog, name: &str) -> Option<&'a Item> {
    let key = name.to_lowercase().replace(' ', "");
    list.items
        .iter()
        .filter(|it| it.kind == Kind::Live)
        .filter_map(|it| {
            let group = dock_core::discovery::fold(&it.group);
            if !(group.starts_with("fr") || group.contains("france")) {
                return None;
            }
            let title = dock_core::discovery::fold(&it.title);
            let mut words = title
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty());
            let mut first = words.next()?;
            if matches!(first, "fr" | "fra") {
                first = words.next()?;
            }
            if first != key && format!("{}{}", first, words.next().unwrap_or("")) != key {
                return None;
            }
            let rank = (
                !group.contains("france hevc vip"),
                !group.contains("hevc"),
                title.len(),
            );
            Some((rank, it))
        })
        .min_by_key(|(score, _)| *score)
        .map(|(_, it)| it)
}

fn safe_title(title: &str, source: &Source) -> bool {
    let Source::Xtream {
        username, password, ..
    } = source
    else {
        return false;
    };
    !title.chars().any(char::is_control)
        && !title.contains("://")
        && !title.contains('@')
        && !title.contains(username)
        && !title.contains(password)
}
pub(super) fn verify() -> Result<(Catalog, Guide), String> {
    let source = connect()?;
    eprintln!("Lecture des chaînes en direct…");
    let catalog = dock_core::live_catalog(&source)?;
    eprintln!("Catalogue TV reçu. Vérification du guide à la demande.");
    verify_guide(
        &source,
        &catalog,
        now() as i64,
        dock_core::channel_programmes,
    )
}

fn verify_guide(
    source: &Source,
    catalog: &Catalog,
    time: i64,
    mut fetch: impl FnMut(&Source, &Item) -> Result<Vec<Programme>, String>,
) -> Result<(Catalog, Guide), String> {
    let mut result = Catalog::default();
    let mut guide = Guide::default();
    let mut current = 0;
    for name in STATIONS {
        let Some(channel) = station(catalog, name) else {
            continue;
        };
        let mut rows = match fetch(source, channel) {
            Ok(list) => list,
            Err(e) if e.contains("HTTP 429") => {
                eprintln!("Serveur occupé. Vérification interrompue (HTTP 429).");
                break;
            }
            Err(_) => {
                eprintln!("{name} · erreur de consultation");
                continue;
            }
        };
        let item = Item {
            title: name.into(),
            group: "France".into(),
            id: format!("guide-{}", result.items.len()),
            guide_id: name.into(),
            ..Default::default()
        };
        rows.retain(|p| safe_title(&p.title, source));
        for row in &mut rows {
            row.description.clear();
            row.category.clear();
        }
        guide.schedules.insert(name.into(), rows);
        let schedule = guide.schedule(&item);
        if let Some(p) = guide.current(&item, time) {
            current += 1;
            let stamp = |t| {
                chrono::DateTime::from_timestamp(t, 0)
                    .map(|d| d.with_timezone(&chrono::Local).format("%Hh%M").to_string())
                    .unwrap_or_default()
            };
            let next = schedule.iter().any(|entry| entry.start >= p.end);
            eprintln!(
                "{name} · {}–{} · {} émissions · suite {}",
                stamp(p.start),
                stamp(p.end),
                schedule.len(),
                if next { "disponible" } else { "absente" }
            );
        } else {
            eprintln!("{name} · {} émissions, aucune en cours", schedule.len());
        }
        result.items.push(item);
    }
    if current == 0 {
        return Err("Aucun programme en cours reçu pour la sélection.".into());
    }
    eprintln!(
        "PASS · {current} chaînes avec programme en cours sur {} consultées",
        result.items.len()
    );
    Ok((result, guide))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_single_matching_keychain_reference_is_accepted() {
        let one = r#"{"id":"aaaa0000-0000-0000-0000-000000000000","kind":"xtream"}"#;
        assert!(unique(format!("[{one}]").as_bytes())
            .unwrap()
            .starts_with("AAAA"));
        assert!(unique(format!("[{one},{one}]").as_bytes()).is_err());
        assert!(unique(format!("[{}]", one.replace("xtream", "m3uURL")).as_bytes()).is_err());
        assert!(unique(
            format!(
                "[{}]",
                one.replace('}', r#","credentialStorage":"localPrivate"}"#)
            )
            .as_bytes()
        )
        .is_err());
        assert!(unique(br#"[{"id":"bad","kind":"xtream"}]"#).is_err());
    }
    #[test]
    fn choose_public_channel_without_mistaking_a_similar_number() {
        let mut catalog = Catalog::default();
        for title in ["France 24", "FR | France 2 HEVC"] {
            catalog.items.push(Item {
                title: title.into(),
                group: "FR| FRANCE HEVC VIP".into(),
                ..Default::default()
            });
        }
        assert_eq!(
            station(&catalog, "France 2").unwrap().title,
            "FR | France 2 HEVC"
        );
        assert!(station(&catalog, "France 3").is_none());
    }

    #[test]
    fn diagnostic_stops_on_rate_limit_and_never_opens_media_or_exports_the_account() {
        let src = Source::Xtream {
            server: "https://tv.invalid".into(),
            username: "example-user".into(),
            password: "example-pass".into(),
        };
        let catalog = Catalog {
            items: STATIONS
                .iter()
                .map(|name| Item {
                    title: format!("FR | {name} HEVC"),
                    group: "FR | France".into(),
                    url: "https://tv.invalid/private".into(),
                    logo: "https://tv.invalid/private".into(),
                    id: "original-channel-id".into(),
                    ..Default::default()
                })
                .collect(),
            guide_url: Some("https://tv.invalid/private".into()),
        };
        let mut count = 0;
        let (channels, guide) = verify_guide(&src, &catalog, 10, |_, _| {
            count += 1;
            if count > 1 {
                return Err("HTTP 429".into());
            }
            Ok([
                "Journal",
                "Prévisions",
                "https://tv.invalid/private",
                "example-pass",
                "example-user",
            ]
            .into_iter()
            .enumerate()
            .map(|(i, title)| Programme {
                title: title.into(),
                start: i as i64 * 20,
                end: i as i64 * 20 + 20,
                description: "private".into(),
                category: "private".into(),
            })
            .collect())
        })
        .unwrap();
        assert_eq!(count, 2);
        assert_eq!(channels.items.len(), 1);
        assert!(channels.guide_url.is_none());
        let item = &channels.items[0];
        assert!(item.logo.is_empty() && item.url.is_empty());
        assert_eq!(guide.schedule(item).len(), 2);
        assert_eq!(guide.current(item, 10).unwrap().title, "Journal");
        let text = serde_json::to_string(&(channels, guide)).unwrap();
        for marker in [
            "private",
            "tv.invalid",
            "original-channel-id",
            "example-user",
            "example-pass",
        ] {
            assert!(!text.contains(marker));
        }
        assert!(verify_guide(&src, &catalog, 10, |_, _| Ok(vec![])).is_err());
    }
}
