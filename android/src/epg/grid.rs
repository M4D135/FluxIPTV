//! TV grid from windows-catalog.mjs. A page is nine *visible* channels,
//! not nine catalogue items. Grid actions never bypass the profile filter.
use super::{Cache, Item, Kind, Programme};
use crate::browse::Browser;
use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

const PAGE: usize = 9;
const HOUR: i64 = 3600;
const SPAN: i64 = 2 * HOUR;

pub struct Cell<'a> {
    pub row: &'a Programme,
    pub left: f64,
    pub width: f64,
}
pub fn cells(list: &[Programme], start: i64) -> impl Iterator<Item = Cell<'_>> {
    let mut cursor = start;
    let end = start.saturating_add(SPAN);
    list.iter()
        .take_while(move |r| r.start < end)
        .filter_map(move |row| {
            let first = cursor.max(row.start);
            let last = end.min(row.end);
            if last <= first {
                return None;
            }
            cursor = last;
            Some(Cell {
                row,
                left: (first - start) as f64 * 100. / SPAN as f64,
                width: (last - first) as f64 * 100. / SPAN as f64,
            })
        })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Focus {
    Header(usize),
    Day(usize),
    Row(usize),
    Footer(bool),
}
#[derive(PartialEq, Eq, Debug)]
pub enum Action {
    Draw,
    Close,
    Details,
    Watch(Option<i64>),
}
pub struct Grid {
    // Positions refer to Browser.matches. Keep the underlying selection until
    // the viewer actually picks a channel.
    pub channels: Vec<usize>,
    pub slot: usize,
    pub focus: Focus,
    pub days: [i64; 8],
    pub start: i64,
    pub failed: BTreeSet<usize>,
    pub archive: Option<Box<super::archive::Archive>>,
    last_wheel: Option<Instant>,
}
impl Grid {
    pub fn new(browser: &Browser, now: i64, days: [i64; 8]) -> Option<Self> {
        if browser.episodes {
            return None;
        }
        let channels: Vec<_> = browser
            .matches
            .iter()
            .enumerate()
            .filter(|(_, i)| {
                browser
                    .catalog
                    .items
                    .get(**i)
                    .is_some_and(|it| it.kind == Kind::Live)
            })
            .map(|(i, _)| i)
            .collect();
        let slot = channels.iter().position(|&i| i == browser.selected)?;
        Some(Self {
            channels,
            slot,
            days,
            focus: Focus::Row(0),
            start: Self::now(now),
            failed: Default::default(),
            archive: None,
            last_wheel: None,
        })
    }
    fn now(now: i64) -> i64 {
        now.div_euclid(HOUR / 2) * (HOUR / 2)
    }
    pub fn day(&self) -> usize {
        self.days
            .partition_point(|&d| d <= self.start)
            .saturating_sub(1)
            .min(6)
    }
    pub fn first(&self) -> usize {
        self.slot / PAGE * PAGE
    }
    pub fn last(&self) -> usize {
        (self.first() + PAGE).min(self.channels.len())
    }
    pub fn item<'a>(&self, b: &'a Browser, slot: usize) -> Option<&'a Item> {
        b.catalog
            .items
            .get(*b.matches.get(*self.channels.get(slot)?)?)
            .filter(|it| it.kind == Kind::Live)
    }
    pub fn pending(&self, b: &Browser, g: &Cache, now: i64) -> Option<usize> {
        if let Some(detail) = &self.archive {
            return (detail.list.is_none()
                && !self.failed.contains(&self.slot)
                && g.rows(&detail.channel, now, true).is_none())
            .then_some(self.slot);
        }
        std::iter::once(self.slot)
            .chain(self.first()..self.last())
            .find(|&slot| {
                !self.failed.contains(&slot)
                    && self
                        .item(b, slot)
                        .is_some_and(|it| g.rows(it, now, true).is_none())
            })
    }
    pub fn details(&mut self, b: &Browser, g: &Cache, playing: &Item, now: i64, from_player: bool) {
        let Some(channel) = self.item(b, self.slot) else {
            return;
        };
        let stamp = match self.focus {
            Focus::Row(n) if n > 0 => {
                cells(g.rows(channel, now, false).unwrap_or_default(), self.start)
                    .nth(n - 1)
                    .map(|c| c.row.start)
            }
            _ => None,
        };
        self.archive = Some(Box::new(super::archive::Archive::new(
            channel.clone(),
            playing,
            from_player,
            stamp,
        )));
    }
    fn shift(&mut self, hours: i64) {
        self.start = (self.start + hours * HOUR).clamp(self.days[0], self.days[7] - HOUR);
    }
    fn page(&mut self, forward: bool) {
        if forward && self.last() < self.channels.len() {
            self.slot = (self.slot + PAGE).min(self.channels.len() - 1)
        } else if !forward && self.first() != 0 {
            self.slot -= PAGE
        }
    }
    /// Vertical wheel gestures page by nine channels just like the original
    /// guide. Never reinterpret physical D-pad arrows as wheel events.
    pub fn wheel(&mut self, arrow: i32, now: Instant) -> Option<i32> {
        if !matches!(arrow, 19 | 20) {
            return Some(arrow);
        }
        if self
            .last_wheel
            .is_some_and(|last| now.saturating_duration_since(last) <= Duration::from_millis(240))
        {
            return None;
        }
        self.last_wheel = Some(now);
        Some(if arrow == 19 { 92 } else { 93 })
    }
    pub fn enabled(&self, n: usize) -> bool {
        match n {
            1 => self.start > self.days[0],
            3 => self.start < self.days[7] - HOUR,
            _ => true,
        }
    }

    pub fn inset(width: f32) -> f32 {
        let width = width.max(320.);
        ((0.03 * width).max((width - 1650.) / 2.) + (width * 0.017).clamp(12., 32.) + 1.) / width
    }
    /// Touch targets and the fallback renderer use the same day positions.
    pub fn day_edges(&self, viewport: (f32, bool)) -> [f32; 7] {
        let (width, english) = viewport;
        let width = width.max(320.);
        let inset = Self::inset(width);
        let mut end = inset;
        let edges: [f32; 7] = std::array::from_fn(|day| {
            let weekday =
                ((self.days[day] + 12 * HOUR).div_euclid(86400) + 4).rem_euclid(7) as usize;
            let label = match (day, english) {
                (0, false) => 5.0,
                (0, true) => 2.9,
                (1, false) => 3.0,
                (1, true) => 4.4,
                (_, false) => [4.55, 2.4, 2.5, 4., 2.3, 4., 3.3][weekday],
                (_, true) => [3.4, 3.55, 3.85, 5.25, 4.2, 2.8, 4.1][weekday],
            };
            end += (label + 2.35) * 0.0112 + 5. / width;
            end
        });
        let scale = ((1. - 2. * inset) / (end - inset)).min(1.);
        edges.map(|x| inset + (x - inset) * scale)
    }

    /// The local WebView has no scripts or input. Mirror the dialog's
    /// min(94vw,1650px) width, padding and 18% channel column in CSS pixels.
    pub fn touch(
        &mut self,
        b: &Browser,
        g: &Cache,
        now: i64,
        x: f32,
        y: f32,
        viewport: (f32, bool),
    ) -> Option<i32> {
        if let Some(detail) = &mut self.archive {
            return detail.touch(x, y);
        }
        let left = Self::inset(viewport.0);
        let right = 1. - left;
        if !(left..=right).contains(&x) || !(0.05..=0.95).contains(&y) {
            return None;
        }
        if y < 0.121 {
            let n = if x < left + 0.038 {
                0
            } else if x < right - 0.098 {
                return None;
            } else if x < right - 0.064 {
                1
            } else if x < right - 0.031 {
                2
            } else {
                3
            };
            if !self.enabled(n) {
                return None;
            }
            self.focus = Focus::Header(n);
            return Some(23);
        }
        if (0.132..0.185).contains(&y) {
            let day = self
                .day_edges(viewport)
                .into_iter()
                .position(|end| x < end)?;
            self.focus = Focus::Day(day);
            return Some(23);
        }
        let x = 0.048 + (x - left) * 0.904 / (right - left);
        if y > 0.88 {
            return if x < 0.2 {
                Some(92)
            } else if x > 0.8 {
                Some(93)
            } else {
                None
            };
        }
        if y < 0.232 {
            return None;
        }
        let slot = self.first() + ((y - 0.232) * PAGE as f32 / 0.646) as usize;
        if slot >= self.last() {
            return None;
        }
        let it = self.item(b, slot)?;
        let col = if x < 0.21 {
            0
        } else {
            let point = f64::from((x - 0.21) / 0.742 * 100.);
            cells(g.rows(it, now, false)?, self.start)
                .position(|c| c.left <= point && point < c.left + c.width)?
                + 1
        };
        self.slot = slot;
        self.focus = Focus::Row(col);
        Some(23)
    }
    pub fn key(&mut self, b: &Browser, g: &Cache, now: i64, key: i32) -> Action {
        use Focus::*;
        let list = |slot| {
            self.item(b, slot)
                .and_then(|it| g.rows(it, now, false))
                .unwrap_or_default()
        };
        let count = cells(list(self.slot), self.start).count();
        let mut focus = self.focus;
        if let Row(n) = focus {
            focus = Row(n.min(count))
        }
        match key {
            4 => return Action::Close,
            82 | 186 | 165 | 172 => return Action::Details,
            184 => {
                self.start = Self::now(now);
                focus = Row(0);
            }
            92 | 93 | 166 | 167 => {
                self.page(matches!(key, 93 | 167));
                focus = Row(0);
            }
            19 | 20 => {
                let up = key == 19;
                focus = match focus {
                    Header(_) if !up => Day(self.day()),
                    Day(_) if up => Header(2),
                    Day(_) => Row(0),
                    Row(_) if up && self.slot == 0 => Day(self.day()),
                    Row(_) if !up && self.slot + 1 == self.channels.len() => {
                        if self.first() == 0 {
                            focus
                        } else {
                            Footer(false)
                        }
                    }
                    Row(n) => {
                        self.slot = if up { self.slot - 1 } else { self.slot + 1 };
                        let next = self
                            .item(b, self.slot)
                            .and_then(|it| g.rows(it, now, false))
                            .unwrap_or_default();
                        Row(n.min(cells(next, self.start).count()))
                    }
                    Footer(_) if up => Row(0),
                    _ => focus,
                }
            }
            21 | 22 => {
                let left = key == 21;
                let offset = |n: usize, limit| {
                    if left {
                        n.saturating_sub(1)
                    } else {
                        (n + 1).min(limit)
                    }
                };
                focus = match focus {
                    Header(n) => {
                        let adjacent = offset(n, 3);
                        let skip = offset(adjacent, 3);
                        Header(if self.enabled(adjacent) {
                            adjacent
                        } else if self.enabled(skip) {
                            skip
                        } else {
                            n
                        })
                    }
                    Day(n) => Day(offset(n, 6)),
                    Row(0) if left => Day(self.day()),
                    Row(n) if !left && n >= count => {
                        self.shift(1);
                        Row(usize::from(count > 0))
                    }
                    Row(n) => Row(offset(n, count)),
                    Footer(_) if left && self.first() > 0 => Footer(false),
                    Footer(_) if !left && self.last() < self.channels.len() => Footer(true),
                    Footer(_) => focus,
                }
            }
            23 | 66 | 85 | 126 => match focus {
                Header(0) => return Action::Close,
                Header(1) => self.shift(-1),
                Header(2) => self.start = Self::now(now),
                Header(_) => self.shift(1),
                Day(day) => {
                    self.start = if day == 0 {
                        Self::now(now)
                    } else {
                        self.days[day]
                    };
                }
                Footer(forward) => {
                    self.page(forward);
                    focus = Row(0)
                }
                Row(n) => {
                    let replay = n
                        .checked_sub(1)
                        .and_then(|i| cells(list(self.slot), self.start).nth(i))
                        .filter(|cell| cell.row.end <= now)
                        .map(|cell| cell.row.start);
                    return Action::Watch(replay);
                }
            },
            _ => {}
        }
        if matches!(focus,Header(n) if !self.enabled(n)) {
            focus = Header(2);
        }
        // An hour change can leave a track empty. Never leave the TV
        // remote focused on a programme button that no longer exists.
        if let Row(n) = focus {
            if n > 0 {
                let rows = self
                    .item(b, self.slot)
                    .and_then(|it| g.rows(it, now, false))
                    .unwrap_or_default();
                focus = Row(n.min(cells(rows, self.start).count()));
            }
        }
        self.focus = focus;
        Action::Draw
    }
}
