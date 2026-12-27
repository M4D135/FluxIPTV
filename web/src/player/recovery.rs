//! Retry the working decoder only for a temporary outage. A different encode
//! is always chosen by the viewer, independently of catalogue preferences.
use super::*;

pub(super) fn refused(status: u16) -> bool {
    matches!(status, 401 | 403 | 404 | 410 | 429 | 451 | 511 | 521)
}

pub(super) fn vod_delay(
    settings: &Connection,
    attempt: usize,
    status: u16,
    temporary: bool,
    playing: bool,
    remaining: f64,
) -> Option<i64> {
    if !settings.retry(false, attempt)
        || refused(status)
        || !temporary
        || !playing
        || remaining.is_finite() && remaining < 2.
    {
        return None;
    }
    // Preserve the optional sixth attempt offered by this client.
    [1000, 2500, 5000, 10000, 20000, 30000]
        .get(attempt)
        .copied()
}

/// Recheck at loadedmetadata. The server may have replaced the file since
/// this profile last played it, even when its catalogue ID is unchanged.
#[derive(Clone, Copy)]
pub(super) struct Cut {
    pub duration: f64,
    pub position: f64,
}
impl Cut {
    pub fn compatible(self, duration: f64) -> bool {
        duration.is_finite()
            && self.duration.is_finite()
            && duration > 0.
            && self.duration > 0.
            && (self.duration - duration).abs() <= 1.
            && self.position >= 1.
            && self.position < self.duration.min(duration) - 2.
    }
}

impl App {
    pub(super) fn remaining_versions<'a>(
        &'a self,
        p: &'a Playback,
    ) -> impl Iterator<Item = usize> + 'a {
        self.versions
            .get(&p.media.index)
            .into_iter()
            .flatten()
            .copied()
            .filter(move |&i| {
                !p.media.replay
                    && p.media.episode.is_none()
                    && i != p.media.index
                    && !p.tried.contains(&i)
                    && self.visible(i)
                    && self.ids[i] != p.media.key
                    && self.list.items[i].kind == p.media.item.kind
            })
    }

    fn transfer(&self, p: &Playback, index: usize) -> Option<Cut> {
        if p.media.item.kind != Kind::Movie || p.media.replay {
            return None;
        }
        let cut = Cut {
            duration: p.measured,
            position: p.requested,
        };
        let candidate = self.me().entry(&self.ids[index])?;
        cut.compatible(candidate.duration).then_some(cut)
    }

    pub(super) fn offer_version(&self) {
        let Some(p) = self.decoder.as_ref().filter(|p| p.stopped) else {
            return;
        };
        let mut options = self.remaining_versions(p).peekable();
        if options.peek().is_none() {
            return;
        }
        let root = dialog("Autre version");
        append(&root, "p", &tr("Ce choix s’applique à cette lecture."));
        for (n, i) in options.enumerate() {
            let action = if p.media.live() {
                tr("Regarder la chaîne")
            } else if let Some(cut) = self.transfer(p, i) {
                format!("{} {}", tr("Reprendre à"), elapsed(cut.position))
            } else {
                tr("Lire depuis le début")
            };
            let b = button(
                &root,
                &format!("fallback-{i}"),
                &format!("{} · {action}", self.title(i)),
            );
            if n == 0 {
                let _ = b.focus();
            }
        }
    }

    pub(super) fn play_version(&mut self, choice: &str) {
        let Ok(i) = choice.parse::<usize>() else {
            return;
        };
        let Some(p) = self.decoder.as_ref().filter(|p| p.stopped) else {
            return;
        };
        if !self.remaining_versions(p).any(|n| n == i) {
            return;
        }
        let transfer = self.transfer(p, i);
        let mut tried = p.tried.clone();
        tried.push(p.media.index);
        close();
        self.clear_selection();
        self.selected = Some(i);
        self.play_selected(true);
        if let Some(next) = self.decoder.as_mut() {
            next.tried = tried;
            next.transfer = transfer;
        }
        if self.list.items[i].kind == Kind::Live {
            self.ensure_guide();
            if self.guide_task.is_none() {
                self.load_selected_guide(false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn temporary_vod_outage_uses_configured_delays() {
        let mut settings = Connection {
            attempts: 3,
            ..Default::default()
        };
        let delays: Vec<_> = (0..4)
            .map(|a| vod_delay(&settings, a, 502, true, true, 100.))
            .collect();
        assert_eq!(delays, [Some(1000), Some(2500), Some(5000), None]);
        settings.attempts = 5;
        assert_eq!(
            vod_delay(&settings, 4, 0, true, true, f64::NAN),
            Some(20000)
        );
        settings.vod = false;
        assert_eq!(vod_delay(&settings, 0, 0, true, true, 15.), None);
    }
    #[test]
    fn no_reconnect_for_refusal_decode_pause_or_end() {
        let settings = Connection::default();
        for status in [401, 403, 404, 410, 429, 451, 511, 521] {
            assert_eq!(vod_delay(&settings, 0, status, true, true, 100.), None)
        }
        for (network, running, remaining) in
            [(false, true, 12.), (true, false, 25.), (true, true, 1.99)]
        {
            assert_eq!(
                vod_delay(&settings, 0, 0, network, running, remaining),
                None
            )
        }
    }
    #[test]
    fn same_cut_needs_both_clocks_and_enough_remaining_time() {
        let cut = Cut {
            duration: 600.,
            position: 83.,
        };
        assert!(cut.compatible(599.));
        assert!(cut.compatible(600.3));
        for other in [0., f64::NAN, f64::INFINITY, 598.9, 960.] {
            assert!(!cut.compatible(other));
        }
        for position in [0., 0.9, 598., 599., f64::NAN] {
            assert!(!(Cut { position, ..cut }).compatible(600.));
        }
    }
}
