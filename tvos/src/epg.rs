//! Channel-specific schedules are scoped to one installed catalogue. Entries
//! expire even when the last programme has no successor. A failed refresh
//! leaves the last readable window available for navigation and replay.
use dock_core::{Guide, Item, Programme};
use std::collections::VecDeque;

pub const WINDOW: i64 = 7200;
pub const ROWS: usize = 7;

impl crate::Personal {
    /// Capture just the visibility rules for the background catalogue scan.
    pub fn schedule_access(&self) -> Self {
        Self {
            child: self.child,
            allowed: if self.child {
                self.allowed.clone()
            } else {
                Default::default()
            },
            hidden: self.hidden.clone(),
            ..Self::default()
        }
    }
    pub fn schedule_variants(&self, source: &str, items: &[Item], channel: &Item) -> Vec<Item> {
        dock_core::guide_variants(items, channel, |item| self.permits(source, item))
    }
}

#[derive(Default)]
pub struct Schedules {
    retry_at: i64,
    refusals: usize,
    xml: Option<(i64, Guide)>,
    channels: VecDeque<(usize, i64, Vec<Programme>)>,
}
pub fn asks_to_wait(message: &str) -> bool {
    message
        .split_once("HTTP ")
        .and_then(|(_, part)| part.split(|c: char| !c.is_ascii_digit()).next())
        == Some("429")
}
impl Schedules {
    /// Share the provider's cooldown across the grid, zapping and the HUD.
    pub fn refused(&mut self, now: i64) {
        if self.resting(now) {
            return;
        }
        let delay = [20, 40, 80, 160, 120][self.refusals.min(4)];
        self.retry_at = now.saturating_add(delay);
        self.refusals += 1;
    }
    pub fn resting(&self, now: i64) -> bool {
        self.retry_at != 0 && (1..=160).contains(&self.retry_at.saturating_sub(now))
    }
    pub fn retry_visible(&self) -> bool {
        self.refusals <= 4
    }
    fn success(&mut self) {
        self.refusals = 0;
        self.retry_at = 0;
    }
    pub fn install_xml(&mut self, guide: Guide, now: i64) {
        self.success();
        self.xml = Some((now, guide));
    }
    pub fn install_channel(&mut self, index: usize, rows: Vec<Programme>, now: i64) {
        self.success();
        self.channels.retain(|(id, _, _)| *id != index);
        self.channels.push_front((index, now, rows));
        self.channels.truncate(500);
    }
    fn lookup(&self, index: usize, item: &Item) -> Option<(i64, &[Programme])> {
        let source = self.channels.iter().find(|(id, _, _)| *id == index);
        if let Some((_, t, rows)) = source {
            // An exhausted short guide must not hide a successful XMLTV refresh.
            // Keep the old response for replay if the XMLTV has no matching data.
            if let Some((at, xml)) = &self.xml {
                if at >= t
                    && (at.saturating_sub(*t) >= 4 * 3600
                        || rows.last().is_none_or(|p| p.end <= *at))
                {
                    let replacement = xml.schedule(item);
                    if !replacement.is_empty() {
                        return Some((*at, replacement));
                    }
                }
            }
            return Some((*t, rows));
        }
        let (t, xml) = self.xml.as_ref()?;
        Some((*t, xml.schedule(item)))
    }
    pub fn rows(&self, index: usize, item: &Item) -> &[Programme] {
        self.lookup(index, item)
            .map(|(_, rows)| rows)
            .unwrap_or_default()
    }
    pub fn fresh(&self, index: usize, item: &Item, now: i64) -> bool {
        self.lookup(index, item).is_some_and(|(t, rows)| {
            let expiry = rows.last().map_or_else(
                || t.saturating_add(1800),
                |p| {
                    p.end
                        .saturating_sub(1800)
                        .clamp(t.saturating_add(300), t.saturating_add(14400))
                        .min(p.end)
                },
            );
            !rows.is_empty() && now >= t.saturating_sub(60) && now < expiry
        })
    }
}

/// Prefer the programme actually on air. Gaps point to the following entry
/// rather than marking an expired programme as the current one.
pub fn cursor(rows: &[Programme], at: i64) -> usize {
    let next = rows.partition_point(|p| p.start <= at);
    rows[..next]
        .iter()
        .rposition(|p| p.end > at)
        .unwrap_or_else(|| next.min(rows.len().saturating_sub(1)))
}

/// What is playing at the instant the live banner opens. The next slot
/// never fills a gap and a programme ending now is already over.
pub struct OnAir<'a> {
    pub current: Option<&'a Programme>,
    pub next: Option<&'a Programme>,
    pub progress: Option<f64>,
}
pub fn on_air(rows: &[Programme], at: i64) -> OnAir<'_> {
    let split = rows.partition_point(|p| p.start <= at);
    let current = rows[..split].iter().rev().find(|p| p.end > at);
    let next = rows[split..].iter().find(|p| p.end > p.start);
    let progress = current.map(|p| {
        let elapsed = at.abs_diff(p.start);
        let duration = p.end.abs_diff(p.start);
        elapsed as f64 / duration as f64
    });
    OnAir {
        current,
        next,
        progress,
    }
}

#[cfg(test)]
mod broadcast_tests {
    use super::*;
    fn slot(start: i64, end: i64) -> Programme {
        Programme {
            start,
            end,
            ..Default::default()
        }
    }
    #[test]
    fn upcoming_and_expired_slots_are_not_on_air() {
        let rows = [slot(0, 10), slot(15, 15), slot(20, 40)];
        let gap = on_air(&rows, 10);
        assert!(gap.current.is_none() && gap.progress.is_none());
        assert_eq!(gap.next, Some(&rows[2]));
        assert_eq!(on_air(&rows, 0).progress, Some(0.));
        let end = on_air(&rows, 40);
        assert!(end.current.is_none() && end.next.is_none());
        assert!(on_air(&[], 4).progress.is_none());
    }
    #[test]
    fn latest_overlapping_show_wins_and_the_next_is_strictly_in_the_future() {
        let rows = [slot(0, 100), slot(10, 30), slot(50, 90)];
        let banner = on_air(&rows, 20);
        assert_eq!(banner.current, Some(&rows[1]));
        assert_eq!(banner.next, Some(&rows[2]));
        assert_eq!(banner.progress, Some(0.5));
        assert_eq!(on_air(&rows, 30).current, Some(&rows[0]));
    }
    #[test]
    fn progress_at_epoch_extremes_is_bounded() {
        assert_eq!(on_air(&[slot(i64::MIN, i64::MAX)], 0).progress, Some(0.5));
    }
}

/// Last-starting entry takes priority on overlapping provider schedules.
/// All spans are clipped to the time axis, with half-open end dates.
pub fn spans(rows: &[Programme], start: i64) -> Vec<(usize, i64, i64)> {
    dock_core::programme_spans(rows, start, WINDOW)
}
/// Keep the same bounded programme search as the native TV guide.
pub const SEARCH_CHANNELS: usize = 80;
pub fn search_page(page: usize, total: usize) -> std::ops::Range<usize> {
    let first = (page * ROWS)
        .saturating_sub(24)
        .min(total.saturating_sub(SEARCH_CHANNELS));
    first..(first + SEARCH_CHANNELS).min(total)
}
pub fn matches(p: &Programme, channel: &str, search: &str) -> bool {
    let text = dock_core::discovery::fold(&format!(
        "{} {} {} {}",
        channel, p.title, p.category, p.description
    ));
    search.split_whitespace().all(|word| text.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(a: i64, b: i64) -> Programme {
        Programme {
            start: a,
            end: b,
            title: "Météo côtière".into(),
            category: "Édition".into(),
            description: "Au nord".into(),
        }
    }
    #[test]
    fn guide_variants_never_escape_the_selected_profile_or_change_the_stream() {
        let channel = |id, title: &str| Item {
            id: format!("local:live:{id}"),
            title: title.into(),
            url: format!("demo/{id}"),
            group: "FR | TNT".into(),
            kind: dock_core::Kind::Live,
            ..Default::default()
        };
        let mut items = [
            channel(1, "FR: TF1 4K"),
            channel(2, "FR: TF1 HD"),
            channel(3, "FR: TF1 SD"),
            channel(4, "FR: TF1 +1"),
        ];
        items[2].group = "FR | Masqué".into();
        let mut profile = crate::Personal {
            child: true,
            ..Default::default()
        };
        profile.allowed.insert(crate::item_key("source", &items[0]));
        assert!(profile
            .schedule_variants("source", &items, &items[0])
            .is_empty());
        profile
            .allowed
            .extend(items.iter().map(|item| crate::item_key("source", item)));
        profile.hidden.insert(crate::digest("source/FR | Masqué"));
        let variants = profile
            .schedule_access()
            .schedule_variants("source", &items, &items[0]);
        assert_eq!(variants.len(), 1);
        assert_eq!(variants[0].id, "local:live:2");
        assert_eq!(items[0].url, "demo/1");
        assert!(profile
            .schedule_variants("other", &items, &items[0])
            .is_empty());
    }
    #[test]
    fn cursor_observes_gaps_midnight_and_half_open_boundaries() {
        let list = [row(-10, 80), row(10, 30), row(90, 115)];
        assert_eq!(cursor(&list, 11), 1);
        assert_eq!(
            spans(&list, 0),
            [(0, 0, 10), (1, 10, 30), (0, 30, 80), (2, 90, 115)]
        );
        assert_eq!(cursor(&list, 30), 0);
        assert_eq!(cursor(&list, 80), 2);
        assert_eq!(cursor(&list, 150), 2);
        assert_eq!(cursor(&[], 20), 0);
        assert_eq!(
            spans(&[row(-60, 100), row(100, 300), row(280, 8000)], 0),
            [(0, 0, 100), (1, 100, 280), (2, 280, 7200)]
        );
        assert!(spans(&[row(-80, 0), row(7200, 8100)], 0).is_empty());
        assert_eq!(search_page(0, 7), 0..7);
        assert_eq!(search_page(100, 704), 624..704);
        assert_eq!(search_page(10, 704), 46..126);
        assert!(matches(&list[0], "Première", "meteo premiere edition nord"));
        assert!(!matches(&list[0], "Première", "meteo sud"));
    }
    #[test]
    fn provider_cooldown_doubles_per_refusal_then_stops_background_retries() {
        let mut schedules = Schedules::default();
        assert!(asks_to_wait("HTTP 429 · Guide"));
        assert!(!asks_to_wait("HTTP 4290"));
        let mut t = 100;
        for delay in [20, 40, 80, 160] {
            schedules.refused(t);
            assert!(schedules.retry_visible());
            schedules.refused(t + 1);
            assert!(schedules.resting(t + delay - 1));
            t += delay;
            assert!(!schedules.resting(t));
        }
        schedules.refused(t);
        assert!(!schedules.retry_visible());
        schedules.install_channel(1, vec![row(10, 4000)], t + 120);
        schedules.refused(t + 140);
        assert!(schedules.retry_visible());
        assert!(!schedules.resting(t + 160));
    }
    #[test]
    fn per_channel_fallback_is_bounded_and_refreshes_when_exhausted() {
        let mut schedules = Schedules::default();
        let item = Item {
            guide_id: "epg".into(),
            ..Default::default()
        };
        let mut guide = Guide::default();
        guide.schedules.insert("epg".into(), vec![row(10, 4000)]);
        schedules.install_xml(guide, 10);
        schedules.install_channel(1, vec![row(10, 100)], 20);
        assert_eq!(schedules.rows(1, &item)[0].end, 100);
        assert!(schedules.fresh(1, &item, 99));
        assert!(!schedules.fresh(1, &item, 100));
        assert!(schedules.fresh(2, &item, 100));
        assert!(!schedules.fresh(2, &item, 2200));
        let mut fallback = Guide::default();
        fallback.schedules.insert("epg".into(), vec![row(10, 4000)]);
        schedules.install_xml(fallback, 100);
        assert!(schedules.fresh(1, &item, 100));
        assert_eq!(schedules.rows(1, &item)[0].end, 4000);
        for n in 2..504 {
            schedules.install_channel(n, vec![row(10, 300)], 50);
        }
        assert_eq!(schedules.rows(1, &item)[0].end, 4000);
        assert_eq!(schedules.channels.len(), 500);
    }
}
