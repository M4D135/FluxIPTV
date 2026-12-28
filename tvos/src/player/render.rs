//! Read the counters of VLC's AVSampleBufferDisplayLayer on tvOS 17.4+.
//! The asynchronous callback owns no player, layer, or UIKit state.
use crate::apple::*;
use block2::RcBlock;
use dock_tv::quality::{DecodePressure, DecodeSample, RenderWatch};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

#[link(name = "VideoToolbox", kind = "framework")]
extern "C" {
    fn VTIsHardwareDecodeSupported(codec: u32) -> u8;
}

fn hevc_50(decoder: Obj) -> bool {
    let track = o!(o!(decoder, "videoTracks"), "firstObject");
    if send!(track,"codec";u32).to_le_bytes() != *b"hevc" {
        return false;
    }
    let video = o!(track, "video");
    let num = send!(video,"frameRate";u32);
    let den = send!(video,"frameRateDenominator";u32);
    let size = send!(decoder,"videoSize";Point);
    den > 0 && den.checked_mul(50) == Some(num) && size.x == 1920. && size.y == 1080.
}

fn display_layer(layer: Obj, kind: Obj) -> Option<Obj> {
    if send!(layer,"isKindOfClass:",Obj=>kind;bool) {
        return Some(layer);
    }
    let children = o!(layer, "sublayers");
    (0..send!(children,"count";usize))
        .find_map(|i| display_layer(o!(children,"objectAtIndex:",usize=>i), kind))
}

#[derive(Default)]
pub(super) struct Output {
    watch: RenderWatch,
    layer_id: usize,
    margin: super::margin::Margin,
    matched: Option<bool>,
    pending: Option<Receiver<(u64, u64)>>,
    next: u64,
    pressure: DecodePressure,
    overloaded: bool,
    warning: dock_tv::quality::LiveWarning,
}

impl Output {
    pub(super) fn restart(&mut self) {
        self.watch.replace_layer();
        self.pending = None;
        self.next = 0;
        self.layer_id = 0;
        self.matched = None;
        self.margin = Default::default();
        self.pressure = DecodePressure::default();
    }

    pub(super) fn interrupt(&mut self) {
        self.watch.interrupt();
        self.pending = None;
        self.pressure = DecodePressure::default();
    }

    pub(super) fn decode(&mut self, decoder: Obj, playing: bool, sample: DecodeSample) {
        if !self.overloaded && self.pressure.overloaded(playing, sample) {
            self.overloaded = hevc_50(decoder)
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

    // Poll every second, or twice per second for matched live video. Never wait for the renderer on the UI thread.
    pub(super) fn poll(
        &mut self,
        decoder: Obj,
        now: u64,
        position: u64,
        filtering: bool,
        live: bool,
    ) -> bool {
        if !filtering {
            self.watch.interrupt();
        }
        let mut disable = false;
        let mut sample = None;
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok((frames, drops)) => {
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
            self.next = now.saturating_add(1000);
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
            self.watch.replace_layer();
            self.layer_id = layer as usize;
            self.margin = Default::default();
            self.matched = None;
            sample = None;
            disable = false;
        }
        if live
            && self.matched.is_none()
            && !o!(o!(decoder, "videoTracks"), "firstObject").is_null()
        {
            let screen = o!(o!(view, "window"), "screen");
            let hz = send!(screen,"maximumFramesPerSecond";isize);
            if hz > 0 && send!(decoder,"videoSize";Point).x > 0. {
                self.matched = Some(hz == 50 && hevc_50(decoder));
            }
        }
        let adjust = live && self.matched == Some(true);
        if let Some((frames, drops)) = sample {
            self.margin.observe(layer, frames, drops, adjust);
        }
        if !due {
            return disable;
        }
        if adjust {
            self.next = now.saturating_add(500);
        }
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
