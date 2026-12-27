//! Live timeline, first-picture deadline and remembered stream form.
//! Time is local to one uninterrupted media epoch. Never splice distant ranges.
use crate::player::{candidates, Engine};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub type Span = (f64, f64);
pub fn clock() -> f64 {
    crate::window()
        .performance()
        .map_or_else(js_sys::Date::now, |p| p.now())
        / 1000.
}
pub fn containing(ranges: &[Span], pos: f64) -> Option<Span> {
    ranges.iter().copied().rev().find(|&(a, b)| {
        a.is_finite() && b.is_finite() && a >= 0. && b > a && pos >= a - 0.5 && pos <= b + 0.5
    })
}
/// Small media gaps can be crossed locally, without reconnecting the channel.
pub fn bridge(ranges: &[Span], pos: f64) -> Option<f64> {
    ranges.windows(2).find_map(|p| {
        let (_, end) = p[0];
        let (next, tail) = p[1];
        ((end - 0.15..=next).contains(&pos)
            && next > end
            && next - end <= 0.75
            && tail - next >= 0.3)
            .then_some(next + 0.05)
    })
}
#[derive(Default, Clone)]
pub struct Timeline {
    arrival: Option<(f64, f64)>,
    pub held: Option<Span>,
}
impl Timeline {
    pub fn observe(&mut self, clock: f64, pos: f64, segments: &[Span], minutes: u32) {
        self.held = None;
        let Some((start, end)) = containing(segments, pos) else {
            return;
        };
        if !clock.is_finite() {
            return;
        }
        let origin = *self.arrival.get_or_insert((pos.max(start), clock));
        if origin.0 > end || clock < origin.1 {
            self.arrival = Some((pos.max(start), clock));
            return;
        }
        let edge = (end - 0.1).min(pos.max(origin.0 + (clock - origin.1)));
        let cap = if minutes == 0 {
            f64::INFINITY
        } else {
            f64::from(minutes.min(60)) * 60.
        };
        let first = start.max(origin.0).max(edge - cap);
        if edge > first {
            self.held = Some((first, edge))
        }
    }
    pub fn range(&self) -> Option<Span> {
        self.held.filter(|(a, b)| b - a >= 30.)
    }
    pub fn lag(&self, pos: f64) -> f64 {
        self.held.map_or(0., |(_, end)| (end - pos).max(0.))
    }
    pub fn jump(&self, pos: f64, by: f64) -> Option<f64> {
        let (start, end) = self.range()?;
        (pos.is_finite() && by.is_finite()).then(|| (pos + by).clamp(start, end))
    }
    /// Correct decoder drift around the delayed frame, never at the unrelated
    /// live edge if a viewer is replaying an earlier part of the programme.
    pub fn repair(&self, pos: f64) -> f64 {
        self.held.map_or(pos, |(a, b)| {
            if b - pos > 2. {
                (pos + 0.04).clamp(a, b)
            } else {
                (b - 1.5).clamp(a, b)
            }
        })
    }
}
pub fn ranges(v: web_sys::TimeRanges) -> Vec<Span> {
    (0..v.length().min(512))
        .filter_map(|i| Some((v.start(i).ok()?, v.end(i).ok()?)))
        .collect()
}
pub fn silence(timeout: u32, ts: bool, last: bool, received: bool) -> f64 {
    let timeout = f64::from(timeout.clamp(5, 90));
    if last {
        return timeout;
    }
    if received {
        return timeout.min((timeout * 0.5).max(6.));
    }
    timeout.min((timeout * if ts { 0.5 } else { 0.35 }).max(4.))
}
pub fn radio(address: &str) -> bool {
    let path = address.split(['?', '#']).next().unwrap_or_default();
    path.rsplit_once('.').is_some_and(|(_, s)| {
        matches!(
            s.to_ascii_lowercase().as_str(),
            "aac" | "mp3" | "m4a" | "flac" | "ogg" | "wav" | "opus"
        )
    })
}
fn form(address: &str) -> &'static str {
    match candidates(address, true, "auto", false).first() {
        Some(Engine::Ts) => "ts",
        Some(Engine::Hls) => "hls",
        _ => "other",
    }
}
pub fn technique(address: &str, e: Engine) -> String {
    format!(
        "{}:{}",
        form(address),
        match e {
            Engine::Ts => "ts",
            Engine::Hls => "hls",
            Engine::Native => "video",
        }
    )
}
fn identity(item: &str, group: &str) -> (String, String) {
    let source = item.split_once(':').map_or("", |x| x.0);
    (
        format!("{:x}", Sha256::digest(item.as_bytes())),
        format!("{:x}", Sha256::digest(format!("{source}\n{group}"))),
    )
}
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Routes {
    channels: Vec<(String, String)>,
    groups: Vec<(String, String)>,
}
impl Routes {
    pub fn preferred(&self, item: &str, group: &str) -> Option<&str> {
        let (id, folder) = identity(item, group);
        self.channels
            .iter()
            .find(|(k, _)| *k == id)
            .or_else(|| self.groups.iter().find(|(k, _)| *k == folder))
            .map(|(_, choice)| choice.as_str())
    }
    pub fn save(&mut self, item: &str, group: &str, choice: String) -> bool {
        let (id, folder) = identity(item, group);
        let mut changed = false;
        for (rows, key) in [(&mut self.channels, id), (&mut self.groups, folder)] {
            if rows.iter().any(|(k, s)| *k == key && *s == choice) {
                continue;
            }
            rows.retain(|(k, _)| *k != key);
            rows.push((key, choice.clone()));
            rows.drain(..rows.len().saturating_sub(500));
            changed = true;
        }
        changed
    }
}
/// First decoder of each URL before a second decoder on the same form.
pub fn plan(
    urls: &[String],
    engine: &str,
    native: bool,
    known: Option<&str>,
) -> Vec<(usize, Engine)> {
    let mut first = Vec::new();
    let mut others = Vec::new();
    for (i, u) in urls.iter().enumerate() {
        if urls[..i].contains(u) {
            continue;
        }
        for (n, e) in candidates(u, true, engine, native).into_iter().enumerate() {
            if n == 0 {
                first.push((i, e))
            } else {
                others.push((i, e))
            }
        }
    }
    first.extend(others);
    if let Some(choice) = known {
        first.sort_by_key(|&(i, e)| technique(&urls[i], e) != choice)
    }
    first
}
pub fn failure(status: u16, silent: bool, no_picture: bool) -> &'static str {
    match status {
        404 | 410 => "Cette chaîne n’existe plus chez le fournisseur.",
        400..500 => {
            "Le serveur refuse cette chaîne. L’abonnement est peut-être déjà utilisé ailleurs."
        }
        500..600 => "Le serveur de cette chaîne est en panne.",
        _ if silent => "Cette chaîne n’envoie rien pour le moment.",
        _ if no_picture => "Cette chaîne n’envoie pas d’image pour le moment.",
        _ => "Cette chaîne n’a pas pu être lue.",
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn live_range_is_contiguous_and_can_never_predate_tuning() {
        let mut t = Timeline::default();
        let spans = [(0., 5000.), (6000., 8000.)];
        t.observe(1., 3000., &spans, 15);
        t.observe(30., 3002., &spans, 15);
        assert_eq!(t.range(), None);
        t.observe(31., 3002., &spans, 15);
        assert_eq!(t.range(), Some((3000., 3030.)));
        assert_eq!(t.jump(3002., -60.), Some(3000.));
        assert_eq!(t.jump(3002., 6000.), Some(3030.));
        t.observe(32., 5500., &spans, 15);
        assert_eq!(t.range(), None);
        t.observe(41., 3002., &spans, 15);
        assert_eq!(t.lag(3002.), 38.);
        assert_eq!(t.repair(3002.), 3002.04);
    }
    #[test]
    fn paused_time_retention_and_retired_segments() {
        let mut t = Timeline::default();
        let spans = [(1., 7000.)];
        t.observe(0., 1000., &spans, 5);
        t.observe(1000., 1050., &spans, 5);
        assert_eq!(t.range(), Some((1700., 2000.)));
        assert_eq!(t.jump(1050., 0.), Some(1700.));
        t.observe(1000., 1050., &spans, 15);
        assert_eq!(t.range(), Some((1100., 2000.)));
        t.observe(1000., 1050., &spans, 0);
        assert_eq!(t.range(), Some((1000., 2000.)));
        t.observe(1001., 2., &[(0., 50.)], 0);
        assert_eq!(t.range(), None);
        t.observe(1121., 15., &[(0., 50.)], 0);
        assert_eq!(t.range(), Some((2., 49.9)));
    }
    #[test]
    fn narrow_gaps_can_be_bridged_wide_gaps_cannot() {
        assert_eq!(bridge(&[(1., 51.), (51.5, 65.)], 50.9), Some(51.55));
        assert_eq!(bridge(&[(1., 51.), (54., 65.)], 51.), None);
        assert_eq!(bridge(&[(1., 51.), (51.5, 65.)], 49.), None);
    }
    #[test]
    fn live_form_order_patience_and_radio() {
        let urls = vec![
            "https://example.invalid/test.m3u8".to_string(),
            "https://example.invalid/test.ts".to_string(),
        ];
        assert_eq!(
            plan(&urls, "auto", false, None),
            vec![
                (0, Engine::Hls),
                (1, Engine::Ts),
                (0, Engine::Native),
                (1, Engine::Native)
            ]
        );
        assert_eq!(
            plan(&urls, "auto", false, Some("ts:ts"))[0],
            (1, Engine::Ts)
        );
        assert_eq!(silence(20, false, false, false), 7.);
        assert_eq!(silence(20, true, false, false), 10.);
        assert_eq!(silence(20, false, true, false), 20.);
        assert_eq!(silence(5, false, false, true), 5.);
        assert!(radio("https://a.invalid/music.AAC?a=2"));
        assert!(!radio("https://a.invalid/live?extension=.mp3"));
        assert!(failure(403, true, true).contains("refuse"));
        assert!(failure(410, false, false).contains("n’existe"));
        assert!(failure(0, false, true).contains("image"));
    }
    #[test]
    fn route_memory_is_bounded_and_contains_no_channel_metadata() {
        let mut known = Routes::default();
        known.save("first:live-42", "Private sport", "ts:ts".into());
        assert_eq!(
            known.preferred("first:live-61", "Private sport"),
            Some("ts:ts")
        );
        assert_eq!(known.preferred("second:live-61", "Private sport"), None);
        let raw = serde_json::to_string(&known).unwrap();
        assert!(!raw.contains("sport") && !raw.contains("live-") && !raw.contains("first"));
        for n in 0..501 {
            known.save(&format!("first:live-{n}"), "News", "hls:hls".into());
        }
        assert_eq!(known.channels.len(), 500)
    }
}
