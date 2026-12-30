//! Shared catalogue, provider and EPG support. Run blocking calls outside the UI thread.
//! Sources, URLs and programmes may contain private data. Never print or log them.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;
#[cfg(feature = "network")]
use std::time::Duration;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};
use url::Url;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug, Serialize, Deserialize)]
pub enum Kind {
    #[default]
    Live,
    Movie,
    Series,
    Episode,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub kind: Kind,
    pub group: String,
    pub logo: String,
    pub url: String,
    pub guide_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_number: Option<u32>,
    /// Day since 2000-01-01 UTC, matching the original catalogue format.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added_on: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating_milli: Option<u16>,
    /// Genres as supplied by the catalogue. Legacy caches leave this absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub genre: Option<Box<str>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backdrop: Option<Box<str>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime: Option<Box<str>>,
    pub description: String,
    #[serde(default)]
    pub catchup: Option<Catchup>,
    /// A live station can supply local schedule times without offering replay.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub guide_timezone: String,
}

impl Item {
    pub fn schedule_zone(&self) -> &str {
        if self.guide_timezone.is_empty() {
            self.catchup.as_ref().map_or("", |c| &c.timezone)
        } else {
            &self.guide_timezone
        }
    }
}

fn channel_number(kind: Kind, raw: &str) -> Option<u32> {
    let number = raw.trim().parse().ok()?;
    (kind == Kind::Live && (1..100_000).contains(&number)).then_some(number)
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Catchup {
    pub days: u32,
    pub mode: String,
    pub template: String,
    pub timezone: String,
    pub correction_seconds: i64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Catalog {
    pub items: Vec<Item>,
    pub guide_url: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
pub enum Source {
    Playlist(String),
    Xtream {
        server: String,
        username: String,
        password: String,
    },
}

fn fold(value: &str) -> String {
    if value.is_ascii() {
        return value.to_ascii_lowercase();
    }
    value
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

fn stable_id(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    format!(
        "{:032x}",
        u128::from_be_bytes(digest[..16].try_into().unwrap())
    )
}

impl Catalog {
    pub fn search(&self, query: &str, kind: Option<Kind>, group: Option<&str>) -> Vec<usize> {
        let q = fold(query);
        let terms: Vec<_> = q.split_whitespace().collect();
        let mut title = String::new();
        let mut category = String::new();
        let mut previous = None;
        self.items
            .iter()
            .enumerate()
            .filter_map(|(i, item)| {
                if kind.is_some_and(|k| k != item.kind) || group.is_some_and(|g| g != item.group) {
                    return None;
                }
                if terms.is_empty() {
                    return Some(i);
                }
                title.clear();
                if item.title.is_ascii() {
                    title.push_str(&item.title);
                    title.make_ascii_lowercase();
                } else {
                    title.extend(
                        item.title
                            .nfd()
                            .filter(|c| !is_combining_mark(*c))
                            .flat_map(char::to_lowercase),
                    );
                }
                if terms.iter().all(|t| title.contains(t)) {
                    return Some(i);
                }
                if previous != Some(item.group.as_str()) {
                    previous = Some(item.group.as_str());
                    category = fold(&item.group);
                }
                terms
                    .iter()
                    .all(|t| title.contains(t) || category.contains(t))
                    .then_some(i)
            })
            .collect()
    }
}

fn approved(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && url.has_host()
        && url.username().is_empty()
        && url.password().is_none()
}

fn remote(input: &str) -> Result<Url, String> {
    let input = input.trim();
    if input.len() <= 32768 && !input.chars().any(char::is_control) {
        if let Ok(url) = Url::parse(input) {
            if approved(&url) && !matches!(url.host_str(), Some("http" | "https")) {
                return Ok(url);
            }
        }
    }
    Err("Adresse HTTP ou HTTPS invalide.".into())
}

// Normalize only the protocol, preserving ports, proxy paths and signed query strings.
fn server_url(input: &str) -> Result<Url, String> {
    let input = input.trim();
    for scheme in ["https", "http"] {
        if input
            .get(..scheme.len())
            .is_some_and(|s| s.eq_ignore_ascii_case(scheme))
        {
            let tail = input[scheme.len()..].trim_start();
            let rest = tail.strip_prefix([':', ';']).unwrap_or(tail);
            if let Some(host) = rest.strip_prefix('/') {
                return remote(&format!("{scheme}://{}", host.trim_start_matches('/')));
            }
        }
    }
    if input.contains("://") {
        remote(input)
    } else {
        remote(&format!("https://{input}"))
    }
}

impl Source {
    pub fn parse(raw: &str) -> Result<Self, String> {
        let raw = raw.trim();
        if raw.is_empty() {
            return Err("Indiquez une adresse ou un fichier M3U.".into());
        }
        #[cfg(not(target_arch = "wasm32"))]
        if raw.starts_with("file://") {
            let path = Url::parse(raw)
                .ok()
                .and_then(|u| u.to_file_path().ok())
                .ok_or("Chemin de liste invalide.")?;
            return Ok(Self::Playlist(path.to_string_lossy().into_owned()));
        }
        let path = std::path::Path::new(raw);
        if path.is_absolute() || (!raw.contains("://") && path.is_file()) {
            return Ok(Self::Playlist(raw.into()));
        }
        let mut url = server_url(raw)?;
        let endpoint = url
            .path()
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if ["get.php", "player_api.php", "xmltv.php"].contains(&endpoint.as_str()) {
            let field = |key| {
                url.query_pairs()
                    .find(|(k, _)| k.eq_ignore_ascii_case(key))
                    .map(|(_, v)| v.into_owned())
            };
            let username = field("username");
            let password = field("password");
            if username.is_some() || password.is_some() {
                let username = username
                    .map(|v| v.trim().to_owned())
                    .filter(|v| !v.is_empty())
                    .ok_or("Identifiant Xtream manquant.")?;
                let password = password
                    .filter(|v| !v.is_empty())
                    .ok_or("Mot de passe Xtream manquant.")?;
                url.path_segments_mut().unwrap().pop_if_empty().pop();
                url.set_query(None);
                url.set_fragment(None);
                return Ok(Self::Xtream {
                    server: url.as_str().trim_end_matches('/').into(),
                    username,
                    password,
                });
            }
        }
        Ok(Self::Playlist(url.into()))
    }

    /// An opaque key for favourites and history. Credential rotation should not reset progress.
    pub fn id(&self) -> String {
        match self {
            Self::Playlist(path) => stable_id(path),
            Self::Xtream {
                server, username, ..
            } => {
                let base = xtream::base_url(server)
                    .map(String::from)
                    .unwrap_or_default();
                stable_id(&format!(
                    "{}\n{}",
                    base.trim_end_matches('/'),
                    username.trim()
                ))
            }
        }
    }
}

const MAX_LIST: usize = 96 * 1024 * 1024;
fn bounded(reader: impl Read, max: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    reader
        .take((max + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "Lecture interrompue.")?;
    if bytes.len() > max {
        return Err("Réponse trop volumineuse.".into());
    }
    Ok(bytes)
}

#[cfg(feature = "network")]
fn redirect_allowed(previous: &[Url], next: &Url) -> bool {
    let Some(first) = previous.first() else {
        return false;
    };
    if previous.len() > 5
        || !approved(next)
        || previous
            .last()
            .is_some_and(|last| last.scheme() == "https" && next.scheme() != "https")
    {
        return false;
    }
    // A public M3U may be served by a CDN. Never forward a provider login
    // automatically to a new host, port, script or a changed set of parameters.
    if !first
        .query_pairs()
        .any(|(k, _)| k.eq_ignore_ascii_case("password") || k.eq_ignore_ascii_case("username"))
    {
        return true;
    }
    let upgrade = first.scheme() == "http"
        && next.scheme() == "https"
        && next.host() == first.host()
        && first.port().is_none()
        && next.port().is_none();
    let path = next.path().to_ascii_lowercase();
    (first.origin() == next.origin() || upgrade)
        && next.query() == first.query()
        && next.fragment().is_none()
        && !path.contains("%2f")
        && !path.contains("%5c")
        && next.path().rsplit('/').next() == first.path().rsplit('/').next()
}

#[cfg(feature = "network")]
fn connection_error(err: reqwest::Error) -> &'static str {
    use std::{error::Error, io};
    if err.is_timeout() {
        return "Délai de connexion dépassé.";
    }
    let mut cause = err.source();
    while let Some(inner) = cause {
        if let Some(io) = inner.downcast_ref::<io::Error>() {
            match io.kind() {
                io::ErrorKind::ConnectionRefused => return "Le serveur refuse la connexion.",
                io::ErrorKind::TimedOut => return "Délai de connexion dépassé.",
                io::ErrorKind::ConnectionAborted
                | io::ErrorKind::ConnectionReset
                | io::ErrorKind::UnexpectedEof => return "Connexion interrompue.",
                io::ErrorKind::InvalidData if err.is_connect() => {
                    return "Connexion sécurisée impossible."
                }
                _ => {}
            }
        }
        cause = inner.source();
    }
    "Serveur inaccessible."
}

#[cfg(feature = "network")]
fn client() -> Result<reqwest::blocking::Client, String> {
    client_with(reqwest::redirect::Policy::custom(|attempt| {
        if redirect_allowed(attempt.previous(), attempt.url()) {
            attempt.follow()
        } else {
            attempt.stop()
        }
    }))
}

#[cfg(feature = "network")]
mod consent;
#[cfg(feature = "network")]
pub use consent::{load_interactive, load_interactive_progress};

/// No credentials, URLs or provider response bodies cross this boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogStep {
    Reading(Kind),
    Complete(Kind, usize),
    Unavailable(Kind),
}

#[cfg(feature = "network")]
fn client_with(policy: reqwest::redirect::Policy) -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .user_agent("DockIPTV/1.0")
        .timeout(Duration::from_secs(90))
        .connect_timeout(Duration::from_secs(12))
        .referer(false)
        .redirect(policy)
        .build()
        .map_err(|_| "Initialisation réseau impossible.".into())
}

#[cfg(feature = "network")]
fn fetch(
    client: &reqwest::blocking::Client,
    address: &str,
    max: usize,
) -> Result<(String, Vec<u8>), String> {
    let response = client
        .get(remote(address)?)
        .send()
        .map_err(connection_error)?;
    response_bytes(response, max)
}

#[cfg(feature = "network")]
fn response_bytes(
    response: reqwest::blocking::Response,
    max: usize,
) -> Result<(String, Vec<u8>), String> {
    let status = response.status();
    if status.is_redirection() {
        return Err(format!(
            "Redirection refusée (HTTP {}). Vérifiez l’adresse de votre fournisseur.",
            status.as_u16()
        ));
    }
    if !status.is_success() || matches!(status.as_u16(), 204..=206) {
        return Err(format!("Le serveur a répondu HTTP {}.", status.as_u16()));
    }
    if response
        .content_length()
        .is_some_and(|len| len > max as u64)
    {
        return Err("Réponse trop volumineuse.".into());
    }
    Ok((response.url().to_string(), bounded(response, max)?))
}

fn local_playlist(raw: &str) -> Result<Catalog, String> {
    let file = std::fs::File::open(raw).map_err(|_| "Impossible d’ouvrir cette liste M3U.")?;
    let data = bounded(file, MAX_LIST)?;
    parse_m3u(&String::from_utf8_lossy(&data), "")
}

/// Request the live section only when checking programme availability.
/// This uses the same credentials, limits and redirect policy as the player.
#[cfg(feature = "network")]
pub fn live_catalog(source: &Source) -> Result<Catalog, String> {
    let client = client()?;
    xtream::catalog(source, true, |url| fetch(&client, url, MAX_LIST))
}

pub fn load(source: &Source) -> Result<Catalog, String> {
    if let Source::Playlist(path) = source {
        #[cfg(feature = "network")]
        if let Some((folder, true, url)) = folder::Folder::decode(path) {
            return folder::webdav(folder, url);
        }
        if !path.contains("://") {
            return local_playlist(path);
        }
    }
    #[cfg(feature = "network")]
    {
        let client = client()?;
        load_with(source, |url| fetch(&client, url, MAX_LIST))
    }
    #[cfg(not(feature = "network"))]
    {
        Err("Le transport réseau doit être fourni par l’application.".into())
    }
}

pub fn episodes(source: &Source, series: &Item) -> Result<Vec<Item>, String> {
    episodes_with_trailer(source, series).map(|(items, _)| items)
}

/// Keep the provider's optional trailer alongside its episodes without a second request.
pub fn episodes_with_trailer(
    source: &Source,
    series: &Item,
) -> Result<(Vec<Item>, Option<String>), String> {
    if !series.url.is_empty() && series.kind == Kind::Series {
        return direct_episode(series).map(|items| (items, None));
    }
    #[cfg(feature = "network")]
    {
        let client = client()?;
        xtream::episodes(source, series, |url| fetch(&client, url, MAX_LIST))
    }
    #[cfg(not(feature = "network"))]
    {
        let _ = source;
        Err("Le transport réseau doit être fourni par l’application.".into())
    }
}

/// Supply a platform HTTP transport returning the final URL and decoded body.
/// Custom transports must enforce redirect and size limits and return errors
/// suitable for display without logging addresses, credentials or response bodies.
pub fn load_with(
    source: &Source,
    mut get: impl FnMut(&str) -> Result<(String, Vec<u8>), String>,
) -> Result<Catalog, String> {
    if let Some(catalog) = media::network_video(source) {
        return Ok(catalog);
    }
    match source {
        Source::Playlist(raw) if !raw.contains("://") => local_playlist(raw),
        Source::Playlist(raw) => {
            let origin = remote(raw)?;
            let (url, bytes) = get(origin.as_str())?;
            let final_url = remote(&url)?;
            if origin.scheme() == "https" && final_url.scheme() != "https" {
                return Err("Redirection non sécurisée.".into());
            }
            if bytes.len() > MAX_LIST {
                return Err("Liste trop volumineuse.".into());
            }
            parse_m3u(&String::from_utf8_lossy(&bytes), final_url.as_str())
        }
        Source::Xtream { .. } => xtream::catalog(source, false, get),
    }
}

fn direct_episode(series: &Item) -> Result<Vec<Item>, String> {
    let mut item = series.clone();
    item.url = remote(&item.url)?.into();
    item.kind = Kind::Episode;
    Ok(vec![item])
}

pub fn episodes_with(
    source: &Source,
    series: &Item,
    get: impl FnMut(&str) -> Result<(String, Vec<u8>), String>,
) -> Result<Vec<Item>, String> {
    if !series.url.is_empty() && series.kind == Kind::Series {
        return direct_episode(series);
    }
    xtream::episodes(source, series, get).map(|(items, _)| items)
}

pub mod folder;
mod m3u;
pub mod media;
pub mod sleeve;
pub use m3u::parse_m3u;
mod xtream;
pub use xtream::{
    channel_guide_with, channel_programmes_with, movie_info, movie_info_with, parse_xtream_guide,
    valid_xtream_rows, MovieInfo,
};

/// Fetch one channel on demand instead of downloading a full XMLTV feed.
pub fn channel_programmes(source: &Source, channel: &Item) -> Result<Vec<Programme>, String> {
    channel_programmes_or_variants(source, channel, &[])
}

/// An empty response is distinct from an access, network or parsing error.
/// Do not multiply requests on provider errors or change the playback item.
pub fn channel_guide_or_variants_with(
    source: &Source,
    channel: &Item,
    alternatives: &[Item],
    mut get: impl FnMut(&str) -> Result<(String, Vec<u8>), String>,
) -> Result<Vec<Programme>, String> {
    let mut rows = channel_guide_with(source, channel, &mut get)?;
    if rows.is_empty() && !alternatives.is_empty() {
        for other in alternatives
            .iter()
            .filter(|it| variants::same_station(channel, it))
            .take(2)
        {
            rows = channel_guide_with(source, other, &mut get)?;
            if !rows.is_empty() {
                break;
            }
        }
    }
    Ok(rows)
}

pub fn channel_programmes_or_variants(
    source: &Source,
    channel: &Item,
    alternatives: &[Item],
) -> Result<Vec<Programme>, String> {
    #[cfg(feature = "network")]
    {
        let client = client()?;
        channel_guide_or_variants_with(source, channel, alternatives, |url| {
            fetch(&client, url, 4 * 1024 * 1024)
        })
    }
    #[cfg(not(feature = "network"))]
    {
        let _ = (source, channel, alternatives);
        Err("Le transport réseau doit être fourni par l’application.".into())
    }
}

mod variants;
pub use variants::{guide_variants, national_station};

mod guide;
pub use guide::{
    load_guide, load_guide_language, parse_xmltv, parse_xmltv_language, programme_spans,
    replay_url, Guide, Programme,
};

pub mod locale;
pub use locale::{country, country_name, language, language_name, locale_index, title_label};
#[cfg(any(target_os = "macos", target_os = "tvos", test))]
pub mod apple_cloud;
pub mod discovery;
pub mod enrichment;
pub mod online;
pub mod portable;
pub mod sidebar;

pub mod versions;

#[cfg(all(test, feature = "network"))]
#[test]
fn provider_redirects_require_same_origin_script_and_query() {
    fn u(s: &str) -> Url {
        Url::parse(s).unwrap()
    }
    let login = [u("https://tv.invalid/player_api.php?username=test")];
    assert!(redirect_allowed(
        &login,
        &u("https://tv.invalid/proxy/player_api.php?username=test")
    ));
    for target in [
        "https://other.invalid/player_api.php?username=test",
        "https://tv.invalid:8800/player_api.php?username=test",
        "http://tv.invalid/player_api.php?username=test",
        "https://tv.invalid/other.php?username=test",
        "https://tv.invalid/%2f/player_api.php?username=test",
        "https://tv.invalid/player_api.php?username=changed",
    ] {
        assert!(!redirect_allowed(&login, &u(target)));
    }
    assert!(redirect_allowed(
        &[u("https://tv.invalid/list.m3u")],
        &u("https://cdn.invalid/list.m3u")
    ));
    assert!(!redirect_allowed(
        &[u("https://tv.invalid/list.m3u")],
        &u("http://cdn.invalid/list.m3u")
    ));
}
