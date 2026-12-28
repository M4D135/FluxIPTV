//! Public, credential-free state for the players. All times are milliseconds.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Library {
    pub favorites: BTreeSet<String>,
    pub history: BTreeMap<String, Bookmark>,
    pub delay_ms: i32,
    pub volume: u32,
    pub enhance: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bookmark {
    pub at: u64,
    pub length: u64,
    pub seen: u64,
}
impl Library {
    pub fn record(&mut self, id: &str, at: u64, length: u64, now: u64) {
        if at < 1000 || length <= 1000 || at > length || id.is_empty() {
            return;
        }
        self.history.insert(
            id.to_owned(),
            Bookmark {
                at,
                length,
                seen: now,
            },
        );
    }
    pub fn resume(&self, id: &str) -> u64 {
        self.history
            .get(id)
            .filter(|b| {
                b.at >= 5000
                    && b.length.saturating_sub(b.at) > 5000
                    && b.at < b.length - b.length / 50
            })
            .map_or(0, |b| b.at)
    }
    pub fn favorite(&mut self, id: &str) {
        if !self.favorites.remove(id) {
            self.favorites.insert(id.to_owned());
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Hold,
    Resync,
    Reopen,
    Stop,
}
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub clock: u64,
    pub position: u64,
    pub frames: u64,
    pub audio: u64,
    pub lost: u64,
    pub duration: u64,
    pub live: bool,
    pub playing: bool,
    pub seekable: bool,
}
#[derive(Default)]
pub struct Watch {
    from: Option<Sample>,
    last: Option<Sample>,
    quiet_until: u64,
    retries: u8,
    stable: Option<u64>,
    pub resyncs: u8,
}
impl Watch {
    pub fn interrupt(&mut self, now: u64) {
        self.from = None;
        self.last = None;
        self.stable = None;
        self.quiet_until = now.saturating_add(4000);
    }
    pub fn read(&mut self, s: Sample) -> Action {
        if !s.playing
            || s.clock < self.quiet_until
            || (!s.live && s.duration > 0 && s.position.saturating_add(5000) >= s.duration)
        {
            self.last = None;
            self.from = None;
            self.stable = None;
            return Action::Hold;
        }
        if let Some(last) = self.last {
            if s.clock <= last.clock
                || s.clock - last.clock > 2000
                || s.live != last.live
                // A live PCR can jump, wrap or disappear while audio continues.
                // A jump is not a user seek and cannot prove that video resumed.
                || (!s.live && (s.position < last.position || s.position - last.position > 3000))
                || s.frames < last.frames
                || s.audio < last.audio
                || s.lost < last.lost
            {
                self.interrupt(s.clock);
                return Action::Hold;
            }
            if s.frames > last.frames {
                if s.clock - *self.stable.get_or_insert(s.clock) >= 30000 {
                    self.retries = 0;
                }
            } else if s.clock - last.clock >= 500 {
                self.stable = None;
            }
        }
        self.last = Some(s);
        let b = *self.from.get_or_insert(s);
        let elapsed = s.clock - b.clock;
        let advanced = s.position.saturating_sub(b.position);
        let shown = s.frames - b.frames;
        if elapsed < 3000 {
            return Action::Hold;
        }
        let starved = shown == 0 && b.frames > 0;
        let late = shown < elapsed / 100 && s.lost - b.lost >= 10;
        if !s.live
            && s.seekable
            && (starved || late)
            && s.audio > b.audio
            && advanced >= 2000
            && self.resyncs < 2
            && (self.resyncs == 0 || s.clock >= self.quiet_until.saturating_add(56000))
        {
            self.resyncs += 1;
            self.interrupt(s.clock);
            return Action::Resync;
        }
        if starved && elapsed >= 12000 && (s.live || s.seekable) {
            self.interrupt(s.clock);
            if self.retries >= 2 {
                return Action::Stop;
            }
            self.retries += 1;
            return Action::Reopen;
        }
        if !starved {
            self.from = Some(s)
        }
        Action::Hold
    }
}
