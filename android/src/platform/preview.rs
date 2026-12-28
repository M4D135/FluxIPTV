use super::provider::remote;
use super::*;

impl View {
    fn preview_bounds(&self, env: &mut JNIEnv, cell: Option<usize>) -> Result<()> {
        let root = &self.surfaces.root;
        let size = |name: &str, env: &mut JNIEnv| env.call_method(root, name, "()I", &[])?.i();
        let (x, y, w, h) = if let Some(cell) = cell {
            let w = size("getWidth", env)?;
            let h = size("getHeight", env)?;
            if w <= 0 || h <= 0 {
                return Err(jni::errors::Error::NullPtr("Cadre TV"));
            }
            crate::preview::rectangle(cell, w, h)
        } else {
            (0, 0, MATCH, MATCH)
        };
        for v in [&self.floating.video, &self.floating.sub] {
            let params = frame(env, w, h, 51)?;
            env.call_method(
                &params,
                "setMargins",
                "(IIII)V",
                &[x.into(), y.into(), 0.into(), 0.into()],
            )?;
            env.call_method(
                v,
                "setLayoutParams",
                "(Landroid/view/ViewGroup$LayoutParams;)V",
                &[(&params).into()],
            )?;
            int(env, v, "setVisibility", 0)?;
        }
        self.preview_alpha(env, if cell.is_some() { 0. } else { 1. })
    }
    pub(super) fn preview_alpha(&self, env: &mut JNIEnv, a: f32) -> Result<()> {
        for v in [&self.floating.video, &self.floating.sub] {
            env.call_method(v, "setAlpha", "(F)V", &[a.into()])?;
        }
        Ok(())
    }
}
impl App {
    pub(super) fn preview_focus(&mut self, env: &mut JNIEnv) -> Result<()> {
        if self.play.is_some() {
            return Ok(());
        }
        let b = &self.browser;
        let s = &self.house.current.settings;
        let eligible = self.grid.is_none()
            && !self.blocked
            && self.menu.is_empty()
            && self.waiting.is_none()
            && self.entry.is_none()
            && !b.episodes
            && b.toolbar.is_none()
            && !b.batch.active
            && b.filter == 1
            && b.query.is_empty()
            && !matches!(self.selection.deck, Deck::Hidden | Deck::Folder(_))
            && !s.dock_visible
            && s.start_playing
            && !s.spdif
            && s.engine != Engine::Android
            && self.view.web.as_ref().is_some_and(|w| !w.broken.get())
            && b.current()
                .is_some_and(|it| it.kind == Kind::Live && remote(&it.url));
        let active = self.preview.timed();
        if self.preview.focus(
            eligible.then_some(b.selected),
            s.preview_delay,
            Instant::now(),
        ) {
            self.release(env)?;
        }
        if active != self.preview.timed() || self.closing.is_some() {
            self.timer_mode()
        }
        Ok(())
    }
    pub(super) fn abort_preview(&mut self, env: &mut JNIEnv) -> Result<()> {
        self.preview.block();
        self.release(env)?;
        self.timer_mode();
        Ok(())
    }
    pub(super) fn preview_tick(&mut self, env: &mut JNIEnv) -> Result<()> {
        let now = Instant::now();
        self.preview.begin(now, self.closing.is_some());
        if matches!(self.preview, Preview::Running(..)) && self.player.is_none() {
            let Some(it) = self.browser.current() else {
                return self.abort_preview(env);
            };
            match network::permit(&mut self.permit, &it.url, self.source.as_deref()) {
                None => return Ok(()),
                Some(false) => return self.abort_preview(env),
                Some(true) => {}
            }
            let ctx = &self.view.activity;
            if vlc::distrust(&self.dir) >= 2
                || !vlc::available(env, ctx)?
                || !env
                    .call_method(
                        &self.view.surfaces.root,
                        "isHardwareAccelerated",
                        "()Z",
                        &[],
                    )?
                    .z()?
            {
                self.preview.block();
                self.timer_mode();
                return Ok(());
            }
            let Some(it) = self.browser.current().cloned() else {
                return self.abort_preview(env);
            };
            let play = Play::new(it, 0, now);
            let grid = crate::browse_grid::Grid::new(
                &self.browser,
                self.house.current.settings.horizontal,
            );
            self.view
                .preview_bounds(env, Some(grid.cell(self.browser.selected)))?;
            vlc::risk(&self.dir);
            if self.core.as_ref().is_some_and(|c| c.1) {
                if let Some(old) = self.core.take() {
                    old.close(env)
                }
            }
            if self.core.is_none() {
                self.core = Some(vlc::Core::create(env, ctx, false)?)
            }
            let core = self
                .core
                .as_ref()
                .ok_or(jni::errors::Error::NullPtr("VLC"))?;
            self.player = Some(vlc::Player::open(
                env,
                core,
                ctx,
                &self.view.floating,
                &play,
                &self.house.current,
                self.house.current.settings.engine,
                vlc::Input::Uri,
                &mut self.closing,
            )?);
        }
        if let Preview::Running(_, start) = self.preview {
            let Some(player) = self.player.as_mut() else {
                return self.abort_preview(env);
            };
            player.resize(env, &self.view.floating)?;
            let (sample, state) =
                player.sample(env, now.duration_since(start).as_millis() as u64, true)?;
            if matches!(state, 6 | 7)
                || (sample.frames == 0 && now.duration_since(start) >= Duration::from_secs(10))
            {
                return self.abort_preview(env);
            }
            if sample.playing && !player.active {
                player.mute(env)?;
                player.active = true;
            }
            if sample.frames > 0 {
                self.view.preview_alpha(env, 1.)?;
                if vlc::distrust(&self.dir) > 0 {
                    vlc::safe(&self.dir);
                }
            }
        }
        Ok(())
    }
    pub(super) fn promote_preview(&mut self, env: &mut JNIEnv) -> Result<()> {
        self.view.preview_bounds(env, None)?;
        env.call_method(
            &self.view.surfaces.root,
            "setKeepScreenOn",
            "(Z)V",
            &[true.into()],
        )?;
        let player = self
            .player
            .as_mut()
            .ok_or(jni::errors::Error::NullPtr("VLC"))?;
        player.acquire_audio(env, &self.view.activity)?;
        player.settings(env, &self.house.current)?;
        // VLC may still be buffering when OK is pressed. Reapply once in Playing.
        player.active = false;
        self.landing.expect(0, self.clock);
        self.watch.interrupt(0);
        Ok(())
    }
}
