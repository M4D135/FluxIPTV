//! Read the counters of VLC's AVSampleBufferDisplayLayer on tvOS 17.4+.
//! The asynchronous callback owns no player, layer, or UIKit state.
use crate::apple::*;
use block2::RcBlock;
use dock_tv::quality::{DecodePressure, DecodeSample, LivePhase, RenderWatch};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

#[link(name = "VideoToolbox", kind = "framework")]
extern "C" {
    fn VTIsHardwareDecodeSupported(codec: u32) -> u8;
}

// A track can exist before VLC knows its size or cadence.
fn hevc_50(decoder: Obj) -> Option<bool> {
    let track = o!(o!(decoder, "videoTracks"), "firstObject");
    if track.is_null() {
        return None;
    }
    let video = o!(track, "video");
    let num = send!(video,"frameRate";u32);
    let den = send!(video,"frameRateDenominator";u32);
    let size = send!(decoder,"videoSize";Point);
    if den == 0 || num == 0 || size.x <= 0. || size.y <= 0. {
        return None;
    }
    Some(
        send!(track,"codec";u32).to_le_bytes() == *b"hevc"
            && den.checked_mul(50) == Some(num)
            && size.x == 1920.
            && size.y == 1080.,
    )
}

pub(super) fn display_layer(layer: Obj, kind: Obj) -> Option<Obj> {
    if send!(layer,"isKindOfClass:",Obj=>kind;bool) {
        return Some(layer);
    }
    let children = o!(layer, "sublayers");
    (0..send!(children,"count";usize))
        .find_map(|i| display_layer(o!(children,"objectAtIndex:",usize=>i), kind))
}

/// VLC can report "shown" before the video has reached the screen.
/// Older VLC outputs without a sample-buffer layer use their own counter.
pub(super) fn visible(decoder: Obj) -> bool {
    if !send!(decoder,"hasVideoOut";bool) {
        return false;
    }
    let view = o!(decoder, "drawable");
    if !send!(view,"isKindOfClass:",Obj=>class("UIView");bool)
        || o!(view, "window").is_null()
        || send!(view,"isHidden";bool)
    {
        return false;
    }
    let bounds = send!(view,"bounds";Rect);
    if bounds.w <= 0. || bounds.h <= 0. {
        return false;
    }
    let Some(layer) = display_layer(o!(view, "layer"), class("AVSampleBufferDisplayLayer")) else {
        return true;
    };
    let renderer = o!(layer, "sampleBufferRenderer");
    !send!(layer,"isHidden";bool)
        && send!(renderer,"status";isize) != 2
        && !send!(renderer,"requiresFlushToResumeDecoding";bool)
        && (!send!(layer,"respondsToSelector:",Obj=>sel("isReadyForDisplay\0");bool)
            || send!(layer,"isReadyForDisplay";bool))
}

#[derive(Default)]
pub(super) struct Output {
    pub(super) metrics: Option<(u64, u64, u64)>,
    watch: RenderWatch,
    layer_id: usize,
    margin: super::margin::Margin,
    matched: Option<bool>,
    phase: LivePhase,
    refresh: super::refresh::Refresh,
    pending: Option<Receiver<(u64, u64)>>,
    next: u64,
    pressure: DecodePressure,
    overloaded: bool,
    warning: dock_tv::quality::LiveWarning,
}

impl Output {
    pub(super) fn prime_refresh(&mut self) {
        self.refresh.start();
    }

    pub(super) fn prepare_resume(&mut self, now: u64) {
        if self.matched == Some(true) {
            self.refresh.resample(now);
        }
    }

    pub(super) fn restart(&mut self) {
        self.metrics = None;
        self.watch.replace_layer();
        self.pending = None;
        self.next = 0;
        self.layer_id = 0;
        self.phase = LivePhase::default();
        self.refresh = Default::default();
        self.matched = None;
        self.margin = Default::default();
        self.pressure = DecodePressure::default();
    }

    pub(super) fn manual_delay(&mut self) {
        // The user now owns the trim, even if it matches our previous value.
        self.phase.restore_due(0, false);
    }

    pub(super) fn interrupt(&mut self) {
        self.watch.interrupt();
        self.pending = None;
        self.pressure = DecodePressure::default();
    }

    pub(super) fn decode(&mut self, decoder: Obj, playing: bool, sample: DecodeSample) {
        if !self.overloaded && self.pressure.overloaded(playing, sample) {
            self.overloaded = hevc_50(decoder) == Some(true)
                && unsafe { VTIsHardwareDecodeSupported(u32::from_be_bytes(*b"hvc1")) == 0 };
        }
    }

    pub(super) fn show_warning(&mut self, now: u64, unobstructed: bool) -> bool {
        self.warning.visible(now, self.overloaded, unobstructed)
    }

    pub(super) fn summary(&self) -> String {
        let mut text = self
            .watch
            .dropped()
            .map(|n| format!("   ·   Sauts tvOS {n}"))
            .unwrap_or_default();
        if self.overloaded {
            text.push_str("   ·   HEVC 1080p50 trop exigeant · Essayez une version H.264");
        }
        text
    }

    pub(super) fn refresh_due(&self, link: Obj, now: u64) -> bool {
        self.refresh.0 == link
            && (2150..=3600).contains(&now)
            && (now >= self.next || self.pending.is_some())
    }

    // Poll asynchronously. During the handoff to the audio clock we take
    // two phase readings 120 ms apart instead of waiting for two UI ticks.
    pub(super) fn poll(
        &mut self,
        decoder: Obj,
        now: u64,
        position: u64,
        filtering: bool,
        live: bool,
        aligned: bool,
    ) -> bool {
        // Restoration cannot depend on a metrics callback or a live layer.
        if self.phase.restore_due(now, live)
            && send!(decoder,"currentAudioPlaybackDelay";isize) == self.phase.trim_us()
        {
            v!(decoder,"setCurrentAudioPlaybackDelay:",isize=>0);
        }
        let phase =
            self.refresh
                .sample(decoder, now, aligned && live && self.matched == Some(true));
        if !filtering {
            self.watch.interrupt();
        }
        // A pause or a manual audio adjustment takes precedence over
        // the next metrics callback, which can arrive several ticks later.
        if !live && self.margin.active() {
            self.pending = None;
            self.next = 0;
        }
        let mut disable = false;
        let mut sample = None;
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok((frames, drops)) => {
                    self.metrics = Some((now, frames, drops));
                    sample = Some((frames, drops));
                    disable = self.watch.observe(filtering, now, position, frames, drops);
                }
                Err(TryRecvError::Empty) if now < self.next.saturating_add(1000) => return false,
                Err(_) => self.watch.interrupt(),
            }
            self.pending = None;
        }
        if now < self.next && sample.is_none() {
            return disable;
        }

        let due = now >= self.next;
        if due {
            let starting = live && self.matched.is_none() && now < 2000;
            self.next = now.saturating_add(if starting { 80 } else { 1000 });
        }
        let view = o!(decoder, "drawable");
        if !send!(view,"isKindOfClass:",Obj=>class("UIView");bool) {
            return disable;
        }
        let Some(layer) = display_layer(o!(view, "layer"), class("AVSampleBufferDisplayLayer"))
        else {
            return disable;
        };
        let renderer = o!(layer, "sampleBufferRenderer");
        if !send!(renderer,"respondsToSelector:",Obj=>sel("loadVideoPerformanceMetricsWithCompletionHandler:\0");bool)
        {
            self.next = u64::MAX;
            return disable;
        }
        if self.layer_id != layer as usize {
            self.phase.rebase();
            self.metrics = None;
            self.watch.replace_layer();
            self.layer_id = layer as usize;
            self.margin = Default::default();
            self.matched = None;
            sample = None;
            disable = false;
        }
        // The same layer can survive a track or display mode change.
        if live && (due || self.matched.is_none()) {
            let screen = o!(o!(view, "window"), "screen");
            let hz = send!(screen,"maximumFramesPerSecond";isize);
            self.matched = hevc_50(decoder)
                .filter(|_| hz > 0)
                .map(|hevc| hz == 50 && hevc);
        }
        // The producer and timebase margins are mutually exclusive.
        // For paced pictures the feeder already controls submission.
        // A second correction would also move the audio master.
        let adjust = live && self.matched == Some(true);
        let paced = adjust && super::opening::paced(layer);
        if paced && aligned && super::opening::take_resumed(layer) {
            if crate::arg("--trace-live") {
                eprintln!("DP PROBE relock_ms={now}");
            }
            self.refresh.resample(now);
        }
        self.margin.update(layer, sample, adjust && !paced);
        if !adjust || paced || !self.margin.active() {
            self.phase.rebase();
        } else if send!(decoder,"currentAudioPlaybackDelay";isize) == 0
            && sample.is_some_and(|(frames, drops)| {
                // A fixed delay can shift a good phase into the late window.
                if aligned {
                    phase.is_some_and(|us| self.phase.forecast(now, frames, drops, us))
                } else {
                    self.phase.observe(now, frames, drops)
                }
            })
        {
            v!(decoder,"setCurrentAudioPlaybackDelay:",isize=>self.phase.trim_us());
        }
        if !due || (live && self.matched.is_none() && now < 2000) {
            return disable;
        }
        self.next = if adjust && aligned && now < 3600 {
            if now < 2150 {
                (now + 500).min(2150)
            } else {
                now + 120
            }
        } else {
            now.saturating_add(if adjust { 500 } else { 1000 })
        };
        let (tx, rx) = channel();
        let reply = RcBlock::new(move |metrics: Obj| {
            let frames = send!(metrics,"totalNumberOfFrames";isize);
            let dropped = send!(metrics,"numberOfDroppedFrames";isize);
            if frames > 0 && dropped >= 0 {
                let _ = tx.send((frames as u64, dropped as u64));
            }
        });
        self.pending = Some(rx);
        v!(renderer,"loadVideoPerformanceMetricsWithCompletionHandler:",Obj=>RcBlock::as_ptr(&reply).cast());
        disable
    }
}
