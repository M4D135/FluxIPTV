//! Android's WebView never fetches a provider URL. API requests stay on the
//! original origin; artwork can come from public CDNs. Pin validated addresses
//! for every image/guide hop to avoid a second lookup after validation.
use dock_core::Source;
use reqwest::{
    blocking::Client,
    header::{ACCEPT, CONTENT_TYPE, LOCATION},
    redirect::Policy,
    Url,
};
use std::{
    io::Read,
    net::{IpAddr, SocketAddr, ToSocketAddrs},
    time::Duration,
};

const REJECTED: &str = "Adresse extérieure refusée.";
const INTERRUPTED: &str = "Réponse interrompue.";
const LARGE: &str = "Réponse trop volumineuse.";
const MAX_HOPS: usize = 6;
pub const LIST: usize = 96 * 1024 * 1024;
pub const IMAGE: usize = 8 * 1024 * 1024;
pub const GUIDE: usize = 64 * 1024 * 1024;
const AGENT: &str = "DockIPTV/1.0";

pub fn http(raw: &str) -> Option<Url> {
    if raw.len() > 32768 || raw.chars().any(|c| c.is_control()) {
        return None;
    }
    let u = Url::parse(raw).ok()?;
    (matches!(u.scheme(), "http" | "https")
        && u.has_host()
        && u.username().is_empty()
        && u.password().is_none()
        && u.port() != Some(0))
    .then_some(u)
}
pub fn origin(src: &Source) -> Option<Url> {
    let s = match src {
        Source::Playlist(s) => s,
        Source::Xtream { server, .. } => server,
    };
    let mut u = http(s)?;
    u.set_query(None);
    u.set_fragment(None);
    u.set_path("/");
    Some(u)
}
fn link(url: &Url, location: &str, count: usize, api: bool) -> Option<Url> {
    if count >= MAX_HOPS || location.len() > 32768 || location.chars().any(|c| c.is_control()) {
        return None;
    }
    let next = http(url.join(location).ok()?.as_str())?;
    if url.scheme() == "https" && next.scheme() != "https" {
        return None;
    }
    if api && url.origin() != next.origin() {
        return None;
    }
    Some(next)
}
fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
            !(v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_broadcast()
                || v.is_documentation()
                || a == 0
                || a >= 224
                || (a == 100 && (64..=127).contains(&b))
                || (a == 198 && (18..=19).contains(&b))
                || (a == 192 && b == 0 && c == 0))
        }
        IpAddr::V6(v) => {
            if let Some(ip) = v.to_ipv4_mapped() {
                return public(IpAddr::V4(ip));
            }
            let s = v.segments();
            (0x2000..=0x3fff).contains(&s[0])
                && !(s[0] == 0x2001 && matches!(s[1], 0 | 0xdb8))
                && s[0] != 0x2002
        }
    }
}
fn resolved(u: &Url) -> Result<Vec<SocketAddr>, String> {
    let host = u.host_str().ok_or(REJECTED)?.trim_matches(&['[', ']'][..]);
    let port = u.port_or_known_default().ok_or(REJECTED)?;
    let v: Vec<_> = (host, port)
        .to_socket_addrs()
        .map_err(|_| "Serveur inaccessible.")?
        .collect();
    if v.is_empty() {
        return Err(REJECTED.into());
    }
    Ok(v)
}
fn only_public(addrs: &[SocketAddr]) -> bool {
    !addrs.is_empty() && addrs.iter().all(|a| public(a.ip()))
}
fn local_supplier(src: Option<&Url>) -> bool {
    src.and_then(|u| resolved(u).ok())
        .is_some_and(|v| v.iter().all(|a| !public(a.ip())))
}
// VLC and VideoView resolve their own redirects. Check the initial origin
// separately, without making a duplicate HTTP request to a live channel.
pub fn media_authorized(raw: &str, src: Option<&Url>) -> bool {
    let Some(url) = http(raw) else { return false };
    if src.is_some_and(|u| u.origin() == url.origin()) {
        return true;
    }
    resolved(&url).is_ok_and(|addrs| only_public(&addrs))
}
fn bounded(input: impl Read, size: Option<u64>, max: usize) -> Result<Vec<u8>, String> {
    if size.is_some_and(|len| len > max as u64) {
        return Err(LARGE.into());
    }
    let mut bytes = Vec::new();
    input
        .take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| INTERRUPTED)?;
    if bytes.len() > max {
        return Err(LARGE.into());
    }
    if size.is_some_and(|len| len != bytes.len() as u64) {
        return Err(INTERRUPTED.into());
    }
    Ok(bytes)
}
fn builder(seconds: u64) -> reqwest::blocking::ClientBuilder {
    Client::builder()
        .user_agent(AGENT)
        .referer(false)
        .no_proxy()
        .timeout(Duration::from_secs(seconds))
        .connect_timeout(Duration::from_secs(seconds.min(12)))
        .redirect(Policy::none())
}
fn metadata_url(raw: &str) -> Option<Url> {
    let url = http(raw)?;
    let host = url.host_str()?;
    (url.scheme() == "https"
        && url.port().is_none()
        && matches!(
            host,
            "itunes.apple.com"
                | "www.wikidata.org"
                | "fr.wikipedia.org"
                | "en.wikipedia.org"
                | "api.themoviedb.org"
                | "api.tvmaze.com"
                | "api.kinocheck.com"
                | "archive.org"
        )
        && (host == "api.themoviedb.org" || !url.query_pairs().any(|(k, _)| k == "api_key")))
    .then_some(url)
}
pub struct Http {
    client: Option<Client>,
    provider: Option<Url>,
    allow_local_art: bool,
    max: usize,
}
impl Http {
    pub fn store() -> Result<Self, String> {
        let client = builder(5).build().map_err(|_| INTERRUPTED)?;
        Ok(Self {
            client: Some(client),
            provider: http("https://itunes.apple.com/"),
            allow_local_art: false,
            max: 1024 * 1024,
        })
    }
    /// Each request is built by dock_core. Never forward a key or follow a redirect.
    pub fn metadata(&self, raw: &str) -> Result<Vec<u8>, String> {
        let url = metadata_url(raw).ok_or(REJECTED)?;
        let response = self
            .client
            .as_ref()
            .ok_or(REJECTED)?
            .get(url)
            .send()
            .map_err(|_| INTERRUPTED)?;
        if !response.status().is_success() {
            return Err(INTERRUPTED.into());
        }
        let length = response.content_length();
        bounded(response, length, 4 * 1024 * 1024)
    }
    pub fn api(source: &Source, max: usize) -> Result<Self, String> {
        let provider = origin(source).ok_or(REJECTED)?;
        let client = builder(90).build().map_err(|_| INTERRUPTED)?;
        Ok(Self {
            client: Some(client),
            provider: Some(provider),
            allow_local_art: false,
            max,
        })
    }
    pub fn auxiliary(provider: Option<Url>, max: usize) -> Self {
        let allow_local_art = max == IMAGE && local_supplier(provider.as_ref());
        Self {
            client: None,
            provider,
            allow_local_art,
            max,
        }
    }
    fn for_url(&self, url: &Url) -> Result<Client, String> {
        let own = self
            .provider
            .as_ref()
            .is_some_and(|u| u.origin() == url.origin());
        if let Some(client) = &self.client {
            if !own {
                return Err(REJECTED.into());
            }
            return Ok(client.clone());
        }
        let endpoints = resolved(url)?;
        if !own && !self.allow_local_art && !only_public(&endpoints) {
            return Err(REJECTED.into());
        }
        builder(if self.max == IMAGE { 4 } else { 90 })
            .resolve_to_addrs(url.host_str().ok_or(REJECTED)?, &endpoints)
            .build()
            .map_err(|_| INTERRUPTED.into())
    }
    pub fn fetch(&self, raw: &str) -> Result<(String, Vec<u8>), String> {
        let mut u = http(raw).ok_or(REJECTED)?;
        let art = self.client.is_none() && self.max == IMAGE;
        for hops in 0..=MAX_HOPS {
            let client = self.for_url(&u)?;
            let mut req = client.get(u.clone());
            if art {
                req = req.header(ACCEPT, "image/*");
            }
            let response = req.send().map_err(|_| INTERRUPTED)?;
            let status = response.status().as_u16();
            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                let location = response
                    .headers()
                    .get(LOCATION)
                    .and_then(|v| v.to_str().ok())
                    .ok_or(REJECTED)?;
                u = link(&u, location, hops, self.client.is_some()).ok_or(REJECTED)?;
                continue;
            }
            if status != 200 {
                return Err(format!("Le serveur a répondu HTTP {status}."));
            }
            if art
                && !response
                    .headers()
                    .get(CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(image_type)
            {
                return Err(REJECTED.into());
            }
            let length = response.content_length();
            let data = bounded(response, length, self.max)?;
            return Ok((u.to_string(), data));
        }
        Err(REJECTED.into())
    }
}
fn image_type(s: &str) -> bool {
    matches!(
        s.split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase()
            .as_str(),
        "image/png" | "image/jpeg" | "image/jpg" | "image/webp"
    )
}
pub fn image_format(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(&[255, 216, 255]) {
        Some("jpeg")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("webp")
    } else {
        None
    }
}
#[cfg(test)]
#[path = "../tests/unit/network.rs"]
mod tests;

/// Synchronous for resources or the provider the user entered. Otherwise
/// DNS is off the Android looper and cancellation drops the pending result.
pub fn permit(
    pending: &mut crate::browse::Pending<bool>,
    url: &str,
    src: Option<&Source>,
) -> Option<bool> {
    if crate::browse::local(url) {
        return Some(true);
    }
    if pending.is_some() {
        return crate::browse::take_finished(pending).map(|r| r.unwrap_or(false));
    }
    let Some(u) = http(url) else {
        return Some(false);
    };
    let source = src.and_then(origin);
    if source.as_ref().is_some_and(|o| o.origin() == u.origin()) {
        return Some(true);
    }
    *pending = crate::browse::worker(move || Ok(media_authorized(u.as_str(), source.as_ref())));
    None
}

/// Local M3U episodes already point to playable resources. They have no API
/// origin, and constructing an API client would reject them before parsing.
pub fn episodes(source: &Source, item: &dock_core::Item) -> Result<Vec<dock_core::Item>, String> {
    dock_core::episodes_with(source, item, |url| Http::api(source, LIST)?.fetch(url))
}

/// Only swap Xtream's generated HLS endpoint. Never rewrite a provider's
/// direct_source, a signed URL, a different origin, or an arbitrary playlist.
pub fn transport_stream(src: &Source, it: &dock_core::Item) -> Option<String> {
    let Source::Xtream {
        server,
        username,
        password,
    } = src
    else {
        return None;
    };
    if it.kind != dock_core::Kind::Live {
        return None;
    }
    let id = it.id.rsplit_once(":live:")?.1;
    if id.is_empty() || !id.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let mut url = http(server)?;
    url.set_query(None);
    url.set_fragment(None);
    url.path_segments_mut().ok()?.pop_if_empty().extend(&[
        "live",
        username,
        password,
        &format!("{id}.m3u8"),
    ]);
    if url.as_str() != it.url {
        return None;
    }
    url.path_segments_mut()
        .ok()?
        .pop()
        .push(&format!("{id}.ts"));
    Some(url.into())
}

pub mod relay;
