use super::transport_input::Transport;
use crate::apple::*;
use dock_core::{Item, Kind};
use dock_playback::{Action, Sample, Watch};
use dock_tv::{
    live::{Range, Window},
    quality::{
        compatible_duration, resume_decision, Decoder, FilterGuard, OpeningPicture, Picture,
        PictureWatch, Profile, ResumeDecision, SeekIntent,
    },
    track_language,
    track_memory::{Choice, Memory, Plan, Track},
    Options, Stall,
};
use std::time::Instant;

mod cadence;
mod margin;
mod opening;
mod refresh;
mod render;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(super) struct Time {
    value: i64,
    scale: i32,
    flags: u32,
    epoch: i64,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Span {
    start: Time,
    duration: Time,
}
impl Time {
    pub(super) fn seconds(self) -> f64 {
        if self.flags & 1 == 1 && self.scale > 0 {
            self.value as f64 / self.scale as f64
        } else {
            0.
        }
    }
    pub(super) fn at(seconds: f64) -> Self {
        Self {
            value: (seconds * 1000.).round() as i64,
            scale: 1000,
            flags: 1,
            epoch: 0,
        }
    }
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(obj: Obj);
}

// Public VLCMediaStats from VLCKit 4. Scalar order matters for the arm64 ABI.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Stats {
    read: u64,
    input: f32,
    bytes: u64,
    rate: f32,
    corrupt: u64,
    discontinuous: u64,
    video: u64,
    decoded_audio: u64,
    shown: u64,
    late: u64,
    lost: u64,
    audio: u64,
    lost_audio: u64,
}

pub fn duration(seconds: u64) -> String {
    if seconds >= 3600 {
        format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    } else {
        format!("{}:{:02}", seconds / 60, seconds % 60)
    }
}
pub fn prefer_vlc(url: &str, mode: usize) -> bool {
    let ext = url
        .split('?')
        .next()
        .unwrap_or("")
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    mode == 2 || mode == 0 && matches!(ext.as_str(), "mkv" | "avi" | "ts" | "webm" | "wmv" | "mpg")
}

pub struct Player {
    pub id: String,
    pub vlc: bool,
    pub ready: bool,
    pub position: f64,
    pub length: f64,
    pub paused: bool,
    pub tracks: [String; 2],
    requested: Plan,
    initialised: [bool; 2],
    pub(super) skip: u32,
    timeout: u32,
    stall: u32,
    monitor: Stall,
    live_opening: dock_tv::quality::LiveOpening,
    live_picture: dock_tv::quality::LivePicture,
    live_input: dock_tv::quality::LiveInput,
    retried_transport: bool,
    pub tray: Obj,
    hud_keys: Vec<Obj>,
    pub live_panel: Obj,
    live_layer: Obj,
    pub corrections: u32,
    pub shown: u64,
    pub lost: u64,
    pub started: Instant,
    pub last_save: Instant,
    decoder: Obj,
    modal: Obj,
    output: Obj,
    overlay: Obj,
    overlay_until: u64,
    live: bool,
    transport: Option<Transport>,
    resume: f64,
    resume_sent: bool,
    resume_retried: bool,
    resume_paused: bool,
    requested_seek: SeekIntent,
    vlc_clock: dock_tv::quality::VlcClock,
    resume_mask: Obj,
    seek_clock: u64,
    seek_frames: u64,
    opening: OpeningPicture,
    reference_length: Option<f64>,
    hd: bool,
    watch: Watch,
    pictures: PictureWatch,
    pub window: Window,
    unlimited: bool,
    #[cfg(target_abi = "sim")]
    probe: Option<super::media_probe::Probe>,
    next_native_seek: u64,
    delay_us: isize,
    filter_guard: Option<FilterGuard>,
    filter_pending: bool,
    native_filter: crate::enhancement::Native,
    pub filter_suspended: bool,
    decode_guard: Option<FilterGuard>,
    pending_surface: Option<Obj>,
    cadence: Option<cadence::Cadence>,
    movie_50: bool,
    rendering: render::Output,
    primed_audio: bool,
    pub software: bool,
}

pub enum Status {
    Software,
    Active,
    Closed,
    Ended,
    Failed,
}

pub struct Start<'a> {
    pub app_age: std::time::Duration,
    pub id: String,
    pub vlc: bool,
    pub settings: &'a Options,
    pub requested: Plan,
    pub resume: f64,
    pub reference_length: Option<f64>,
    pub resume_paused: bool,
    pub profile: Profile,
    pub preview: Option<Preview>,
}

fn vlc_time(time: Obj, duration_ms: u64) -> Option<u64> {
    let value = o!(time, "value");
    if value.is_null() {
        return None;
    }
    dock_tv::quality::vlc_millis(send!(value,"longLongValue";i64), duration_ms)
}

// Inspect only the existing display-mode preparse. Unknown formats,
// additional tracks and subtitle attachments stay on VLC's default path.
fn movie_track_50(media: Obj) -> bool {
    if send!(media,"parsedStatus";u32) != 6 {
        return false;
    }
    let tracks = o!(media, "videoTracks");
    if send!(tracks,"count";usize) != 1
        || send!(o!(media,"audioTracks"),"count";usize) != 1
        || send!(o!(media,"textTracks"),"count";usize) != 0
        || send!(o!(media,"slaves"),"count";usize) != 0
    {
        return false;
    }
    let track = o!(tracks, "firstObject");
    let video = o!(track, "video");
    send!(track,"codec";u32).to_le_bytes() == *b"h264"
        && dock_tv::quality::movie_format_50(
            send!(video,"width";u32),
            send!(video,"height";u32),
            send!(video,"frameRate";u32),
            send!(video,"frameRateDenominator";u32),
        )
}

impl Player {
    pub fn preparing_movie(&self) -> bool {
        self.movie_50 && self.pending_surface.is_some()
    }

    pub fn start(root: Obj, item: &Item, request: Start<'_>) -> Option<Self> {
        let Start {
            app_age,
            id,
            vlc,
            settings,
            requested,
            resume,
            reference_length,
            resume_paused,
            profile,
            preview,
        } = request;
        let hd = profile.monitor_hd;
        let url = if item.url == "demo" {
            resource("mire", "mp4")
        } else {
            if !item.url.starts_with("https://") && !item.url.starts_with("http://") {
                return None;
            }
            o!(class("NSURL"),"URLWithString:",Obj=>string(&item.url))
        };
        #[cfg(target_abi = "sim")]
        let url = if crate::arg("--test-sound") {
            resource("test-dual", "mov")
        } else if crate::arg("--test-theatre") {
            resource("test-theatre", "mov")
        } else if crate::arg("--test-sync") {
            resource("test-sync", "mov")
        } else if crate::arg("--test-scenes") || crate::arg("--test-film") {
            resource("test-scenes", "mov")
        } else {
            url
        };
        if url.is_null() || vlc && class("VLCMediaPlayer").is_null() {
            return None;
        }
        let live = item.kind == Kind::Live;
        let mut transport = None;
        let existing = preview.and_then(|mut v| {
            let existing_transport = v.transport.take();
            let pair = v.promote(item, vlc)?;
            transport = existing_transport;
            Some(pair)
        });
        if vlc && live && existing.is_none() {
            transport = Transport::start(&item.url, url, settings);
        }
        let modal = o!(
            class(if vlc || live {
                "DockCinema"
            } else {
                "AVPlayerViewController"
            }),
            "new"
        );
        v!(modal,"setModalPresentationStyle:",isize=>0);
        let movie_candidate = vlc
            && settings.hardware
            && settings.display_match
            && item.kind == Kind::Movie
            && resume == 0.
            && !resume_paused
            && reference_length.is_none()
            && profile.audio_delay_us == 0
            && !profile.vivid
            && rust_string(o!(url, "pathExtension")).eq_ignore_ascii_case("mp4");
        let local_movie = movie_candidate
            && send!(url,"isFileURL";bool)
            && send!(o!(o!(o!(root,"view"),"window"),"screen"),"maximumFramesPerSecond";isize)
                == 50;
        let mut live_layer = NIL;
        let mut output = NIL;
        let mut overlay = NIL;
        let mut pending_surface = None;
        let mut primed_audio = false;
        let decoder = if vlc {
            let video = o!(modal, "view");
            let frame = send!(video,"bounds";Rect);
            let cold_hd = existing.is_none()
                && live
                && hd
                && settings.hardware
                && transport.is_some()
                && app_age < dock_tv::quality::COLD_LAUNCH;
            // A warm hardware reconnect can also replay the first AVC
            // still. Give it the guarded layer without the cold-start wait.
            let warm_live = existing.is_none()
                && live
                && hd
                && settings.hardware
                && transport.is_some()
                && app_age >= dock_tv::quality::COLD_LAUNCH;
            let host = if cold_hd || warm_live {
                opening::surface(video, frame)
            } else {
                view(video, "UIView", frame)
            };
            v!(video,"setBackgroundColor:",Obj=>color(0));
            let decoder = if let Some((decoder, drawable)) = existing {
                v!(host,"addSubview:",Obj=>drawable);
                v!(drawable,"setFrame:",Rect=>frame);
                v!(drawable,"setAutoresizingMask:",usize=>2 | 16);
                v!(drawable, "release");
                v!(o!(decoder,"audio"),"setMuted:",bool=>false);
                decoder
            } else {
                // The TS reader, not the age of the app, determines whether
                // we need a clock probe. A populated library routinely takes
                // longer than the cold launch budget to become interactive.
                let prepare_live = live
                    && transport.is_some()
                    && dock_tv::quality::prepare_live_transport(hd, settings.hardware);
                if live && crate::arg("--trace-live") {
                    eprintln!(
                        "DP PROBE age={} prep={} cache={}",
                        app_age.as_millis(),
                        prepare_live as u8,
                        settings.cache
                    );
                }
                let wait_hd = cold_hd && {
                    let screen = o!(o!(o!(root, "view"), "window"), "screen");
                    send!(screen,"maximumFramesPerSecond";isize) == 50
                };
                if local_movie
                    || prepare_live
                    || wait_hd
                    || dock_tv::quality::defer_vlc_start(hd, live, settings.hardware)
                {
                    // The modal owns this view until the player is dropped.
                    v!(host,"setAutoresizingMask:",usize=>2 | 16);
                    pending_surface = Some(host);
                    primed_audio = !local_movie
                        && dock_tv::quality::prime_audio_at_decoder_start(
                            hd,
                            live,
                            settings.hardware,
                            resume,
                        )
                        && prime_audio_at_start();
                }
                if local_movie {
                    local_decoder(url, settings, hd)
                } else {
                    vlc_decoder(
                        pending_surface.is_none().then_some(host),
                        url,
                        settings,
                        hd,
                        live,
                        resume,
                        &mut transport,
                    )
                }
            };
            overlay = label(
                video,
                rect(80., frame.h - 175., frame.w - 160., 95.),
                "  Ouverture de la vidéo…",
                28.,
                0.2,
                0xffffff,
            );
            v!(overlay,"setBackgroundColor:",Obj=>o!(color(0x0d1524),"colorWithAlphaComponent:",f64=>0.88));
            v!(overlay,"setTextAlignment:",isize=>1);
            decoder
        } else {
            let media = if let Some((decoder, _)) = existing {
                o!(decoder, "currentItem")
            } else {
                o!(class("AVPlayerItem"),"playerItemWithURL:",Obj=>url)
            };
            #[cfg(target_abi = "sim")]
            let media = if crate::arg("--test-window") {
                super::media_probe::repeat(url)
            } else {
                media
            };
            v!(media,"setPreferredForwardBufferDuration:",f64=>settings.cache as f64/1000.);
            v!(media,"setPreferredPeakBitRate:",f64=>settings.bitrate as f64*1_000_000.);
            if (hd || resume > 0.) && !live {
                output = o!(o!(class("AVPlayerItemVideoOutput"),"alloc"),"initWithPixelBufferAttributes:",Obj=>NIL);
                v!(media,"addOutput:",Obj=>output);
            }
            let decoder = if let Some((decoder, _)) = existing {
                v!(decoder,"setMuted:",bool=>false);
                v!(decoder,"setVolume:",f32=>1.);
                decoder
            } else {
                o!(o!(class("AVPlayer"),"alloc"),"initWithPlayerItem:",Obj=>media)
            };
            v!(decoder,"setAutomaticallyWaitsToMinimizeStalling:",bool=>settings.native_wait);
            if live {
                let host = o!(modal, "view");
                v!(host,"setBackgroundColor:",Obj=>color(0));
                live_layer = if let Some((_, layer)) = existing {
                    layer
                } else {
                    o!(class("AVPlayerLayer"),"playerLayerWithPlayer:",Obj=>decoder)
                };
                v!(live_layer,"setFrame:",Rect=>send!(host,"bounds";Rect));
                v!(o!(host,"layer"),"addSublayer:",Obj=>live_layer);
                if existing.is_some() {
                    v!(live_layer,"setZPosition:",f64=>0.);
                    v!(live_layer, "release");
                }
            } else {
                v!(modal,"setPlayer:",Obj=>decoder);
                if send!(modal,"respondsToSelector:",Obj=>sel("setAppliesPreferredDisplayCriteriaAutomatically:\0");bool)
                {
                    v!(modal,"setAppliesPreferredDisplayCriteriaAutomatically:",bool=>settings.display_match);
                }
            }
            decoder
        };
        let live_panel = if live {
            let pane = panel(
                o!(modal, "view"),
                rect(70., 84., 620., 933.),
                0x0d111a,
                0.84,
                33.,
            );
            stroke(pane, 0xffffff, 0.19, 1.3);
            v!(pane,"setHidden:",bool=>true);
            pane
        } else {
            NIL
        };
        let host = o!(modal, "view");
        let hold = gesture(
            host,
            root,
            "cinemaHold:\0",
            "UILongPressGestureRecognizer",
            6,
        );
        // The tray is intentionally non-interactive. Listen on the presented
        // controller for both touch movement and physical clickpad arrows.
        // DockCinema already handles Select, Menu and Play in pressesBegan.
        let pan = gesture(host, root, "cinemaPan:\0", "UIPanGestureRecognizer", -1);
        let indirect = o!(class("NSNumber"),"numberWithInteger:",isize=>1); // UITouchTypeIndirect
        v!(pan,"setAllowedTouchTypes:",Obj=>o!(class("NSArray"),"arrayWithObject:",Obj=>indirect));
        v!(pan,"setAllowedPressTypes:",Obj=>o!(class("NSArray"),"array"));
        v!(pan,"setEnabled:",bool=>false);
        let mut hud_keys = vec![pan];
        let last = if vlc || live { 3 } else { 6 };
        for key in 0..=last {
            let tap = gesture(host, root, "cinemaTap:\0", "UITapGestureRecognizer", key);
            v!(tap,"setName:",Obj=>string(&key.to_string()));
            // A recognized arrow must not also reach DockCinema's raw handler.
            v!(tap,"setDelaysTouchesBegan:",bool=>true);
            if key == 6 {
                v!(tap,"requireGestureRecognizerToFail:",Obj=>hold);
            }
            v!(tap,"setEnabled:",bool=>false);
            hud_keys.push(tap);
        }
        let resume_mask = if resume > 0. && !live {
            let content = if vlc {
                host
            } else {
                o!(modal, "contentOverlayView")
            };
            let layer = panel(
                if content.is_null() { host } else { content },
                send!(host,"bounds";Rect),
                0x06080d,
                1.,
                0.,
            );
            v!(o!(layer,"layer"),"setZPosition:",f64=>100.);
            let message = format!("Reprise à {}", duration(resume as u64));
            center(label(
                layer,
                rect(120., 480., 1680., 120.),
                &message,
                36.,
                0.4,
                0xeaf0ff,
            ));
            v!(if vlc{o!(decoder,"audio")}else{decoder},"setMuted:",bool=>true);
            layer
        } else {
            NIL
        };
        let cadence =
            if !live && pending_surface.is_some() && settings.display_match && resume == 0. {
                cadence::Cadence::begin(root, decoder, url, movie_candidate && (hd || local_movie))
            } else {
                None
            };
        // Let VLC inspect the local file while tvOS prepares the audio route.
        if local_movie && pending_surface.is_some() {
            primed_audio = prime_audio_at_start();
        }
        let tray = view(host, "UIView", send!(host,"bounds";Rect));
        v!(tray,"setUserInteractionEnabled:",bool=>false);
        v!(tray,"setHidden:",bool=>true);
        v!(root,"presentViewController:animated:completion:",Obj=>modal,bool=>false,Obj=>NIL);
        #[cfg(target_abi = "sim")]
        let probe =
            (crate::arg("--test-sync") && !vlc).then(|| super::media_probe::Probe::new(decoder));
        if existing.is_none() && pending_surface.is_none() {
            if !vlc && !live && resume > 0. && reference_length.is_none() {
                let zero = Time::at(0.);
                v!(decoder,"seekToTime:toleranceBefore:toleranceAfter:",Time=>Time::at(resume),Time=>zero,Time=>zero);
            }
            #[cfg(target_abi = "sim")]
            if crate::arg("--test-sound") || crate::arg("--test-sync") && !vlc {
                if vlc {
                    v!(o!(decoder,"audio"),"setMuted:",bool=>true);
                } else {
                    v!(decoder,"setVolume:",f32=>0.);
                    v!(decoder,"setMuted:",bool=>true);
                }
            }
            v!(decoder, "play");
        }
        Some(Self {
            id,
            vlc,
            tray,
            hud_keys,
            live_panel,
            live_layer,
            paused: false,
            skip: settings.skip,
            timeout: settings.timeout,
            stall: settings.stall,
            monitor: Default::default(),
            live_opening: Default::default(),
            live_picture: Default::default(),
            live_input: Default::default(),
            retried_transport: false,
            tracks: Default::default(),
            requested,
            initialised: [false; 2],
            decoder,
            modal,
            output,
            overlay,
            hd,
            live,
            transport,
            resume,
            resume_sent: !vlc && resume > 0. && reference_length.is_none(),
            resume_retried: false,
            resume_paused,
            requested_seek: Default::default(),
            vlc_clock: Default::default(),
            resume_mask,
            seek_clock: 0,
            seek_frames: 0,
            opening: OpeningPicture::default(),
            reference_length,
            position: 0.,
            length: 0.,
            ready: false,
            started: Instant::now(),
            last_save: Instant::now(),
            corrections: 0,
            shown: 0,
            lost: 0,
            overlay_until: 6500,
            watch: Watch::default(),
            pictures: PictureWatch::default(),
            window: Window::default(),
            unlimited: settings.unlimited_live,
            #[cfg(target_abi = "sim")]
            probe,
            next_native_seek: 4000,
            delay_us: profile.audio_delay_us,
            filter_guard: None,
            filter_pending: profile.vivid && !live,
            native_filter: Default::default(),
            filter_suspended: false,
            software: vlc && !settings.hardware,
            pending_surface,
            movie_50: movie_candidate && (hd || local_movie) && cadence.is_some(),
            cadence,
            rendering: Default::default(),
            primed_audio,
            decode_guard: (vlc && settings.hardware && !live && settings.reconnect_vod)
                .then(FilterGuard::default),
        })
    }

    fn interrupted(&mut self, now: u64) {
        self.vlc_clock.reset();
        self.rendering.interrupt();
        self.live_picture = Default::default();
        self.live_input = Default::default();
        if let Some(g) = self.filter_guard.as_mut() {
            g.interrupt();
        }
        if let Some(g) = self.decode_guard.as_mut() {
            g.interrupt();
        }
        self.watch.interrupt(now);
        self.pictures.interrupt();
    }

    pub fn rendering_summary(&self) -> String {
        self.rendering.summary()
    }

    fn elapsed(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    fn seek(&mut self, sec: f64) {
        if self.live || self.length <= 0. {
            return;
        }
        let at = sec.clamp(0., self.length);
        if self.vlc {
            if !send!(self.decoder,"isSeekable";bool) {
                return;
            }
            let time = o!(class("VLCTime"),"timeWithInt:",i32=>(at*1000.) as i32);
            v!(self.decoder,"setTime:",Obj=>time);
        } else {
            let zero = Time::at(0.);
            v!(self.decoder,"seekToTime:toleranceBefore:toleranceAfter:",Time=>Time::at(at),Time=>zero,Time=>zero);
        }
        self.did_seek(at);
    }

    fn did_seek(&mut self, at: f64) {
        let now = self.elapsed();
        self.interrupted(now);
        self.requested_seek.requested(at, now);
        self.next_native_seek = now + 4000;
        self.overlay_until = now + 3000;
    }

    pub fn command(&mut self, press: isize) {
        match press {
            5 => self.dismiss(),
            4 if self.vlc && self.ready && !self.live && send!(self.decoder,"isSeekable";bool) => {
                self.sync();
            }
            4 | 6 if self.pending_surface.is_some() => self.paused = !self.paused,
            4 | 6 => {
                self.interrupted(self.elapsed());
                if self.paused {
                    v!(self.decoder, "play")
                } else {
                    v!(self.decoder, "pause")
                }
            }
            2 => self.seek(self.current_position() - self.skip as f64),
            3 => self.seek(self.current_position() + self.skip as f64),
            0 | 1 => self.cycle_track(press as usize),
            _ => {}
        }
        self.overlay_until = self.elapsed() + 3500;
    }

    fn frame_time(&self, time: Time) -> Option<f64> {
        if self.output.is_null()
            || !send!(self.output,"hasNewPixelBufferForItemTime:",Time=>time;bool)
        {
            return None;
        }
        let mut stamp = Time::default();
        let buffer = o!(self.output,"copyPixelBufferForItemTime:itemTimeForDisplay:",Time=>time,*mut Time=>&mut stamp);
        if buffer.is_null() {
            return None;
        }
        unsafe { CFRelease(buffer) };
        // CMTime valid, excluding infinities and indefinite time.
        (stamp.scale > 0 && stamp.flags & 0x1d == 1).then(|| stamp.seconds())
    }

    pub fn tick(
        &mut self,
        root: Obj,
        app_age: std::time::Duration,
        can_switch_live: bool,
    ) -> Status {
        if o!(root, "presentedViewController") != self.modal {
            return Status::Closed;
        }
        let now = self.elapsed();
        let previous_shown = self.shown;
        if let Some(host) = self.pending_surface {
            if send!(self.modal,"isBeingDismissed";bool) {
                return Status::Active;
            }
            if self.cadence.as_mut().is_some_and(cadence::Cadence::waiting) || self.paused {
                return Status::Active;
            }
            // Start the 4K HEVC probe before the surface is ready. Keep
            // collecting AVC until attachment, without delaying playback.
            if !self.hd
                && app_age + std::time::Duration::from_millis(450) >= dock_tv::quality::COLD_LAUNCH
            {
                if let Some(t) = &mut self.transport {
                    if !t.avc() {
                        t.start_reader();
                    }
                }
            }
            // As in the original player, attach VLC to a fresh drawable only
            // once UIKit has put the host on screen and laid it out.
            let bounds = send!(host,"bounds";Rect);
            let attached = !o!(host, "window").is_null();
            let matched = self.movie_50
                && self.delay_us == 0
                && self
                    .cadence
                    .as_ref()
                    .is_some_and(cadence::Cadence::matched_movie)
                && send!(o!(o!(host,"window"),"screen"),"maximumFramesPerSecond";isize) == 50;
            let ready = if matched {
                dock_tv::quality::movie_surface_ready(app_age, attached, bounds.w, bounds.h)
            } else {
                dock_tv::quality::vlc_surface_ready(app_age, attached, bounds.w, bounds.h)
            };
            if ready {
                if self
                    .transport
                    .as_mut()
                    .is_some_and(|t| !t.prepare_reader(self.decoder))
                {
                    return Status::Active;
                }
                if self.movie_50 {
                    self.movie_50 = self.delay_us == 0 && movie_track_50(o!(self.decoder, "media"));
                }
                // On HD the live opening surface already belongs to the modal.
                // Keep downloading on the same connection while UIKit attaches it.
                let output = if self.hd && self.live {
                    host
                } else if self.movie_50 || self.live && self.transport.is_some() && !self.software {
                    opening::surface(host, bounds)
                } else {
                    view(host, "UIView", bounds)
                };
                v!(output,"setAutoresizingMask:",usize=>2 | 16);
                if matched && self.movie_50 {
                    self.rendering.prime_refresh();
                    opening::bind_matched_movie(self.decoder, host, output);
                } else {
                    v!(self.decoder,"setDrawable:",Obj=>output);
                }
                self.pending_surface = None;
                self.started = Instant::now();
                v!(self.decoder, "play");
            } else if now >= u64::from(self.timeout.clamp(5, 90)) * 1000 {
                return Status::Failed;
            }
            return Status::Active;
        }
        if self.vlc {
            let state = send!(self.decoder,"state";isize);
            if self.paused != (state == 3) {
                self.vlc_clock.reset();
            }
            self.paused = state == 3;
            if (state == 6 || state == 4 || !self.ready && now >= u64::from(self.timeout) * 1000)
                && self.transport.is_some()
                // A failed TS reader can reconnect even before the first
                // 30 seconds required for seeking have accumulated.
                && !crate::arg("--test-transport")
            {
                return self.direct_live();
            }
            if state == 6 || state == 4 && !self.ready && now > 1500 {
                return Status::Failed;
            }
            if self.ready && state == 4 {
                return if self.live || (self.length > 0. && self.position + 3. < self.length) {
                    Status::Failed
                } else {
                    Status::Ended
                };
            }
            let media = o!(self.decoder, "media");
            if media.is_null() {
                return Status::Failed;
            }
            let stats = send!(media,"statistics";Stats);
            if crate::arg("--test-video") {
                eprintln!(
                    "COMPTEUR t={now} decoded={} shown={} late={} lost={} audio={}",
                    stats.video, stats.shown, stats.late, stats.lost, stats.audio
                );
            }
            let losses_changed = self.lost != stats.lost;
            self.shown = stats.shown;
            self.lost = stats.lost;
            let total = vlc_time(o!(media, "length"), 0).unwrap_or(0);
            let clock = vlc_time(o!(self.decoder, "time"), if self.live { 0 } else { total });
            // Keep checking readiness and timeouts, but never seek from an invalid clock.
            let ms = clock.unwrap_or((self.position * 1000.) as u64);
            let guarded = self.resume == 0.
                && dock_tv::quality::vlc_clock_guard(self.hd, self.vlc, self.live, self.software);
            // Do not move the DVR cursor back during a transient clock
            // correction. Health checks still see the raw decoder time.
            let display_ms = if self.live {
                let elapsed = dock_tv::quality::opening_live_time(clock, now);
                self.vlc_clock
                    .observe(elapsed, stats.shown, stats.audio, now, state == 2)
                    .unwrap_or(0)
            } else if guarded {
                self.vlc_clock
                    .observe(clock, stats.shown, stats.audio, now, state == 2)
                    .unwrap_or(ms)
            } else {
                ms
            };
            self.position = display_ms as f64 / 1000.;
            self.length = total as f64 / 1000.;
            let visible = stats.shown > 0
                && if self.live {
                    render::visible(self.decoder)
                } else {
                    send!(self.decoder,"hasVideoOut";bool)
                };
            if self.live && (losses_changed || !self.ready && visible) && crate::arg("--trace-live")
            {
                eprintln!("DP PROBE t={now} first_visible={} decoded={} shown={} late={} lost={} audio={} audio_lost={}",
                    (!self.ready && visible) as u8, stats.video, stats.shown, stats.late, stats.lost, stats.audio, stats.lost_audio);
            }
            if !self.ready && visible {
                self.ready = true;
                if self.delay_us != 0 {
                    v!(self.decoder,"setCurrentAudioPlaybackDelay:",isize=>self.delay_us);
                }
            }
            let playing = self.ready && self.resume == 0. && state == 2;
            if playing && self.filter_pending {
                if let Some(ok) = crate::enhancement::vlc_eligible(self.decoder, self.hd) {
                    self.filter_pending = false;
                    if ok {
                        self.enable_vlc(true);
                    }
                }
            }
            if let Some(transport) = self.transport.as_mut() {
                let dated = playing && self.vlc_clock.position().is_some();
                self.position = transport.update(self.position, dated, &mut self.window);
                if playing && transport.pause_when_ready {
                    v!(self.decoder, "pause");
                    transport.pause_when_ready = false;
                }
            }
            if self.hd && self.live {
                self.rendering.decode(
                    self.decoder,
                    playing,
                    dock_tv::quality::DecodeSample {
                        time: now,
                        decoded: stats.video,
                        lost: stats.lost,
                        audio: stats.audio,
                    },
                );
            }
            // The first pictures often reach the layer before VLC reports
            // ready. Only inspect the live layer early, never wait on it.
            let live_margin = !self.hd
                && !self.software
                && self.live
                && !self.paused
                && self.delay_us == 0
                && self.filter_guard.is_none()
                && (playing || !self.ready);
            let render_pressure = (self.ready || live_margin)
                && self.rendering.poll(
                    self.decoder,
                    now,
                    ms,
                    playing && self.filter_guard.is_some(),
                    live_margin,
                    self.transport.as_ref().is_some_and(Transport::aligned),
                );
            if self.live {
                let metrics = self
                    .rendering
                    .metrics
                    .filter(|(date, _, _)| now.saturating_sub(*date) < 2200);
                let displayed =
                    metrics.map_or(stats.shown, |(_, total, lost)| total.saturating_sub(lost));
                if crate::arg("--trace-live") {
                    let video = o!(o!(self.decoder, "videoTracks"), "firstObject");
                    let hevc = send!(video,"codec";u32).to_le_bytes() == *b"hevc";
                    let info = o!(video, "video");
                    let fps = send!(info,"frameRate";u32)
                        .checked_div(send!(info,"frameRateDenominator";u32))
                        .unwrap_or_default();
                    let hz = send!(o!(o!(o!(self.modal,"view"),"window"),"screen"),"maximumFramesPerSecond";isize);
                    let (rx, done, aligned, avc) = self
                        .transport
                        .as_ref()
                        .map(Transport::diagnostics)
                        .unwrap_or_default();
                    let demux = stats.bytes;
                    let cc = stats.discontinuous;
                    let size = send!(self.decoder,"videoSize";Point);
                    let (_, frames, drops) = metrics.unwrap_or_default();
                    eprintln!("DP LIVE t={now} vlc=1 hevc={} w={} h={} state={state} transport={} visible={} decoded={} shown={} lost={} audio={} audio_lost={} frames={frames} drops={drops} rx={rx} done={done} aligned={aligned} avc={avc} fps={fps} hz={hz} demux={demux} discontinuities={cc}",
                        hevc as u8,size.x as u32,size.y as u32,self.transport.is_some() as u8,visible as u8,stats.video,stats.shown,stats.lost,stats.audio,stats.lost_audio);
                }
                if self
                    .live_input
                    .stalled(now, stats.video, stats.shown, stats.audio, playing)
                    && !crate::arg("--test-transport")
                {
                    if self.transport.is_some() {
                        return self.direct_live();
                    }
                    // If the direct VLC fallback also runs dry, use the
                    // remaining routes of this channel, within its retry budget.
                    if self.retried_transport && can_switch_live {
                        return Status::Failed;
                    }
                }
                // A short cut can begin and end between two UI ticks. Keep
                // the refresh timestamp fresh on verified segmented 50p input.
                // Other streams only request it while stalled.
                if live_margin
                    && self.transport.as_ref().is_some_and(|t| {
                        t.aligned() && (t.segmented() || self.live_input.resample_due())
                    })
                {
                    self.rendering.prepare_resume(now);
                }
                if self.live_picture.missing(
                    now,
                    stats.audio,
                    visible.then_some(displayed),
                    state == 2,
                ) {
                    if self.transport.is_some() {
                        return self.direct_live();
                    }
                    return Status::Failed;
                }
            }
            if render_pressure
                || self.filter_guard.as_mut().is_some_and(|g| {
                    crate::enhancement::hot()
                        || g.should_disable(playing, now, ms, stats.shown, stats.lost)
                })
            {
                v!(o!(self.decoder,"adjustFilter"),"setEnabled:",bool=>false);
                self.filter_guard = None;
                self.filter_suspended = true;
                // Give video output time to reconfigure before considering an HD resync.
                self.watch.interrupt(now);
            }
            if self.decode_guard.as_mut().is_some_and(|g| {
                g.hardware_starved(
                    playing && self.filter_guard.is_none() && total > ms + 5000,
                    now,
                    ms,
                    stats.video,
                    stats.lost,
                )
            }) {
                let size = send!(self.decoder,"videoSize";Point);
                if crate::arg("--test-video") {
                    eprintln!(
                        "PERTE persistante résolution {}×{} t={ms} ms",
                        size.x, size.y
                    );
                }
                if dock_tv::quality::software_candidate(size.x, size.y, self.hd)
                    && send!(self.decoder,"isSeekable";bool)
                {
                    return Status::Software;
                }
            }
            // Check live video progress on 4K too, even if the broadcaster's
            // clock is temporarily invalid. VOD correction remains HD-only.
            if self.ready && self.resume == 0. && (self.live || (self.hd && clock.is_some())) {
                let allow_resync =
                    !guarded || dock_tv::quality::auto_resync_allowed(ms, self.vlc_clock.held());
                let sample = Sample {
                    clock: now,
                    position: ms,
                    duration: total,
                    frames: stats.shown,
                    lost: stats.lost,
                    audio: stats.audio,
                    playing: state == 2,
                    seekable: send!(self.decoder,"isSeekable";bool),
                    live: self.live,
                };
                if playing
                    && allow_resync
                    && !self.live
                    && sample.seekable
                    && ms + 5000 < total
                    && self.corrections < 2
                    && now >= self.next_native_seek
                {
                    if self.pictures.observe(Picture {
                        ms: now,
                        position: ms,
                        shown: stats.shown,
                        late: stats.late,
                        dropped: stats.lost,
                        audio: stats.audio,
                    }) {
                        self.sync();
                        self.next_native_seek = now + 60_000;
                        return Status::Active;
                    }
                } else {
                    self.pictures.interrupt();
                }
                match self.watch.read(sample) {
                    Action::Resync
                        if allow_resync && self.corrections < 2 && now >= self.next_native_seek =>
                    {
                        self.sync();
                        self.next_native_seek = now + 60_000;
                    }
                    Action::Resync => {}
                    Action::Reopen if self.live && self.transport.is_some() => {
                        return self.direct_live();
                    }
                    Action::Reopen | Action::Stop => return Status::Failed,
                    Action::Hold => {}
                }
            }
            let free = send!(self.tray,"isHidden";bool);
            let warn = self.live
                && self.rendering.show_warning(
                    now,
                    free && self.ready && playing && send!(self.live_panel,"isHidden";bool),
                );
            let show = free && !self.live && (now < self.overlay_until || state == 3);
            let waiting = self.live
                && free
                && send!(self.live_panel,"isHidden";bool)
                && (!self.ready || self.live_input.waiting())
                && !self.paused;
            v!(self.overlay,"setHidden:",bool=>!(show || warn || waiting));
            if waiting {
                let message = if self.ready && self.retried_transport {
                    "Signal instable · Essayez une autre version de cette chaîne."
                } else if self.ready {
                    "Direct interrompu · En attente du signal…"
                } else if self.retried_transport {
                    "Reconnexion au direct…"
                } else {
                    "Ouverture de la vidéo…"
                };
                v!(self.overlay,"setText:",Obj=>ui(message));
            } else if warn {
                v!(self.overlay,"setText:",Obj=>ui("HEVC 1080p50 trop exigeant pour cette Apple TV. Essayez la même chaîne en H.264 (AVC)."));
            } else if show && self.ready {
                let pos = if self.live {
                    "Direct".into()
                } else {
                    format!(
                        "{} / {}",
                        duration(display_ms / 1000),
                        duration(total / 1000)
                    )
                };
                let pause = if state == 3 { "Pause · " } else { "" };
                let text = format!("{pause}{pos}     ← → {} s     OK · Commandes     ↑ Audio {}     ↓ Sous-titres {}     Menu · Retour", self.skip,self.tracks[0],self.tracks[1]);
                v!(self.overlay,"setText:",Obj=>string(&text));
            }
        } else {
            let media = o!(self.decoder, "currentItem");
            if media.is_null() || send!(media,"status";isize) == 2 {
                return Status::Failed;
            }
            let time = send!(self.decoder,"currentTime";Time);
            self.position = time.seconds();
            self.length = send!(media,"duration";Time).seconds();
            let first_picture = !self.ready;
            self.ready |=
                send!(if self.live{self.live_layer}else{self.modal},"isReadyForDisplay";bool);
            if first_picture && self.ready {
                // Leave the opening buffer budget to AVFoundation once the
                // first picture arrives. Its adaptive buffer can grow again.
                v!(media,"setPreferredForwardBufferDuration:",f64=>0.);
            }
            let control = send!(self.decoder,"timeControlStatus";isize);
            self.paused = control == 0;
            let visible = self.live && send!(self.live_layer,"isReadyForDisplay";bool);
            if self.live && crate::arg("--trace-live") {
                let event = o!(o!(o!(media, "accessLog"), "events"), "lastObject");
                let drops = send!(event,"numberOfDroppedVideoFrames";isize);
                let stalls = send!(event,"numberOfStalls";isize);
                let measured = !event.is_null() && drops >= 0 && stalls >= 0;
                let detail = if measured {
                    format!(" av_drops={drops} av_stalls={stalls}")
                } else {
                    String::new()
                };
                eprintln!(
                    "DP LIVE t={now} vlc=0 state={control} visible={} position={}{detail}",
                    visible as u8,
                    (self.position * 1000.) as u64
                );
            }
            if can_switch_live
                && self.live
                && !self.ready
                && now >= 6500
                && !send!(self.decoder,"isExternalPlaybackActive";bool)
                && control == 0
                && self.position > 0.
            {
                // A failed HLS handoff may advance briefly and then stop
                // without ever exposing a video surface.
                return Status::Failed;
            }
            if can_switch_live
                && self.live
                && self.live_opening.no_picture(
                    now,
                    self.position,
                    control == 2
                        && !visible
                        && !send!(self.decoder,"isExternalPlaybackActive";bool),
                )
            {
                return Status::Failed;
            }
            if self.ready && self.paused && self.length > 0. && self.position + 0.12 >= self.length
            {
                return if self.live {
                    Status::Failed
                } else {
                    Status::Ended
                };
            }
            if self.filter_pending
                && self.ready
                && self.resume == 0.
                && !send!(self.decoder,"isExternalPlaybackActive";bool)
            {
                if let Some(ok) = self.native_filter.prepare(media, self.hd) {
                    self.filter_pending = false;
                    self.filter_guard = ok.then(FilterGuard::default);
                }
            }
            if self.filter_guard.is_some()
                && self.native_filter.over_budget(
                    media,
                    now,
                    self.position,
                    !self.paused && self.resume == 0.,
                )
            {
                self.set_vivid(false);
                self.filter_suspended = true;
            }
            if self.live {
                let values = o!(media, "seekableTimeRanges");
                let mut ranges = vec![];
                for n in 0..send!(values,"count";usize) {
                    let span = send!(o!(values,"objectAtIndex:",usize=>n),"CMTimeRangeValue";Span);
                    let start = span.start.seconds();
                    let duration = span.duration.seconds();
                    if duration > 0. && span.start.flags & 1 != 0 && span.start.scale > 0 {
                        ranges.push(Range {
                            start,
                            end: start + (duration - 0.05).max(0.),
                        });
                    }
                }
                ranges.sort_by(|a, b| a.start.total_cmp(&b.start));
                self.window.update(
                    self.position,
                    self.ready && !self.paused,
                    now as f64 / 1000.,
                    &ranges,
                    self.unlimited,
                );
            }
            if !self.output.is_null()
                && self.ready
                && self.resume == 0.
                && !send!(self.decoder,"isExternalPlaybackActive";bool)
                && now >= self.next_native_seek
                && self.corrections < 2
                && self.position + 5. < self.length
                && send!(self.decoder,"rate";f32) == 1.
            {
                if let Some(stamp) = self.frame_time(time) {
                    if self.pictures.stamp(now, self.position, stamp) {
                        self.sync();
                        self.next_native_seek = now + 60_000;
                    }
                } else {
                    self.pictures.interrupt();
                }
            } else {
                self.pictures.interrupt();
            }
        }
        if self.ready {
            self.requested_seek.observe(self.position, now);
            // A stationary live timestamp alone cannot justify throwing
            // away a decoder that is still presenting new pictures.
            let video_progress = self.live && self.vlc && self.shown > previous_shown;
            if self.monitor.frozen(
                now,
                self.position,
                self.paused || video_progress,
                self.stall,
            ) {
                if self.live && self.transport.is_some() && !crate::arg("--test-transport") {
                    return self.direct_live();
                }
                return Status::Failed;
            }
            if self.last_save.elapsed().as_secs() == 0 || self.initialised != [true; 2] {
                self.refresh_tracks();
            }
        }
        if !self.ready && now >= self.timeout.clamp(5, 90) as u64 * 1000 {
            return Status::Failed;
        }
        if self.resume > 0. && self.ready {
            let audio = if self.vlc {
                o!(self.decoder, "audio")
            } else {
                self.decoder
            };
            let seekable = self.length > 0. && (!self.vlc || send!(self.decoder,"isSeekable";bool));
            if !seekable {
                return if now < u64::from(self.timeout.clamp(5, 90)) * 1000 {
                    Status::Active
                } else {
                    Status::Failed
                };
            }
            if self
                .reference_length
                .take()
                .is_some_and(|old| !compatible_duration(old, self.length))
            {
                // A different cut keeps a separate bookmark. No seek has yet
                // been sent. Restart at its beginning behind the same cover.
                self.resume = 0.001;
                self.resume_sent = false;
            }
            if self.resume >= self.length {
                // A shortened source cannot honour the stored position.
                return Status::Failed;
            }
            let distance = self.position - self.resume;
            let fresh = if self.vlc {
                self.opening.vlc(
                    distance.abs() <= 1.5,
                    self.shown,
                    self.seek_frames,
                    self.resume_paused,
                )
            } else if send!(self.decoder,"isExternalPlaybackActive";bool) {
                true
            } else {
                let stamp = self.frame_time(send!(self.decoder,"currentTime";Time));
                self.opening.native(self.resume, stamp)
            };
            let decision = resume_decision(
                if fresh { distance } else { f64::INFINITY },
                now.saturating_sub(self.seek_clock),
                self.vlc,
                fresh,
                self.resume_retried,
            );
            if !self.resume_sent || decision == ResumeDecision::Retry {
                v!(audio,"setMuted:",bool=>true);
                if self.resume_paused && self.vlc && !self.paused {
                    // Seeking a stationary decoder requests one replacement
                    // picture instead of racing the first resumed frames.
                    v!(self.decoder, "pause");
                }
                self.resume_retried = self.resume_sent;
                self.seek_clock = now;
                self.seek_frames = self.shown;
                self.opening = OpeningPicture::default();
                self.seek(self.resume);
                self.resume_sent = true;
                return Status::Active;
            }
            match decision {
                ResumeDecision::Wait => return Status::Active,
                ResumeDecision::Fail => return Status::Failed,
                _ => {}
            }
            if self.resume_paused && !self.paused {
                if now.saturating_sub(self.seek_clock) > 5000 {
                    return Status::Failed;
                }
                v!(self.decoder, "pause");
                return Status::Active;
            }
            if !self.hd && !self.output.is_null() {
                v!(o!(self.decoder,"currentItem"),"removeOutput:",Obj=>self.output);
                v!(self.output, "release");
                self.output = NIL;
            }
            self.resume_paused = false;
            v!(self.resume_mask, "removeFromSuperview");
            self.resume_mask = NIL;
            v!(audio,"setMuted:",bool=>cfg!(target_abi="sim") && crate::arg("--test-sync"));
            self.resume = 0.;
        }
        Status::Active
    }

    pub fn current_position(&self) -> f64 {
        if self.resume > 0. {
            return self.resume;
        }
        let clock = if let Some(ms) = self.vlc_clock.position() {
            ms as f64 / 1000.
        } else if self.vlc {
            vlc_time(
                o!(self.decoder, "time"),
                if self.live {
                    0
                } else {
                    (self.length * 1000.) as u64
                },
            )
            .map_or(self.position, |ms| ms as f64 / 1000.)
        } else {
            send!(self.decoder,"currentTime";Time).seconds()
        };
        self.requested_seek.effective(clock, self.elapsed())
    }
    pub fn wants_pause(&self) -> bool {
        self.paused || self.resume_paused
    }
    // Reuse the short, coalesced resume callback while waiting for the
    // surface or the live audio probe. The regular 500 ms UI timer can
    // otherwise overshoot both deadlines by an entire polling interval.
    pub fn needs_start_tick(&self) -> bool {
        self.resume > 0. || (self.pending_surface.is_some() && !self.paused)
    }
    pub fn presenting(&self) -> bool {
        self.ready && self.resume == 0.
    }
    pub fn same_decoder(&self, decoder: Obj) -> bool {
        self.decoder == decoder
    }
    pub fn dismiss(&self) {
        v!(self.modal,"dismissViewControllerAnimated:completion:",bool=>false,Obj=>NIL);
    }
}

// A VLC 4 stop is asynchronous. The UI must remain available until the
// input worker and the detached video surface finish retiring.
struct Retired {
    decoder: Obj,
    surface: Obj,
    released: Option<std::sync::mpsc::Receiver<()>>,
}
thread_local! {
    static RETIRED:std::cell::RefCell<Vec<Retired>>=const{std::cell::RefCell::new(Vec::new())};
}
fn retire(decoder: Obj) {
    if decoder.is_null() {
        return;
    }
    let surface = o!(o!(decoder, "drawable"), "retain");
    v!(decoder,"setDrawable:",Obj=>surface);
    v!(decoder, "stop");
    opening::detach(surface);
    RETIRED.with(|list| {
        list.borrow_mut().push(Retired {
            decoder,
            surface,
            released: None,
        })
    });
}
pub fn drain_retired() {
    RETIRED.with(|list| {
        list.borrow_mut().retain_mut(|old| {
            if let Some(rx) = &old.released {
                if matches!(rx.try_recv(), Err(std::sync::mpsc::TryRecvError::Empty)) {
                    return true;
                }
                v!(old.surface, "release");
                return false;
            }
            let state = send!(old.decoder,"state";isize);
            if matches!(state, 4 | 6) && !send!(old.decoder,"hasVideoOut";bool) {
                let (tx, rx) = std::sync::mpsc::channel();
                let decoder = old.decoder as usize;
                old.released = Some(rx);
                std::thread::spawn(move || {
                    let pool = unsafe { objc_autoreleasePoolPush() };
                    v!(decoder as Obj, "release");
                    unsafe { objc_autoreleasePoolPop(pool) };
                    let _ = tx.send(());
                });
            }
            true
        })
    });
}
impl Drop for Player {
    fn drop(&mut self) {
        if self.vlc {
            self.transport = None;
            // Before the first play VLC has no audio output to release.
            // After play, leave the shared session to VLC.
            if self.pending_surface.is_some() && self.primed_audio {
                let session = o!(class("AVAudioSession"), "sharedInstance");
                send!(session,"setActive:withOptions:error:",bool=>false,usize=>1,Obj=>NIL;bool);
            }
            // Unbound TS players never started. Their normal release
            // below must not wait for a stopped event that cannot arrive.
            if self.pending_surface.is_none() || !o!(self.decoder, "media").is_null() {
                retire(std::mem::replace(&mut self.decoder, NIL));
            }
        } else {
            v!(self.decoder, "pause");
            v!(if self.live{self.live_layer}else{self.modal},"setPlayer:",Obj=>NIL);
        }
        v!(self.output, "release");
        v!(self.decoder, "release");
        v!(self.modal, "release");
    }
}

#[link(name = "AVFoundation", kind = "framework")]
extern "C" {
    static AVAudioSessionCategoryPlayback: Obj;
    static AVAudioSessionModeMoviePlayback: Obj;
    static AVMediaCharacteristicAudible: Obj;
    static AVMediaCharacteristicLegible: Obj;
}

struct Group {
    options: Obj,
    selected: Obj,
    native: Obj,
    decoder: Obj,
    index: usize,
}
impl Group {
    fn count(&self) -> usize {
        send!(self.options,"count";usize)
    }
    fn at(&self, i: usize) -> Obj {
        o!(self.options,"objectAtIndex:",usize=>i)
    }
    fn label(&self, option: Obj) -> String {
        rust_string(if self.native.is_null() {
            o!(option, "trackName")
        } else {
            o!(option, "displayName")
        })
    }
    fn signature(&self, option: Obj) -> Track {
        Track::from_label(&self.label(option), &self.code(option))
    }
    fn code(&self, option: Obj) -> String {
        let text = if self.native.is_null() {
            rust_string(o!(option, "language"))
        } else {
            rust_string(o!(option, "extendedLanguageTag"))
        };
        track_language(&text.to_lowercase()).into()
    }
    fn select(&self, option: Obj) {
        if option.is_null() && self.index == 0 {
            return;
        }
        if !self.native.is_null() {
            v!(o!(self.decoder,"currentItem"),"selectMediaOption:inMediaSelectionGroup:",Obj=>option,Obj=>self.native)
        } else if option.is_null() {
            v!(self.decoder, "deselectAllTextTracks")
        } else {
            v!(option,"setSelectedExclusively:",bool=>true)
        }
    }
}

impl Player {
    fn group(&self, index: usize) -> Group {
        let decoder = self.decoder;
        if self.vlc {
            let options = if index == 0 {
                o!(decoder, "audioTracks")
            } else {
                o!(decoder, "textTracks")
            };
            let selected = (0..send!(options,"count";usize))
                .map(|n| o!(options,"objectAtIndex:",usize=>n))
                .find(|&v| send!(v,"isSelected";bool))
                .unwrap_or(NIL);
            Group {
                options,
                selected,
                native: NIL,
                decoder,
                index,
            }
        } else {
            let item = o!(decoder, "currentItem");
            let code = unsafe {
                if index == 0 {
                    AVMediaCharacteristicAudible
                } else {
                    AVMediaCharacteristicLegible
                }
            };
            let native =
                o!(o!(item,"asset"),"mediaSelectionGroupForMediaCharacteristic:",Obj=>code);
            let options = o!(native, "options");
            let selected = if native.is_null() {
                NIL
            } else {
                o!(o!(item,"currentMediaSelection"),"selectedMediaOptionInMediaSelectionGroup:",Obj=>native)
            };
            Group {
                options,
                selected,
                native,
                decoder,
                index,
            }
        }
    }
    fn cycle_track(&mut self, n: usize) {
        let g = self.group(n);
        if g.count() == 0 {
            return;
        }
        let next = (0..g.count())
            .position(|i| g.at(i) == g.selected)
            .map_or(0, |i| i + 1);
        let idx = if n == 0 { next % g.count() } else { next };
        self.pick_track(n, idx)
    }
    pub fn track_change(&mut self) -> Option<Memory> {
        self.requested.changed()
    }

    fn set_choice(&mut self, n: usize, g: &Group, option: Obj) {
        g.select(option);
        self.tracks[n] = if option.is_null() {
            "off".into()
        } else {
            let code = g.code(option);
            if code.is_empty() {
                g.signature(option).language
            } else {
                code
            }
        };
        self.initialised[n] = true;
    }

    fn refresh_track(&mut self, n: usize) {
        let g = self.group(n);
        if g.count() == 0 {
            return;
        }
        if !self.initialised[n] {
            if let Some(choice) = self.requested.wanted(n, &self.tracks[0]) {
                let option = match choice {
                    Choice::Off => Some(NIL),
                    Choice::Track(wanted) => {
                        let names = (0..g.count())
                            .map(|i| g.signature(g.at(i)))
                            .collect::<Vec<_>>();
                        wanted.best(&names).map(|i| g.at(i))
                    }
                };
                if let Some(option) = option {
                    self.set_choice(n, &g, option);
                    return;
                }
            }
            self.initialised[n] = true;
        }
        self.tracks[n] = if n == 1 && g.selected.is_null() {
            "off".into()
        } else {
            let code = g.code(g.selected);
            if code.is_empty() && !g.selected.is_null() {
                g.signature(g.selected).language
            } else {
                code
            }
        };
    }

    pub fn refresh_tracks(&mut self) {
        self.refresh_track(0);
        self.refresh_track(1);
    }
}

pub(super) fn prime_audio_at_start() -> bool {
    // Let VLC do its normal setup if tvOS refuses the session.
    let session = o!(class("AVAudioSession"), "sharedInstance");
    if session.is_null() {
        return false;
    }
    if !send!(
        session,
        "setCategory:mode:options:error:",
        Obj => AVAudioSessionCategoryPlayback,
        Obj => AVAudioSessionModeMoviePlayback,
        usize => 0,
        Obj => NIL;
        bool
    ) {
        return false;
    }
    send!(
        session,
        "setActive:error:",
        bool => true,
        Obj => NIL;
        bool
    )
}

// A file already on the device can hand late pictures to our bounded
// presentation queue. A per-player option keeps the shared VLC instance
// and every network stream on their normal dropping policy.
fn local_decoder(url: Obj, settings: &Options, hd: bool) -> Obj {
    let opts = o!(class("NSArray"),"arrayWithObject:",Obj=>string("--no-drop-late-frames"));
    let player = class("VLCMediaPlayer");
    let mut decoder = o!(o!(player,"alloc"),"initWithOptions:",Obj=>opts);
    if decoder.is_null() {
        decoder = o!(player, "new");
    }
    let media = o!(class("VLCMedia"),"mediaWithURL:",Obj=>url);
    for option in [":file-caching=230", ":no-drop-late-frames"] {
        v!(media,"addOption:",Obj=>string(option));
    }
    configure(decoder, None, media, settings, hd, false, 0.)
}

fn vlc_decoder(
    host: Option<Obj>,
    url: Obj,
    settings: &Options,
    hd: bool,
    live: bool,
    resume: f64,
    transport: &mut Option<Transport>,
) -> Obj {
    let decoder = o!(class("VLCMediaPlayer"), "new");
    let cold = host.is_none() && live && settings.hardware;
    let media = transport
        .as_mut()
        .and_then(|v| v.media(decoder, None, cold))
        .unwrap_or_else(|| {
            *transport = None;
            o!(class("VLCMedia"),"mediaWithURL:",Obj=>url)
        });
    if cold && !hd && transport.is_some() {
        // libvlc snapshots input options on setMedia. The PCR worker
        // supplies the audio hint before prepare_reader binds this media.
        return decoder;
    }
    if !live
        && (hd || Decoder::opening(settings.hardware, hd, live, resume) == Decoder::AvcodecAuto)
    {
        for option in [":drop-late-frames", ":skip-frames"] {
            v!(media,"addOption:",Obj=>string(option));
        }
    }
    configure(decoder, host, media, settings, hd, live, resume)
}
pub(super) fn configure(
    decoder: Obj,
    host: Option<Obj>,
    media: Obj,
    settings: &Options,
    hd: bool,
    live: bool,
    resume: f64,
) -> Obj {
    #[cfg(target_abi = "sim")]
    if crate::arg("--test-sound") {
        v!(media,"addOption:",Obj=>string(":aout=dummy"));
    }
    #[cfg(target_abi = "sim")]
    if crate::arg("--test-sync")
        || crate::arg("--test-transport")
        || crate::arg("--test-scenes")
        || crate::arg("--test-film")
    {
        v!(media,"addOption:",Obj=>string(":no-audio"));
        v!(media,"addOption:",Obj=>string(":aout=dummy"));
    }
    v!(media,"addOption:",Obj=>string(&format!(":network-caching={}",settings.cache)));
    let policy = Decoder::opening(settings.hardware, hd, live, resume);
    for option in policy.options() {
        v!(media,"addOption:",Obj=>string(option));
    }
    #[cfg(target_abi = "sim")]
    if crate::arg("--test-video") {
        eprintln!("POLITIQUE VLC {policy:?}");
    }
    let pending = host.is_none();
    if !live {
        // VLCKit reads both intervals when playback starts. Keep the
        // interpolated position close to the latest decoder update.
        v!(decoder,"setMinimalTimePeriod:",i64=>85_000);
        if !pending || resume == 0. {
            v!(decoder,"setTimeChangeUpdateInterval:",f64=>0.10);
        }
    }
    if let Some(host) = host {
        v!(decoder,"setDrawable:",Obj=>host);
    }
    v!(decoder,"setMedia:",Obj=>media);
    if pending && !(hd && live) {
        // Match the Swift player on interlaced material only (VLCDeinterlaceAuto).
        v!(decoder,"setDeinterlace:withFilter:",isize=>-1,Obj=>string("bob"));
    }
    decoder
}

/// Move the same muted decoder and drawable from the grid into full screen.
/// No second network request, stop or seek when the selected route matches.
pub struct Preview {
    pub decoder: Obj,
    drawable: Obj,
    preparing: bool,
    vlc: bool,
    id: String,
    url: String,
    transport: Option<Transport>,
}
impl Preview {
    pub fn start(item: &Item, host: Obj, settings: &Options, engine: usize) -> Option<Self> {
        if item.kind != Kind::Live || host.is_null() {
            return None;
        }
        let mut options = settings.clone();
        options.cache = settings.effective_cache(&[], 0, true);
        Self::begin(item, host, &options, engine, true)
    }
    pub fn inline(route: &str, host: Obj, settings: &Options) -> Option<Self> {
        let item = Item {
            url: route.to_owned(),
            kind: Kind::Movie,
            ..Default::default()
        };
        Self::begin(&item, host, settings, 0, false)
    }
    pub fn toggle_inline(&self) {
        let paused = if self.vlc {
            send!(self.decoder,"state";isize) == 3
        } else {
            send!(self.decoder,"timeControlStatus";isize) == 0
        };
        if paused {
            v!(self.decoder, "play")
        } else {
            v!(self.decoder, "pause")
        }
    }
    pub fn done(&self) -> bool {
        if self.vlc {
            return matches!(send!(self.decoder,"state";isize), 4 | 6);
        }
        let item = o!(self.decoder, "currentItem");
        let duration = send!(item,"duration";Time).seconds();
        send!(item,"status";isize) == 2
            || duration > 0. && send!(self.decoder,"currentTime";Time).seconds() >= duration - 0.05
    }
    fn begin(
        item: &Item,
        host: Obj,
        settings: &Options,
        engine: usize,
        live: bool,
    ) -> Option<Self> {
        let muted = live || crate::testing();
        let format = dock_tv::live_preference(item, settings.live_format, engine);
        let route = dock_tv::variants(item, &[], format).into_iter().next()?;
        let vlc = prefer_vlc(&route, engine);
        let url = if route == "demo" {
            resource("mire", "mp4")
        } else {
            o!(class("NSURL"),"URLWithString:",Obj=>string(&route))
        };
        if url.is_null() || vlc && class("VLCMediaPlayer").is_null() {
            return None;
        }
        // The picture is a separate clipped view so the channel number,
        // catch-up badge and labels remain visible as the decoder starts.
        let picture = if live {
            o!(host,"viewWithTag:",isize=>-120)
        } else {
            NIL
        };
        let host = if picture.is_null() { host } else { picture };
        let bounds = send!(host,"bounds";Rect);
        let frame = rect(
            0.,
            0.,
            bounds.w,
            bounds.h - if live && picture.is_null() { 68. } else { 0. },
        );
        let mut transport = None;
        let mut preparing = false;
        let (decoder, drawable) = if vlc {
            let surface = o!(view(host, "UIView", frame), "retain");
            v!(surface,"setUserInteractionEnabled:",bool=>false);
            v!(surface,"setClipsToBounds:",bool=>true);
            if live {
                transport = Transport::start(&route, url, settings);
            }
            preparing = transport.is_some()
                && dock_tv::quality::prepare_live_transport(crate::is_hd(), settings.hardware);
            let decoder = vlc_decoder(
                (!preparing).then_some(surface),
                url,
                settings,
                false,
                live,
                0.,
                &mut transport,
            );
            if preparing && transport.is_none() {
                preparing = false;
                v!(decoder,"setDrawable:",Obj=>surface);
            }
            v!(o!(decoder,"audio"),"setMuted:",bool=>muted);
            (decoder, surface)
        } else {
            let media = o!(class("AVPlayerItem"),"playerItemWithURL:",Obj=>url);
            v!(media,"setPreferredPeakBitRate:",f64=>2_000_000.);
            v!(media,"setPreferredForwardBufferDuration:",f64=>1.);
            let decoder = o!(o!(class("AVPlayer"),"alloc"),"initWithPlayerItem:",Obj=>media);
            if muted {
                v!(decoder,"setMuted:",bool=>true);
                v!(decoder,"setVolume:",f32=>0.);
            }
            let layer = o!(
                o!(class("AVPlayerLayer"),"playerLayerWithPlayer:",Obj=>decoder),
                "retain"
            );
            v!(layer,"setFrame:",Rect=>frame);
            v!(layer,"setZPosition:",f64=>2.);
            v!(o!(host,"layer"),"addSublayer:",Obj=>layer);
            (decoder, layer)
        };
        if !preparing {
            v!(decoder, "play");
        }
        Some(Self {
            decoder,
            drawable,
            preparing,
            vlc,
            id: item.id.clone(),
            url: route,
            transport,
        })
    }
    // A promoted preview keeps its input, so it must run the same probe.
    pub fn prepare(&mut self) -> bool {
        if self.preparing {
            if self
                .transport
                .as_mut()
                .is_some_and(|t| !t.prepare_reader(self.decoder))
            {
                return true;
            }
            self.preparing = false;
            v!(self.decoder,"setDrawable:",Obj=>self.drawable);
            v!(o!(self.decoder,"audio"),"setMuted:",bool=>true);
            v!(self.decoder, "play");
        }
        false
    }

    pub fn showing(&self, item: &Item) -> bool {
        self.id == item.id
    }
    pub fn ready(&self) -> bool {
        if self.vlc {
            let media = o!(self.decoder, "media");
            !media.is_null()
                && send!(media,"statistics";Stats).shown > 0
                && render::visible(self.decoder)
        } else {
            send!(self.drawable,"isReadyForDisplay";bool)
        }
    }
    fn promote(mut self, item: &Item, vlc: bool) -> Option<(Obj, Obj)> {
        if item.kind != Kind::Live
            || item.id != self.id
            || item.url != self.url
            || vlc != self.vlc
            || !self.ready()
        {
            return None;
        }
        if vlc {
            if matches!(send!(self.decoder,"state";isize), 4 | 6) {
                return None;
            }
            v!(self.drawable, "removeFromSuperview");
        } else {
            if send!(o!(self.decoder,"currentItem"),"status";isize) == 2 {
                return None;
            }
            v!(self.drawable, "removeFromSuperlayer");
        }
        let decoder = std::mem::replace(&mut self.decoder, NIL);
        Some((decoder, self.drawable))
    }
}
impl Drop for Preview {
    fn drop(&mut self) {
        if self.decoder.is_null() {
            return;
        }
        if self.vlc {
            self.transport = None;
            // A cancelled, unbound preview has never played. It cannot
            // signal VLC's stopped state to the retirement queue.
            if !self.preparing {
                retire(std::mem::replace(&mut self.decoder, NIL));
            }
            v!(self.drawable, "removeFromSuperview");
        } else {
            v!(self.decoder, "pause");
            v!(self.drawable,"setPlayer:",Obj=>NIL);
            v!(self.drawable, "removeFromSuperlayer");
        }
        v!(self.drawable, "release");
        v!(self.decoder, "release");
    }
}
impl Player {
    pub fn hud_input(&self, enabled: bool) {
        for &key in &self.hud_keys {
            v!(key,"setEnabled:",bool=>enabled)
        }
    }
    pub fn controls(&self, show: bool) {
        if !self.vlc && !self.live {
            v!(self.modal,"setShowsPlaybackControls:",bool=>!show);
        }
        self.hud_input(show);
        if show {
            v!(o!(self.modal,"view"),"bringSubviewToFront:",Obj=>self.tray);
            v!(self.overlay,"setHidden:",bool=>true);
            v!(self.live_panel,"setHidden:",bool=>true);
        }
        v!(self.tray,"setHidden:",bool=>!show);
    }
    #[cfg(target_abi = "sim")]
    pub fn check_hud_input(&self, enabled: bool) -> [Obj; 4] {
        let host = o!(self.modal, "view");
        for &g in &self.hud_keys {
            assert_eq!(o!(g, "view"), host);
            assert_eq!(send!(g,"isEnabled";bool), enabled);
        }
        let pan = self.hud_keys[0];
        assert!(send!(pan,"isKindOfClass:",Obj=>class("UIPanGestureRecognizer");bool));
        assert_eq!(send!(o!(pan,"allowedPressTypes"),"count";usize), 0);
        let touch = o!(o!(pan, "allowedTouchTypes"), "firstObject");
        assert_eq!(send!(touch,"integerValue";isize), 1);
        std::array::from_fn(|key| {
            let tap = self.hud_keys[key + 1];
            assert!(send!(tap,"delaysTouchesBegan";bool));
            assert_eq!(send!(o!(tap,"allowedTouchTypes"),"count";usize), 0);
            let press = o!(o!(tap, "allowedPressTypes"), "firstObject");
            assert!(!press.is_null());
            assert_eq!(send!(press,"integerValue";usize), key);
            tap
        })
    }
    #[cfg(target_abi = "sim")]
    pub fn probe_tracks(&mut self, stage: &mut u8) {
        let group = self.group(0);
        if group.count() < 2 || group.selected.is_null() {
            return;
        }
        let actual = group.signature(group.selected).language;
        let index = |lang: &str| {
            (0..group.count())
                .find(|i| group.signature(group.at(*i)).language == lang)
                .expect("langue de la mire")
        };
        match *stage {
            0 => {
                self.pick_track(0, index("ja"));
                *stage = 1;
            }
            1 if actual == "ja" => {
                let prefs = self.requested.wanted(0, "");
                assert!(matches!(prefs,Some(Choice::Track(t)) if t.language=="ja"));
                group.select(group.at(index("fr")));
                *stage = 2;
            }
            2 if actual == "fr" => {
                // Force the same path that a new decoder takes after a switch.
                self.initialised = [false; 2];
                self.refresh_tracks();
                *stage = 3;
            }
            3 if actual == "ja" => {
                assert_eq!(self.selected_track(0), index("ja"));
                eprintln!(
                    "PASS piste japonaise rétablie après piste française sur {}",
                    if self.vlc { "VLC" } else { "AVPlayer" }
                );
                *stage = 4;
            }
            _ => {}
        }
    }

    pub fn selected_track(&self, n: usize) -> usize {
        let g = self.group(n);
        (0..g.count())
            .position(|i| g.at(i) == g.selected)
            .unwrap_or_else(|| if n == 1 { g.count() } else { 0 })
    }
    pub fn track_names(&self, n: usize) -> Vec<(String, bool)> {
        let group = self.group(n);
        let mut out = vec![];
        for i in 0..group.count() {
            let row = group.at(i);
            let name = group.label(row);
            out.push((
                if name.is_empty() {
                    format!("Piste {}", i + 1)
                } else {
                    name
                },
                row == group.selected,
            ));
        }
        if n == 1 {
            out.push((
                dock_tv::language::text("Désactivés").into(),
                group.selected.is_null(),
            ))
        }
        out
    }
    pub fn pick_track(&mut self, n: usize, idx: usize) {
        let g = self.group(n);
        if idx > g.count() || idx == g.count() && (n == 0 || g.native.is_null() && !self.vlc) {
            return;
        }
        let (option, choice) = if idx == g.count() {
            (NIL, Choice::Off)
        } else {
            let row = g.at(idx);
            (row, Choice::Track(g.signature(row)))
        };
        self.requested.choose(n, choice, &self.tracks[0]);
        self.set_choice(n, &g, option);
        if n == 0 {
            self.initialised[1] = false;
            self.refresh_track(1);
        }
    }
    #[cfg(target_abi = "sim")]
    pub fn probe_tick(&mut self) {
        if let Some(probe) = &mut self.probe {
            probe.inspect(self.decoder)
        }
    }
    pub fn set_vivid(&mut self, active: bool) {
        if self.live {
            return;
        }
        self.filter_pending = active;
        self.filter_suspended = false;
        if !active {
            self.filter_guard = None;
            if self.vlc {
                self.enable_vlc(false);
            } else {
                self.native_filter.disable();
            }
        }
    }
    fn enable_vlc(&mut self, active: bool) {
        if active && crate::arg("--test-video") {
            eprintln!("FILTRE VLC activé");
        }
        let adjust = o!(self.decoder, "adjustFilter");
        v!(adjust,"setEnabled:",bool=>active);
        if active {
            for (key, value) in [
                (o!(adjust, "contrast"), 1.035f32),
                (o!(adjust, "saturation"), 1.04),
            ] {
                v!(key,"setValue:",Obj=>o!(class("NSNumber"),"numberWithFloat:",f32=>value));
            }
        }
        self.rendering.interrupt();
        self.filter_guard = active.then(FilterGuard::default);
        self.filter_suspended = false;
    }
    pub fn sync(&mut self) {
        if self.live
            || !self.presenting()
            || self.length <= 0.
            || self.vlc && !send!(self.decoder,"isSeekable";bool)
            || !self.vlc && send!(self.decoder,"isExternalPlaybackActive";bool)
        {
            return;
        }
        // Resync flushes at the decoder clock. current_position() includes a
        // pending remote jump, which may belong to another scene. Preserve
        // VLCTime and CMTime directly, including the native scale and epoch.
        let suspend = |player: &mut Self| {
            if player.filter_guard.is_some() || player.filter_pending {
                player.set_vivid(false);
                player.filter_suspended = true;
            }
        };
        let at = if self.vlc {
            let time = o!(self.decoder, "time");
            let Some(milliseconds) = vlc_time(time, (self.length * 1000.) as u64) else {
                return;
            };
            if milliseconds as f64 > self.length * 1000. {
                return;
            }
            suspend(self);
            v!(self.decoder,"setTime:",Obj=>time);
            milliseconds as f64 / 1000.
        } else {
            let time = send!(self.decoder,"currentTime";Time);
            if time.scale <= 0 || time.flags & 0x1d != 1 || time.value < 0 {
                return;
            }
            suspend(self);
            let zero = Time::at(0.);
            v!(self.decoder,"seekToTime:toleranceBefore:toleranceAfter:",Time=>time,Time=>zero,Time=>zero);
            time.seconds()
        };
        self.did_seek(at);
        self.corrections += 1;
    }
    #[cfg(target_abi = "sim")]
    pub fn probe_resync(&mut self, stage: &mut u8) {
        if !self.presenting() || self.position < 1. || self.length < 10. {
            return;
        }
        if *stage == 0 {
            let clock = self.position;
            self.requested_seek.requested(clock + 7., self.elapsed());
            assert!((self.current_position() - clock - 7.).abs() < 0.1);
            self.sync();
            assert_eq!(self.corrections, 1);
            let target = self.current_position();
            assert!((target - clock).abs() < 0.5);
            eprintln!("RECALAGE horloge {clock:.3} s, destination demandée {:.3} s, recalage {target:.3} s",clock+7.);
            *stage = 1;
        } else if *stage == 1 && self.position >= 3. {
            assert!(self.position < 7.);
            assert_eq!(self.corrections, 1);
            eprintln!(
                "PASS recalage sur horloge du décodeur {} à {:.3} s",
                if self.vlc { "VLC" } else { "AVPlayer" },
                self.position
            );
            *stage = 2;
        }
    }
    // Consume the old session first. A working HEVC stream that ran dry
    // gets one fresh protected input, then the original direct fallback.
    // Neither a seek nor a new decoder replenishes the retry budget.
    fn direct_live(&mut self) -> Status {
        let Some(previous) = self.transport.take() else {
            return Status::Failed;
        };
        if crate::arg("--trace-live") {
            eprintln!("DP PROBE reconnect=1 t={}", self.elapsed());
        }
        let url = o!(class("NSURL"),"URLWithString:",Obj=>string(&previous.url));
        let options = previous.options.clone();
        let retry = self.ready
            && options.reconnect_live
            && previous.hevc()
            && !self.retried_transport
            && dock_tv::quality::prepare_live_transport(self.hd, options.hardware);
        let route = previous.url.clone();
        drop(previous);
        if url.is_null() {
            return Status::Failed;
        }
        if retry {
            self.retried_transport = true;
            self.transport = Transport::start(&route, url, &options);
        }
        self.restart_live(url, &options, None);
        Status::Active
    }
    fn restart_live(&mut self, url: Obj, s: &Options, target: Option<f64>) {
        let replacement = o!(class("VLCMediaPlayer"), "new");
        let mut prepared = false;
        let media = if let Some(sec) = target {
            let Some(media) = self
                .transport
                .as_mut()
                .and_then(|t| t.media(replacement, Some(sec), false))
            else {
                v!(replacement, "release");
                return;
            };
            media
        } else if let Some(media) = self
            .transport
            .as_mut()
            .and_then(|t| t.media(replacement, None, true))
        {
            prepared = true;
            media
        } else {
            self.transport = None;
            o!(class("VLCMedia"),"mediaWithURL:",Obj=>url)
        };
        let host = o!(self.modal, "view");
        let drawer = view(host, "UIView", send!(host,"bounds";Rect));
        v!(host,"sendSubviewToBack:",Obj=>drawer);
        retire(self.decoder);
        self.rendering.restart();
        self.live_picture = Default::default();
        self.live_input = Default::default();
        self.shown = 0;
        self.lost = 0;
        self.filter_guard = None;
        self.filter_pending = false;
        self.vlc_clock.reset();
        self.decoder = if prepared {
            v!(drawer,"setAutoresizingMask:",usize=>2 | 16);
            self.pending_surface = Some(drawer);
            replacement
        } else {
            configure(replacement, Some(drawer), media, s, self.hd, true, 0.)
        };
        #[cfg(target_abi = "sim")]
        if crate::arg("--test-transport") {
            eprintln!("LECTEUR nouvelle sortie, position visée {target:?}");
        }
        self.ready = false;
        self.started = Instant::now();
        self.monitor = Default::default();
        self.initialised = [false; 2];
        self.watch = Default::default();
        self.paused = false;
        if target.is_none() {
            self.window = Window::default();
        }
        if prepared {
            v!(self.overlay,"setText:",Obj=>ui("Reconnexion au direct…"));
            if send!(self.tray,"isHidden";bool) && send!(self.live_panel,"isHidden";bool) {
                v!(self.overlay,"setHidden:",bool=>false);
            }
        } else {
            v!(self.decoder, "play");
        }
    }
    pub fn move_live(&mut self, offset: i32) {
        if !self.live || !self.window.ready() || !self.ready {
            return;
        }
        let range = self.window.range;
        let target = if offset == 0 {
            range.end
        } else {
            (self.position + f64::from(offset) * self.skip as f64).clamp(range.start, range.end)
        };
        if let Some(transport) = &mut self.transport {
            transport.pause_when_ready = self.paused && offset != 0;
            let opts = transport.options.clone();
            self.restart_live(NIL, &opts, Some(target));
        } else if !self.vlc {
            let zero = Time::at(0.);
            v!(self.decoder,"seekToTime:toleranceBefore:toleranceAfter:",Time=>Time::at(target),Time=>zero,Time=>zero);
            if offset == 0 && self.paused {
                v!(self.decoder, "play");
            }
        }
        self.interrupted(self.elapsed());
    }
    pub fn delay(&mut self, value: i32) {
        self.rendering.manual_delay();
        self.delay_us = value.clamp(-3000, 3000) as isize * 1000;
        if self.vlc {
            v!(self.decoder,"setCurrentAudioPlaybackDelay:",isize=>self.delay_us);
        }
    }
}
