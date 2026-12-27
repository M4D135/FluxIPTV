//! Single-use handoff between the provider worker and the activity. Keep large
//! playlist hashing, profile filtering and dock discovery off the main looper.
use crate::{
    browse::Browser,
    cache::{self, Header, Prepared, Vault},
    dock::Bar,
    house::{Member, Selection},
    network,
};
use dock_core::{Catalog, Source};
use std::path::Path;
const OFFLINE: &str = "Source indisponible ou liste vide. Le catalogue précédent reste accessible.";

pub struct Catalogue {
    pub header: Header,
    pub slot: u8,
    pub browser: Browser,
    pub scope: String,
    pub bar: Bar,
    pub draft: Option<Prepared>,
    pub stored: bool,
}
impl Catalogue {
    fn index(header: Header, slot: u8, catalog: Catalog, member: &Member) -> Result<Self, String> {
        if catalog.items.is_empty() {
            return Err(OFFLINE.into());
        }
        let mut browser = Browser::new(catalog, false);
        let scope = dock_core::portable::alias(&header.source);
        Selection::default().refine(&mut browser, member, &scope);
        let bar = Bar::build(&browser, member, &scope);
        Ok(Self {
            header,
            slot,
            browser,
            scope,
            bar,
            draft: None,
            stored: true,
        })
    }
    pub fn fetch(
        mut header: Header,
        slot: u8,
        dir: &Path,
        vault: &mut impl Vault,
        member: &Member,
    ) -> Result<Self, String> {
        let mut catalog = match &header.source {
            Source::Playlist(raw) if raw.trim_start().starts_with("#EXTM3U") => {
                dock_core::parse_m3u(raw, "")
            }
            src => network::Http::api(src, network::LIST)
                .and_then(|http| dock_core::load_with(src, |u| http.fetch(u))),
        }
        .map_err(|_| OFFLINE.to_string())?;
        if header.mpeg {
            for item in &mut catalog.items {
                if let Some(ts) = network::transport_stream(&header.source, item) {
                    item.url = ts;
                }
            }
        }
        // Preserve the playlist's original guide. The source-specific override
        // lives in the header and can be removed entirely offline.
        header.stale_guide = Some(false);
        let mut batch = Self::index(header, slot, catalog, member)?;
        if batch.header.volatile {
            batch.stored = false;
            return Ok(batch);
        }
        batch.draft = cache::prepare(dir, slot, &batch.header, &batch.browser.catalog, vault).ok();
        batch.stored = batch.draft.is_some();
        Ok(batch)
    }
    pub fn restore(
        dir: &Path,
        slot: u8,
        vault: &mut impl Vault,
        member: &Member,
    ) -> Result<Self, String> {
        let (header, catalog) = cache::restore(dir, slot, vault)
            .map_err(|_| "Cache illisible. Actualisez cette source dans Sources.")?;
        Self::index(header, slot, catalog, member)
    }
}

// WebView loading is asynchronous. Keep the crash marker until two consecutive
// samples after a completed layout, or switch to the native list after 10s.
#[derive(Default)]
pub struct FirstLayout {
    ticks: u8,
    ready: u8,
}
#[derive(PartialEq, Eq, Debug)]
pub enum Layout {
    Waiting,
    Ready,
    Native,
}
impl FirstLayout {
    pub fn poll(&mut self, web: Option<bool>) -> Layout {
        self.ticks = self.ticks.saturating_add(1);
        self.ready = if web == Some(true) {
            self.ready.saturating_add(1)
        } else {
            0
        };
        if web.is_none() || self.ready >= 2 {
            Layout::Ready
        } else if self.ticks >= 20 {
            Layout::Native
        } else {
            Layout::Waiting
        }
    }
}

/// Only the first draw of a pending operation may replace the document.
/// Android can call onResume multiple times, including after the file picker.
#[derive(Default)]
pub struct LoadingPage(std::cell::Cell<Option<&'static str>>);
impl LoadingPage {
    pub fn unchanged(&self, label: Option<&'static str>) -> bool {
        self.0.replace(label) == label && label.is_some()
    }
}
/// Android calls onResume and requestLayout repeatedly after the picker or
/// standby. Never throw away a completed layout to submit identical content.
/// Store only a fingerprint: one document may contain many inline posters.
#[derive(Default)]
pub struct Document(std::cell::Cell<Option<(usize, u64)>>);
impl Document {
    pub fn unchanged(&self, html: &str) -> bool {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut h = DefaultHasher::new();
        html.hash(&mut h);
        let stamp = Some((html.len(), h.finish()));
        self.0.replace(stamp) == stamp
    }
}
pub fn poll_nanos(active: bool, waiting: bool) -> i64 {
    match (active, waiting) {
        (false, _) => 0,
        (true, true) => 50_000_000,
        _ => 500_000_000,
    }
}
