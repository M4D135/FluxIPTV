//! One player surface over two engines. Sillage plays what it reproduces
//! exactly, VLC plays everything else. A hand-over keeps the position, the
//! tracks and the settings, so the rest of the application never has to ask
//! which engine is running.
mod check;
mod names;
use crate::{live, vlc};
pub use check::{compare, verify};
use eframe::egui::{ColorImage, Context};
use std::cell::RefCell;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;
use vibe_lib::{self as vibe, LocalFile, Settings, Source, State};

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Engine {
    #[default]
    Auto,
    Sillage,
    Vlc,
}

static CHOICE: AtomicU8 = AtomicU8::new(Engine::Auto as u8);

/// Applies to the next opening. The current playback keeps its engine.
pub fn prefer(engine: Engine) {
    CHOICE.store(engine as u8, Relaxed);
}

/// Engine the automatic choice stands for on this system.
pub fn automatic() -> &'static str {
    "Vibe Lib"
}

/// Sillage may decode with the video chip, as VLC does. A measurement can ask
/// for its Rust decoders instead.
static CHIP: AtomicBool = AtomicBool::new(true);

/// `DOCK_ENGINE` imposes an engine during checks and measurements.
fn imposed() -> Option<bool> {
    static ENGINE: OnceLock<Option<bool>> = OnceLock::new();
    *ENGINE.get_or_init(|| match std::env::var("DOCK_ENGINE").ok()?.as_str() {
        "vibe-lib" | "sillage" => Some(true),
        "vibe-lib-logiciel" | "sillage-logiciel" => {
            CHIP.store(false, Relaxed);
            Some(true)
        }
        "vlc" => Some(false),
        _ => None,
    })
}

fn sillage_first() -> bool {
    // Auto tries the integrated player on every desktop. The format checks
    // and fallback to VLC still apply to both Auto and Sillage.
    imposed().unwrap_or_else(|| CHOICE.load(Relaxed) != Engine::Vlc as u8)
}

/// Media that already needed VLC. They skip the attempt until restart, which
/// also surfaces the real error when VLC is missing. Only hashes are kept.
static REFUSED: Mutex<Vec<u64>> = Mutex::new(Vec::new());

fn refused(key: u64) -> bool {
    REFUSED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .contains(&key)
}

fn refuse(key: u64) {
    let mut keys = REFUSED.lock().unwrap_or_else(PoisonError::into_inner);
    if !keys.contains(&key) {
        if keys.len() == 512 {
            keys.remove(0);
        }
        keys.push(key);
    }
}

pub fn key(url: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    url.hash(&mut hasher);
    hasher.finish()
}

fn local_path(url: &str) -> Option<PathBuf> {
    vlc::local_file(url)
        .then(|| url::Url::parse(url).ok()?.to_file_path().ok())
        .flatten()
}

/// Resolve VLC on a worker while the user browses, unless Sillage opens
/// these files.
pub fn prepare_local(url: &str) {
    if !sillage_first() {
        vlc::prepare_local(url);
    }
}

pub struct Picture {
    pub w: usize,
    pub h: usize,
    planes: Planes,
}
enum Planes {
    Sillage(Arc<vibe::Picture>),
    Vlc(Box<vlc::Picture>),
}

/// Write into either the texture or the caller's RGBA storage. Large
/// allocations are normally aligned. Keep a safe fallback for other slices.
fn write_pixels(bytes: &mut [u8], write: impl FnOnce(&mut [u32])) {
    if let Ok(out) = bytemuck::try_cast_slice_mut(bytes) {
        write(out);
    } else {
        let mut aligned = vec![0u32; bytes.len() / 4];
        write(&mut aligned);
        bytes.copy_from_slice(bytemuck::cast_slice(&aligned));
    }
}

fn convert(picture: &vibe::Picture, bytes: &mut [u8]) {
    write_pixels(bytes, |out| {
        if picture.write_rgba(out).is_err() {
            out.fill(0);
        }
    });
}

#[test]
fn pixel_output_writes_directly_or_handles_unaligned_storage() {
    let mut storage = [0u32; 3];
    let bytes = bytemuck::cast_slice_mut::<_, u8>(&mut storage);
    let at = bytes.as_ptr();
    let fill = [0x12345678, 0xabcdef00];
    write_pixels(&mut bytes[..8], |out| {
        assert_eq!(out.as_ptr().cast::<u8>(), at);
        out.copy_from_slice(&fill);
    });
    assert_eq!(&bytes[..8], bytemuck::cast_slice::<u32, u8>(&fill));
    let before = bytes[0];
    write_pixels(&mut bytes[1..9], |out| out.copy_from_slice(&fill));
    assert_eq!(&bytes[1..9], bytemuck::cast_slice::<u32, u8>(&fill));
    assert_eq!(bytes[0], before);
    assert_eq!(bytes[9..], [0; 3]);
}

/// Images lent to egui, taken back once uploaded. The system would clear the
/// 33 MB of a new one for every 4K picture.
#[derive(Default)]
pub struct Canvas(Vec<Arc<ColorImage>>);

impl Canvas {
    fn take(&mut self, size: [usize; 2]) -> Arc<ColorImage> {
        // Drop our references to obsolete textures on a resolution change.
        // The renderer still owns every image it has not uploaded yet.
        self.0.retain(|image| image.size == size);
        let free = self
            .0
            .iter()
            .position(|image| Arc::strong_count(image) == 1);
        free.map_or_else(Default::default, |i| self.0.swap_remove(i))
    }

    /// Convert into egui's final texture storage in a single pass.
    pub fn paint(&mut self, picture: &Picture) -> Arc<ColorImage> {
        let mut image = self.take([picture.w, picture.h]);
        let ColorImage { size, pixels } = Arc::make_mut(&mut image);
        *size = [picture.w, picture.h];
        match &picture.planes {
            Planes::Vlc(picture) => picture.write(pixels),
            Planes::Sillage(picture) => {
                let count = picture.width() * picture.height();
                if pixels.len() != count {
                    *pixels = bytemuck::zeroed_vec(count);
                }
                convert(picture, bytemuck::cast_slice_mut(pixels));
            }
        }
        self.0.truncate(2);
        self.0.push(image.clone());
        image
    }
}

#[test]
fn canvas_recycles_matching_textures_and_releases_old_sizes() {
    let pending = Arc::new(ColorImage::new([8, 8], Default::default()));
    let old = Arc::new(ColorImage::new([8, 8], Default::default()));
    let expired = Arc::downgrade(&old);
    let hd = Arc::new(ColorImage::new([4, 4], Default::default()));
    let reused = Arc::as_ptr(&hd);
    let mut canvas = Canvas(vec![pending.clone(), old, hd]);
    let frame = canvas.take([4, 4]);
    assert_eq!(Arc::as_ptr(&frame), reused);
    assert!(expired.upgrade().is_none());
    assert_eq!(Arc::strong_count(&pending), 1);
    assert_eq!(pending.pixels.len(), 64);
    assert!(canvas.0.is_empty());
}

impl Picture {
    pub fn rgba(&self, out: &mut Vec<u8>, enhance: bool) {
        match &self.planes {
            Planes::Vlc(picture) => picture.rgba(out, enhance),
            Planes::Sillage(picture) => {
                let len = picture.width() * picture.height() * 4;
                if out.len() != len {
                    out.resize(len, 0);
                }
                convert(picture, out);
                if enhance {
                    for p in out.chunks_exact_mut(4) {
                        for v in &mut p[..3] {
                            *v = vlc::contrast(*v);
                        }
                    }
                }
            }
        }
    }
}

/// Independent readers over the same window of a live programme.
struct Channel {
    first: Arc<live::Reader>,
    /// Closed channels hand out readers that are already cancelled.
    readers: Mutex<(bool, Vec<Arc<live::Reader>>)>,
}
impl Channel {
    fn new(first: Arc<live::Reader>) -> Self {
        Self {
            first,
            readers: Default::default(),
        }
    }
}
struct Tap(Arc<live::Reader>);
impl Read for Tap {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        Ok(self.0.read(out))
    }
}
impl vibe::Feed for Channel {
    fn reader(&self) -> vibe::Result<Box<dyn Read + Send>> {
        let reader = self.first.again();
        let mut readers = self.readers.lock().unwrap_or_else(PoisonError::into_inner);
        if readers.0 {
            reader.cancel();
        }
        readers.1.push(reader.clone());
        Ok(Box::new(Tap(reader)))
    }

    fn cancel(&self) {
        let mut readers = self.readers.lock().unwrap_or_else(PoisonError::into_inner);
        readers.0 = true;
        for reader in &readers.1 {
            reader.cancel();
        }
    }
}

enum Media {
    Url { url: String, cache: u32 },
    Live(Arc<live::Reader>),
}
impl Media {
    fn key(&self) -> u64 {
        match self {
            Self::Url { url, .. } => key(url),
            Self::Live(reader) => reader.key(),
        }
    }
}

enum Running {
    Sillage(vibe::Player),
    Vlc(vlc::Player),
    /// VLC could not take over.
    Broken,
}

struct Inner {
    running: Running,
    media: Media,
    ctx: Option<Context>,
    volume: u32,
    delay: i32,
    rate: f32,
    paused: bool,
    /// Sound track chosen since the opening. Without one, VLC starts on the
    /// default track by itself.
    sound: Option<i32>,
    /// Counters of the engine that handed over. Callers expect them to grow.
    base: (u64, u64, u64),
    /// Programme time of a live reader reopened further than the first one.
    offset: u64,
    /// Position to show, and settings to apply, until VLC presents a picture.
    arriving: Option<Arrival>,
    // libVLC often exposes zero until its first clock sample, even after
    // delivering the right picture. A seek cancels this temporary lower bound.
    resume_at: u64,
    /// Why Sillage stopped, for the statistics line.
    reason: Option<String>,
    stopped: bool,
}
struct Arrival {
    position: u64,
}

/// VLC can publish audio tracks after its first picture. An explicit
/// deselection must stay quiet even when the track API isn't ready yet.
fn output_volume(volume: u32, track: Option<i32>, pause_pending: bool) -> u32 {
    if pause_pending || track.is_some_and(|id| id < 0) {
        0
    } else {
        volume
    }
}

fn resumed_position(resume_at: &mut u64, actual: u64) -> u64 {
    if actual < *resume_at {
        return *resume_at;
    }
    *resume_at = 0;
    actual
}

pub struct Player(RefCell<Inner>);

impl Player {
    pub fn open(url: &str, cache: u32, ctx: Option<Context>, volume: u32) -> Result<Self, String> {
        Self::open_file_or_url(url, cache, ctx, volume, false)
    }

    fn open_file_or_url(
        url: &str,
        cache: u32,
        ctx: Option<Context>,
        volume: u32,
        silent: bool,
    ) -> Result<Self, String> {
        let media = Media::Url {
            url: url.to_owned(),
            cache,
        };
        let source = local_path(url).map(|path| Source::File(Arc::new(LocalFile(path))));
        Self::create(media, source, ctx, volume, silent)
    }

    pub fn buffered(ctx: &Context, volume: u32, reader: Arc<live::Reader>) -> Result<Self, String> {
        Self::open_channel(ctx, volume, reader, false)
    }

    fn open_channel(
        ctx: &Context,
        volume: u32,
        reader: Arc<live::Reader>,
        silent: bool,
    ) -> Result<Self, String> {
        let source = Source::Live(Arc::new(Channel::new(reader.clone())));
        Self::create(
            Media::Live(reader),
            Some(source),
            Some(ctx.clone()),
            volume,
            silent,
        )
    }

    fn create(
        media: Media,
        source: Option<Source>,
        ctx: Option<Context>,
        volume: u32,
        silent: bool,
    ) -> Result<Self, String> {
        let source = source.filter(|_| sillage_first() && !refused(media.key()));
        let started = source.and_then(|source| {
            let settings = Settings {
                volume: volume.min(100) as f32 / 100.,
                // Some channels send a key picture every ten seconds. What
                // Sillage cannot play is refused long before.
                patience: Duration::from_secs(if matches!(media, Media::Live(_)) {
                    12
                } else {
                    6
                }),
                hardware: CHIP.load(Relaxed),
                silent,
                ..Default::default()
            };
            let ctx = ctx.clone();
            vibe::Player::open(source, settings, move || {
                if let Some(ctx) = &ctx {
                    ctx.request_repaint();
                }
            })
            .ok()
        });
        let running = match started {
            Some(player) => Running::Sillage(player),
            None => Running::Vlc(match &media {
                Media::Url { url, cache } => vlc::Player::open(url, *cache, ctx.clone(), volume)?,
                Media::Live(reader) => {
                    let ctx = ctx.as_ref().ok_or("Direct sans fenêtre")?;
                    vlc::Player::buffered(ctx, volume, reader.clone())?
                }
            }),
        };
        Ok(Self(RefCell::new(Inner {
            running,
            media,
            ctx,
            volume,
            delay: 0,
            rate: 1.,
            paused: false,
            sound: None,
            base: (0, 0, 0),
            offset: 0,
            arriving: None,
            resume_at: 0,
            reason: None,
            stopped: false,
        })))
    }

    /// Hand over as soon as Sillage gives up, whichever call notices it.
    /// Playback is lost anyway, even if VLC cannot open.
    fn inner(&self) -> std::cell::RefMut<'_, Inner> {
        let mut inner = self.0.borrow_mut();
        let _ = inner.poll_sillage();
        inner
    }

    pub fn picture(&self) -> Option<Picture> {
        let mut inner = self.inner();
        match &inner.running {
            Running::Sillage(player) => player.picture().map(|picture| Picture {
                w: picture.width(),
                h: picture.height(),
                planes: Planes::Sillage(picture),
            }),
            Running::Vlc(player) => {
                let picture = player.picture()?;
                inner.arrive();
                Some(Picture {
                    w: picture.w,
                    h: picture.h,
                    planes: Planes::Vlc(picture),
                })
            }
            Running::Broken => None,
        }
    }

    pub fn recycle(&self, picture: Picture) {
        if let (Running::Vlc(player), Planes::Vlc(picture)) =
            (&self.0.borrow().running, picture.planes)
        {
            player.recycle(picture);
        }
    }

    pub fn stop(&self) {
        let mut inner = self.0.borrow_mut();
        inner.stopped = true;
        match &inner.running {
            Running::Sillage(player) => player.stop(),
            Running::Vlc(player) => player.stop(),
            Running::Broken => {}
        }
    }

    /// Same values as libVLC 3. Three while playing, four when paused, six at
    /// the end and seven after an error.
    pub fn state(&self) -> i32 {
        // Check for a hand-over and translate the same snapshot. Reading
        // twice could expose a failure to Session::reopen before VLC tried.
        let mut inner = self.0.borrow_mut();
        if let Some(state) = inner.poll_sillage() {
            return match state {
                State::Opening => 1,
                State::Seeking | State::Playing => 3,
                State::Paused => 4,
                State::Ended => 6,
                State::Failed => 7,
            };
        }
        match &inner.running {
            Running::Vlc(player) => player.state(),
            Running::Broken | Running::Sillage(_) => 7,
        }
    }

    pub fn position(&self) -> u64 {
        let mut inner = self.inner();
        match (&inner.running, &inner.arriving) {
            (Running::Sillage(player), _) => player.position(),
            (_, Some(arrival)) => arrival.position,
            (Running::Vlc(player), None) => {
                let actual = inner.offset.saturating_add(player.position());
                resumed_position(&mut inner.resume_at, actual)
            }
            (Running::Broken, None) => 0,
        }
    }

    pub fn duration(&self) -> u64 {
        match &self.inner().running {
            Running::Sillage(player) => player.duration(),
            Running::Vlc(player) => player.duration(),
            Running::Broken => 0,
        }
    }

    pub fn seekable(&self) -> bool {
        match &self.inner().running {
            Running::Sillage(player) => player.seekable(),
            Running::Vlc(player) => player.seekable(),
            Running::Broken => false,
        }
    }

    pub fn seek(&self, ms: u64) {
        let mut inner = self.inner();
        match &inner.running {
            Running::Sillage(player) => player.seek(ms),
            Running::Vlc(player) => {
                if player.seekable() {
                    player.seek(ms);
                    inner.resume_at = 0;
                    if let Some(arrival) = &mut inner.arriving {
                        arrival.position = ms;
                    }
                }
            }
            Running::Broken => {}
        }
    }

    pub fn pause(&self, pause: bool) {
        let mut inner = self.inner();
        inner.paused = pause;
        match &inner.running {
            Running::Sillage(player) => player.pause(pause),
            // Pausing VLC before its first picture would stop it.
            Running::Vlc(player) if inner.arriving.is_none() => player.pause(pause),
            Running::Vlc(_) => inner.apply_vlc_sound(),
            _ => {}
        }
    }

    pub fn rate(&self, rate: f32) -> bool {
        let mut inner = self.inner();
        match &inner.running {
            Running::Sillage(_) if rate == 1. => {}
            Running::Sillage(_) if !vlc::installed() => return false,
            Running::Sillage(_) => {
                let previous = inner.rate;
                inner.rate = rate;
                if !inner.relay("Vitesse de lecture".into(), None) {
                    inner.rate = previous;
                    return false;
                }
                return true;
            }
            Running::Vlc(player) if !player.rate(rate) => return false,
            Running::Vlc(_) => {}
            Running::Broken => return false,
        }
        inner.rate = rate;
        true
    }

    pub fn sound(&self, volume: u32, delay: i32) {
        let mut inner = self.inner();
        (inner.volume, inner.delay) = (volume, delay);
        match &inner.running {
            Running::Sillage(player) => player.sound(volume.min(100) as f32 / 100., delay),
            Running::Vlc(_) => inner.apply_vlc_sound(),
            Running::Broken => {}
        }
    }

    /// Pictures shown, sound buffers played, pictures lost.
    pub fn stats(&self) -> (u64, u64, u64) {
        let inner = self.inner();
        let own = match &inner.running {
            Running::Sillage(player) => counts(player),
            Running::Vlc(player) => player.stats(),
            Running::Broken => (0, 0, 0),
        };
        let base = inner.base;
        (base.0 + own.0, base.1 + own.1, base.2 + own.2)
    }

    /// Engine now playing, with the reason when VLC replaced Sillage.
    pub fn engine(&self) -> String {
        let inner = self.inner();
        match (&inner.running, &inner.reason) {
            (Running::Broken, _) => "Relais VLC indisponible".into(),
            (Running::Sillage(player), _) if player.stats().hardware => {
                "Vibe Lib (puce vidéo)".into()
            }
            (Running::Sillage(_), _) => "Vibe Lib".into(),
            (_, Some(reason)) => format!("VLC ({reason})"),
            _ => "VLC".into(),
        }
    }

    pub fn tracks(&self, sub: bool) -> Vec<(i32, String, bool)> {
        let inner = self.inner();
        match &inner.running {
            Running::Sillage(player) => names::tracks(player, inner.live(), sub),
            Running::Vlc(player) => {
                let mut tracks = player.tracks(sub);
                for (_, name, _) in &mut tracks {
                    names::normalize_vlc(name);
                }
                // Retry a deselection if VLC announced its tracks late.
                // Always report the real selection, including in checks.
                if !sub
                    && inner.sound.is_some_and(|id| id < 0)
                    && tracks.iter().any(|&(id, _, active)| id >= 0 && active)
                {
                    player.select(false, -1);
                }
                tracks
            }
            Running::Broken => vec![],
        }
    }

    pub fn select(&self, sub: bool, id: i32) -> bool {
        let mut inner = self.inner();
        let player = match &inner.running {
            Running::Sillage(player) => player,
            Running::Vlc(player) => {
                if !player.select(sub, id) {
                    return false;
                }
                if !sub {
                    inner.sound = Some(id);
                    inner.apply_vlc_sound();
                }
                return true;
            }
            Running::Broken => return false,
        };
        // Sillage shows no subtitles, there is nothing to turn off.
        if sub && id < 0 {
            return true;
        }
        let track = names::find(player, inner.live(), sub, id);
        if id >= 0 && track.is_none() {
            return false;
        }
        if !sub && player.select_audio(track) {
            inner.sound = Some(id);
            return true;
        }
        // Keep playing when nothing can honour the choice.
        if !vlc::installed() {
            return false;
        }
        let previous = inner.sound;
        let what = if sub {
            "Sous-titres"
        } else {
            inner.sound = Some(id);
            "Piste audio"
        };
        if !inner.relay(what.into(), sub.then_some(id)) {
            inner.sound = previous;
            return false;
        }
        true
    }
}

fn counts(player: &vibe::Player) -> (u64, u64, u64) {
    let stats = player.stats();
    (stats.shown, stats.blocks, stats.skipped)
}

impl Inner {
    fn live(&self) -> bool {
        matches!(self.media, Media::Live(_))
    }

    fn poll_sillage(&mut self) -> Option<State> {
        let Running::Sillage(player) = &self.running else {
            return None;
        };
        let state = player.state();
        if state != State::Failed || self.stopped {
            return Some(state);
        }
        let reason = player.failure().unwrap_or_default();
        // A stalled server says nothing about the media itself.
        if !player.interrupted() {
            refuse(self.media.key());
        }
        self.relay(reason, None);
        None
    }

    fn apply_vlc_sound(&self) {
        if let Running::Vlc(player) = &self.running {
            let volume = output_volume(
                self.volume,
                self.sound,
                self.paused && self.arriving.is_some(),
            );
            player.sound(volume, self.delay);
        }
    }

    /// Reopen the same media in VLC, at the same place, with the same tracks.
    fn relay(&mut self, reason: String, sub: Option<i32>) -> bool {
        let Running::Sillage(player) = &self.running else {
            return false;
        };
        if self.stopped {
            return false;
        }
        let own = counts(player);
        let position = player.position();
        let start = vlc::Start {
            ms: position,
            audio: self.sound.filter(|&id| id >= 0),
            sub,
        };
        let volume = output_volume(self.volume, self.sound, self.paused);
        let mut offset = 0;
        // Keep the new player inaudible until the old one has stopped.
        let next = match &self.media {
            Media::Url { url, cache } => {
                vlc::Player::resume(url, *cache, self.ctx.clone(), 0, &start)
            }
            Media::Live(reader) => {
                let next = if own.0 > 0 {
                    reader.at(reader.start.saturating_add(position))
                } else {
                    reader.again()
                };
                offset = next.start.saturating_sub(reader.start);
                vlc::Player::rejoin(self.ctx.clone(), 0, next, &start)
            }
        };
        // A speed or track request is optional. Do not lose an otherwise
        // working playback if VLC cannot open the replacement player.
        if next.is_err() && player.state() != State::Failed {
            return false;
        }
        player.stop();
        self.base.0 += own.0;
        self.base.1 += own.1;
        self.base.2 += own.2;
        self.offset = offset;
        self.reason = Some(reason);
        self.running = match next {
            Ok(player) => {
                player.sound(volume, self.delay);
                if self.rate != 1. {
                    player.rate(self.rate);
                }
                Running::Vlc(player)
            }
            Err(_) => Running::Broken,
        };
        self.arriving = Some(Arrival { position });
        !matches!(self.running, Running::Broken)
    }

    /// First picture after a hand-over.
    fn arrive(&mut self) {
        let Some(arrival) = self.arriving.take() else {
            return;
        };
        if let Running::Vlc(player) = &self.running {
            self.resume_at = arrival.position;
            if self.sound.is_some_and(|id| id < 0) {
                player.select(false, -1);
            }
            if self.paused {
                player.pause(true);
            }
            self.apply_vlc_sound();
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/engine.rs"]
mod tests;
