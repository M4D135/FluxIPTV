//! One decoder for a live tile and subsequent playback. Releasing a decoder
//! precedes opening another one, even when changing channel during startup.
use super::*;

#[derive(Default)]
pub struct Preview {
    pub active: Option<Session>,
    pub visible: Option<usize>,
    candidate: Option<(u64, usize, Instant)>,
    attempted: bool,
}
impl Preview {
    fn ready(&mut self, year: u64, id: usize, now: Instant, delay: u32) -> Option<Duration> {
        let since = match self.candidate {
            Some((v, index, at)) if v == year && index == id => at,
            _ => {
                *self = Self {
                    candidate: Some((year, id, now)),
                    ..Self::default()
                };
                now
            }
        };
        if self.attempted {
            return None;
        }
        let rest = Duration::from_secs(delay.clamp(1, 10) as u64)
            .saturating_sub(now.saturating_duration_since(since));
        if rest.is_zero() {
            self.attempted = true
        }
        Some(rest)
    }
    pub fn promote(&mut self, item: &Item, lib: &Library) -> Option<Session> {
        let current = std::mem::take(self).active?;
        if item.kind == Kind::Live
            && current.item.id == item.id
            && current.item.url == item.url
            && !current.error
        {
            current.player.sound(lib.volume, lib.delay_ms);
            Some(current)
        } else {
            None
        }
    }
}
impl Dock {
    pub fn update_preview(&mut self, ctx: &Context) {
        let Some(i) = self.preview.visible.take().filter(|&i| {
            self.desk.home.auto_preview
                && self.desk.space == 1
                && self.session.is_none()
                && self.selected.is_none()
                && self.desk.manage.is_none()
                && self.desk.unlock.is_none()
                && self.import.is_none()
                && self.resume.is_none()
                && !self.loading_form
                && self.results.get(self.desk.cursor) == Some(&i)
                && self
                    .catalog
                    .items
                    .get(i)
                    .is_some_and(|it| it.kind == Kind::Live && self.desk.person.permits(it))
        }) else {
            self.preview = Default::default();
            return;
        };
        if let Some(wait) =
            self.preview
                .ready(self.year, i, Instant::now(), self.desk.home.preview_delay)
        {
            if wait.is_zero() {
                let item = self.catalog.items[i].clone();
                self.preview.active = Session::with_mode(
                    ctx,
                    item,
                    &Library::default(),
                    0,
                    self.desk.home.cache,
                    self.desk.home.live_history,
                )
                .ok();
            } else {
                ctx.request_repaint_after(wait);
            }
        }
        if let Some(s) = &mut self.preview.active {
            if s.update(ctx, &Library::default()) || s.error {
                self.preview.active = None;
            }
        }
    }
}

/// Run against the local, silent movie in the packaged app, without a provider.
pub fn verify(url: String) -> Result<(), String> {
    let ctx = Context::default();
    let mut dock = Dock::default();
    let item = Item {
        url,
        kind: Kind::Live,
        id: "demo-tile".into(),
        ..Default::default()
    };
    dock.desk.transient = true;
    dock.desk.home.auto_preview = true;
    dock.desk.home.preview_delay = 1;
    dock.desk.space = 1;
    dock.catalog.items.push(item.clone());
    dock.results.push(0);
    let start = Instant::now();
    loop {
        dock.preview.visible = Some(0);
        dock.update_preview(&ctx);
        if let Some(texture) = dock
            .preview
            .active
            .as_ref()
            .and_then(|v| v.texture.as_ref())
        {
            let id = texture.id();
            dock.play(&ctx, item);
            if dock.preview.active.is_none()
                && dock
                    .session
                    .as_ref()
                    .and_then(|v| v.texture.as_ref())
                    .is_some_and(|t| t.id() == id)
            {
                println!(
                    "PASS aperçu puis lecteur avec la même texture VLC à {} ms",
                    start.elapsed().as_millis()
                );
                return Ok(());
            }
            return Err("Nouvelle session au passage au lecteur".into());
        }
        if start.elapsed() > Duration::from_secs(8) {
            return Err("Aucune image dans la vignette du direct".into());
        }
        std::thread::sleep(Duration::from_millis(12));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_selection_starts_once() {
        let mut p = Preview::default();
        let now = Instant::now();
        let delay = Duration::from_secs(1);
        assert_eq!(p.ready(0, 7, now, 1), Some(delay));
        assert_eq!(p.ready(0, 7, now + delay, 1), Some(Duration::ZERO));
        assert_eq!(p.ready(0, 7, now + delay * 2, 1), None);
        assert_eq!(p.ready(1, 7, now + delay * 3, 1), Some(delay));
    }
    #[test]
    fn fast_navigation_and_leaving_cancel_the_old_timer() {
        let mut p = Preview::default();
        let now = Instant::now();
        for n in 0..15 {
            assert_eq!(
                p.ready(0, n, now + Duration::from_millis(n as u64 * 410), 2),
                Some(Duration::from_secs(2))
            );
        }
        let item = Item::default();
        assert!(p.promote(&item, &Library::default()).is_none());
        assert!(p.candidate.is_none());
    }
}
