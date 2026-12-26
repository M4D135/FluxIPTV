use crate::apple::*;
use crate::quality::{FilterGuard, Profile};
use dock_core::{Item, Kind};
use dock_playback::{Action, Sample, Watch};
use std::time::Instant;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Time {
    value: i64,
    scale: i32,
    flags: u32,
    epoch: i64,
}
impl Time {
    fn seconds(self) -> f64 {
        if self.flags & 1 == 1 && self.scale > 0 {
            self.value as f64 / self.scale as f64
        } else {
            0.
        }
    }
    fn at(seconds: f64) -> Self {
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
    pub retry: bool,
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
    hd: bool,
    watch: Watch,
    bad_stamps: u8,
    next_native_seek: u64,
    delay_us: isize,
    filter_guard: Option<FilterGuard>,
    pub filter_suspended: bool,
}

pub enum Status {
    Active,
    Closed,
    Failed,
}

impl Player {
    pub fn start(
        root: Obj,
        item: &Item,
        id: String,
        vlc: bool,
        retry: bool,
        resume: f64,
        profile: Profile,
    ) -> Option<Self> {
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
        let modal = o!(
            class(if vlc {
                "DockCinema"
            } else {
                "AVPlayerViewController"
            }),
            "new"
        );
        v!(modal,"setModalPresentationStyle:",isize=>0);
        let mut output = NIL;
        let mut overlay = NIL;
        let decoder = if vlc {
            let video = o!(modal, "view");
            let frame = send!(video,"bounds";Rect);
            let host = view(video, "UIView", frame);
            v!(video,"setBackgroundColor:",Obj=>color(0));
            let media = o!(class("VLCMedia"),"mediaWithURL:",Obj=>url);
            for option in [
                ":network-caching=3000",
                ":drop-late-frames",
                ":skip-frames",
                ":avcodec-hw=any",
            ] {
                v!(media,"addOption:",Obj=>string(option));
            }
            let decoder = o!(class("VLCMediaPlayer"), "new");
            v!(decoder,"setDrawable:",Obj=>host);
            v!(decoder,"setMedia:",Obj=>media);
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
            let media = o!(class("AVPlayerItem"),"playerItemWithURL:",Obj=>url);
            if hd && !live {
                output = o!(o!(class("AVPlayerItemVideoOutput"),"alloc"),"initWithPixelBufferAttributes:",Obj=>NIL);
                v!(media,"addOutput:",Obj=>output);
            }
            let decoder = o!(o!(class("AVPlayer"),"alloc"),"initWithPlayerItem:",Obj=>media);
            v!(modal,"setPlayer:",Obj=>decoder);
            decoder
        };
        v!(root,"presentViewController:animated:completion:",Obj=>modal,bool=>false,Obj=>NIL);
        v!(decoder, "play");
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
            retry,
            decoder,
            modal,
            output,
            overlay,
            hd,
            live,
            resume,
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
        })
    }

    fn interrupted(&mut self, now: u64) {
        if let Some(g) = self.filter_guard.as_mut() {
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
            4 if self.ready && !self.live && send!(self.decoder,"isSeekable";bool) => {
                self.seek(self.position);
                self.corrections += 1;
            }
            4 | 6 => {
                self.interrupted(self.elapsed());
                if send!(self.decoder,"state";isize) == 3 {
                    v!(self.decoder, "play")
                } else {
                    v!(self.decoder, "pause")
                }
            }
            2 => self.seek(self.position - 15.),
            3 => self.seek(self.position + 15.),
            0 | 1 => {
                let tracks = if press == 0 {
                    o!(self.decoder, "audioTracks")
                } else {
                    o!(self.decoder, "textTracks")
                };
                let count = send!(tracks,"count";usize);
                let track = |i: usize| o!(tracks,"objectAtIndex:",usize=>i);
                let index = (0..count)
                    .find(|i| send!(track(*i),"isSelected";bool))
                    .map_or(0, |i| i + 1);
                if press == 1 && index == count {
                    v!(self.decoder, "deselectAllTextTracks");
                } else if count > 0 {
                    v!(track(index%count),"setSelectedExclusively:",bool=>true);
                }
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
            if state == 6 || state == 4 && !self.ready && now > 1500 {
                return Status::Failed;
            }
            if self.ready && state == 4 {
                return Status::Closed;
            }
            let media = o!(self.decoder, "media");
            if media.is_null() {
                return Status::Failed;
            }
            let stats = send!(media,"statistics";Stats);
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
            if self.hd && self.ready && !self.live && self.resume == 0. {
                let sample = Sample {
                    clock: now,
                    position: ms,
                    duration: total,
                    frames: stats.shown,
                    lost: stats.lost,
                    audio: stats.audio,
                    playing: state == 2,
                    seekable: send!(self.decoder,"isSeekable";bool),
                    live: false,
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
            let show = now < self.overlay_until || state == 3;
            v!(self.overlay,"setHidden:",bool=>!show);
            if show && self.ready {
                let pos = if self.live {
                    "Direct".into()
                } else {
                    format!("{} / {}", duration(ms / 1000), duration(total / 1000))
                };
                let pause = if state == 3 { "Pause · " } else { "" };
                let navigation = if self.live {
                    ""
                } else {
                    "← → 15 s      Centre · Recaler"
                };
                let text = format!("{pause}{pos}      {navigation}      ↑ Audio      ↓ Sous-titres      Menu · Retour");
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
            self.ready |= send!(self.modal,"isReadyForDisplay";bool);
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
        if !self.ready && now >= 22000 {
            return Status::Failed;
        }
        if self.ready && self.resume > 0. && self.length > 0. {
            if self.resume + 5. < self.length {
                self.seek(self.resume);
            }
            self.resume = 0.;
        }
        Status::Active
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
            v!(self.modal,"setPlayer:",Obj=>NIL);
        }
        v!(self.output, "release");
        v!(self.decoder, "release");
        v!(self.modal, "release");
    }
}
