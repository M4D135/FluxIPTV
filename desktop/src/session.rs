use crate::vlc::Player;
use dock_core::{Item, Kind};
use dock_playback::{Action, Library, Sample, Watch};
use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn time(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}
pub struct Session {
    pub item: Item,
    pub player: Player,
    pub texture: Option<TextureHandle>,
    pub pixels: Vec<u8>,
    pub watch: Watch,
    pub first: Option<u64>,
    pub speed: f32,
    pub stats: (u64, u64, u64),
    pub position: u64,
    feed: Option<crate::live::Feed>,
    origin: u64,
    pub duration: u64,
    pub paused: bool,
    pub message: String,
    pub attempts: u8,
    pub alternates: Vec<String>,
    pub dragging: Option<u64>,
    pub show_stats: bool,
    pub enhanced: bool,
    pub detail: bool,
    filter: crate::clarity::Clarity,
    started: Instant,
    checked: Instant,
    opened: Instant,
    resume: u64,
    settings_applied: bool,
    volume: u32,
    pub recovery: crate::recovery::Recovery,
    pub error: bool,
    pub tracks_applied: bool,
    last_frame: Instant,
}
impl Session {
    pub fn new(
        ctx: &Context,
        item: Item,
        lib: &Library,
        at: u64,
        cache: u32,
    ) -> Result<Self, String> {
        Self::with_mode(ctx, item, lib, at, cache, crate::live::Mode::QuarterHour)
    }
    pub fn with_mode(
        ctx: &Context,
        item: Item,
        lib: &Library,
        at: u64,
        cache: u32,
        mode: crate::live::Mode,
    ) -> Result<Self, String> {
        let delay = if cache > 0 {
            cache.clamp(250, 12000)
        } else if item.kind == Kind::Live {
            1500
        } else {
            3000
        };
        let feed = if item.kind == Kind::Live && item.url == "dock-demo://transport" {
            Some(crate::live::demonstration())
        } else if item.kind == Kind::Live {
            crate::live::Feed::open(&item.url, mode, delay)
        } else {
            None
        };
        let player = match &feed {
            Some(f) => Player::buffered(ctx, lib.volume, f.reader(None))?,
            None => Player::open(&item.url, delay, Some(ctx.clone()), lib.volume)?,
        };
        let started = Instant::now();
        Ok(Self {
            item,
            player,
            texture: None,
            pixels: vec![],
            watch: Watch::default(),
            first: None,
            speed: 1.,
            stats: (0, 0, 0),
            position: 0,
            feed,
            origin: 0,
            duration: 0,
            paused: false,
            message: String::new(),
            attempts: 0,
            alternates: vec![],
            dragging: None,
            show_stats: false,
            enhanced: lib.enhance,
            detail: false,
            filter: Default::default(),
            started,
            checked: started,
            opened: started,
            resume: at,
            settings_applied: false,
            volume: lib.volume,
            recovery: Default::default(),
            error: false,
            tracks_applied: false,
            last_frame: started,
        })
    }
    fn tick(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }
    pub fn live(&self) -> bool {
        self.item.kind == Kind::Live
    }
    pub fn window(&self) -> Option<(u64, u64, usize)> {
        self.feed.as_ref()?.window()
    }
    pub fn tune(&mut self, ctx: &Context, requested: u64, volume: u32) {
        let Some((floor, edge, _)) = self.window() else {
            return;
        };
        let feed = self.feed.as_ref().unwrap();
        let reader = feed.reader(Some(requested.clamp(floor, edge)));
        let start = reader.start;
        self.player.stop();
        match Player::buffered(ctx, volume, reader) {
            Ok(next) => {
                self.player = next;
                self.origin = start;
                self.position = start;
                self.last_frame = Instant::now();
                self.opened = self.last_frame;
                self.texture = None;
                self.paused = false;
                self.tracks_applied = false;
                self.settings_applied = false;
                self.stats = (0, 0, 0);
                self.watch = Watch::default();
                self.dragging = None;
                self.error = false;
                self.message.clear();
            }
            Err(msg) => {
                self.error = true;
                self.message = msg;
            }
        }
    }
    pub fn jump(&mut self, to: u64) {
        if self.live() || !self.player.seekable() {
            return;
        }
        self.watch.interrupt(self.tick());
        self.player.seek(to.min(self.duration.saturating_sub(1000)));
        self.texture = None;
        self.last_frame = Instant::now();
        self.opened = self.last_frame;
    }
    pub fn pause(&mut self) {
        self.paused = !self.paused;
        self.player.pause(self.paused);
        self.last_frame = Instant::now();
        self.watch.interrupt(self.tick());
    }
    pub fn sync(&mut self) {
        if self.live() || !self.player.seekable() {
            return;
        }
        self.detail = false;
        self.enhanced = false;
        self.jump(self.player.position());
        self.message = "Recalage au point de lecture".into();
    }
    pub fn reopen(&mut self, ctx: &Context) {
        if self.attempts >= 2 {
            self.error = true;
            self.message = "Flux interrompu après deux tentatives de reconnexion.".into();
            return;
        }
        self.attempts += 1;
        let clock = self.tick();
        self.watch.interrupt(clock);
        self.resume = self.retry_position();
        self.opened = Instant::now();
        self.settings_applied = false;
        self.tracks_applied = false;
        self.last_frame = Instant::now();
        self.stats = (0, 0, 0);
        self.detail = false;
        self.enhanced = false;
        self.player.stop();
        self.feed = None;
        self.origin = 0;
        // Preserve the catalogue URL for a manual retry or external hand-off.
        let address = if self.live() {
            &self.item.url
        } else {
            self.alternates
                .get(self.attempts as usize - 1)
                .or_else(|| self.alternates.last())
                .unwrap_or(&self.item.url)
        };
        let cache = if self.live() { 3000 } else { 5000 };
        match Player::open(
            address,
            cache * self.attempts as u32,
            Some(ctx.clone()),
            self.volume,
        ) {
            Ok(v) => {
                self.player = v;
                self.message = format!("Reconnexion {}/2", self.attempts);
                self.texture = None;
            }
            Err(msg) => {
                self.message = msg;
                self.error = true;
            }
        }
    }
    pub fn retry_position(&self) -> u64 {
        if self.live() {
            0
        } else {
            self.position.max(self.resume)
        }
    }
    pub fn record(&self, lib: &mut Library) {
        if self.live() && self.first.is_some() {
            crate::history::visit(lib, &self.item.id, now());
            return;
        }
        if !self.live()
            && !self.item.id.starts_with("trailer-")
            && self.resume == 0
            && self.first.is_some()
        {
            lib.record(&self.item.id, self.position, self.duration, now());
        }
    }
    /// True only at the natural end of a programme.
    pub fn update(&mut self, ctx: &Context, lib: &Library) -> bool {
        self.volume = lib.volume;
        if self.error {
            return false;
        }
        ctx.request_repaint_after(Duration::from_millis(200));
        if let Some(frame) = self.player.picture() {
            self.last_frame = Instant::now();
            let elapsed = self.tick();
            self.first.get_or_insert(elapsed);
            let improve = self.enhanced && frame.h < 720 && !self.live();
            frame.rgba(&mut self.pixels, improve);
            if self.detail && !self.live() && frame.h < 720 && frame.w <= 1280 {
                let start = Instant::now();
                self.filter.apply(&mut self.pixels, frame.w);
                if start.elapsed() > Duration::from_millis(6) {
                    self.detail = false;
                    self.message = "Netteté suspendue pour préserver la fluidité".into();
                }
            }
            let image = ColorImage::from_rgba_premultiplied([frame.w, frame.h], &self.pixels);
            if let Some(tex) = self.texture.as_mut() {
                tex.set(image, TextureOptions::LINEAR)
            } else {
                self.texture = Some(ctx.load_texture("image", image, TextureOptions::LINEAR))
            }
            self.player.recycle(frame);
        }
        if self.checked.elapsed() < Duration::from_millis(350) {
            return false;
        }
        self.checked = Instant::now();
        let state = self.player.state();
        if !self.paused
            && self.window().is_some_and(|(first, _, _)| {
                self.position < first
                    && (state == 6 || state == 7 || self.last_frame.elapsed().as_secs() >= 3)
            })
        {
            self.tune(ctx, 0, lib.volume);
            self.message =
                "Pause plus longue que la réserve. Reprise au premier point disponible.".into();
            return false;
        }
        if self.paused || state == 4 {
            self.watch.interrupt(self.tick());
            return false;
        }
        if state == 6
            && !self.live()
            && self.duration > 0
            && self.duration.saturating_sub(self.position) < 5000
        {
            self.position = self.duration;
            return true;
        }
        if state == 7
            || state == 6
            || (self.texture.is_none() && self.opened.elapsed().as_secs() > 18)
        {
            self.reopen(ctx);
            return false;
        }
        if self.last_frame.elapsed().as_secs() > 18 {
            self.reopen(ctx);
            return false;
        }
        if state != 3 {
            return false;
        }
        if self.stats.0 > 12 && self.message.starts_with("Reconnexion") {
            self.message.clear();
        }
        self.position = self.origin.saturating_add(self.player.position());
        self.duration = self.player.duration();
        self.recovery.resume(&mut self.resume, self.duration);
        if !self.settings_applied {
            self.player.sound(lib.volume, lib.delay_ms);
            if self.speed != 1. {
                self.player.rate(self.speed);
            }
            self.settings_applied = true;
        }
        if self.resume > 0 && self.duration > 0 && self.player.seekable() {
            let at = std::mem::take(&mut self.resume);
            if at.saturating_add(5000) < self.duration {
                self.jump(at)
            }
            return false;
        }
        let (frames, audio, lost) = self.player.stats();
        if lost.saturating_sub(self.stats.2) >= 3 {
            self.detail = false;
            self.enhanced = false
        }
        self.stats = (frames, audio, lost);
        let sample = Sample {
            clock: self.tick(),
            position: self.position,
            frames,
            audio,
            lost,
            duration: self.duration,
            live: self.live(),
            playing: self.speed == 1.0 && self.dragging.is_none(),
            seekable: self.player.seekable(),
        };
        match self.watch.read(sample) {
            Action::Hold => {}
            Action::Resync => self.sync(),
            Action::Reopen => self.reopen(ctx),
            Action::Stop => {
                self.error = true;
                self.message = "Le flux ne fournit plus d’image.".into();
            }
        }
        false
    }
}
pub fn verify(url: &str) -> Result<(), String> {
    let p = Player::open(url, 1500, None, 0)?;
    let start = Instant::now();
    let mut sought = false;
    let mut after = 0;
    let mut previous = Vec::new();
    let mut differences = 0;
    while start.elapsed().as_secs() < 15 {
        if let Some(pic) = p.picture() {
            let mut pixels = vec![];
            pic.rgba(&mut pixels, false);
            if pixels.len() != pic.w * pic.h * 4 {
                return Err("Taille d’image invalide".into());
            }
            if !previous.is_empty() && previous != pixels {
                differences += 1;
            }
            previous = pixels;
            if sought && (64000..70000).contains(&p.position()) {
                after += 1;
                if after >= 5 && differences > 3 {
                    println!(
                        "PASS vidéo {} × {}, {} images, {} changements, reprise à {} ms",
                        pic.w,
                        pic.h,
                        p.stats().0,
                        differences,
                        p.position()
                    );
                    return Ok(());
                }
            }
            p.recycle(pic);
            if p.position() > 500 && !sought && p.seekable() {
                p.seek(64000);
                sought = true;
            }
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    Err("La mire ne reprend pas au repère de 64 secondes.".into())
}

pub fn playback_track(
    tracks: &[(i32, String, bool)],
    person: &crate::personal::Person,
    item: &str,
    sub: bool,
) -> Option<i32> {
    let ids = person.tracks.get(item).copied().unwrap_or_default();
    let (saved, lang) = if sub {
        (ids.1, &person.sub)
    } else {
        (ids.0, &person.audio)
    };
    if saved.is_none() {
        let choice = |key: &str| {
            person
                .imported_tracks
                .get(key)?
                .get(usize::from(sub))?
                .as_ref()
        };
        let fallback = item
            .split_once(":episode:")
            .and_then(|(series, _)| choice(series));
        if let Some(selected) = choice(item).or(fallback) {
            if selected.off {
                return preferred_track(tracks, None, "off");
            }
            if !selected.label.is_empty() {
                let mut exact = tracks
                    .iter()
                    .filter(|(id, name, _)| *id >= 0 && name.trim() == selected.label);
                if let Some((id, _, _)) = exact.next() {
                    if exact.next().is_none() {
                        return Some(*id);
                    }
                }
            }
            if !selected.language.is_empty() {
                if let Some(id) = preferred_track(tracks, None, &selected.language) {
                    return Some(id);
                }
            }
        }
    }
    preferred_track(tracks, saved, lang)
}

pub fn preferred_track(
    tracks: &[(i32, String, bool)],
    saved: Option<i32>,
    language: &str,
) -> Option<i32> {
    if let Some(id) = saved.filter(|id| tracks.iter().any(|(i, _, _)| i == id)) {
        return Some(id);
    }
    let code = language.trim().to_lowercase();
    let words: &[&str] = match code.as_str() {
        "auto" | "" => return None,
        "off" => return tracks.iter().find(|t| t.0 < 0).map(|t| t.0),
        "fr" | "fra" | "fre" => &["fr", "fra", "fre", "french", "français", "francais"],
        "en" | "eng" => &["en", "eng", "english", "anglais"],
        "de" | "deu" => &["de", "deu", "ger", "allemand", "german", "deutsch"],
        "es" | "spa" => &["es", "spa", "spanish", "español", "espagnol"],
        "it" | "ita" => &["it", "ita", "italian", "italiano", "italien"],
        _ => &[code.as_str()],
    };
    tracks
        .iter()
        .find(|(i, name, _)| {
            let lower = name.to_lowercase();
            *i >= 0
                && !["commentar", "commentaire", "audio descr", "audiodescr"]
                    .iter()
                    .any(|t| lower.contains(t))
                && lower
                    .split(|c: char| !c.is_alphabetic())
                    .any(|s| words.contains(&s))
        })
        .map(|t| t.0)
}

#[cfg(test)]
mod track_tests {
    use super::*;
    use crate::personal::{Person, TrackChoice};

    #[test]
    fn prefer_the_local_choice_then_the_episode_then_its_series() {
        let mut person = Person::default();
        let tracks = [
            (-1, "Désactivé".into(), false),
            (23, "Français commentaire".into(), false),
            (42, "English".into(), false),
            (51, "Français".into(), true),
        ];
        let episode = "show:episode:3";
        person.imported_tracks.insert(
            "show".into(),
            [
                Some(TrackChoice {
                    language: "fr".into(),
                    ..Default::default()
                }),
                Some(TrackChoice {
                    off: true,
                    ..Default::default()
                }),
            ],
        );
        assert_eq!(playback_track(&tracks, &person, episode, false), Some(51));
        person.imported_tracks.insert(
            episode.into(),
            [
                Some(TrackChoice {
                    label: "English".into(),
                    ..Default::default()
                }),
                None,
            ],
        );
        assert_eq!(playback_track(&tracks, &person, episode, false), Some(42));
        assert_eq!(playback_track(&tracks, &person, episode, true), Some(-1));
        person.tracks.insert(episode.into(), (Some(23), None));
        assert_eq!(playback_track(&tracks, &person, episode, false), Some(23));
        assert_eq!(playback_track(&tracks, &person, "unrelated", false), None);
    }
}
