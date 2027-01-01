use super::provider::remote;
use super::*;
impl App {
    pub(super) fn start(&mut self, env: &mut JNIEnv, item: Item, resume: bool) -> Result<()> {
        self.recovery = Default::default();
        let at = if resume && item.kind != Kind::Live {
            self.browser
                .resume(&self.house.current, &self.scope, &item)
                .min(i32::MAX as u64) as i32
        } else {
            0
        };
        self.start_at(env, item, at)
    }
    pub(super) fn start_at(&mut self, env: &mut JNIEnv, mut item: Item, at: i32) -> Result<()> {
        let alternatives = crate::film::playback(&mut item, self.movie.as_ref());
        if self.document_uri.as_ref() != Some(&item.url) && !local(&item.url) && !remote(&item.url)
        {
            self.note = if item.url.is_empty() {
                if self
                    .browser
                    .broadcasts
                    .get(self.browser.selected)
                    .is_some_and(|&(_, end)| end <= epoch() as i64)
                {
                    "Replay indisponible".into()
                } else {
                    "Ce programme n’a pas encore commencé.".into()
                }
            } else {
                "Adresse vidéo non prise en charge.".into()
            };
            return Ok(());
        }
        // The schedule row has a synthetic replay ID. Keep the actual channel
        // and its list so zapping and last-channel state survive the guide.
        if item.kind == Kind::Live && !self.browser.broadcasts.is_empty() {
            self.leave_details();
            if let Some(channel) = self.browser.current() {
                item = channel.clone();
            }
        }
        self.images.cancel();
        let same = item.kind == Kind::Live
            && self
                .browser
                .current()
                .is_some_and(|it| it.id == item.id && it.url == item.url);
        let transfer = self.preview.take(same.then_some(self.browser.selected));
        if transfer == Take::Release {
            self.release(env)?;
        }
        let continuation = self.play.is_some();
        if continuation {
            self.save();
            self.release(env)?;
        }
        self.menu.clear();
        self.recent_zap = None;
        self.digits = Digits::default();
        self.alternatives = alternatives;
        self.note.clear();
        if self.house.current.settings.engine == Engine::Auto {
            if let Some(ts) = self
                .source
                .as_ref()
                .and_then(|src| network::transport_stream(src, &item))
            {
                self.alternatives.push(ts);
            }
        }
        let member = &mut self.house.current;
        if item.kind == Kind::Episode {
            if let Some(series) = self.parent.as_ref().and_then(Browser::current) {
                if let Some(f) = member.follows.get_mut(&series.id) {
                    f.new.remove(&item.id);
                }
            }
        }
        if !continuation {
            self.update_sleep();
        }
        self.engine = self.house.current.settings.engine;
        self.watch = Watch::default();
        self.clock = Instant::now();
        self.sample = None;
        let mut play = Play::new(item, at, self.clock);
        play.timeout = self.house.current.settings.timeout;
        // Waiting for Play must not contact the stream or consume a
        // provider slot. The ordinary resume path performs authorization.
        self.suspended = !self.house.current.settings.start_playing;
        play.paused = self.suspended;
        self.vibe_tried = false;
        self.play = Some(play);
        if self.suspended {
            self.timer_mode();
            return self.draw(env);
        }
        if transfer == Take::Promote && self.player.is_some() {
            if self.promote_preview(env).is_err() {
                env.exception_clear()?;
                self.release(env)?;
                self.open(env)?;
            }
        } else {
            self.open(env)?;
        }
        self.timer_mode();
        self.draw(env)
    }
    pub(super) fn update_sleep(&mut self) {
        let m = self.house.current.settings.sleep;
        self.sleep = (m > 0).then(|| Instant::now() + Duration::from_secs(u64::from(m) * 60));
    }
    fn open(&mut self, env: &mut JNIEnv) -> Result<()> {
        let Some(p) = self.play.as_mut() else {
            return Ok(());
        };
        self.opening = true;
        if self.closing.is_some() {
            return Ok(());
        }
        let local_document = self.document_uri.as_ref() == Some(&p.item.url);
        let mut prepared = if self.document_pending.is_some() {
            if p.opening_expired(Instant::now()) {
                self.note = "Ouverture de la vidéo trop longue.".into();
                return self.stop(env);
            }
            let Some(result) = vlc::DocumentRequest::take(&mut self.document_pending) else {
                return Ok(());
            };
            Some(result)
        } else {
            None
        };
        let routed = self.house.current.settings.relay && network::relay::candidate(&p.item);
        let relay = if local_document {
            None
        } else if routed {
            if self.relay_pending.is_none() {
                if self.engine == Engine::Android
                    || vlc::distrust(&self.dir) >= 2
                    || !vlc::available(env, &self.view.activity)?
                {
                    self.note="Le relais VOD requiert VLC sur ARM. Modifiez le lecteur ou désactivez le relais dans Réseau.".into();
                    return self.stop(env);
                }
                let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                self.relay_cancel = Some(cancel.clone());
                let url = p.item.url.clone();
                let provider = self.source.as_deref().and_then(network::origin);
                self.relay_pending =
                    worker(move || network::relay::Relay::open(&url, provider, cancel));
                return Ok(());
            }
            match take_finished(&mut self.relay_pending) {
                Some(Ok(relay)) => Some(relay),
                Some(Err(message)) => {
                    if matches!(p.failure(!self.alternatives.is_empty()), Pulse::Retry) {
                        return self.retry(env);
                    }
                    self.note = message;
                    return self.failed(env);
                }
                None => return Ok(()),
            }
        } else {
            match network::permit(&mut self.permit, &p.item.url, self.source.as_deref()) {
                None => return Ok(()),
                Some(false) => {
                    if matches!(p.failure(!self.alternatives.is_empty()), Pulse::Retry) {
                        return self.retry(env);
                    }
                    self.note =
                        "Adresse vidéo inaccessible ou privée en dehors du fournisseur.".into();
                    return self.failed(env);
                }
                Some(true) => {}
            }
            None
        };
        self.opening = false;
        p.paused = false;
        p.ready = false;
        p.dvr = false;
        p.progress = VideoProgress::default();
        if p.item.kind == Kind::Live {
            p.position = 0;
            p.duration = 0;
        }
        let now = Instant::now();
        if prepared.is_none() {
            p.changed = now;
        }
        p.show_until = now + Duration::from_secs(5);
        self.landing.expect(p.position, now);
        self.watch
            .interrupt(self.clock.elapsed().as_millis() as u64);
        let ctx = &self.view.activity;
        // A pending document already passed the crash guard before launch.
        let can_vlc = prepared.is_some()
            || (!local(&p.item.url)
                && self.engine != Engine::Android
                && vlc::distrust(&self.dir) < 2
                && vlc::available(env, ctx)?);
        if prepared.is_none() {
            env.call_method(
                &self.view.surfaces.root,
                "setKeepScreenOn",
                "(Z)V",
                &[true.into()],
            )?;
        }
        // Même validation du fournisseur et même autorisation SAF que pour le relais.
        // Un seul essai par titre. Le moteur explicitement choisi garde la priorité.
        let s = &self.house.current.settings;
        if !self.vibe_tried
            && self.engine == Engine::Auto
            && p.item.kind != Kind::Live
            && !s.spdif
            && !self.house.current.library.enhance
            && s.zoom == 0
            && self.house.current.library.volume <= 100
            && !routed
            && s.speed == 100
            && s.audio == "auto"
            && s.sub_mode == "auto"
            && s.subtitle_delay == 0
            && p.retries == 0
        {
            if local_document && prepared.is_none() {
                self.document_pending = Some(vlc::Document::request(env, ctx, p)?);
                self.opening = true;
                self.timer_mode();
                return Ok(());
            }
            self.vibe_tried = true;
            let source = if local_document {
                prepared
                    .take()
                    .and_then(|d| d.ok())
                    .and_then(|d| vibe::document(env, d).ok())
            } else {
                vibe::source(&p.item.url)
            };
            if let Some(source) = source {
                if let Ok(screen) =
                    vibe::Screen::open(env, &self.view, source, p.position, &self.house.current)
                {
                    self.vibe = Some(screen);
                    self.timer_mode();
                    return Ok(());
                }
            }
            if env.exception_check()? {
                env.exception_clear()?;
            }
            if local_document {
                return self.open(env);
            }
        }
        if can_vlc {
            let surfaces = &self.view.surfaces;
            if prepared.is_none() {
                int(env, &surfaces.video, "setVisibility", 0)?;
                int(env, &surfaces.sub, "setVisibility", 0)?;
            }
            let spdif = self.house.current.settings.spdif;
            let start = || -> Result<Option<vlc::Player>> {
                if prepared.is_none() {
                    if local_document {
                        self.document_pending = Some(vlc::Document::request(env, ctx, p)?);
                    }
                    vlc::risk(&self.dir);
                }
                if self.core.as_ref().is_some_and(|c| c.1 != spdif) {
                    if let Some(old) = self.core.take() {
                        old.close(env);
                    }
                }
                if self.core.is_none() {
                    self.core = Some(vlc::Core::create(env, ctx, spdif)?);
                }
                let core = self
                    .core
                    .as_ref()
                    .ok_or(jni::errors::Error::NullPtr("VLC"))?;
                let input = if local_document {
                    match prepared
                        .or_else(|| vlc::DocumentRequest::take(&mut self.document_pending))
                    {
                        None => return Ok(None),
                        Some(Ok(doc)) => vlc::Input::Document(doc),
                        Some(Err(_)) => {
                            vlc::cancel_document(&self.dir);
                            return Err(jni::errors::Error::NullPtr("document"));
                        }
                    }
                } else {
                    relay.map_or(vlc::Input::Uri, vlc::Input::Relay)
                };
                vlc::Player::open(
                    env,
                    core,
                    ctx,
                    surfaces,
                    p,
                    &self.house.current,
                    self.engine,
                    input,
                    &mut self.closing,
                )
                .map(Some)
            };
            match start() {
                Ok(None) => {
                    self.opening = true;
                    self.timer_mode();
                    return Ok(());
                }
                Ok(Some(player)) => {
                    self.player = Some(player);
                    return Ok(());
                }
                Err(_) => {
                    env.exception_clear()?;
                    self.document_pending = None;
                    int(env, &surfaces.video, "setVisibility", 8)?;
                    int(env, &surfaces.sub, "setVisibility", 8)?;
                    self.note = "VLC indisponible. Lecture Android.".into();
                }
            }
        }
        if routed {
            self.note =
                "Le descripteur vidéo Android est indisponible. Vérifiez le relais dans Réseau."
                    .into();
            return self.stop(env);
        }
        self.engine = Engine::Android;
        if self.closing.is_some() {
            self.opening = true;
            return Ok(());
        }
        self.view.show_video(env, p)
    }
    pub(super) fn release(&mut self, env: &mut JNIEnv) -> Result<()> {
        self.opening = false;
        self.permit = None;
        if self.document_pending.take().is_some() {
            vlc::cancel_document(&self.dir);
        }
        if let Some(token) = self.relay_cancel.take() {
            token.store(true, std::sync::atomic::Ordering::Release);
        }
        self.relay_pending = None;
        self.sample = None;
        self.recent_zap = None;
        self.digits = Digits::default();
        if let Some(screen) = self.vibe.take() {
            screen.close(env, &self.view.picture);
        } else if let Some(mut player) = self.player.take() {
            player.display_rate(env, &self.view.surfaces, 0, false);
            self.closing = player.close(env);
            vlc::safe(&self.dir);
        } else if !self.suspended {
            env.call_method(&self.view.video, "stopPlayback", "()V", &[])?;
        }
        for view in [
            &self.view.video,
            &self.view.picture,
            &self.view.surfaces.video,
            &self.view.surfaces.sub,
            &self.view.floating.video,
            &self.view.floating.sub,
        ] {
            int(env, view, "setVisibility", 8)?;
        }
        env.call_method(
            &self.view.surfaces.root,
            "setKeepScreenOn",
            "(Z)V",
            &[false.into()],
        )?;
        Ok(())
    }
    pub(super) fn restart(&mut self, env: &mut JNIEnv) -> Result<()> {
        self.release(env)?;
        self.suspended = false;
        self.vibe_tried = false;
        self.engine = self.house.current.settings.engine;
        self.menu.clear();
        self.open(env)
    }
    pub(super) fn stop(&mut self, env: &mut JNIEnv) -> Result<()> {
        self.recovery = Default::default();
        self.finish(env)
    }
    fn failed(&mut self, env: &mut JNIEnv) -> Result<()> {
        if let Some(p) = &self.play {
            self.recovery.fail(p, &self.scope);
        }
        self.finish(env)
    }
    fn finish(&mut self, env: &mut JNIEnv) -> Result<()> {
        self.save();
        self.menu.clear();
        self.release(env)?;
        self.suspended = false;
        self.play = None;
        let document = self.document_uri.take().is_some();
        self.grid = None;
        self.preview = Preview::Blocked(self.browser.selected);
        self.sleep = None;
        self.timer_mode();
        if document {
            let scan = self.scan.take();
            self.home();
            if scan.is_some() {
                self.scan = scan;
                self.push(Page::Locations);
                self.push(Page::Directory);
            }
            return self.draw(env);
        }
        // Preserve the filtered cursor while the viewer decides. A history
        // sort could otherwise offer encodes of another film.
        if !self
            .recovery
            .choices(&self.browser, &self.house.current, &self.scope)
            .is_empty()
        {
            self.push(Page::RecoverVersion);
            return self.draw(env);
        }
        self.recovery = Default::default();
        if !self.browser.episodes
            && self
                .selection
                .affected_by_history(&self.browser, &self.house.current)
        {
            self.refresh();
        }
        self.draw(env)
    }
    pub(super) fn hud(&self, env: &mut JNIEnv) -> Result<()> {
        let Some(p) = self.play.as_ref() else {
            return Ok(());
        };
        let now = Instant::now();
        let m = &self.house.current;
        let next = if m.settings.autoplay
            && p.item.kind == Kind::Episode
            && p.duration > 0
            && p.duration.saturating_sub(p.position) < 15000
        {
            adjacent(&self.browser, &p.item, true, Kind::Episode, false)
        } else {
            None
        };
        let visible = !p.ready
            || p.paused
            || now < p.show_until
            || next.is_some()
            || self.digits.number().is_some()
            || self.recent_zap.is_some()
            || m.settings.diagnose;
        int(
            env,
            &self.view.hud,
            "setVisibility",
            if visible { 0 } else { 8 },
        )?;
        if !visible {
            return Ok(());
        }
        let live = p.item.kind == Kind::Live;
        let status = if p.paused {
            "En pause"
        } else if !p.ready {
            if p.retries > 0 {
                "Reconnexion…"
            } else {
                "Ouverture…"
            }
        } else if live {
            "Direct"
        } else {
            "Lecture"
        };
        let title =
            if m.settings.spoilers && p.item.kind == Kind::Episode && !m.completed(&p.item.id) {
                "Épisode"
            } else {
                m.title(&p.item)
            };
        let title = if let Some(number) = self.digits.number() {
            format!("{number}…   •   {title}")
        } else if let Some((zap, channel)) = self
            .recent_zap
            .as_ref()
            .and_then(|zap| zap.target(&self.browser).map(|it| (zap, it)))
        {
            let label = if m.settings.spoilers
                && channel.kind == Kind::Episode
                && !m.completed(&channel.id)
            {
                "Épisode"
            } else {
                m.title(channel)
            };
            format!(
                "{}   ▶   {}",
                channel.channel_number.map_or(zap.slot + 1, |v| v as usize),
                label
            )
        } else {
            title.to_string()
        };
        let detail = if live {
            let (on_air, after) = self.guide.next_pair(&p.item, epoch() as i64);
            let format_show = |show: &dock_core::Programme| {
                let (_, time) = web::guide_time(show.start);
                format!("{time} {}", show.title)
            };
            let t = |fr, en| {
                if crate::locale::english(m.settings.language) {
                    en
                } else {
                    fr
                }
            };
            match (on_air, after) {
                (Some(a), Some(b)) => format!("{}   →   {}", format_show(a), format_show(b)),
                (Some(a), None) => format_show(a),
                (None, Some(b)) => format!("{}   {}", t("À suivre", "Up next"), format_show(b)),
                _ => t(
                    "↑ ↓   Chaînes   •   Info   Programme",
                    "↑ ↓   Channels   •   Info   TV guide",
                )
                .into(),
            }
        } else if next.is_some() {
            format!(
                "Épisode suivant dans {} s    •    Retour pour arrêter",
                p.duration.saturating_sub(p.position) / 1000
            )
        } else {
            format!(
                "{}   /   {}    •    ← →   {} s",
                clock(p.position),
                clock(p.duration),
                m.settings.skip
            )
        };
        let detail = if live && p.dvr {
            let delay = p.duration.saturating_sub(p.position);
            format!("{detail}  •  ← → Différé   −{}    ⏩ Direct", clock(delay))
        } else {
            detail
        };
        let diagnostics = if m.settings.diagnose {
            match (
                self.player.as_ref().and_then(|v| v.audio_and_stream_losses),
                self.sample,
            ) {
                (Some((lost, breaks)), Some(s)) => {
                    format!("\nVLC   •   {} images   ·   {} perdues   ·   {} blocs audio   ·   {} perdus   ·   {} ruptures   ·   {} recalages", s.frames, s.lost, s.audio, lost, breaks, self.watch.resyncs)
                }
                _ if self.vibe.is_some() => {
                    let screen = self.vibe.as_ref().unwrap();
                    let stats = screen.engine.stats();
                    format!(
                        "\nVibe Lib   •   {}   •   {} images   ·   {} perdues   ·   {} blocs audio",
                        screen.format(), stats.shown, stats.skipped, stats.blocks
                    )
                }
                _ if self.player.is_some() => "\nVLC   •   Compteurs indisponibles".into(),
                _ => "\nLecteur Android   •   Compteurs vidéo indisponibles".into(),
            }
        } else {
            String::new()
        };
        let traffic = if m.settings.diagnose {
            self.player
                .as_ref()
                .and_then(vlc::Player::bytes_read)
                .map(|n| format!("   ·   Relais VOD   {} Kio", n / 1024))
                .unwrap_or_default()
        } else {
            String::new()
        };
        let note = if now < p.show_until && !self.note.is_empty() {
            format!("\n{}", self.note)
        } else {
            String::new()
        };
        text(env,&self.view.hud,&format!("{title}   •   {status}   •   {detail}\nOK   Lecture / Pause     Menu   Réglages     Rouge   Recaler     Retour   Quitter{diagnostics}{traffic}{note}"))
    }
    fn seek(&mut self, env: &mut JNIEnv, delta: i32) -> Result<()> {
        if self.suspended || self.opening {
            return Ok(());
        }
        let now = Instant::now();
        if let Some(at) = self
            .play
            .as_mut()
            .and_then(|p| p.seek_window(delta, now, self.house.current.settings.unlimited_live))
        {
            self.watch
                .interrupt(self.clock.elapsed().as_millis() as u64);
            self.landing.expect(at, now);
            self.seek_to(env, at)?;
        }
        Ok(())
    }
    fn seek_to(&mut self, env: &mut JNIEnv, at: i32) -> Result<()> {
        if let Some(v) = self.vibe.as_ref() {
            v.engine.seek(at.max(0) as u64);
            Ok(())
        } else if let Some(player) = self.player.as_ref() {
            player.seek(env, at)
        } else {
            int(env, &self.view.video, "seekTo", at)
        }
    }
    pub(super) fn resync(&mut self, env: &mut JNIEnv) -> Result<()> {
        self.menu.clear();
        if self
            .play
            .as_ref()
            .is_some_and(|p| p.item.kind == Kind::Live || p.duration <= 0)
        {
            self.restart(env)?;
        } else {
            self.seek(env, 0)?;
        }
        self.note = "Recalage demandé.".into();
        Ok(())
    }
    pub(super) fn play_key(&mut self, env: &mut JNIEnv, key: i32) -> Result<()> {
        let Some(p) = self.play.as_mut() else {
            return Ok(());
        };
        let now = Instant::now();
        p.show_until = now + Duration::from_secs(5);
        let kind = p.item.kind;
        if kind == Kind::Live && !self.suspended {
            if (7..=16).contains(&key) {
                self.recent_zap = None;
                self.digits.push((key - 7) as u32, now);
                return self.hud(env);
            }
            if self.digits.number().is_some() {
                if matches!(key, 23 | 66) {
                    if let Some(n) = self.digits.take(now, true) {
                        return self.tune(env, n);
                    }
                }
                self.digits = Digits::default();
                if key == 4 {
                    return self.hud(env);
                }
            }
        }
        if let Some(next) = remote::next_item(key) {
            if matches!(kind, Kind::Episode | Kind::Live) {
                PendingZap::step(&mut self.recent_zap, &self.browser, &p.item, next, now);
                return self.hud(env);
            }
        } else if self.recent_zap.take().is_some() {
            if key == 4 {
                return self.hud(env);
            }
        }
        match key {
            4 | 86 => return self.stop(env),
            23 | 66 | 85 | 126 | 127 => {
                if self.opening {
                    return Ok(());
                }
                let paused = key == 127 || (key != 126 && !p.paused);
                if self.suspended {
                    if !paused {
                        self.suspended = false;
                        self.open(env)?;
                    }
                } else if paused != p.paused {
                    p.paused = paused;
                    p.progress = VideoProgress::default();
                    p.changed = now;
                    if !paused && kind != Kind::Live {
                        self.landing.expect(p.position, now);
                    }
                    self.watch
                        .interrupt(self.clock.elapsed().as_millis() as u64);
                    if let Some(v) = self.vibe.as_ref() {
                        v.engine.pause(paused);
                        self.timer_mode();
                    } else if let Some(v) = self.player.as_ref() {
                        v.pause(env, paused)?;
                    } else {
                        env.call_method(
                            &self.view.video,
                            if paused { "pause" } else { "start" },
                            "()V",
                            &[],
                        )?;
                    }
                    env.call_method(
                        &self.view.surfaces.root,
                        "setKeepScreenOn",
                        "(Z)V",
                        &[(!paused).into()],
                    )?;
                    if paused {
                        self.save();
                    }
                }
            }
            41 | 69 | 70 | 81 if self.player.is_some() || self.vibe.is_some() => {
                // App-local volume only. Physical volume keys stay with Android.
                use super::menu::Preference;
                self.preference(
                    env,
                    match key {
                        41 => Preference::Muted,
                        69 => Preference::Volume(-2),
                        _ => Preference::Volume(2),
                    },
                )?;
                let member = &self.house.current;
                self.note = if member.settings.muted {
                    crate::locale::label(member.settings.language, "Muet").into()
                } else {
                    format!("Volume  {} %", member.library.volume)
                };
            }
            90 if kind == Kind::Live && p.dvr => {
                let delta = p
                    .duration
                    .saturating_sub(p.position)
                    .saturating_sub(1000)
                    .max(0);
                self.seek(env, delta)?;
            }
            21 | 22 | 89 | 90 if kind == Kind::Live && !p.dvr => {
                self.note = "Cette chaîne ne propose pas de différé. Info ouvre le guide.".into();
            }
            21 | 22 | 89 | 90 => {
                let step = if matches!(key, 89 | 90) {
                    60000
                } else {
                    self.house.current.settings.skip as i32 * 1000
                };
                self.seek(env, if matches!(key, 21 | 89) { -step } else { step })?;
            }
            43 | 82 | 186 | 20 | 19 => self.push(Page::Player),
            35 | 165 | 172 if kind == Kind::Live => self.open_grid(env)?,
            165 => self.push(Page::Player),
            183 => self.resync(env)?,
            40 | 184 | 185 => self.tracks(env, key == 185)?,
            _ => {}
        }
        self.draw(env)
    }
    fn tune(&mut self, env: &mut JNIEnv, number: u32) -> Result<()> {
        if let Some(i) = self.browser.channel(number) {
            if i != self.browser.selected {
                return self.switch_item(env, i);
            }
        } else {
            self.note = crate::locale::label(
                self.house.current.settings.language,
                "Chaîne introuvable dans cette liste.",
            )
            .into();
        }
        self.hud(env)
    }
    pub(super) fn switch_item(&mut self, env: &mut JNIEnv, i: usize) -> Result<()> {
        if let Some(&j) = self.browser.matches.get(i) {
            self.browser.selected = i;
            self.start(env, self.browser.catalog.items[j].clone(), true)?;
        }
        Ok(())
    }
    fn retry(&mut self, env: &mut JNIEnv) -> Result<()> {
        let attempt = self.play.as_ref().map_or(0, |p| p.retries);
        let rendered = self.sample.is_some_and(|s| s.frames > 0);
        self.release(env)?;
        if let Some(p) = &mut self.play {
            if !self.alternatives.is_empty() {
                p.item.url = self.alternatives.remove(0);
            } else if self.house.current.settings.engine == Engine::Auto {
                self.engine = self.engine.automatic_retry(
                    attempt,
                    p.item.kind == Kind::Live,
                    rendered,
                    self.house.current.settings.relay && network::relay::candidate(&p.item),
                );
            }
            self.note = format!("Reprise {attempt} sur 2   •   {}", self.engine.name());
        }
        self.menu.clear();
        self.open(env)
    }
    pub(super) fn play_tick(&mut self, env: &mut JNIEnv) -> Result<()> {
        let now = Instant::now();
        if self.sleep.is_some_and(|until| now >= until) {
            self.note = "Minuterie terminée.".into();
            return self.stop(env);
        }
        if let Some(number) = self.digits.take(now, false) {
            return self.tune(env, number);
        }
        if let Some(zap) = self.recent_zap.as_ref() {
            if now < zap.due {
                return self.hud(env);
            }
            let target = zap
                .target(&self.browser)
                .filter(|it| it.kind != Kind::Live || self.house.current.visible(it, &self.scope))
                .map(|_| zap.slot);
            self.recent_zap = None;
            if let Some(slot) = target {
                return self.switch_item(env, slot);
            }
        }
        if self.suspended || self.closing.is_some() {
            return Ok(());
        }
        if self.opening {
            let attempt = self.play.as_ref().map(|p| p.retries);
            self.open(env)?;
            // The permit/relay worker can take seconds. Do not rebuild an
            // unchanged HUD and touch all native views every 50 ms.
            if self.opening && attempt == self.play.as_ref().map(|p| p.retries) {
                return Ok(());
            }
            self.timer_mode();
            return self.draw(env);
        }
        let Some(p) = self.play.as_mut() else {
            return Ok(());
        };
        let mut action = Action::Hold;
        let mut ended = false;
        let mut error = false;
        let live = p.item.kind == Kind::Live;
        let (playing, pos, duration) = if let Some(v) = self.vibe.as_mut() {
            use vibe_lib::State;
            if v.draw(env, &self.view.picture).is_err() || (!p.ready && p.opening_expired(now)) {
                if env.exception_check()? {
                    env.exception_clear()?;
                }
                // Le descripteur est rouvert par le relais avec le même droit.
                if p.ready {
                    p.position = v.engine.position().min(i32::MAX as u64) as i32;
                }
                self.release(env)?;
                self.note = "Lecture avec le moteur de secours".into();
                self.open(env)?;
                self.timer_mode();
                return self.draw(env);
            }
            let state = v.engine.state();
            ended = state == State::Ended;
            (
                state == State::Playing,
                v.engine.position().min(i32::MAX as u64) as i32,
                v.engine.duration().min(i32::MAX as u64) as i32,
            )
        } else if let Some(player) = self.player.as_mut() {
            player.resize(
                env,
                if player.texture {
                    &self.view.floating
                } else {
                    &self.view.surfaces
                },
            )?;
            let (sample, state) =
                player.sample(env, self.clock.elapsed().as_millis() as u64, live)?;
            if sample.playing && !player.active {
                player.settings(env, &self.house.current)?;
                vlc::safe(&self.dir);
            }
            // Preserve the hint during short buffering gaps.
            if sample.playing || state == 4 || p.paused {
                player.display_rate(
                    env,
                    &self.view.surfaces,
                    sample.clock,
                    sample.playing && !p.paused,
                );
            }
            if sample.playing && !live && player.pending_tracks != [0; 2] {
                player.restore_tracks(
                    env,
                    &self.house.current,
                    &p.item,
                    self.parent.as_ref().and_then(Browser::current),
                );
            }
            p.dvr = live && sample.seekable && sample.duration > 1000;
            p.rendered(self.sample, sample, now);
            self.sample = Some(sample);
            if !p.paused && self.house.current.settings.auto_sync {
                action = self.watch.read(sample);
                let video = sample.frames > 0
                    || (sample.playing
                        && (sample.audio > 0 || sample.lost > 0)
                        && player.has_video(env)?);
                if p.progress.observe(sample, video, &mut p.retries) && (live || sample.frames == 0)
                {
                    action = Action::Reopen;
                }
            }
            ended = state == 6
                && p.ready
                && !live
                && (p.duration <= 0 || p.duration.saturating_sub(p.position) < 2500);
            error = state == 7 || (state == 6 && !ended);
            (
                sample.playing,
                sample.position.min(i32::MAX as u64) as i32,
                sample.duration.min(i32::MAX as u64) as i32,
            )
        } else {
            let v = &self.view.video;
            (
                env.call_method(v, "isPlaying", "()Z", &[])?.z()?,
                env.call_method(v, "getCurrentPosition", "()I", &[])?.i()?,
                env.call_method(v, "getDuration", "()I", &[])?.i()?,
            )
        };
        if playing && !live && !p.paused {
            match self
                .landing
                .clock(pos, now, self.house.current.settings.auto_sync)
            {
                LandingState::Wait => return Ok(()),
                LandingState::Seek(at) => {
                    self.watch
                        .interrupt(self.clock.elapsed().as_millis() as u64);
                    p.progress = VideoProgress::default();
                    return self.seek_to(env, at);
                }
                LandingState::Failed => error = true,
                LandingState::Ready => {}
            }
        }
        if !live && !playing && self.landing.pending() && !p.paused {
            // Seeking near the credits can transiently return !playing.
            // Do not complete a title or autoplay until the new clock lands.
            error |= ended || p.opening_expired(now);
            if !error && matches!(action, Action::Hold) {
                return Ok(());
            }
        }
        let pulse = if error || action == Action::Reopen {
            p.failure(true)
        } else if action == Action::Stop {
            Pulse::Abort
        } else if ended {
            Pulse::End
        } else {
            p.pulse(playing, pos, duration, now)
        };
        match pulse {
            Pulse::Retry => {
                self.retry(env)?;
                return self.draw(env);
            }
            Pulse::Abort => {
                self.note = "Lecture interrompue après deux essais de reprise.".into();
                return self.failed(env);
            }
            Pulse::End => {
                p.position = p.duration;
                if p.item.kind == Kind::Episode && self.house.current.settings.autoplay {
                    if let Some(i) = adjacent(&self.browser, &p.item, true, Kind::Episode, false) {
                        return self.switch_item(env, i);
                    }
                }
                return self.stop(env);
            }
            Pulse::Continue => {}
        }
        if action == Action::Resync {
            self.note = "Image figée. Recalage sur le temps du film.".into();
            let at = p.position;
            p.show_until = now + Duration::from_secs(4);
            self.seek_to(env, at)?;
        } else if playing && now.duration_since(p.last_save) >= Duration::from_secs(15) {
            p.last_save = now;
            self.save();
        }
        if self.menu.is_empty() && self.grid.is_none() && !self.starting_vlc() {
            if let Some(screen) = self.vibe.as_mut() {
                if now < screen.next_hud {
                    return Ok(());
                }
                screen.next_hud = now + Duration::from_millis(160);
            }
            self.hud(env)?;
        }
        Ok(())
    }
}
