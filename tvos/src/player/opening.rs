//! Schedule decoded live and 50p movie pictures and coalesce redundant refreshes.
//! VLCKit owns the video view. It adds it to our drawable on the main
//! thread before publishing its layer to the serialized video output.
mod feed;

use super::Transport;
use crate::apple::*;
use std::sync::OnceLock;

#[repr(C)]
struct Super {
    object: Obj,
    parent: Obj,
}

#[link(name = "objc")]
extern "C" {
    fn objc_msgSendSuper(info: *mut Super, cmd: Obj, arg: Obj);
    fn object_getClass(object: Obj) -> Obj;
    fn object_setClass(object: Obj, kind: Obj) -> Obj;
    fn class_getInstanceMethod(kind: Obj, cmd: Obj) -> Obj;
    fn class_getMethodImplementation(kind: Obj, cmd: Obj) -> Obj;
    fn class_getInstanceSize(kind: Obj) -> usize;
    fn objc_setAssociatedObject(object: Obj, key: *const u8, value: Obj, policy: usize);
    fn objc_getAssociatedObject(object: Obj, key: *const u8) -> Obj;
}

#[link(name = "CoreMedia", kind = "framework")]
extern "C" {
    fn CMSampleBufferGetPresentationTimeStamp(sample: Obj) -> super::Time;
    fn CMSampleBufferGetImageBuffer(sample: Obj) -> Obj;
    fn CMSampleBufferGetSampleAttachmentsArray(sample: Obj, create: u8) -> Obj;
}
#[link(name = "CoreVideo", kind = "framework")]
extern "C" {
    fn CVPixelBufferGetWidth(image: Obj) -> usize;
    fn CVPixelBufferGetHeight(image: Obj) -> usize;
}
#[link(name = "QuartzCore", kind = "framework")]
extern "C" {
    fn CACurrentMediaTime() -> f64;
}

fn base_layer() -> Obj {
    static BASE: OnceLock<usize> = OnceLock::new();
    *BASE.get_or_init(|| class("AVSampleBufferDisplayLayer") as usize) as Obj
}

static FIRST: u8 = 0;
static WHEN: u8 = 1;
static HD: u8 = 2;
static AVC: u8 = 3;
static LAST: u8 = 4;
static MARGIN: u8 = 5;
static LOCKED: u8 = 6;
static RESUMED: u8 = 8;
static MOVIE_SCREEN: u8 = 9;
static MOVIE: u8 = 10;

// VLC uses the drawable's UIWindow to request a mode switch. For a movie
// that matches the current output, present its complete layer tree in the
// visible host, leaving display negotiation with the player. VLCKit owns
// the drawable strongly. No UIWindow or display manager is modified.
pub(super) fn bind_matched_movie(decoder: Obj, host: Obj, output: Obj) {
    let screen = o!(o!(host, "window"), "screen");
    v!(output, "retain");
    v!(output, "removeFromSuperview");
    unsafe { objc_setAssociatedObject(output, &MOVIE_SCREEN, screen, 1) };
    v!(o!(host,"layer"),"addSublayer:",Obj=>o!(output,"layer"));
    v!(decoder,"setDrawable:",Obj=>output);
    v!(output, "release");
}

pub(super) fn detach(surface: Obj) {
    if !unsafe { objc_getAssociatedObject(surface, &MOVIE_SCREEN) }.is_null() {
        v!(o!(surface, "layer"), "removeFromSuperlayer");
    } else {
        v!(surface, "removeFromSuperview");
    }
}

// The producer and the metrics poll are on different threads. Coalesce
// outstanding requests on this layer only, without retaining its pictures.
const RETAIN_ATOMIC: usize = 0x301;
pub(super) fn take_resumed(layer: Obj) -> bool {
    unsafe {
        if objc_getAssociatedObject(layer, &RESUMED).is_null() {
            return false;
        }
        objc_setAssociatedObject(layer, &RESUMED, NIL, RETAIN_ATOMIC);
        true
    }
}

#[repr(C)]
#[derive(Default)]
struct SampleTiming {
    duration: super::Time,
    pts: super::Time,
    dts: super::Time,
}

#[link(name = "CoreMedia", kind = "framework")]
extern "C" {
    fn CMSampleBufferGetNumSamples(sample: Obj) -> isize;
    fn CMSampleBufferGetSampleTimingInfo(sample: Obj, index: isize, out: *mut SampleTiming) -> i32;
    fn CMSampleBufferCreateCopyWithNewTiming(
        allocator: Obj,
        sample: Obj,
        count: isize,
        timing: *const SampleTiming,
        out: *mut Obj,
    ) -> i32;
}

// Copy timing only. VLC owns the original sample, including the timestamps
// used to identify redraws. Both samples share the decoded pixel buffer.
unsafe fn presentation(sample: Obj, margin_us: i64) -> Obj {
    let mut time = SampleTiming::default();
    if CMSampleBufferGetNumSamples(sample) != 1
        || CMSampleBufferGetSampleTimingInfo(sample, 0, &mut time) != 0
        || time.dts.flags & 1 != 0
        || time.pts.flags & 0x1d != 1
        || time.pts.epoch != 0
        || time.pts.scale < 1000
    {
        return NIL;
    }
    let Some(value) = time
        .pts
        .value
        .checked_add((i64::from(time.pts.scale) * margin_us + 500_000) / 1_000_000)
    else {
        return NIL;
    };
    time.pts.value = value;
    let mut copy = NIL;
    if CMSampleBufferCreateCopyWithNewTiming(NIL, sample, 1, &time, &mut copy) == 0 {
        copy
    } else {
        NIL
    }
}

// VLCKit serializes enqueue on this layer. Retaining the first sample
// until the next distinct frame prevents recycling of its pixel buffer.
extern "C" fn enqueue(layer: Obj, cmd: Obj, sample: Obj) {
    unsafe {
        let device_hd = !objc_getAssociatedObject(layer, &HD).is_null();
        let start = objc_getAssociatedObject(layer, &WHEN);
        let first = objc_getAssociatedObject(layer, &FIRST);
        let paced = !objc_getAssociatedObject(layer, &MARGIN).is_null();
        let avc = !objc_getAssociatedObject(layer, &AVC).is_null();
        let movie = paced && !objc_getAssociatedObject(layer, &MOVIE).is_null();
        let hd = device_hd || movie;
        let mut copy = NIL;
        if paced || start.is_null() || !first.is_null() {
            let time = CACurrentMediaTime();
            let image = CMSampleBufferGetImageBuffer(sample);
            let plain = CMSampleBufferGetSampleAttachmentsArray(sample, 0).is_null();
            let pts = CMSampleBufferGetPresentationTimeStamp(sample);
            let hevc = !avc && !hd;
            let valid = plain
                && (!(avc || paced) || (pts.epoch == 0 && o!(layer, "controlTimebase").is_null()))
                && !image.is_null()
                && pts.flags & 0x1d == 1
                && pts.scale > 0
                && CVPixelBufferGetWidth(image) == 1920
                && matches!(CVPixelBufferGetHeight(image), 1080 | 1088);
            let queued = hd
                && valid
                && pts.epoch == 0
                && (0.001..0.600).contains(&(pts.seconds() - time))
                && o!(layer, "controlTimebase").is_null();
            let mut handoff = false;
            if start.is_null() {
                let timestamp = o!(class("NSNumber"),"numberWithDouble:",f64=>time);
                objc_setAssociatedObject(layer, &WHEN, timestamp, 1);
                if valid && (paced || avc || !hd || queued) {
                    objc_setAssociatedObject(layer, &FIRST, sample, 1);
                }
            } else if !first.is_null() {
                let age = time - send!(start,"doubleValue";f64);
                let original = CMSampleBufferGetPresentationTimeStamp(first);
                let same = valid
                    && pts.epoch == original.epoch
                    && image == CMSampleBufferGetImageBuffer(first);
                let delta = pts.seconds() - original.seconds();
                let duplicate = if avc {
                    let last = objc_getAssociatedObject(layer, &LAST);
                    let elapsed = if last.is_null() {
                        age
                    } else {
                        time - send!(last,"doubleValue";f64)
                    };
                    pts.epoch == 0
                        && dock_tv::quality::avc_redraw(
                            same,
                            age,
                            elapsed,
                            delta,
                            original.seconds() - time,
                        )
                } else if hd {
                    // VLC can keep repainting the same still until audio starts.
                    (paced && dock_tv::quality::movie_redraw(same, age, delta))
                        || queued
                            && dock_tv::quality::pending_redraw(
                                same,
                                age,
                                delta,
                                original.seconds() - time,
                            )
                } else {
                    dock_tv::quality::opening_redraw(same, age, delta)
                        || dock_tv::quality::live_redraw(same, delta, original.seconds() - time)
                };
                if duplicate {
                    return;
                }
                if avc
                    && paced
                    && valid
                    && !same
                    && (0.8..1.2).contains(&(pts.seconds() - send!(start,"doubleValue";f64)))
                    && objc_getAssociatedObject(layer, &LOCKED).is_null()
                {
                    let extra = dock_tv::quality::avc_handoff_extra_us(
                        pts.seconds(),
                        time,
                        super::refresh::reference(),
                        delta,
                    );
                    if extra > 0 {
                        let shift = o!(class("NSNumber"),"numberWithLongLong:",i64=>extra);
                        objc_setAssociatedObject(layer, &LOCKED, shift, 1);
                    }
                }
                let movie_gap = movie && valid && dock_tv::quality::movie_handoff(same, age, delta);
                let resumed = hevc
                    && paced
                    && valid
                    && dock_tv::quality::hevc_relock(same, age, delta, pts.seconds() - time);
                if resumed || (movie_gap && age >= 0.620) {
                    let yes = o!(class("NSNumber"),"numberWithBool:",bool=>true);
                    objc_setAssociatedObject(layer, &RESUMED, yes, RETAIN_ATOMIC);
                }
                // A new picture after a long gap can safely relock in
                // that gap, before a stale phase costs another refresh.
                handoff = movie_gap
                    || resumed
                    || (hevc
                        && paced
                        && dock_tv::quality::hevc_clock_handoff(
                            same,
                            age,
                            delta,
                            pts.seconds() - time,
                        ));
                // Keep one sample through the audio handoff. Its replacement
                // is always forwarded. Only a repeated buffer can be merged.
                let next =
                    if movie && valid && (0.0..dock_tv::quality::MOVIE_HANDOFF).contains(&age) {
                        sample
                    } else if avc && valid && (0.0..dock_tv::quality::AVC_HANDOFF).contains(&age) {
                        if age < 1.2 {
                            let timestamp = o!(class("NSNumber"),"numberWithDouble:",f64=>time);
                            objc_setAssociatedObject(layer, &LAST, timestamp, 1);
                        }
                        sample
                    } else if (hevc && valid && paced)
                        || (!avc && queued && (0.0..1.2).contains(&age))
                    {
                        sample
                    } else {
                        NIL
                    };
                objc_setAssociatedObject(layer, &FIRST, next, 1);
            }
            if paced && valid {
                let locked = objc_getAssociatedObject(layer, &LOCKED);
                let margin_us = if avc {
                    let age = if start.is_null() {
                        0.
                    } else {
                        pts.seconds() - send!(start,"doubleValue";f64)
                    };
                    if hd {
                        dock_tv::quality::avc_locked_margin_us(
                            age,
                            send!(locked,"longLongValue";i64),
                        )
                    } else {
                        dock_tv::quality::avc_4k_margin_us(age, send!(locked,"longLongValue";i64))
                    }
                } else {
                    let previous = send!(locked,"longLongValue";i64);
                    let target = if movie {
                        dock_tv::quality::movie_refresh_us(
                            pts.seconds(),
                            time,
                            super::refresh::reference(),
                        )
                    } else {
                        dock_tv::quality::refresh_margin_us(
                            pts.seconds(),
                            time,
                            super::refresh::reference(),
                        )
                    };
                    match target {
                        Some(us) => {
                            let us = if locked.is_null() || handoff {
                                us
                            } else {
                                dock_tv::quality::follow_refresh_us(previous, us)
                            };
                            if us != previous {
                                let delay = o!(class("NSNumber"),"numberWithLongLong:",i64=>us);
                                objc_setAssociatedObject(layer, &LOCKED, delay, 1);
                            }
                            us
                        }
                        None if locked.is_null() => 36_000,
                        None => previous,
                    }
                };
                let margin_us = if movie {
                    dock_tv::quality::movie_margin_us(
                        margin_us,
                        start.is_null(),
                        !objc_getAssociatedObject(layer, &RESUMED).is_null(),
                        pts.seconds() - time,
                        device_hd,
                    )
                } else {
                    margin_us
                };
                if margin_us > 0 {
                    copy = presentation(sample, margin_us);
                }
            }
        }
        if paced {
            // A paced HD-style queue without live AVC holds a movie.
            // Send its first still immediately, then follow the display link.
            let timing = if (avc || hd) && start.is_null() {
                feed::Timing::Immediate
            } else if avc && !hd {
                feed::Timing::Avc4k
            } else if avc {
                feed::Timing::Avc
            } else if movie {
                feed::Timing::Movie
            } else {
                feed::Timing::Hevc
            };
            if !copy.is_null() && feed::submit(layer, cmd, copy, timing) {
                return;
            }
            // Preserve ordering on invalid timing, attachments and fallback.
            feed::drain();
        }
        let mut info = Super {
            object: layer,
            parent: base_layer(),
        };
        if copy.is_null() {
            objc_msgSendSuper(&mut info, cmd, sample);
        } else {
            objc_msgSendSuper(&mut info, cmd, copy);
            super::CFRelease(copy);
        }
    }
}

extern "C" fn flush(layer: Obj, cmd: Obj) {
    unsafe {
        if paced(layer) {
            feed::drain();
        }
        let clear: unsafe extern "C" fn(Obj, Obj) =
            std::mem::transmute(class_getMethodImplementation(base_layer(), cmd));
        clear(layer, cmd);
    }
}

extern "C" fn added(host: Obj, cmd: Obj, child: Obj) {
    let mut info = Super {
        object: host,
        parent: class("UIView"),
    };
    unsafe { objc_msgSendSuper(&mut info, cmd, child) };
    let layer = o!(child, "layer");
    let base = base_layer();
    let Some(layer) = super::render::display_layer(layer, base) else {
        return;
    };
    let owner = unsafe { objc_getAssociatedObject(host, &MOVIE_SCREEN) };
    let screen = if owner.is_null() {
        o!(o!(host, "window"), "screen")
    } else {
        owner
    };
    if send!(screen, "maximumFramesPerSecond";isize) != 50
        || unsafe { object_getClass(layer) } != base
    {
        return;
    }
    crate::with_tv(|tv| {
        let Some(p) = tv.player.as_mut() else { return };
        if p.software || o!(p.decoder, "drawable") != host {
            return;
        }
        let avc = p.transport.as_ref().is_some_and(Transport::avc);
        let aligned = p.transport.as_ref().is_some_and(Transport::aligned);
        let movie =
            p.movie_50 && !p.live && p.delay_us == 0 && o!(layer, "controlTimebase").is_null();
        let hevc = p.transport.as_ref().is_some_and(Transport::hevc);
        if !(movie || p.live && p.transport.is_some() && (avc || hevc || p.hd || aligned)) {
            return;
        }
        // Only this fresh, unmodified instance. Never replace a method
        // on UIKit, AVFoundation, a third-party class, or a KVO subclass.
        let kind = class("DockOpeningLayer");
        unsafe {
            if !kind.is_null()
                && class_getInstanceSize(base) == class_getInstanceSize(kind)
                && object_getClass(layer) == base
            {
                let yes = o!(class("NSNumber"),"numberWithBool:",bool=>true);
                if movie {
                    objc_setAssociatedObject(layer, &MOVIE, yes, 1);
                }
                if p.hd {
                    objc_setAssociatedObject(layer, &HD, yes, 1);
                }
                if avc {
                    objc_setAssociatedObject(layer, &AVC, yes, 1);
                }
                let timed = movie || avc || (!p.hd && (aligned || hevc));
                if p.live && crate::arg("--trace-live") {
                    eprintln!(
                        "DP PROBE surface=1 avc={} hevc={} aligned={} paced={}",
                        avc as u8,
                        hevc as u8,
                        aligned as u8,
                        (timed && p.delay_us == 0 && o!(layer, "controlTimebase").is_null()) as u8
                    );
                }
                if timed && p.delay_us == 0 && o!(layer, "controlTimebase").is_null() {
                    p.rendering.prime_refresh();
                    objc_setAssociatedObject(
                        layer,
                        &MARGIN,
                        o!(class("NSNumber"),"numberWithBool:",bool=>true),
                        1,
                    );
                }
                object_setClass(layer, kind);
            }
        }
    });
}

pub(super) fn paced(layer: Obj) -> bool {
    unsafe { !objc_getAssociatedObject(layer, &MARGIN).is_null() }
}

pub(super) fn surface(host: Obj, frame: Rect) -> Obj {
    static INSTALL: OnceLock<bool> = OnceLock::new();
    let installed = INSTALL.get_or_init(|| {
        let base = base_layer();
        if base.is_null()
            || unsafe { class_getInstanceMethod(base, sel("enqueueSampleBuffer:\0")) }.is_null()
        {
            return false;
        }
        try_register(
            "AVSampleBufferDisplayLayer",
            "DockOpeningLayer",
            "",
            &[
                ("enqueueSampleBuffer:", enqueue as *const (), "v@:@"),
                ("flush", flush as *const (), "v@:"),
                ("flushAndRemoveImage", flush as *const (), "v@:"),
            ],
        ) && try_register(
            "UIView",
            "DockOpeningView",
            "",
            &[("didAddSubview:", added as *const (), "v@:@")],
        )
    });
    view(
        host,
        if *installed {
            "DockOpeningView"
        } else {
            "UIView"
        },
        frame,
    )
}
