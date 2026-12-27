//! The trailer occupies the sleeve's slot, never the film player's session.
use super::*;
use cinema_info::Update;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Default)]
pub struct Sleeve {
    requested: bool,
    lookup: Option<Receiver<Update>>,
    cancelled: Arc<AtomicBool>,
    wait: Option<Instant>,
    pub cast_page: usize,
    pub faces: std::collections::BTreeMap<String, String>,
    countdown: Option<Instant>,
    interacted: bool,
    started: Option<Instant>,
    pub show: bool,
    pub searching: bool,
    #[cfg(target_abi = "sim")]
    reported: bool,
}
impl Sleeve {
    pub fn cancel_countdown(&mut self) {
        self.interacted = true;
        self.countdown = None;
    }
}
impl Drop for Sleeve {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}
impl Tv {
    pub fn details_with_catalogue(&self) -> MovieInfo {
        let mut info = self.metadata.clone().unwrap_or_default();
        let item = self.item();
        if matches!(info.release_date.trim(), "" | "0") {
            if let Some(year) = item.year {
                info.release_date = year.to_string();
            }
        }
        if !info.rating.is_some_and(|v| v.is_finite() && v > 0.) {
            info.rating = item.rating_milli.map(|value| value as f32 / 1000.);
        }
        info
    }
    fn can_complete(&self) -> bool {
        self.desk.screen == Panel::Detail
            && self.replay.is_none()
            && self.item().kind == Kind::Movie
            && self.library.settings.history
            && !self.library.child
            && self.source_id != "demo"
            && !testing()
            && self.fetch_info.is_none()
            && self.sleeve.requested
            && !self.sleeve.searching
            && self.trailer_route().is_none()
    }
    pub fn complete_sheet(&mut self) {
        if self.can_complete() {
            self.sleeve.cancelled.store(true, Ordering::Release);
            self.sleeve.cancelled = Arc::default();
            self.lookup_movie(true);
        }
    }
    fn lookup_movie(&mut self, extended: bool) {
        let cancel = self.sleeve.cancelled.clone();
        let title = self.item().title.clone();
        let info = self.details_with_catalogue();
        let (tx, rx) = channel();
        self.sleeve.searching = true;
        self.sleeve.lookup = Some(rx);
        let english = language::english();
        std::thread::spawn(move || {
            cinema_info::lookup(&title, info, english, now(), &cancel, tx, extended)
        });
        if self.layout.inline.is_none() {
            self.draw(if extended { 50 } else { self.focused_tag });
        }
    }
    fn trailer_route(&self) -> Option<String> {
        #[cfg(target_abi = "sim")]
        if arg("--test-trailer") && self.source_id == "demo" {
            return Some("demo".into());
        }
        let info = self.metadata.as_ref()?;
        let url = cinema_info::stream(info.trailer.as_deref()?)?;
        (url != self.item().url && !info.playback_urls.contains(&url)).then_some(url)
    }
    pub fn trailer(&mut self) {
        if self.layout.inline.is_some() {
            return self.close_inline();
        }
        if self.trailer_route().is_none() {
            return;
        }
        self.sleeve.cancel_countdown();
        self.sleeve.show = true;
        self.draw(27);
    }
    pub fn close_inline(&mut self) {
        self.sleeve.show = false;
        self.sleeve.cancel_countdown();
        self.draw(27);
    }
    pub fn trailer_command(&mut self, x: f64, y: f64) -> f64 {
        if self.trailer_route().is_some() {
            let show = self.sleeve.show;
            let b = self.glyph(
                rect(x, y, 48., 64.),
                27,
                if show {
                    "Revoir la jaquette"
                } else {
                    "Bande-annonce"
                },
                if show { "photo" } else { "play.rectangle" },
            );
            if !self.sleeve.interacted {
                self.sleeve.countdown.get_or_insert_with(Instant::now);
                panel(b, rect(5., 54., 38., 4.), 0xffffff, 0.22, 2.);
                self.layout.countdown = Some(panel(b, rect(5., 54., 0., 4.), 0x5ee6ff, 0.96, 2.));
            }
            return 60.;
        }
        if self.can_complete() {
            let label = "Recherche en ligne";
            self.glyph(rect(x, y, 48., 64.), 28, label, "magnifyingglass");
            lines(
                self.canvas,
                rect(x + 60., y, 220., 64.),
                label,
                19.,
                0.18,
                MUTE,
                1,
            );
            return 282.;
        }
        let plate = panel(self.canvas, rect(x, y, 48., 64.), 0, 0.12, 12.);
        stroke(plate, INK, 0.14, 1.);
        image(
            plate,
            rect(12., 20., 24., 24.),
            symbol("play.rectangle", 0x767a80),
            true,
        );
        lines(
            self.canvas,
            rect(x + 60., y, 220., 64.),
            if self.fetch_info.is_some() || self.sleeve.searching {
                "Recherche en cours…"
            } else {
                "Pas de bande-annonce"
            },
            19.,
            0.18,
            0x767a80,
            1,
        );
        286.
    }
    pub fn inline_video(&mut self) -> bool {
        if !self.sleeve.show {
            return false;
        }
        let Some(url) = self.trailer_route() else {
            return false;
        };
        let surface = panel(self.canvas, rect(764., 114., 1088., 612.), 0, 1., 14.);
        v!(surface,"setClipsToBounds:",bool=>true);
        self.layout.inline = player::Preview::inline(&url, surface, &self.library.settings);
        if self.layout.inline.is_none() {
            v!(surface, "removeFromSuperview");
            self.sleeve.show = false;
            return false;
        }
        self.sleeve.started = Some(Instant::now());
        true
    }
    pub fn sleeve_tick(&mut self) {
        if self.desk.screen != Panel::Detail
            || self.cinema.waiting
            || self.pending.is_some()
            || self.replay.is_some()
            || self.item().kind != Kind::Movie
        {
            return;
        }
        let active =
            send!(o!(class("UIApplication"),"sharedApplication"),"applicationState";isize) == 0;
        if !active {
            if self.layout.inline.is_some() {
                self.close_inline()
            }
            self.sleeve.countdown = None;
            return;
        }
        if !self.sleeve.requested
            && self.fetch_info.is_none()
            && !self.library.child
            && self.library.settings.history
            && !testing()
            && self.source_id != "demo"
            && self
                .sleeve
                .wait
                .get_or_insert_with(Instant::now)
                .elapsed()
                .as_millis()
                >= 350
        {
            self.sleeve.requested = true;
            let info = self.details_with_catalogue();
            if info
                .trailer
                .as_deref()
                .and_then(cinema_info::stream)
                .is_none()
                || !info.cast.is_empty()
            {
                self.lookup_movie(false);
            }
        }
        if let Some(rx) = &self.sleeve.lookup {
            let mut updated = false;
            loop {
                match rx.try_recv() {
                    Ok(Update::Details(info)) => {
                        self.metadata = Some(*info);
                        self.sleeve.searching = false;
                        updated = true;
                    }
                    Ok(Update::Faces(faces)) => {
                        self.sleeve.faces = faces;
                        updated = true;
                    }
                    Err(TryRecvError::Disconnected) => {
                        self.sleeve.lookup = None;
                        updated |= self.sleeve.searching;
                        self.sleeve.searching = false;
                        break;
                    }
                    _ => break,
                }
            }
            if updated && self.layout.inline.is_none() {
                self.draw(self.focused_tag)
            }
        }
        if let Some(video) = self.layout.inline.as_ref() {
            let elapsed = self.sleeve.started.map_or(0, |t| t.elapsed().as_millis());
            if video.done() || !video.ready() && elapsed > 12000 {
                self.close_inline();
                return;
            }
            #[cfg(target_abi = "sim")]
            if arg("--test-trailer") && video.ready() && !self.sleeve.reported && elapsed >= 1000 {
                assert!(self.player.is_none() && self.library.recent.is_empty());
                assert!(send!(video.decoder,"isMuted";bool));
                video.toggle_inline();
                video.toggle_inline();
                self.sleeve.reported = true;
                eprintln!("PASS bande-annonce dans la fiche, image affichée, son coupé, pause et reprise, historique inchangé");
                if arg("--return-cover") {
                    self.back();
                    assert!(
                        self.layout.inline.is_none()
                            && self.player.is_none()
                            && self.library.recent.is_empty()
                    );
                    assert!(self.desk.screen == Panel::Detail && !self.control(950).is_null());
                    eprintln!("PASS retour à la jaquette et libération du lecteur");
                }
            }
            return;
        }
        if let Some(start) = self.sleeve.countdown {
            let elapsed = start.elapsed().as_secs_f64();
            if let Some(gauge) = self.layout.countdown {
                v!(gauge,"setFrame:",Rect=>rect(5.,54.,38.*(elapsed/5.).min(1.),4.))
            }
            if elapsed >= 5. {
                self.trailer()
            }
        }
    }
    #[cfg(target_abi = "sim")]
    pub fn sleeve_check(&mut self) {
        if arg("--test-countries") {
            self.switch(11);
            self.select(33);
            assert_eq!(self.desk.facets.len(), 3);
            self.select(100);
            self.select(101);
            self.select(364);
            assert_eq!(self.matches.len(), 12);
            self.switch(12);
            self.switch(11);
            assert_eq!(self.matches.len(), 12);
            self.select(33);
            assert_eq!(self.desk.selected_facets.len(), 2);
            eprintln!("PASS deux pays, douze chaînes sur dix-huit, conservation après changement de rubrique");
            return;
        }
        self.switch(12);
        self.select(101);
        if arg("--test-versions") {
            self.select(23);
            self.select(373);
            assert_eq!(self.desk.screen, Panel::Versions);
            assert_eq!(self.rows(), 2);
            self.select(101);
            assert!(self.playback_urls(self.item())[0].ends_with("/4k.mp4"));
            self.back();
            self.select(373);
            assert!(self.playback_urls(self.item())[0].ends_with("/4k.mp4"));
            self.select(374);
            assert_eq!(self.playback_urls(self.item())[0], "demo");
            self.select(101);
            eprintln!("PASS version 4K depuis le panneau personnel, persistance du choix, retour automatique puis resélection");
        } else if !arg("--automatic") {
            self.select(27);
        }
    }
}
