use crate::apple::*;
use dock_core::{Item, Kind};
use dock_playback::{Action, Sample, Watch};
use dock_tv::{
    quality::{FilterGuard, Profile},
    track_language, Options, Stall,
};
use std::time::Instant;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(super) struct Time {
    value: i64,
    scale: i32,
    flags: u32,
    epoch: i64,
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
pub fn prefer_vlc(item: &Item, mode: usize) -> bool {
    let ext = item
        .url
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
    requested: [String; 2],
    initialised: [bool; 2],
    skip: u32,
    timeout: u32,
    stall: u32,
    monitor: Stall,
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
    resume: f64,
    resume_sent: bool,
    resume_mask: Obj,
    seek_clock: u64,
    seek_frames: u64,
    hd: bool,
    watch: Watch,
    bad_stamps: u8,
    next_native_seek: u64,
    delay_us: isize,
    filter_guard: Option<FilterGuard>,
    pub filter_suspended: bool,
    decode_guard: Option<FilterGuard>,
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
    pub id: String,
    pub vlc: bool,
    pub settings: &'a Options,
    pub requested: [String; 2],
    pub resume: f64,
    pub profile: Profile,
    pub preview: Option<Preview>,
}
impl Player {
    pub fn start(root: Obj, item: &Item, request: Start<'_>) -> Option<Self> {
        let Start {
            id,
            vlc,
            settings,
            requested,
            resume,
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
        if url.is_null() || vlc && class("VLCMediaPlayer").is_null() {
            return None;
        }
        let live = item.kind == Kind::Live;
        let existing = preview.and_then(|v| v.promote(item, vlc));
        let modal = o!(
            class(if vlc || live {
                "DockCinema"
            } else {
                "AVPlayerViewController"
            }),
            "new"
        );
        v!(modal,"setModalPresentationStyle:",isize=>0);
        let mut live_layer = NIL;
        let mut output = NIL;
        let mut overlay = NIL;
        let decoder = if vlc {
            let video = o!(modal, "view");
            let frame = send!(video,"bounds";Rect);
            let host = view(video, "UIView", frame);
            v!(video,"setBackgroundColor:",Obj=>color(0));
            let decoder = if let Some((decoder, drawable)) = existing {
                v!(host,"addSubview:",Obj=>drawable);
                v!(drawable,"setFrame:",Rect=>frame);
                v!(drawable, "release");
                v!(o!(decoder,"audio"),"setMuted:",bool=>false);
                decoder
            } else {
                vlc_decoder(host, url, settings, hd, live)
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
            v!(media,"setPreferredForwardBufferDuration:",f64=>settings.cache as f64/1000.);
            v!(media,"setPreferredPeakBitRate:",f64=>settings.bitrate as f64*1_000_000.);
            if hd && !live {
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
        let mut hud_keys = vec![];
        if !vlc && !live {
            for key in 0..=6 {
                let tap = gesture(host, root, "cinemaTap:\0", "UITapGestureRecognizer", key);
                v!(tap,"setName:",Obj=>string(&key.to_string()));
                if key == 6 {
                    v!(tap,"requireGestureRecognizerToFail:",Obj=>hold);
                }
                v!(tap,"setEnabled:",bool=>false);
                hud_keys.push(tap);
            }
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
        let tray = view(host, "UIView", send!(host,"bounds";Rect));
        v!(tray,"setUserInteractionEnabled:",bool=>false);
        v!(tray,"setHidden:",bool=>true);
        v!(root,"presentViewController:animated:completion:",Obj=>modal,bool=>false,Obj=>NIL);
        if existing.is_none() {
            if !vlc && !live && resume > 0. {
                let zero = Time::at(0.);
                v!(decoder,"seekToTime:toleranceBefore:toleranceAfter:",Time=>Time::at(resume),Time=>zero,Time=>zero);
            }
            v!(decoder, "play");
        }
        let filter_guard = if vlc && profile.vivid {
            let adjust = o!(decoder, "adjustFilter");
            v!(adjust,"setEnabled:",bool=>true);
            for (parameter, value) in [
                (o!(adjust, "contrast"), 1.04f32),
                (o!(adjust, "saturation"), 1.06),
            ] {
                v!(parameter,"setValue:",Obj=>o!(class("NSNumber"),"numberWithFloat:",f32=>value));
            }
            Some(FilterGuard::default())
        } else {
            None
        };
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
            tracks: Default::default(),
            requested,
            initialised: [false; 2],
            decoder,
            modal,
            output,
            overlay,
            hd,
            live,
            resume,
            resume_sent: !vlc && resume > 0.,
            resume_mask,
            seek_clock: 0,
            seek_frames: 0,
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
            bad_stamps: 0,
            next_native_seek: 4000,
            delay_us: profile.audio_delay_us,
            filter_guard,
            filter_suspended: false,
            software: vlc && !settings.hardware,
            decode_guard: (vlc && settings.hardware && !live && settings.reconnect_vod)
                .then(FilterGuard::default),
        })
    }

    fn interrupted(&mut self, now: u64) {
        if let Some(g) = self.filter_guard.as_mut() {
            g.interrupt();
        }
        if let Some(g) = self.decode_guard.as_mut() {
            g.interrupt();
        }
        self.watch.interrupt(now);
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
        let now = self.elapsed();
        self.interrupted(now);
        self.bad_stamps = 0;
        self.next_native_seek = now + 4000;
        self.overlay_until = now + 3000;
    }

    pub fn command(&mut self, press: isize) {
        match press {
            5 => self.dismiss(),
            4 if self.vlc && self.ready && !self.live && send!(self.decoder,"isSeekable";bool) => {
                self.seek(self.position);
                self.corrections += 1;
            }
            4 | 6 => {
                self.interrupted(self.elapsed());
                if self.paused {
                    v!(self.decoder, "play")
                } else {
                    v!(self.decoder, "pause")
                }
            }
            2 => self.seek(self.position - self.skip as f64),
            3 => self.seek(self.position + self.skip as f64),
            0 | 1 => {
                self.cycle_track(press as usize);
                self.refresh_tracks();
            }
            _ => {}
        }
        self.overlay_until = self.elapsed() + 3500;
    }

    pub fn tick(&mut self, root: Obj) -> Status {
        if o!(root, "presentedViewController") != self.modal {
            return Status::Closed;
        }
        let now = self.elapsed();
        if self.vlc {
            let state = send!(self.decoder,"state";isize);
            self.paused = state == 3;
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
            self.shown = stats.shown;
            self.lost = stats.lost;
            let ms = send!(o!(self.decoder,"time"),"intValue";i32).max(0) as u64;
            let total = send!(o!(media,"length"),"intValue";i32).max(0) as u64;
            self.position = ms as f64 / 1000.;
            self.length = total as f64 / 1000.;
            if !self.ready && stats.shown > 0 && send!(self.decoder,"hasVideoOut";bool) {
                self.ready = true;
                if self.delay_us != 0 {
                    v!(self.decoder,"setCurrentAudioPlaybackDelay:",isize=>self.delay_us);
                }
            }
            let playing = self.ready && self.resume == 0. && state == 2;
            if self
                .filter_guard
                .as_mut()
                .is_some_and(|g| g.should_disable(playing, now, ms, stats.shown, stats.lost))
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
            if self.hd && self.ready && self.resume == 0. {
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
                match self.watch.read(sample) {
                    Action::Resync => {
                        self.seek(self.position);
                        self.corrections += 1;
                    }
                    Action::Reopen | Action::Stop => return Status::Failed,
                    Action::Hold => {}
                }
            }
            let show = send!(self.tray,"isHidden";bool)
                && !self.live
                && (now < self.overlay_until || state == 3);
            v!(self.overlay,"setHidden:",bool=>!show);
            if show && self.ready {
                let pos = if self.live {
                    "Direct".into()
                } else {
                    format!("{} / {}", duration(ms / 1000), duration(total / 1000))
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
            self.ready |=
                send!(if self.live{self.live_layer}else{self.modal},"isReadyForDisplay";bool);
            self.paused = send!(self.decoder,"timeControlStatus";isize) == 0;
            if self.ready && self.paused && self.length > 0. && self.position + 0.12 >= self.length
            {
                return if self.live {
                    Status::Failed
                } else {
                    Status::Ended
                };
            }
            if !self.output.is_null()
                && self.ready
                && now >= self.next_native_seek
                && self.corrections < 2
                && self.position + 5. < self.length
                && send!(self.decoder,"rate";f32) == 1.
                && send!(self.output,"hasNewPixelBufferForItemTime:",Time=>time;bool)
            {
                let mut stamp = Time::default();
                let buffer = o!(self.output,"copyPixelBufferForItemTime:itemTimeForDisplay:",Time=>time,*mut Time=>&mut stamp);
                if !buffer.is_null() {
                    unsafe { CFRelease(buffer) };
                    if stamp.scale > 0 && (stamp.seconds() - self.position).abs() > 1.5 {
                        self.bad_stamps += 1;
                    } else {
                        self.bad_stamps = 0;
                    }
                    if self.bad_stamps >= 3 {
                        self.seek(self.position);
                        self.corrections += 1;
                        self.next_native_seek = now + 60000;
                    }
                }
            } else {
                self.bad_stamps = 0;
            }
        }
        if self.ready {
            if self
                .monitor
                .frozen(now, self.position, self.paused, self.stall)
            {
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
            if !self.resume_sent && seekable && self.resume + 5. < self.length {
                v!(audio,"setMuted:",bool=>true);
                self.seek_clock = now;
                self.seek_frames = self.shown;
                self.seek(self.resume);
                self.resume_sent = true;
                return Status::Active;
            }
            // The reported time moves before the output queue is replaced.
            // Keep the shield until fresh video has reached the drawable.
            if self.resume_sent
                && self.vlc
                && (now < self.seek_clock + 165
                    || self.shown == self.seek_frames && now < self.seek_clock + 800)
            {
                return Status::Active;
            }
            if self.resume_sent && (self.position - self.resume).abs() > 1.5 {
                return if now > u64::from(self.timeout) * 1000 {
                    Status::Failed
                } else {
                    Status::Active
                };
            }
            if !seekable && now < 4000 {
                return Status::Active;
            }
            v!(self.resume_mask, "removeFromSuperview");
            self.resume_mask = NIL;
            v!(audio,"setMuted:",bool=>false);
            self.resume = 0.;
        }
        Status::Active
    }

    pub fn current_position(&self) -> f64 {
        if self.resume > 0. {
            return self.resume;
        }
        if self.vlc {
            send!(o!(self.decoder,"time"),"intValue";i32).max(0) as f64 / 1000.
        } else {
            send!(self.decoder,"currentTime";Time).seconds()
        }
    }
    pub fn resuming(&self) -> bool {
        self.resume > 0.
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

impl Drop for Player {
    fn drop(&mut self) {
        if self.vlc {
            v!(self.decoder, "stop");
            v!(self.decoder,"setDrawable:",Obj=>NIL);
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
        g.select(if n == 1 && next == g.count() {
            NIL
        } else {
            g.at(next % g.count())
        });
        self.initialised[n] = true;
    }
    pub fn refresh_tracks(&mut self) {
        for n in 0..2 {
            let g = self.group(n);
            if g.count() == 0 {
                continue;
            }
            if !self.initialised[n] {
                let code = self.requested[n].as_str();
                if code == "off" && n == 1 {
                    g.select(NIL)
                } else if !code.is_empty() {
                    if let Some(track) =
                        (0..g.count()).map(|i| g.at(i)).find(|&v| g.code(v) == code)
                    {
                        g.select(track)
                    }
                }
                self.initialised[n] = true;
            }
            self.tracks[n] = if n == 1 && g.selected.is_null() {
                "off".into()
            } else {
                g.code(g.selected)
            };
        }
    }
}

fn vlc_decoder(host: Obj, url: Obj, settings: &Options, hd: bool, live: bool) -> Obj {
    let media = o!(class("VLCMedia"),"mediaWithURL:",Obj=>url);
    for option in [
        format!(":network-caching={}", settings.cache).as_str(),
        if settings.hardware {
            ":avcodec-hw=any"
        } else {
            ":avcodec-hw=none"
        },
    ] {
        v!(media,"addOption:",Obj=>string(option));
    }
    if !settings.hardware {
        // Selecting the codec is required as well as disabling avcodec's
        // hardware bridge. Otherwise VideoToolbox can claim the input first.
        v!(media,"addOption:",Obj=>string(":codec=avcodec,all"));
    }
    if hd && !live {
        for option in [":drop-late-frames", ":skip-frames"] {
            v!(media,"addOption:",Obj=>string(option));
        }
    }
    let decoder = o!(class("VLCMediaPlayer"), "new");
    // A half-second stale clock can resume on the preceding shot.
    if !live {
        v!(decoder,"setMinimalTimePeriod:",i64=>85_000);
        v!(decoder,"setTimeChangeUpdateInterval:",f64=>0.10);
    }
    v!(decoder,"setDrawable:",Obj=>host);
    v!(decoder,"setMedia:",Obj=>media);

    decoder
}

/// Move the same muted decoder and drawable from the grid into full screen.
/// No second network request, stop or seek when the selected route matches.
pub struct Preview {
    pub decoder: Obj,
    drawable: Obj,
    vlc: bool,
    id: String,
    url: String,
}
impl Preview {
    pub fn start(item: &Item, host: Obj, settings: &Options, engine: usize) -> Option<Self> {
        if item.kind != Kind::Live || host.is_null() {
            return None;
        }
        let vlc = prefer_vlc(item, engine);
        let route = dock_tv::variants(item, &[], settings.live_format)
            .into_iter()
            .next()?;
        let url = if route == "demo" {
            resource("mire", "mp4")
        } else {
            o!(class("NSURL"),"URLWithString:",Obj=>string(&route))
        };
        if url.is_null() || vlc && class("VLCMediaPlayer").is_null() {
            return None;
        }
        let bounds = send!(host,"bounds";Rect);
        let frame = rect(0., 0., bounds.w, bounds.h - 68.);
        let (decoder, drawable) = if vlc {
            let surface = o!(view(host, "UIView", frame), "retain");
            v!(surface,"setUserInteractionEnabled:",bool=>false);
            v!(surface,"setClipsToBounds:",bool=>true);
            let decoder = vlc_decoder(surface, url, settings, false, true);
            v!(o!(decoder,"audio"),"setMuted:",bool=>true);
            (decoder, surface)
        } else {
            let media = o!(class("AVPlayerItem"),"playerItemWithURL:",Obj=>url);
            v!(media,"setPreferredPeakBitRate:",f64=>2_000_000.);
            v!(media,"setPreferredForwardBufferDuration:",f64=>1.);
            let decoder = o!(o!(class("AVPlayer"),"alloc"),"initWithPlayerItem:",Obj=>media);
            v!(decoder,"setMuted:",bool=>true);
            v!(decoder,"setVolume:",f32=>0.);
            let layer = o!(
                o!(class("AVPlayerLayer"),"playerLayerWithPlayer:",Obj=>decoder),
                "retain"
            );
            v!(layer,"setFrame:",Rect=>frame);
            v!(layer,"setZPosition:",f64=>2.);
            v!(o!(host,"layer"),"addSublayer:",Obj=>layer);
            (decoder, layer)
        };
        v!(decoder, "play");
        Some(Self {
            decoder,
            drawable,
            vlc,
            id: item.id.clone(),
            url: route,
        })
    }
    pub fn showing(&self, item: &Item) -> bool {
        self.id == item.id
    }
    pub fn ready(&self) -> bool {
        if self.vlc {
            send!(o!(self.decoder,"media"),"statistics";Stats).shown > 0
        } else {
            send!(self.drawable,"isReadyForDisplay";bool)
        }
    }
    fn promote(mut self, item: &Item, vlc: bool) -> Option<(Obj, Obj)> {
        if item.kind != Kind::Live || item.id != self.id || item.url != self.url || vlc != self.vlc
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
            v!(self.decoder, "stop");
            v!(self.decoder,"setDrawable:",Obj=>NIL);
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
    pub fn controls(&self, show: bool) {
        if !self.vlc && !self.live {
            v!(self.modal,"setShowsPlaybackControls:",bool=>!show);
            for &key in &self.hud_keys {
                v!(key,"setEnabled:",bool=>show)
            }
        }
        if show {
            v!(o!(self.modal,"view"),"bringSubviewToFront:",Obj=>self.tray);
            v!(self.overlay,"setHidden:",bool=>true);
            v!(self.live_panel,"setHidden:",bool=>true);
        }
        v!(self.tray,"setHidden:",bool=>!show);
    }
    pub fn track_names(&self, n: usize) -> Vec<(String, bool)> {
        let group = self.group(n);
        let mut out = vec![];
        for i in 0..group.count() {
            let row = group.at(i);
            let name = if self.vlc {
                rust_string(o!(row, "trackName"))
            } else {
                rust_string(o!(row, "displayName"))
            };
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
            out.push(("Désactivés".into(), group.selected.is_null()))
        }
        out
    }
    pub fn pick_track(&mut self, n: usize, idx: usize) {
        let g = self.group(n);
        if idx > g.count() {
            return;
        }
        if idx == g.count() && g.native.is_null() && !self.vlc {
            return;
        }
        g.select(if idx == g.count() { NIL } else { g.at(idx) });
        self.initialised[n] = true;
        self.refresh_tracks()
    }
    pub fn sync(&mut self) {
        if !self.live && self.ready {
            self.seek(self.position);
            self.corrections += 1;
        }
    }
    pub fn delay(&mut self, value: i32) {
        self.delay_us = value.clamp(-3000, 3000) as isize * 1000;
        if self.vlc {
            v!(self.decoder,"setCurrentAudioPlaybackDelay:",isize=>self.delay_us);
        }
    }
}
