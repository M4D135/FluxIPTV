//! A failed stream may offer a different permitted encode for this viewing.
//! Keep the explicit version preference and the list cursor untouched.
use crate::{
    browse::{local, Browser, Play},
    house::Member,
    locale, network,
};
use dock_core::{Item, Kind};
use std::collections::BTreeSet;

pub fn same_cut(a: u64, b: u64) -> bool {
    a > 0 && b > 0 && a.abs_diff(b) <= 1000
}

/// A list refresh can reorder a film's encodes while the dialog is open.
/// Confirm the stable identity again, even for an "automatic" selection.
#[derive(Clone)]
pub struct Request {
    scope: String,
    anchor: String,
    id: Option<String>,
}
impl Request {
    pub fn new(browser: &Browser, scope: &str, item: Option<&Item>) -> Self {
        Self {
            scope: scope.to_owned(),
            anchor: browser
                .current()
                .map(|it| it.id.clone())
                .unwrap_or_default(),
            id: item.map(|it| it.id.clone()),
        }
    }
    pub fn apply(self, browser: &Browser, profile: &mut Member, scope: &str) -> bool {
        if self.scope != scope
            || self.anchor.is_empty()
            || browser.current().is_none_or(|it| it.id != self.anchor)
        {
            return false;
        }
        let wanted = match self.id {
            None => None,
            Some(id) => {
                let mut matches = browser
                    .variants(profile, scope)
                    .into_iter()
                    .filter(|&n| browser.catalog.items[n].id == id);
                let Some(n) = matches.next() else {
                    return false;
                };
                if id.is_empty() || matches.next().is_some() {
                    return false;
                }
                Some(n)
            }
        };
        browser.choose_variant(profile, scope, wanted)
    }
}

pub struct Choice<'a> {
    pub item: &'a Item,
    pub at: i32,
}
impl Choice<'_> {
    pub fn label(&self, language: u8) -> String {
        let start = if self.at > 0 {
            let time = crate::browse::clock(self.at);
            if locale::english(language) {
                format!("Resume at {time}")
            } else {
                format!("Reprendre à {time}")
            }
        } else {
            locale::label(language, "Lire depuis le début").into()
        };
        format!("{} · {start}", label(self.item))
    }
}

/// A container name can disambiguate equal titles. Never print a stream URL,
/// provider key or arbitrary filename in the version picker.
pub fn label(item: &Item) -> String {
    let path = item.url.split(['?', '#']).next().unwrap_or_default();
    let extension = path
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default();
    match extension.as_str() {
        "mkv" | "mp4" | "m4v" | "avi" | "mov" | "ts" | "m3u8" | "webm" | "mpg" | "mpeg" => {
            format!("{} · {extension}", item.title)
        }
        _ => item.title.clone(),
    }
}

#[derive(Default)]
pub struct Recovery {
    scope: String,
    failed: String,
    tried: BTreeSet<String>,
    duration: u64,
    position: i32,
}
impl Recovery {
    pub fn fail(&mut self, play: &Play, scope: &str) {
        if self.scope != scope || play.item.kind != Kind::Movie {
            *self = Self::default();
        }
        if play.item.kind != Kind::Movie {
            return;
        }
        self.scope = scope.to_owned();
        self.failed = play.item.id.clone();
        self.tried.insert(self.failed.clone());
        self.position = play.position;
        self.duration = play.duration.max(0) as u64;
    }
    pub fn choices<'a>(&self, b: &'a Browser, m: &Member, scope: &str) -> Vec<Choice<'a>> {
        if self.failed.is_empty() || self.scope != scope {
            return vec![];
        }
        let options = b.variants(m, scope);
        if !options
            .iter()
            .any(|&i| b.catalog.items[i].id == self.failed)
        {
            return vec![];
        }
        let mut unique = BTreeSet::new();
        // Some catalogues list a single stream more than once. Do not send
        // the viewer back to an address that failed under a different title.
        let mut addresses: BTreeSet<&str> = options
            .iter()
            .map(|&i| &b.catalog.items[i])
            .filter(|item| self.tried.contains(&item.id))
            .map(|item| item.url.as_str())
            .collect();
        options
            .into_iter()
            .filter_map(|i| {
                let item = &b.catalog.items[i];
                if item.id.is_empty()
                    || self.tried.contains(&item.id)
                    || !(local(&item.url) || network::http(&item.url).is_some())
                    || !unique.insert(&item.id)
                    || !addresses.insert(&item.url)
                {
                    return None;
                }
                // Only measured durations count. Metadata may describe another cut.
                let shared = !m.settings.private
                    && m.settings.offer_resume
                    && self.position >= 1000
                    && self.position as u64 + 2000 < self.duration
                    && m.library
                        .history
                        .get(&item.id)
                        .is_some_and(|book| same_cut(self.duration, book.length));
                Some(Choice {
                    item,
                    at: if shared { self.position } else { 0 },
                })
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "../tests/unit/versions.rs"]
mod tests;

/// Geometry shared with the six visible rows of the original TV dialog.
/// The native fallback uses the activity's regular list navigation.
pub fn touch(count: usize, selected: usize, x: f32, y: f32, viewport: (f32, f32)) -> Option<usize> {
    let (width, height) = viewport;
    if selected >= count
        || !width.is_finite()
        || !height.is_finite()
        || width <= 0.
        || height <= 0.
        || !(0.0..=1.0).contains(&x)
        || !(0.0..=1.0).contains(&y)
    {
        return None;
    }
    let first = selected / crate::browse::PAGE * crate::browse::PAGE;
    let visible = (count.checked_sub(first)?).min(crate::browse::PAGE);
    // Historical .personal-dialog uses 42rem, 1.4em padding and
    // .personal-fields rows with 2.5em buttons and a 0.6em gap.
    let em = (0.0112 * width).clamp(14., 20.);
    let offset = (y - 0.5) * height / em - (3.25 - visible as f32 * 1.55);
    if ((x - 0.5) * width).abs() > (19.5 * em).min(0.46 * width - 1.4 * em) || offset < 0. {
        return None;
    }
    let row = (offset / 3.1) as usize;
    (row < visible).then_some(first + row)
}
