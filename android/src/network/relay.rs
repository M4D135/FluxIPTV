//! Read-only VOD ranges for Android's ProxyFileDescriptorCallback. No HTTP
//! listener or local URL. Every open has its own client, validator and lifetime.
use super::{builder, http, link, only_public, resolved, INTERRUPTED, MAX_HOPS, REJECTED};
use dock_core::{Item, Kind};
use reqwest::{
    blocking::Client,
    header::{
        ACCEPT_ENCODING, CONTENT_ENCODING, CONTENT_RANGE, CONTENT_TYPE, ETAG, IF_RANGE,
        LAST_MODIFIED, LOCATION, RANGE,
    },
    Url,
};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex,
};

const WINDOW: u64 = 1024 * 1024;
const REVOKED: &str = "Lecture fermée.";
const UNSUPPORTED: &str =
    "Cette vidéo ne fournit pas de plages HTTP valides. Choisissez la lecture directe dans Réseau.";
type Result<T> = std::result::Result<T, &'static str>;

pub fn candidate(it: &Item) -> bool {
    matches!(it.kind, Kind::Movie | Kind::Episode)
        && http(&it.url).is_some_and(|url| {
            url.path().rsplit_once('.').is_some_and(|(_, ext)| {
                matches!(
                    ext.to_ascii_lowercase().as_str(),
                    "mp4" | "m4v" | "mkv" | "avi" | "mov" | "webm" | "mpeg" | "mpg"
                )
            })
        })
}
fn destination(u: &Url) -> bool {
    let Some(host) = u.host_str() else {
        return false;
    };
    let domain = host.trim_end_matches('.');
    !domain.is_empty() && domain != "appassets.androidplatform.net" && !domain.ends_with(".invalid")
}
fn numeric(v: &str) -> Result<u64> {
    if v.is_empty() || !v.bytes().all(|b| b.is_ascii_digit()) {
        return Err(UNSUPPORTED);
    }
    v.parse().map_err(|_| UNSUPPORTED)
}
fn bounds(text: &str, offset: u64, last: u64) -> Result<(u64, u64)> {
    let (unit, rest) = text.split_once(' ').ok_or(UNSUPPORTED)?;
    let (range, length) = rest.split_once('/').ok_or(UNSUPPORTED)?;
    let (a, b) = range.split_once('-').ok_or(UNSUPPORTED)?;
    let (a, b, len) = (numeric(a)?, numeric(b)?, numeric(length)?);
    if !unit.eq_ignore_ascii_case("bytes")
        || a != offset
        || b < a
        || b > last
        || b >= len
        || len > i64::MAX as u64
    {
        return Err(UNSUPPORTED);
    }
    Ok((len, b - a + 1))
}
struct Part {
    bytes: Vec<u8>,
    length: u64,
    tag: Option<String>,
}
trait Source {
    fn request(
        &mut self,
        offset: u64,
        last: u64,
        tag: Option<&str>,
        closed: &AtomicBool,
    ) -> Result<Part>;
}
struct Wire {
    url: Url,
    provider: Option<Url>,
    client: Option<(Client, Vec<std::net::SocketAddr>)>,
}
impl Source for Wire {
    fn request(
        &mut self,
        offset: u64,
        last: u64,
        tag: Option<&str>,
        closed: &AtomicBool,
    ) -> Result<Part> {
        for hops in 0..=MAX_HOPS {
            if closed.load(Ordering::Acquire) {
                return Err(REVOKED);
            }
            if !destination(&self.url) {
                return Err(REJECTED);
            }
            if self.client.is_none() {
                let addresses = resolved(&self.url).map_err(|_| REJECTED)?;
                if !only_public(&addresses)
                    && !self
                        .provider
                        .as_ref()
                        .is_some_and(|u| u.origin() == self.url.origin())
                {
                    return Err(REJECTED);
                }
                let client = builder(15)
                    .no_gzip()
                    .resolve_to_addrs(self.url.host_str().ok_or(REJECTED)?, &addresses)
                    .build()
                    .map_err(|_| INTERRUPTED)?;
                self.client = Some((client, addresses));
            }
            let (client, pinned) = self.client.as_ref().ok_or(REJECTED)?;
            let mut request = client
                .get(self.url.clone())
                .header(ACCEPT_ENCODING, "identity")
                .header(RANGE, format!("bytes={offset}-{last}"));
            if let Some(value) = tag {
                request = request.header(IF_RANGE, value);
            }
            let response = request.send().map_err(|_| INTERRUPTED)?;
            if response.remote_addr().is_some_and(|a| !pinned.contains(&a)) {
                return Err(REJECTED);
            }
            let status = response.status().as_u16();
            let headers = response.headers();
            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                let location = headers
                    .get(LOCATION)
                    .and_then(|v| v.to_str().ok())
                    .ok_or(REJECTED)?;
                self.url = link(&self.url, location, hops, false).ok_or(REJECTED)?;
                self.client = None;
                continue;
            }
            if headers
                .get(CONTENT_ENCODING)
                .is_some_and(|v| v != "identity")
                || headers
                    .get(CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(|v| {
                        let v = v.to_ascii_lowercase();
                        v.contains("mpegurl") || v.contains("dash+xml") || v.starts_with("text/")
                    })
            {
                return Err(UNSUPPORTED);
            }
            let (length, count) = match status {
                206 => bounds(
                    headers
                        .get(CONTENT_RANGE)
                        .and_then(|v| v.to_str().ok())
                        .ok_or(UNSUPPORTED)?,
                    offset,
                    last,
                )?,
                200 if offset == 0 && tag.is_none() => {
                    let n = response
                        .content_length()
                        .filter(|&n| n > 0 && n <= last + 1)
                        .ok_or(UNSUPPORTED)?;
                    (n, n)
                }
                _ => return Err(UNSUPPORTED),
            };
            if response.content_length().is_some_and(|n| n != count) {
                return Err(INTERRUPTED);
            }
            let tag = headers
                .get(ETAG)
                .and_then(|v| v.to_str().ok())
                .filter(|s| s.starts_with('"') && s.ends_with('"'))
                .or_else(|| headers.get(LAST_MODIFIED).and_then(|v| v.to_str().ok()))
                .filter(|s| s.len() <= 1024)
                .map(str::to_string);
            let bytes =
                super::bounded(response, Some(count), count as usize).map_err(|_| INTERRUPTED)?;
            if offset == 0 && bytes.starts_with(b"#EXTM3U") {
                return Err(UNSUPPORTED);
            }
            return Ok(Part { bytes, length, tag });
        }
        Err(REJECTED)
    }
}

struct Window<S> {
    source: S,
    offset: u64,
    part: Part,
}
impl<S: Source> Window<S> {
    fn open(mut source: S, closed: &AtomicBool) -> Result<Self> {
        let part = source.request(0, WINDOW - 1, None, closed)?;
        if part.bytes.is_empty()
            || part.bytes.len() as u64 > part.length
            || part.length > i64::MAX as u64
        {
            return Err(UNSUPPORTED);
        }
        Ok(Self {
            source,
            offset: 0,
            part,
        })
    }
    fn read_at(&mut self, offset: u64, count: usize, closed: &AtomicBool) -> Result<Vec<u8>> {
        if closed.load(Ordering::Acquire) {
            return Err(REVOKED);
        }
        if count as u64 > WINDOW {
            return Err(UNSUPPORTED);
        }
        let total = self.part.length;
        let size = total.saturating_sub(offset).min(count as u64) as usize;
        let mut bytes = Vec::with_capacity(size);
        let mut hops = 0;
        while bytes.len() < size {
            let at = offset + bytes.len() as u64;
            if closed.load(Ordering::Acquire) {
                return Err(REVOKED);
            }
            if at < self.offset || at - self.offset >= self.part.bytes.len() as u64 {
                hops += 1;
                if hops > 16 {
                    return Err(INTERRUPTED);
                }
                let last = (at + WINDOW - 1).min(total - 1);
                let next = self
                    .source
                    .request(at, last, self.part.tag.as_deref(), closed)?;
                if next.length != total
                    || next.tag != self.part.tag
                    || next.bytes.is_empty()
                    || next.bytes.len() as u64 > last - at + 1
                {
                    return Err(INTERRUPTED);
                }
                self.offset = at;
                self.part = next;
            }
            let skip = (at - self.offset) as usize;
            let block = &self.part.bytes[skip..];
            bytes.extend_from_slice(&block[..block.len().min(size - bytes.len())]);
        }
        if closed.load(Ordering::Acquire) {
            return Err(REVOKED);
        }
        Ok(bytes)
    }
}

pub struct Relay {
    reader: Mutex<Window<Wire>>,
    pub length: u64,
    pub delivered: AtomicU64,
    closed: Arc<AtomicBool>,
}
impl Relay {
    pub fn open(
        raw: &str,
        provider: Option<Url>,
        closed: Arc<AtomicBool>,
    ) -> std::result::Result<Arc<Self>, String> {
        let url = http(raw).ok_or(REJECTED)?;
        let reader = Window::open(
            Wire {
                url,
                provider,
                client: None,
            },
            &closed,
        )?;
        if closed.load(Ordering::Acquire) {
            return Err(REVOKED.into());
        }
        Ok(Arc::new(Self {
            length: reader.part.length,
            reader: Mutex::new(reader),
            closed,
            delivered: AtomicU64::default(),
        }))
    }
    pub fn read(&self, offset: u64, count: usize) -> Result<Vec<u8>> {
        let bytes =
            self.reader
                .lock()
                .map_err(|_| INTERRUPTED)?
                .read_at(offset, count, &self.closed)?;
        self.delivered
            .fetch_add(bytes.len() as u64, Ordering::Relaxed);
        Ok(bytes)
    }
    pub fn revoke(&self) {
        self.closed.store(true, Ordering::Release);
    }
}
#[cfg(test)]
#[path = "../../tests/unit/relay.rs"]
mod tests;
