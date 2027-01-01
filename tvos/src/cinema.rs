#[cfg(target_abi = "sim")]
#[path = "scene_check.rs"]
mod scene_check;
use super::*;
use settings::CODES;

#[derive(Default)]
pub struct Cinema {
    pub controls: controls::Controls,
    pub timer: sleep::Timer,
    pub routes: Routes,
    pub resume: f64,
    pub timeline: Option<editions::Timeline>,
    pub resume_paused: bool,
    pub waiting: bool,
    resume_tick: bool,
    cuts: Vec<i64>,
    pub(super) channels: Channels,
    pub logos: artwork::Artwork,
    switching: bool,
    pub(super) list: bool,
    pub(super) visible_until: i64,
    next: Option<usize>,
    pub return_channel: bool,
    pub guide_task: Option<(usize, Receiver<Reply>)>,
    test_step: u8,
    #[cfg(target_abi = "sim")]
    test_hold: Option<(std::time::Instant, f64)>,
}
pub extern "C" fn resume_tick(_: Obj, _: Obj, _: Obj) {
    with_tv(|tv| {
        tv.cinema.resume_tick = false;
        if tv.cinema.waiting {
            tv.open_route();
        } else if tv.player.as_ref().is_some_and(Player::needs_start_tick) {
            tv.playback_tick();
        }
        let preview_waiting = tv.preview.as_mut().is_some_and(player::Preview::prepare);
        if preview_waiting
            || tv.cinema.waiting
            || tv.player.as_ref().is_some_and(Player::needs_start_tick)
        {
            tv.schedule_resume();
        }
    })
}
impl Tv {
    pub fn schedule_resume(&mut self) {
        if !self.cinema.resume_tick {
            self.cinema.resume_tick = true;
            let interval = if self.player.as_ref().is_some_and(Player::preparing_movie) {
                0.025
            } else {
                0.085
            };
            v!(self.root,"performSelector:withObject:afterDelay:",Obj=>sel("resumeTick:\0"),Obj=>NIL,f64=>interval);
        }
    }
    pub fn begin_test_video(&mut self) {
        if arg("--test-software") {
            self.library.settings.hardware = false;
        }
        #[cfg(target_abi = "sim")]
        if arg("--test-theatre") && self.source_id == "demo" {
            self.selection = 1;
            self.metadata = Some(MovieInfo {
                release_date: "2024".into(),
                genre: "Aventure, Drame".into(),
                ..Default::default()
            });
            return self.start_video(true);
        }
        self.library.engine = if self.smoke_vlc { 2 } else { 1 };
        self.start_video(true);
    }
    pub(super) fn playback_urls(&self, item: &Item) -> Vec<String> {
        let meta = self.metadata.as_ref().filter(|_| {
            item.kind == Kind::Movie && self.desk.trailer.is_none() && self.replay.is_none()
        });
        let preference = if item.kind == Kind::Live && crate::probing() && arg("--probe-hls") {
            // Diagnostics may select the same channel's alternative route
            // without persisting a change to the viewer's live settings.
            1
        } else {
            dock_tv::live_preference(item, self.library.settings.live_format, self.library.engine)
        };
        let mut urls = variants(
            item,
            meta.map_or(&[][..], |v| v.playback_urls.as_slice()),
            preference,
        );
        if item.kind == Kind::Movie && self.desk.trailer.is_none() && self.replay.is_none() {
            self.index.rank_editions(
                &self.catalog,
                &self.source_id,
                &self.library,
                self.selection,
                &mut urls,
            );
        }
        urls
    }
    pub(super) fn playback_key(&self, item: &Item, url: &str) -> String {
        if item.kind == Kind::Movie && self.desk.trailer.is_none() && self.replay.is_none() {
            if let Some(n) = self.index.edition_for_address(
                &self.catalog,
                &self.source_id,
                &self.library,
                self.selection,
                url,
            ) {
                return self.index.keys[n].clone();
            }
        }
        item_key(&self.source_id, item)
    }
    pub fn start_video(&mut self, from_start: bool) {
        if self.desk.screen == Panel::Detail {
            self.sleeve.cancel_countdown();
            self.sleeve.show = false;
            self.layout.inline = None;
        }
        self.preview_target = None;
        if let Some(view) = self.layout.case_scene.as_mut() {
            view.stop();
        }
        let item = self.item().clone();
        let live = item.kind == Kind::Live;
        let key = item_key(&self.source_id, &item);
        let mut resume = 0.;
        if !live && !from_start {
            resume = self.library.data.resume(&key) as f64 / 1000.;
        }
        let settings = &self.library.settings;
        let urls = self.playback_urls(&item);
        let retries = if self.smoke { 0 } else { settings.retries };
        let vlc = player::prefer_vlc(urls.first().unwrap_or(&item.url), self.library.engine);
        self.cinema.routes = if live
            && self.library.engine == 0
            && self.replay.is_none()
            && item.id.contains(":live:")
        {
            Routes::live(&urls, vlc, retries)
        } else {
            Routes::new(&urls, vlc, retries)
        };
        self.cinema.resume = resume;
        self.cinema.timeline =
            (!live && !from_start).then(|| editions::Timeline::saved(&self.library, key));
        self.cinema.resume_paused = false;
        self.cinema.next = None;
        self.cinema.guide_task =
            if live && !self.fresh_guide() && !self.guide.resting(now()) && self.source.is_some() {
                Some((self.selection, self.guide_task()))
            } else {
                None
            };
        if live && !self.cinema.switching {
            let allowed = if !self.matches.contains(&self.selection) {
                (0..self.catalog.items.len())
                    .filter(|&id| {
                        self.catalog.items[id].kind == Kind::Live
                            && self
                                .library
                                .permits(&self.source_id, &self.catalog.items[id])
                    })
                    .collect()
            } else {
                self.matches
                    .iter()
                    .copied()
                    .filter(|&id| {
                        self.catalog.items[id].kind == Kind::Live
                            && self
                                .library
                                .permits(&self.source_id, &self.catalog.items[id])
                    })
                    .collect()
            };
            self.cinema.channels = Channels::from(&self.catalog.items, allowed, self.selection);
        }
        if !self.cinema.switching {
            self.cinema.list = false;
            self.cinema.visible_until = 0;
        }
        let use_vibe = !self.cinema.switching;
        self.cinema.switching = false;
        if use_vibe && self.try_vibe(&item, urls.first().unwrap_or(&item.url)) {
            return;
        }
        self.open_route()
    }
    pub fn open_route(&mut self) {
        if !o!(self.root, "presentedViewController").is_null() {
            self.cinema.waiting = true;
            self.schedule_resume();
            return;
        }
        self.cinema.waiting = false;
        let mut item = self.item().clone();
        let live = item.kind == Kind::Live;
        let prefs = self
            .library
            .tracks_key(&self.source_id, &self.catalog.items[self.selection]);
        let mut settings = self.library.settings.clone();
        if self.cinema.routes.software() {
            settings.hardware = false;
        }
        settings.cache = settings.effective_cache(&self.cinema.cuts, now(), live);
        let preferred = [
            CODES[settings.audio % CODES.len()].to_owned(),
            if settings.captions {
                CODES[settings.subtitles % CODES.len()].to_owned()
            } else {
                "off".into()
            },
        ];
        let parent = &self.catalog.items[self.selection];
        let tracks = track_memory::Plan::new(
            preferred,
            matches!(parent.kind, Kind::Series | Kind::Live).then(|| prefs.clone()),
            settings.remember.then_some(&self.library.track_memory),
            self.library
                .tracks
                .get(&prefs)
                .filter(|_| settings.remember),
        );
        let profile = quality::Profile::new(
            is_hd(),
            !self.cinema.routes.software()
                && (self.library.data.enhance || self.smoke && arg("--test-controls")),
            self.library.data.delay_ms,
        );
        while let Some((url, vlc)) = self.cinema.routes.pop() {
            let key = self.playback_key(&item, &url);
            let (resume, reference_length) = self
                .cinema
                .timeline
                .as_ref()
                .map_or((self.cinema.resume, None), |t| {
                    t.on(&self.library, &key, self.cinema.resume)
                });
            item.url = url;
            self.player = Player::start(
                self.root,
                &item,
                player::Start {
                    app_age: self.launched.elapsed(),
                    id: key,
                    vlc,
                    settings: &settings,
                    requested: tracks.clone(),
                    resume,
                    reference_length,
                    resume_paused: self.cinema.resume_paused,
                    profile,
                    preview: self.preview.take(),
                },
            );
            if self.player.is_some() {
                self.cinema.controls = Default::default();
                if self.player.as_ref().is_some_and(Player::needs_start_tick) {
                    self.schedule_resume();
                }
                if live {
                    self.banner(self.cinema.list);
                }
                return;
            }
        }
        self.preview = None;
        self.desk.trailer = None;
        self.note = "Vidéo indisponible sur cet appareil.".into();
        self.draw(53)
    }
    pub(super) fn zap(&mut self, n: usize) {
        if let Some(&next) = self.cinema.channels.ids().get(n) {
            if next == self.selection {
                self.banner(false);
                return;
            }
            self.cinema.next = Some(next);
            if let Some(p) = &self.player {
                p.dismiss()
            }
        }
    }
    pub fn video_key(&mut self, key: isize) {
        if self.cinema.controls.mode != 0 {
            self.control_key(key);
            return;
        }
        if key == 4 && !self.cinema.list {
            self.controls_open();
            return;
        }
        if self.item().kind != Kind::Live {
            if let Some(p) = self.player.as_mut() {
                p.command(key)
            }
            return;
        }
        let count = self.cinema.channels.ids().len();
        if self.cinema.list {
            match key {
                0 | 1 if count > 0 => {
                    let step = [-1, 1][key as usize];
                    self.cinema.channels.row = (self.cinema.channels.row as isize + step)
                        .rem_euclid(count as isize)
                        as usize;
                    self.banner(true)
                }
                2 | 3 => {
                    self.cinema
                        .channels
                        .category(if key == 2 { -1 } else { 1 }, self.selection);
                    self.banner(true)
                }
                4 | 6 => self.zap(self.cinema.channels.row),
                5 => self.banner(false),
                _ => {}
            }
            return;
        }
        match key {
            0 | 1 if count > 0 => {
                let at = self
                    .cinema
                    .channels
                    .ids()
                    .iter()
                    .position(|&id| id == self.selection)
                    .unwrap_or(0);
                self.zap((at + if key == 0 { count - 1 } else { 1 }) % count)
            }
            2 => {
                self.cinema.channels.row = self
                    .cinema
                    .channels
                    .ids()
                    .iter()
                    .position(|&id| id == self.selection)
                    .unwrap_or(0);
                self.banner(true)
            }
            3 | 4 | 6 => {
                if let Some(p) = self.player.as_mut() {
                    p.command(if key == 6 { 6 } else { key - 3 })
                }
                self.banner(false)
            }
            5 => {
                if let Some(p) = &self.player {
                    p.dismiss()
                }
            }
            _ => {}
        }
    }
    pub fn save_video(&mut self) {
        let Some(p) = self.player.as_mut() else {
            return;
        };
        if self.desk.trailer.is_some() || !p.presenting() {
            return;
        }
        p.refresh_tracks();
        p.last_save = Instant::now();
        let parent = &self.catalog.items[self.selection];
        if self.library.settings.remember {
            if let Some(memory) = p.track_change() {
                self.library.track_memory = memory;
            }
        }
        if self.library.settings.remember && p.tracks.iter().any(|v| !v.is_empty()) {
            let key = self.library.tracks_key(&self.source_id, parent);
            self.library.tracks.insert(key, p.tracks.clone());
        }
        if self.library.settings.history {
            let id = self.index.keys[self.selection].clone();
            let live = parent.kind == Kind::Live && self.replay.is_none();
            self.library.record(
                &p.id,
                if live { 0. } else { p.current_position() },
                if live { 0. } else { p.length },
                now() as u64,
            );
            if self.replay.is_some() || self.episode.is_some() {
                self.library
                    .recent
                    .retain(|entry| *entry != id && *entry != p.id);
                self.library.recent.insert(0, id.clone());
            }
            if let Some(current) = self.episode.filter(|_| p.position > 0.) {
                self.library
                    .remember_episode(self.source.as_ref(), &self.episodes[current]);
                let end = p.length > 0. && p.position + 5. >= p.length;
                if end {
                    if let Some(next) = self.episodes.get(current + 1) {
                        self.library.remember_episode(self.source.as_ref(), next);
                        self.library
                            .last_episode
                            .insert(id, item_key(&self.source_id, next));
                    } else {
                        self.library.last_episode.remove(&id);
                        self.library.watched.insert(id);
                    }
                } else {
                    self.library.last_episode.insert(id, p.id.clone());
                }
            }
        }
        self.persist()
    }
    pub fn playback_tick(&mut self) {
        let Some(p) = self.player.as_mut() else {
            return;
        };
        // Keep a deliberate pick even when the viewer immediately dismisses the
        // player, before the next 15-second history checkpoint.
        if self.desk.trailer.is_none() && self.library.settings.remember {
            if let Some(memory) = p.track_change() {
                self.library.track_memory = memory;
                self.persist();
            }
        }
        let p = self.player.as_mut().unwrap();
        let can_switch_live = self.library.engine == 0
            && self.replay.is_none()
            && !self.smoke
            && self.cinema.routes.more();
        let mut state = p.tick(self.root, self.launched.elapsed(), can_switch_live);
        #[cfg(target_abi="sim")]
        if arg("--test-vibe-relay") && self.cinema.test_step==0 && p.ready && p.position>=1. {
            self.cinema.test_step=1;
            eprintln!("PASS Vibe Lib relais à {:.2} s",p.position);
        }
        #[cfg(target_abi = "sim")]
        if arg("--test-epg")
            && self.replay.is_some()
            && !self.recorded
            && p.presenting()
            && p.position > 1.
        {
            self.recorded = true;
            eprintln!("PASS lecture locale du replay à {:.3} s", p.position);
        }
        let timed_out = self.cinema.timer.tick(now())
            || matches!(state, Status::Ended)
                && self.episode.is_some()
                && self.desk.trailer.is_none()
                && self.cinema.timer.natural_end(&p.id);
        if timed_out {
            p.dismiss();
            state = Status::Closed;
            self.cinema.next = None;
            if testing() {
                eprintln!("PASS minuterie expirée, arrêt de la lecture");
            }
        }
        if matches!(state, Status::Software) && self.cinema.routes.retry_software() {
            self.cinema.resume = p.current_position();
            self.cinema.timeline = Some(editions::Timeline::new(p.id.clone(), p.length));
            if self.smoke {
                eprintln!(
                    "TRANSITION décodage logiciel à {:.3} s, affichées {}, pertes {}",
                    p.position, p.shown, p.lost
                );
            }
            self.save_video();
            let player = self.player.take().unwrap();
            player.dismiss();
            drop(player);
            self.cinema.waiting = true;
            self.schedule_resume();
            return;
        }
        #[cfg(target_abi = "sim")]
        if arg("--test-resync") && matches!(state, Status::Active) {
            p.probe_resync(&mut self.cinema.test_step);
        }
        if (self.cinema.visible_until > 0 || self.cinema.controls.mode != 0)
            && matches!(state, Status::Active)
        {
            self.cinema.logos.tick();
        }
        #[cfg(target_abi = "sim")]
        if arg("--test-sound") && p.ready && p.position > 0.5 {
            p.probe_tracks(&mut self.cinema.test_step);
        }
        #[cfg(target_abi = "sim")]
        if arg("--test-scenes") && matches!(state, Status::Active) {
            self.scene_check();
            return;
        }
        if self.smoke
            && p.vlc
            && p.ready
            && arg("--test-controls")
            && p.position >= 2.
            && p.corrections == 0
            && !self.cinema.routes.software()
        {
            p.command(4);
            p.command(0);
            p.command(1)
        }
        #[cfg(target_abi = "sim")]
        if (arg("--test-window") || arg("--test-transport")) && p.presenting() {
            let stage = self.cinema.test_step;
            if stage == 0 && p.window.ready() {
                eprintln!(
                    "DIFFERE plage {:.3} à {:.3}, horloge {:.3}",
                    p.window.range.start, p.window.range.end, p.position
                );
                self.cinema.test_step = 1;
                self.controls_open();
                self.control_key(0);
                self.control_key(2);
                self.control_key(4);
                return;
            }
            if stage == 1 && p.window.range.end - p.position > 8. {
                eprintln!(
                    "PASS différé recul constaté {:.3} s",
                    p.window.range.end - p.position
                );
                self.cinema.test_step = 2;
                self.control_key(3);
                self.control_key(4);
                return;
            }
            if stage == 2 && p.paused {
                eprintln!("PASS différé pause à {:.3} s", p.position);
                self.cinema.test_step = 3;
                self.cinema.test_hold = Some((std::time::Instant::now(), p.position));
                return;
            }
            if stage == 3
                && p.paused
                && p.window.range.end - p.position >= 17.
                && self
                    .cinema
                    .test_hold
                    .is_some_and(|(start, _)| start.elapsed().as_secs_f64() >= 2.5)
            {
                let (start, pos) = self.cinema.test_hold.take().unwrap();
                assert!((p.position - pos).abs() < 0.3);
                eprintln!(
                    "PASS position stable pendant {:.3} s",
                    start.elapsed().as_secs_f64()
                );
                self.cinema.test_step = 4;
                self.control_key(3);
                self.control_key(3);
                self.control_key(4);
                return;
            }
            if stage == 4 && !p.paused && p.window.range.end - p.position < 4. {
                self.cinema.test_step = 5;
                self.cinema.test_hold = Some((std::time::Instant::now(), p.position));
                eprintln!(
                    "PASS retour au direct à {:.3} s, bord {:.3} s",
                    p.position, p.window.range.end
                );
            }
            if stage == 5
                && !p.paused
                && self
                    .cinema
                    .test_hold
                    .is_some_and(|(_, pos)| p.position - pos >= 2.)
            {
                let (start, pos) = self.cinema.test_hold.take().unwrap();
                self.cinema.test_step = 6;
                eprintln!(
                    "PASS position avancée de {:.3} s en {:.3} s après le retour",
                    p.position - pos,
                    start.elapsed().as_secs_f64()
                );
                eprintln!(
                    "DIFFERE mesure finale position {:.3} s, bord {:.3} s, distance {:.3} s",
                    p.position,
                    p.window.range.end,
                    (p.window.range.end - p.position).max(0.)
                );
            }
        }
        #[cfg(target_abi = "sim")]
        if p.presenting()
            && p.position > 1.
            && (arg("--test-episode-player") || arg("--test-player-guide"))
        {
            if self.cinema.test_step == 0 {
                self.cinema.test_step = 1;
                self.controls_open();
                let press = |app: &mut Self, keys: &[isize]| {
                    for key in keys {
                        app.control_key(*key);
                    }
                };
                if arg("--test-player-guide") {
                    if arg("--test-short-programme") {
                        self.short_slot();
                    }
                    press(self, &[2, 2, 4]);
                    assert_eq!(self.cinema.controls.mode, 6);
                    let playing = self.selection;
                    let decoder = self.player.as_ref().unwrap().tray;
                    if arg("--test-short-programme") {
                        guide_probe::check_short(decoder, true);
                        press(self, &[3]);
                        guide_probe::check_short(decoder, false);
                        press(self, &[2]);
                        guide_probe::check_short(decoder, true);
                        assert_eq!(self.selection, playing);
                        assert_eq!(self.player.as_ref().unwrap().tray, decoder);
                        eprintln!("PASS créneau court en lecture et maintien du direct");
                        return;
                    }
                    let row = self.cinema.controls.guide.row;
                    press(self, &[1, 4]);
                    assert_eq!(self.cinema.controls.mode, 8);
                    assert_eq!(self.cinema.controls.guide.row, row + 1);
                    press(self, &[5, 0]);
                    assert_eq!(self.cinema.controls.mode, 6);
                    assert_eq!(self.selection, playing);
                    assert_eq!(self.player.as_ref().unwrap().tray, decoder);
                    eprintln!("PASS guide et fiche programme sans fermer la chaîne");
                    if arg("--detail") {
                        self.control_key(4);
                    }
                    if arg("--test-guide-search") {
                        press(self, &[6, 3, 3, 3, 4]);
                        assert_eq!(self.cinema.controls.mode, 9);
                        let input = o!(decoder,"viewWithTag:",isize=>-7100);
                        assert!(!input.is_null());
                        self.player.as_ref().unwrap().check_hud_input(false);
                        eprintln!("CHAMP actif {}", send!(input,"isFirstResponder";bool));
                        v!(input,"setText:",Obj=>string(&format!("prisme ecran {}",demo::MOVIES[3])));
                        v!(input, "resignFirstResponder");
                        self.controls_tick();
                        assert_eq!(self.cinema.controls.mode, 9);
                        self.player.as_ref().unwrap().check_hud_input(true);
                        self.control_key(4);
                        assert_eq!(self.cinema.controls.mode, 8);
                        assert_eq!(self.cinema.controls.guide.row, 1);
                        assert_eq!(self.player.as_ref().unwrap().tray, decoder);
                        assert_eq!(self.selection, playing);
                        press(self, &[5, 5]);
                        assert_eq!(self.cinema.controls.mode, 0);
                        eprintln!("PASS recherche de programme dans le lecteur, accents, chaîne voisine et retour au direct");
                    }
                    if arg("--test-guide-zap") {
                        let time = self.cinema.controls.guide.start;
                        let paused = self.player.as_ref().unwrap().paused;
                        press(self, &[6, 3, 4]);
                        assert_eq!(self.cinema.controls.guide.start, time + epg::WINDOW);
                        press(self, &[3, 4]);
                        assert_eq!(
                            self.cinema.controls.guide.start,
                            day_offset(time + epg::WINDOW, 1)
                        );
                        press(self, &[2, 2, 4, 1, 3, 4]);
                        assert_eq!(self.cinema.controls.guide.start, time);
                        assert_eq!(self.cinema.controls.mode, 8);
                        assert_eq!(self.player.as_ref().unwrap().paused, paused);
                        press(self, &[6, 1, 4]);
                        assert_eq!(self.cinema.controls.mode, 8);
                        assert_eq!(self.player.as_ref().unwrap().tray, decoder);
                        assert_eq!(self.selection, playing);
                        assert_eq!(self.cinema.next, None);
                        eprintln!("PASS créneaux, jour suivant, maintenant et fiche d’une autre chaîne sans couper le direct");
                        self.control_key(4);
                        assert_eq!(self.cinema.next, Some(self.cinema.channels.ids()[row + 1]));
                    }
                } else if arg("--test-next") {
                    press(self, &[3, 3, 4]);
                    assert_eq!(self.episode, Some(8));
                } else if arg("--test-hud") {
                    self.check_hud_navigation();
                } else {
                    press(self, &[2, 2, 2, 4]);
                    assert_eq!(self.cinema.controls.mode, 7);
                    press(self, &[1, 3]);
                    assert_eq!(self.episode, Some(7));
                    eprintln!(
                        "PASS sélecteur d’épisodes, changement de saison sans interrompre le titre"
                    );
                    if arg("--test-choose") {
                        self.control_key(4);
                        assert_eq!(self.episode, Some(17));
                    }
                }
                return;
            }
            if self.cinema.test_step == 1 && arg("--test-guide-zap") && self.cinema.next.is_none() {
                assert_eq!(self.selection, self.cinema.channels.ids()[1]);
                assert_eq!(
                    p.id,
                    item_key(&self.source_id, &self.catalog.items[self.selection])
                );
                self.cinema.test_step = 2;
                eprintln!("PASS changement de chaîne confirmé dans le guide en lecture");
            }
            if self.cinema.test_step == 1 && matches!(self.episode, Some(8 | 17)) {
                let id = item_key(&self.source_id, &self.episodes[self.episode.unwrap()]);
                assert_eq!(p.id, id);
                self.cinema.test_step = 2;
                eprintln!("PASS lecture de l’épisode choisi par le bandeau");
            }
        }
        #[cfg(target_abi = "sim")]
        if p.presenting()
            && p.position > 1.
            && self.cinema.test_step == 0
            && (arg("--test-hud")
                || arg("--test-options")
                || arg("--test-timer")
                || arg("--test-stop"))
        {
            self.cinema.test_step = 1;
            self.controls_open();
            if arg("--test-hud") {
                assert_eq!(self.cinema.controls.mode, 1);
                self.check_hud_navigation();
                eprintln!("PASS commandes de lecture ouvertes");
                if arg("--tracks") {
                    for key in [3, 3, 3, 4] {
                        self.control_key(key);
                    }
                    assert_eq!(self.cinema.controls.mode, 2);
                    eprintln!("PASS ouverture des pistes depuis le lecteur");
                }
            }
            if arg("--test-options") {
                self.control_key(0);
                assert_eq!(self.cinema.controls.mode, 3);
                let old = self.library.settings.skip;
                self.control_key(3);
                for _ in 0..4 {
                    self.control_key(1);
                }
                self.control_key(4);
                assert_ne!(self.library.settings.skip, old);
                assert_eq!(
                    self.player.as_ref().unwrap().skip,
                    self.library.settings.skip
                );
                self.control_key(2);
                for _ in 0..7 {
                    self.control_key(1);
                }
                self.check_static_overlay();
                eprintln!(
                    "PASS sept rubriques du lecteur et changement du saut en cours de lecture"
                );
                return;
            }
            if arg("--test-timer") || arg("--test-stop") {
                self.control_key(0);
                self.control_key(3);
                self.control_key(4);
                assert_eq!(self.cinema.controls.mode, 5);
                self.control_key(4);
                assert!(self
                    .cinema
                    .timer
                    .deadline
                    .is_some_and(|t| (1799..=1800).contains(&(t - now()))));
                eprintln!("PASS activation de la minuterie de trente minutes par les commandes du lecteur");
                if arg("--test-stop") {
                    self.control_key(6);
                    self.cinema.timer.deadline = Some(now() + 2);
                    self.recorded = true;
                }
            }
            return;
        }
        if p.presenting() && arg("--test-engine") {
            let stage = self.cinema.test_step;
            if stage == 0 && p.position > 2. {
                self.cinema.test_step = 1;
                self.controls_open();
                return;
            }
            if stage == 1 && p.position >= 5. {
                eprintln!("TRANSITION Apple vers VLC à {:.3} s", p.position);
                self.cinema.test_step = 2;
                self.switch_engine();
                return;
            }
            if stage == 2 && p.vlc && p.position >= self.cinema.resume && p.ready {
                eprintln!(
                    "PASS VLC reprend à {:.3} s, cible {:.3} s",
                    p.position, self.cinema.resume
                );
                self.cinema.test_step = 3;
            }
            if stage == 3 && p.position >= 8. {
                eprintln!("TRANSITION VLC vers Apple à {:.3} s", p.position);
                self.cinema.test_step = 4;
                self.switch_engine();
                return;
            }
            if stage == 4 && !p.vlc && p.position >= self.cinema.resume && p.ready {
                eprintln!(
                    "PASS Apple reprend à {:.3} s, cible {:.3} s",
                    p.position, self.cinema.resume
                );
                self.cinema.test_step = 5;
            }
        }
        let length = if self.smoke && arg("--test-sync") {
            8.4
        } else if self.smoke && arg("--test-long") {
            16.
        } else if self.smoke && arg("--test-engine") {
            11.
        } else if self.smoke && arg("--test-controls") {
            12.
        } else {
            5.
        };
        if self.smoke
            && p.presenting()
            && p.position >= length
            && !self.recorded
            && (!arg("--test-engine") || self.cinema.test_step == 5)
        {
            self.recorded = true;
            if p.vlc {
                eprintln!(
                    "DÉCODAGE logiciel {} repli {}",
                    p.software,
                    self.cinema.routes.software()
                );
            }
            eprintln!("PASS lecture {} temps {:.2} s, images VLC {}, pertes VLC {}, recalages {}, filtre suspendu {}",if p.vlc{"VLC"}else{"AVPlayer"},p.position,p.shown,p.lost,p.corrections,p.filter_suspended);
            p.dismiss()
        }
        if self.cinema.visible_until > 0 && now() >= self.cinema.visible_until {
            self.cinema.visible_until = 0;
            self.cinema.list = false;
            self.cinema.channels.locate(self.selection);
            self.cinema.logos.reset();
            v!(p.live_panel,"setHidden:",bool=>true);
        }
        if p.presenting() && p.position > 2. && arg("--test-preview") && self.cinema.test_step == 0
        {
            self.cinema.test_step = 1;
            eprintln!(
                "PASS lecture plein écran après aperçu à {:.2} s",
                p.position
            );
            self.video_key(5);
            return;
        }
        #[cfg(target_abi = "sim")]
        if p.ready && p.position >= 1. && arg("--test-banner") && self.cinema.test_step == 0 {
            self.cinema.test_step = 1;
            let tray = p.tray;
            let pane = p.live_panel;
            self.video_key(2);
            assert!(self.cinema.list);
            self.video_key(5);
            assert!(!self.cinema.list);
            let card = o!(o!(pane, "subviews"), "lastObject");
            assert_eq!(
                rust_string(o!(card, "accessibilityIdentifier")),
                "player-banner"
            );
            let title = rust_string(o!(card, "accessibilityLabel"));
            let spoken = rust_string(o!(card, "accessibilityValue"));
            let schedule = epg::on_air(self.schedule(), now());
            assert!(title.contains(&self.item().title));
            assert!(spoken.contains(&schedule.current.unwrap().title));
            assert!(spoken.contains(&schedule.next.unwrap().title));
            assert!(spoken.contains('%'));
            assert_eq!(self.player.as_ref().unwrap().tray, tray);
            assert!(!send!(pane,"isHidden";bool));
            eprintln!("PASS bandeau en direct, chaîne, programme en cours, progression et suivant sur le même lecteur");
            return;
        }
        if p.ready && p.position >= 1. && arg("--test-zapping-list") && self.cinema.test_step == 0 {
            self.cinema.test_step = 1;
            self.video_key(2);
            return;
        }
        if p.ready && p.position >= 1. && arg("--test-zap") && self.cinema.test_step < 2 {
            if self.cinema.test_step == 0 {
                self.cinema.test_step = 1;
                self.video_key(2);
                self.video_key(3);
                assert_eq!(self.cinema.channels.ids().len(), 3);
                self.video_key(2);
                assert_eq!(self.cinema.channels.ids().len(), 18);
                self.video_key(1);
                self.video_key(4);
                return;
            }
            if self.cinema.next.is_none() {
                self.cinema.test_step = 2;
                assert_eq!(self.cinema.channels.row, 1);
                assert!(self.cinema.list);
                self.video_key(5);
                assert!(!self.cinema.list);
                eprintln!("PASS zapping sur la chaîne suivante, catégories et retour");
                self.video_key(5);
                return;
            }
        }
        if p.ready && (p.last_save.elapsed().as_secs() >= 15 || !matches!(state, Status::Active)) {
            self.save_video()
        }
        if matches!(state, Status::Active) {
            self.controls_tick();
            return;
        }
        self.cinema.logos.reset();
        let p = self.player.take().unwrap();
        let failed = matches!(state, Status::Failed);
        let ended = matches!(state, Status::Ended);
        if failed || ended {
            p.dismiss()
        }
        if let Some(next) = self.cinema.next.take() {
            drop(p);
            self.selection = next;
            self.cinema.channels.locate(next);
            if self.desk.screen == Panel::Browse {
                if self.matches.contains(&next) {
                    self.desk.browse_item = Some(next);
                    self.focused_tag = self.sync_browse_window(true);
                }
            } else if matches!(self.desk.screen, Panel::Programme | Panel::Guide) {
                self.switch(11);
                if self.pending.is_some() {
                    return;
                }
            }
            self.cinema.switching = true;
            self.start_video(true);
            return;
        }
        if failed && !self.smoke && self.cinema.routes.more() {
            let live = self.item().kind == Kind::Live;
            let reconnect = if live {
                self.library.settings.reconnect_live
            } else {
                self.library.settings.reconnect_vod
            };
            if !p.ready || reconnect {
                if p.presenting() && !live && p.current_position() > 0. {
                    self.cinema.resume = p.current_position();
                    self.cinema.timeline = Some(editions::Timeline::new(p.id.clone(), p.length));
                    self.cinema.resume_paused = p.wants_pause();
                }
                let at = now();
                self.cinema.cuts.retain(|t| *t >= at - 600);
                self.cinema.cuts.push(at);
                drop(p);
                self.cinema.waiting = true;
                self.schedule_resume();
                return;
            }
        }
        if std::mem::take(&mut self.cinema.return_channel) && self.replay.is_some() {
            self.replay = None;
            if !timed_out {
                drop(p);
                self.start_video(true);
                return;
            }
        }
        if ended && self.library.settings.autoplay && self.desk.trailer.is_none() {
            if let Some(next) = self
                .episode
                .map(|i| i + 1)
                .filter(|i| *i < self.episodes.len())
            {
                drop(p);
                self.select_clip(next);
                if let Some((Panel::Episodes, tag, page)) = self.desk.stack.last_mut() {
                    *page = 0;
                    *tag = 50;
                }
                self.start_video(true);
                return;
            }
        }
        self.cinema.timer = Default::default();
        self.desk.trailer = None;
        self.note = if timed_out {
            "Fin de la minuterie.".into()
        } else if failed {
            "Lecture interrompue. Vérifiez la source ou changez de lecteur.".into()
        } else if p.vlc {
            format!(
                "VLC   ·   Images perdues {}{}   ·   Recalages {}{}",
                p.lost,
                p.rendering_summary(),
                p.corrections,
                if p.filter_suspended {
                    "   ·   Filtre suspendu pour préserver la fluidité"
                } else {
                    ""
                }
            )
        } else {
            format!("Apple AVPlayer   ·   Recalages {}", p.corrections)
        };
        drop(p);
        if self.smoke {
            eprintln!("Fin du contrôle de lecture. Échec {failed}")
        }
        if self.desk.screen == Panel::Browse && self.desk.tab >= 4 {
            self.open_results(false, self.focused_tag)
        } else {
            self.draw(if self.desk.screen == Panel::Detail {
                50
            } else {
                self.focused_tag
            })
        }
    }
}
