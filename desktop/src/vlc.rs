//! libVLC 3. The video thread publishes the latest presented frame only.
use libloading::Library;
use std::{
    ffi::{c_char, c_void, CStr, CString},
    path::PathBuf,
    sync::{Arc, Mutex},
};
type Ptr = *mut c_void;
type Lock = unsafe extern "C" fn(Ptr, *mut Ptr) -> Ptr;
type Open = unsafe extern "C" fn(Ptr, *mut Ptr, *mut u64) -> i32;
type Read = unsafe extern "C" fn(Ptr, *mut u8, usize) -> isize;
type Seek = unsafe extern "C" fn(Ptr, u64) -> i32;
type Close = unsafe extern "C" fn(Ptr);
type Display = unsafe extern "C" fn(Ptr, Ptr);
type Measure = unsafe extern "C" fn(Ptr, u32, *mut u32, *mut u32) -> i32;
type Setup =
    unsafe extern "C" fn(*mut Ptr, *mut c_char, *mut u32, *mut u32, *mut u32, *mut u32) -> u32;

#[repr(C)]
struct Track {
    id: i32,
    name: *const c_char,
    next: *mut Track,
}

macro_rules! api {
    ($($f:ident($($arg:ty),*) $(-> $out:ty)?;)+) => {
        struct Api { _library:Library, $($f:unsafe extern "C" fn($($arg),*) $(-> $out)?,)+ }
        impl Api {
            unsafe fn resolve(lib:Library)->Option<Self> {
                let version = lib.get::<unsafe extern "C" fn()->*const c_char>(b"libvlc_get_version").ok()?();
                if version.is_null() || !CStr::from_ptr(version).to_bytes().starts_with(b"3.") {
                    return None;
                }
                Some(Self { $($f:*lib.get(concat!("libvlc_",stringify!($f)).as_bytes()).ok()?,)+ _library:lib })
            }
        }
    }
}
api! {
    new(i32,*const *const c_char)->Ptr;
    release(Ptr);
    media_new_callbacks(Ptr,Option<Open>,Read,Option<Seek>,Option<Close>,Ptr)->Ptr;
    media_new_location(Ptr,*const c_char)->Ptr;
    media_add_option(Ptr,*const c_char);
    media_get_stats(Ptr,*mut i32)->i32;
    media_release(Ptr);
    media_player_new_from_media(Ptr)->Ptr;
    media_player_play(Ptr)->i32;
    media_player_stop(Ptr);
    media_player_release(Ptr);
    media_player_get_time(Ptr)->i64;
    media_player_get_length(Ptr)->i64;
    media_player_set_time(Ptr,i64);
    media_player_get_state(Ptr)->i32;
    media_player_set_pause(Ptr,i32);
    media_player_is_seekable(Ptr)->i32;
    media_player_set_rate(Ptr,f32)->i32;
    video_set_callbacks(Ptr,Lock,Option<unsafe extern "C" fn(Ptr,Ptr,*const Ptr)>,Display,Ptr);
    video_set_format_callbacks(Ptr,Setup,Option<unsafe extern "C" fn(Ptr)>);
    video_get_size(Ptr,u32,*mut u32,*mut u32)->i32;
    video_get_spu_description(Ptr)->*mut Track;
    video_get_spu(Ptr)->i32;
    video_set_spu(Ptr,i32)->i32;
    audio_get_track_description(Ptr)->*mut Track;
    audio_get_track(Ptr)->i32;
    audio_set_track(Ptr,i32)->i32;
    track_description_list_release(*mut Track);
    audio_set_volume(Ptr,i32)->i32;
    audio_set_delay(Ptr,i64)->i32;
}
// libvlc.dll imports libvlccore.dll from the same directory. With a plain
// LoadLibrary call Windows can find VLC but fail to locate its dependencies.
// Scope the search to this load, without changing PATH or the working directory.
#[cfg(windows)]
unsafe fn open_library(p: &std::path::Path) -> Option<Library> {
    use libloading::os::windows::{
        Library as WinLibrary, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
    };
    let report = std::env::args_os()
        .nth(1)
        .is_some_and(|s| s.to_string_lossy().starts_with("--verify-"));
    if !p.is_absolute() || !p.is_file() {
        if report {
            eprintln!("VLC · bibliothèque absente de cet emplacement");
        }
        return None;
    }
    let flags = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32;
    let load = |name| {
        WinLibrary::load_with_flags(p.with_file_name(name), flags)
            .inspect_err(|e| {
                if report {
                    eprintln!("VLC · {name} · {e:?}")
                }
            })
            .ok()
    };
    // Load the core from the selected VLC installation first. libvlc keeps
    // its import alive after the temporary handle is released.
    let _core = load("libvlccore.dll")?;
    let lib = load("libvlc.dll")?;
    if report {
        eprintln!("VLC · moteur chargé");
    }
    Some(lib.into())
}

#[cfg(not(windows))]
unsafe fn open_library(p: &std::path::Path) -> Option<Library> {
    Library::new(p).ok()
}

// Keep only the library and resolved symbols. Decoders, media and audio
// settings belong to a single player, and a failed lookup remains retryable.
static FILE_API: Mutex<Option<Arc<Api>>> = Mutex::new(None);

pub fn local_file(url: &str) -> bool {
    url.strip_prefix("file:///")
        .is_some_and(|path| !path.is_empty() && !path.starts_with('/'))
}

pub(crate) fn cpu_duel() -> bool {
    std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--verify-engines-cpu")
}

fn cpu_options() -> &'static [&'static CStr] {
    &[
        c"--quiet",
        c"--no-video-title-show",
        c"--no-snapshot-preview",
        c"--no-drop-late-frames",
        c"--codec=avcodec,none",
        c"--avcodec-hw=none",
    ]
}

// A short pause between the first two pictures can otherwise make VLC
// discard the next one. Only local files may catch up by presenting it.
// Network streams and live readers keep their existing low-latency policy.
fn playback_options(local: bool) -> (&'static [&'static CStr], Option<&'static CStr>) {
    const OPTIONS: [&CStr; 4] = [
        c"--quiet",
        c"--no-video-title-show",
        c"--no-snapshot-preview",
        c"--no-drop-late-frames",
    ];
    if local {
        (&OPTIONS, None)
    } else {
        (&OPTIONS[..3], Some(c":drop-late-frames"))
    }
}

fn cached<T>(
    slot: &Mutex<Option<Arc<T>>>,
    open: impl FnOnce() -> Result<T, String>,
) -> Result<Arc<T>, String> {
    let mut slot = slot.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(api) = slot.as_ref() {
        return Ok(Arc::clone(api));
    }
    let api = Arc::new(open()?);
    *slot = Some(Arc::clone(&api));
    Ok(api)
}

// The catalogue is ready. Resolve VLC on a worker while the user browses,
// without opening any video, creating a player, or starting audio.
pub fn prepare_local(url: &str) {
    if local_file(url) {
        static PREPARE: std::sync::Once = std::sync::Once::new();
        PREPARE.call_once(|| {
            let _ = std::thread::Builder::new()
                .name("vlc-library".into())
                .spawn(|| {
                    let _ = cached(&FILE_API, Api::open);
                });
        });
    }
}

/// Whether VLC can take over a playback, without starting anything.
pub fn installed() -> bool {
    cached(&FILE_API, Api::open).is_ok()
}

impl Api {
    fn open() -> Result<Self, String> {
        let mut paths: Vec<PathBuf> = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(p) = exe.parent() {
                #[cfg(target_os = "macos")]
                paths.push(p.join("../Frameworks/VLCKit.framework/VLCKit"));
                #[cfg(windows)]
                paths.push(p.join("libvlc.dll"));
                #[cfg(target_os = "linux")]
                paths.push(p.join("../lib/libvlc.so.5"));
            }
        }
        #[cfg(target_os = "macos")]
        paths.extend(
            [
                "/Applications/FluxIPTV.app/Contents/Frameworks/VLCKit.framework/VLCKit",
                "/Applications/VLC.app/Contents/MacOS/lib/libvlc.dylib",
            ]
            .map(PathBuf::from),
        );
        #[cfg(windows)]
        for key in ["ProgramFiles", "ProgramW6432"] {
            if let Some(dir) = std::env::var_os(key) {
                let dll = PathBuf::from(dir)
                    .join("VideoLAN")
                    .join("VLC")
                    .join("libvlc.dll");
                if !paths.contains(&dll) {
                    paths.push(dll);
                }
            }
        }
        #[cfg(target_os = "linux")]
        paths.push(PathBuf::from("libvlc.so.5"));
        paths
            .into_iter()
            .find_map(|p| unsafe { Self::resolve(open_library(&p)?) })
            .ok_or_else(|| {
                "Lecteur indisponible. Installez VLC 3 et relancez Vibe Player.".to_string()
            })
    }
}
/// Slight contrast of the improved picture mode.
pub fn contrast(v: u8) -> u8 {
    ((v as i32 - 128) * 106 / 100 + 128).clamp(0, 255) as u8
}

/// Where to continue a media another engine was playing. Track numbers are
/// the ones libVLC gives in its own lists.
#[derive(Clone, Copy, Default)]
pub struct Start {
    pub ms: u64,
    pub audio: Option<i32>,
    pub sub: Option<i32>,
}
impl Start {
    fn options(&self) -> Vec<CString> {
        let mut options = Vec::new();
        if self.ms > 0 {
            options.push(format!(
                ":start-time={}.{:03}",
                self.ms / 1000,
                self.ms % 1000
            ));
        }
        for (name, id) in [("audio", self.audio), ("sub", self.sub)] {
            options.extend(id.map(|id| format!(":{name}-track-id={id}")));
        }
        options
            .into_iter()
            .filter_map(|option| CString::new(option).ok())
            .collect()
    }
}

#[derive(Clone, Copy)]
#[repr(C, align(32))]
struct Block([u8; 32]);
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pitch: usize,
    bytes: Vec<Block>,
}
impl Picture {
    fn rows(&self) -> impl Iterator<Item = &[u8]> {
        // RV32 on a little-endian host is B,G,R,X. Never sample row padding.
        let pixels = unsafe {
            std::slice::from_raw_parts(self.bytes.as_ptr().cast::<u8>(), self.bytes.len() * 32)
        };
        pixels
            .chunks_exact(self.pitch)
            .take(self.h)
            .map(|row| &row[..self.w * 4])
    }

    /// Convert into egui's final texture storage in a single pass.
    pub fn write(&self, pixels: &mut Vec<eframe::egui::Color32>) {
        use eframe::egui::Color32;
        pixels.clear();
        pixels.reserve_exact(self.w * self.h);
        for row in self.rows() {
            pixels.extend(
                row.chunks_exact(4)
                    .map(|p| Color32::from_rgb(p[2], p[1], p[0])),
            );
        }
    }

    pub fn rgba(&self, out: &mut Vec<u8>, enhance: bool) {
        out.clear();
        out.reserve(self.w * self.h * 4);
        for row in self.rows() {
            for p in row.chunks_exact(4) {
                let adjust = |v: u8| if enhance { contrast(v) } else { v };
                out.extend_from_slice(&[adjust(p[2]), adjust(p[1]), adjust(p[0]), 255])
            }
        }
    }
}
/// Size to request. libVLC proposes the padded one of the decoder, and scales
/// the visible picture to the answer. Asking for the padded size would stretch
/// every 1080p movie to 1088 lines.
fn visible((w, h): (u32, u32), (across, down): (u32, u32)) -> (u32, u32) {
    let padded = |size: u32, inner: u32| inner > 0 && inner <= size && size - inner < 64;
    // Rotated pictures swap the announced sides.
    for size in [(across, down), (down, across)] {
        if padded(w, size.0) && padded(h, size.1) {
            return size;
        }
    }
    // A live programme announces nothing that early.
    (w, if h == 1088 { 1080 } else { h })
}

struct Source(Measure, Ptr);
// SAFETY: libVLC accepts calls from any thread, and the player outlives every
// callback that reads its size.
unsafe impl Send for Source {}

#[derive(Default)]
struct Frames {
    /// Reads the visible size announced for the video track of a player.
    source: Option<Source>,
    width: usize,
    height: usize,
    pitch: usize,
    ready: Option<Box<Picture>>,
    recycled: Option<Box<Picture>>,
    count: u64,
    ctx: Option<eframe::egui::Context>,
}
type Shared = Mutex<Frames>;
unsafe extern "C" fn setup(
    opaque: *mut Ptr,
    chroma: *mut c_char,
    w: *mut u32,
    h: *mut u32,
    pitch: *mut u32,
    lines: *mut u32,
) -> u32 {
    if *w == 0 || *h == 0 || *w > 8192 || *h > 8192 {
        return 0;
    }
    let mut f = (&*((*opaque).cast::<Shared>()))
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut announced = (0, 0);
    if let Some(Source(measure, player)) = f.source {
        measure(player, 0, &mut announced.0, &mut announced.1);
    }
    (*w, *h) = visible((*w, *h), announced);
    std::ptr::copy_nonoverlapping(b"RV32".as_ptr(), chroma.cast::<u8>(), 4);
    *pitch = (*w * 4).next_multiple_of(32);
    *lines = (*h).next_multiple_of(32);
    f.width = *w as usize;
    f.height = *h as usize;
    f.pitch = *pitch as usize;
    1
}
unsafe extern "C" fn lock(opaque: Ptr, planes: *mut Ptr) -> Ptr {
    let mut f = (&*opaque.cast::<Shared>())
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut p = f
        .recycled
        .take()
        .filter(|b| {
            b.pitch == f.pitch && b.bytes.len() == f.pitch * f.height.next_multiple_of(32) / 32
        })
        .unwrap_or_else(|| {
            Box::new(Picture {
                w: f.width,
                h: f.height,
                pitch: f.pitch,
                bytes: vec![Block([0; 32]); f.pitch * f.height.next_multiple_of(32) / 32],
            })
        });
    p.w = f.width;
    p.h = f.height;
    *planes = p.bytes.as_mut_ptr().cast();
    Box::into_raw(p).cast()
}
unsafe extern "C" fn display(opaque: Ptr, picture: Ptr) {
    if picture.is_null() {
        return;
    }
    let mut f = (&*opaque.cast::<Shared>())
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Some(old) = f.ready.replace(Box::from_raw(picture.cast::<Picture>())) {
        f.recycled = Some(old)
    }
    f.count += 1;
    if let Some(ctx) = &f.ctx {
        ctx.request_repaint();
    }
}
pub struct Player {
    api: Arc<Api>,
    instance: Ptr,
    media: Ptr,
    player: Ptr,
    frames: Arc<Shared>,
    reader: Option<Arc<crate::live::Reader>>,
}
impl Player {
    pub fn open(
        url: &str,
        cache: u32,
        ctx: Option<eframe::egui::Context>,
        volume: u32,
    ) -> Result<Self, String> {
        Self::resume(url, cache, ctx, volume, &Start::default())
    }
    pub fn resume(
        url: &str,
        cache: u32,
        ctx: Option<eframe::egui::Context>,
        volume: u32,
        start: &Start,
    ) -> Result<Self, String> {
        Self::create(url, cache, ctx, volume, None, start)
    }
    pub fn buffered(
        ctx: &eframe::egui::Context,
        volume: u32,
        reader: Arc<crate::live::Reader>,
    ) -> Result<Self, String> {
        Self::rejoin(Some(ctx.clone()), volume, reader, &Start::default())
    }
    /// The reader already starts at the right place.
    pub fn rejoin(
        ctx: Option<eframe::egui::Context>,
        volume: u32,
        reader: Arc<crate::live::Reader>,
        start: &Start,
    ) -> Result<Self, String> {
        let start = Start { ms: 0, ..*start };
        Self::create("", 500, ctx, volume, Some(reader), &start)
    }
    fn create(
        url: &str,
        cache: u32,
        ctx: Option<eframe::egui::Context>,
        volume: u32,
        reader: Option<Arc<crate::live::Reader>>,
        start: &Start,
    ) -> Result<Self, String> {
        let local = local_file(url);
        let url = CString::new(url).map_err(|_| "Adresse incorrecte")?;
        let api = if local {
            cached(&FILE_API, Api::open)?
        } else {
            Arc::new(Api::open()?)
        };
        let (options, media_option) = playback_options(local);
        let options = if local && cpu_duel() {
            cpu_options()
        } else {
            options
        };
        let args: Vec<_> = options.iter().map(|arg| arg.as_ptr()).collect();
        unsafe {
            let instance = (api.new)(args.len() as i32, args.as_ptr());
            if instance.is_null() {
                return Err("VLC n’a pas pu démarrer.".into());
            }
            let media = if let Some(source) = &reader {
                (api.media_new_callbacks)(
                    instance,
                    None,
                    crate::live::read,
                    None,
                    None,
                    Arc::as_ptr(source).cast_mut().cast(),
                )
            } else {
                (api.media_new_location)(instance, url.as_ptr())
            };
            if media.is_null() {
                (api.release)(instance);
                return Err("Adresse illisible.".into());
            }
            let cache =
                CString::new(format!(":network-caching={}", cache.clamp(500, 12000))).unwrap();
            (api.media_add_option)(media, cache.as_ptr());
            if let Some(option) = media_option {
                (api.media_add_option)(media, option.as_ptr());
            }
            if reader.is_some() {
                (api.media_add_option)(media, c":demux=ts".as_ptr());
                (api.media_add_option)(media, c":file-caching=300".as_ptr());
            }
            for option in start.options() {
                (api.media_add_option)(media, option.as_ptr());
            }
            let player = (api.media_player_new_from_media)(media);
            if player.is_null() {
                (api.media_release)(media);
                (api.release)(instance);
                return Err("Décodage indisponible.".into());
            }
            let frames = Arc::new(Mutex::new(Frames {
                source: Some(Source(api.video_get_size, player)),
                ctx,
                ..Default::default()
            }));
            (api.video_set_callbacks)(
                player,
                lock,
                None,
                display,
                Arc::as_ptr(&frames).cast_mut().cast(),
            );
            (api.video_set_format_callbacks)(player, setup, None);
            let result = Self {
                api,
                instance,
                media,
                player,
                frames,
                reader,
            };
            result.sound(volume, 0);
            if (result.api.media_player_play)(player) < 0 {
                return Err("Lecture impossible.".into());
            }
            Ok(result)
        }
    }
    pub fn picture(&self) -> Option<Box<Picture>> {
        let mut frame = self.frames.lock().ok()?.ready.take()?;
        let (mut width, mut height) = (0, 0);
        // The size of a live programme can still include padding.
        if unsafe { (self.api.video_get_size)(self.player, 0, &mut width, &mut height) } == 0
            && width > 0
            && height > 0
            && width as usize <= frame.w
            && height as usize <= frame.h
        {
            frame.w = width as usize;
            frame.h = height as usize;
        }
        Some(frame)
    }
    pub fn recycle(&self, p: Box<Picture>) {
        self.frames.lock().unwrap().recycled = Some(p)
    }
    pub fn stop(&self) {
        if let Some(reader) = &self.reader {
            reader.cancel();
        }
        unsafe {
            (self.api.media_player_stop)(self.player);
        }
    }
    pub fn state(&self) -> i32 {
        unsafe { (self.api.media_player_get_state)(self.player) }
    }
    pub fn position(&self) -> u64 {
        unsafe { (self.api.media_player_get_time)(self.player).max(0) as u64 }
    }
    pub fn duration(&self) -> u64 {
        unsafe { (self.api.media_player_get_length)(self.player).max(0) as u64 }
    }
    pub fn seekable(&self) -> bool {
        unsafe { (self.api.media_player_is_seekable)(self.player) != 0 }
    }
    pub fn seek(&self, ms: u64) {
        if self.seekable() {
            unsafe { (self.api.media_player_set_time)(self.player, ms as i64) }
        }
    }
    pub fn pause(&self, pause: bool) {
        unsafe { (self.api.media_player_set_pause)(self.player, pause as i32) }
    }
    pub fn rate(&self, rate: f32) -> bool {
        unsafe { (self.api.media_player_set_rate)(self.player, rate) == 0 }
    }
    pub fn sound(&self, volume: u32, delay: i32) {
        unsafe {
            (self.api.audio_set_volume)(self.player, volume.min(100) as i32);
            (self.api.audio_set_delay)(self.player, i64::from(delay) * 1000);
        }
    }
    pub fn stats(&self) -> (u64, u64, u64) {
        // libvlc_media_stats_t in 3.x consists of 15 consecutive 32-bit values.
        let mut counts = [0i32; 15];
        unsafe {
            (self.api.media_get_stats)(self.media, counts.as_mut_ptr());
        }
        (
            self.frames.lock().unwrap().count,
            counts[10].max(0) as u64,
            counts[9].max(0) as u64,
        )
    }
    pub fn tracks(&self, sub: bool) -> Vec<(i32, String, bool)> {
        unsafe {
            let (list, chosen) = if sub {
                (self.api.video_get_spu_description, self.api.video_get_spu)
            } else {
                (
                    self.api.audio_get_track_description,
                    self.api.audio_get_track,
                )
            };
            let head = list(self.player);
            let current = chosen(self.player);
            let mut cursor = head;
            let mut result = vec![];
            while let Some(t) = cursor.as_ref() {
                let name = if t.id < 0 {
                    "Désactiver".into()
                } else if t.name.is_null() {
                    format!("Piste {}", t.id)
                } else {
                    CStr::from_ptr(t.name).to_string_lossy().into_owned()
                };
                result.push((t.id, name, t.id == current));
                cursor = t.next;
            }
            if !head.is_null() {
                (self.api.track_description_list_release)(head)
            }
            result
        }
    }
    pub fn select(&self, sub: bool, id: i32) -> bool {
        unsafe {
            let set = if sub {
                self.api.video_set_spu
            } else {
                self.api.audio_set_track
            };
            set(self.player, id) == 0
        }
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.stop();
        unsafe {
            (self.api.media_player_release)(self.player);
            (self.api.media_release)(self.media);
            (self.api.release)(self.instance);
        }
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;
    #[test]
    fn cpu_duel_uses_software_without_changing_normal_playback() {
        let options = cpu_options();
        let normal = playback_options(true).0;
        assert!(options.starts_with(normal));
        assert_eq!(
            &options[normal.len()..],
            &[c"--codec=avcodec,none", c"--avcodec-hw=none"]
        );
        assert!(!cpu_duel());
    }

    #[test]
    fn only_local_paths_prime_the_library() {
        for url in ["file:///tmp/Film%20%231.mp4", "file:///C:/Films/Film.mkv"] {
            assert!(local_file(url));
        }
        for url in [
            "",
            "file:///",
            "file://nas/video.mp4",
            "file:////nas/video.mp4",
            "https://nas/video.mp4",
            "dock-demo://transport",
        ] {
            assert!(!local_file(url));
        }
    }

    #[test]
    fn local_episodes_keep_late_frames_without_changing_live_or_network_playback() {
        let (args, media) = playback_options(local_file("file:///C:/Films/Episode.mp4"));
        assert_eq!(args.last(), Some(&c"--no-drop-late-frames"));
        assert!(media.is_none());
        for url in [
            "",
            "file://nas/film.mp4",
            "https://host/film.mkv",
            "http://host/tv.ts",
        ] {
            let (network, media) = playback_options(local_file(url));
            assert_eq!(
                network,
                [
                    c"--quiet",
                    c"--no-video-title-show",
                    c"--no-snapshot-preview"
                ]
            );
            assert_eq!(media, Some(c":drop-late-frames"));
        }
    }

    #[test]
    fn requested_size_is_the_visible_one() {
        assert_eq!(visible((160, 96), (160, 90)), (160, 90));
        assert_eq!(visible((1920, 1088), (1920, 1080)), (1920, 1080));
        assert_eq!(visible((1088, 1920), (1920, 1080)), (1080, 1920));
        assert_eq!(visible((1920, 1088), (0, 0)), (1920, 1080));
        assert_eq!(visible((720, 576), (0, 0)), (720, 576));
        // The announcement of another picture is not a padding.
        assert_eq!(visible((1280, 720), (640, 360)), (1280, 720));
        assert_eq!(visible((640, 368), (1920, 1080)), (640, 368));
    }

    #[test]
    fn a_resumed_media_names_its_place_and_tracks() {
        assert!(Start::default().options().is_empty());
        let start = Start {
            ms: 3_600_042,
            audio: Some(2),
            sub: Some(4),
        };
        assert_eq!(
            start.options(),
            [
                c":start-time=3600.042".to_owned(),
                c":audio-track-id=2".to_owned(),
                c":sub-track-id=4".to_owned()
            ]
        );
    }

    #[test]
    fn library_lookup_retries_failures_and_reuses_one_success() {
        let slot = Mutex::new(None);
        assert!(cached(&slot, || Err("missing".into())).is_err());
        let loaded = cached(&slot, || Ok(42)).unwrap();
        let other = cached(&slot, || panic!("duplicate load")).unwrap();
        assert!(Arc::ptr_eq(&loaded, &other));
    }

    #[test]
    fn direct_texture_matches_rgb_conversion_without_padding_or_alpha() {
        let mut bytes = vec![Block([0xa5; 32]); 32];
        bytes[0].0[..8].copy_from_slice(&[0x01, 0x24, 0xfa, 0, 0x14, 0x03, 0x80, 0x11]);
        bytes[1].0[..8].copy_from_slice(&[0x80, 0x00, 0x12, 4, 0, 0xff, 0x23, 0xff]);
        let frame = Picture {
            w: 2,
            h: 2,
            pitch: 32,
            bytes,
        };
        let mut old = Vec::new();
        frame.rgba(&mut old, false);
        let mut pixels = Vec::new();
        for _ in 0..2 {
            frame.write(&mut pixels);
            assert_eq!(pixels[0].to_array(), [0xfa, 0x24, 1, 255]);
            let expected = eframe::egui::ColorImage::from_rgba_premultiplied([2, 2], &old);
            assert!(pixels == expected.pixels);
        }
    }
}
