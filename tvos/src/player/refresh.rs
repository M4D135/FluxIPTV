//! A short-lived refresh reference at 50 Hz startup and after an underrun.
//! No pixel buffers or callbacks on the VLC rendering thread.
use super::Transport;
use crate::apple::*;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Once;

// The single tvOS display is shared by the UI and video threads. Publish
// only its monotonic timestamp, never a borrowed Objective-C object.
static LAST_REFRESH: AtomicU64 = AtomicU64::new(0);

pub(super) fn reference() -> f64 {
    f64::from_bits(LAST_REFRESH.load(Ordering::Relaxed))
}

#[link(name = "QuartzCore", kind = "framework")]
extern "C" {
    fn CACurrentMediaTime() -> f64;
    fn libvlc_media_player_get_time(player: Obj) -> i64;
    static NSRunLoopCommonModes: Obj;
}

#[derive(Default)]
pub(super) struct Refresh(pub(super) Obj, u64);

// Consume the first metrics replies promptly, without running a full UI
// tick or touching audio on the VLC render thread. A detached link cannot
// drive a replacement player, even if a callback is already in flight.
extern "C" fn refresh(_: Obj, _: Obj, link: Obj) {
    let stamp = send!(link,"timestamp";f64);
    let next = send!(link,"targetTimestamp";f64);
    if (0.0199..=0.0201).contains(&(next - stamp)) {
        LAST_REFRESH.store(stamp.to_bits(), Ordering::Relaxed);
    }
    crate::with_tv(|tv| {
        let Some(p) = tv.player.as_mut() else { return };
        let now = p.elapsed();
        if p.rendering.refresh_due(link, now)
            && p.live
            && !p.hd
            && p.ready
            && !p.software
            && !p.paused
            && p.delay_us == 0
            && p.filter_guard.is_none()
            && p.transport.as_ref().is_some_and(Transport::aligned)
            && send!(p.decoder,"state";isize) == 2
        {
            p.rendering.poll(
                p.decoder,
                now,
                (p.position * 1000.) as u64,
                false,
                true,
                true,
            );
        }
    });
}

impl Refresh {
    pub(super) fn resample(&mut self, now: u64) {
        self.1 = now.saturating_add(2000);
        self.start();
    }

    pub(super) fn start(&mut self) {
        if self.0.is_null() {
            static INSTALL: Once = Once::new();
            INSTALL.call_once(|| {
                register(
                    "NSObject",
                    "DockRefresh",
                    "",
                    &[("refresh:", refresh as *const (), "v@:@")],
                );
            });
            let target = o!(class("DockRefresh"), "new");
            let link = o!(class("CADisplayLink"),"displayLinkWithTarget:selector:",Obj=>target,Obj=>sel("refresh:\0"));
            self.0 = o!(link, "retain");
            v!(target, "release");
            v!(link,"addToRunLoop:forMode:",Obj=>o!(class("NSRunLoop"),"mainRunLoop"),Obj=>unsafe{NSRunLoopCommonModes});
        }
    }

    pub(super) fn sample(&mut self, decoder: Obj, now: u64, enabled: bool) -> Option<u32> {
        // The first scheduled picture can precede VLC's track metadata.
        if now <= 5000 && (!enabled || now < 1000) {
            return None;
        }
        if now > 5000 {
            // After startup only the host timestamp is needed. Leave
            // the decoder and its audio clock alone.
            if enabled && now < self.1 {
                return None;
            }
            if !self.0.is_null() {
                *self = Self::default();
            }
            return None;
        }
        // The bridge belongs to VLCKit, and may be absent on another build.
        if self.0.is_null() {
            if !send!(decoder,"respondsToSelector:",Obj=>sel("libVLCMediaPlayer\0");bool) {
                return None;
            }
            self.start();
            return None;
        }
        let stamp = send!(self.0,"timestamp";f64);
        let target = send!(self.0,"targetTimestamp";f64);
        let player = o!(decoder, "libVLCMediaPlayer");
        if player.is_null() || !(0.0199..=0.0201).contains(&(target - stamp)) {
            return None;
        }
        let start = unsafe { CACurrentMediaTime() };
        let time = unsafe { libvlc_media_player_get_time(player) };
        let end = unsafe { CACurrentMediaTime() };
        if time <= 0 || end - start > 0.0005 || !(0.0..0.04).contains(&(end - stamp)) {
            return None;
        }
        let host = ((start - stamp + (end - start) * 0.5) * 1e6).round() as i64;
        // The transport PCR advanced relative to the original video PTS.
        Some(dock_tv::quality::presentation_phase(host, time))
    }
}

impl Drop for Refresh {
    fn drop(&mut self) {
        if !self.0.is_null() {
            v!(self.0, "invalidate");
            v!(self.0, "release");
        }
    }
}
