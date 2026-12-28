//! Coalesce the redundant redraws of the initial decoded picture.
//! VLCKit owns the video view. It adds it to our drawable on the main
//! thread before publishing its layer to the serialized video output.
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

// VLCKit serializes enqueue on this layer. Retaining the first sample
// until the next distinct frame prevents recycling of its pixel buffer.
extern "C" fn enqueue(layer: Obj, cmd: Obj, sample: Obj) {
    unsafe {
        let start = objc_getAssociatedObject(layer, &WHEN);
        let first = objc_getAssociatedObject(layer, &FIRST);
        if start.is_null() || !first.is_null() {
            let time = CACurrentMediaTime();
            let image = CMSampleBufferGetImageBuffer(sample);
            let plain = CMSampleBufferGetSampleAttachmentsArray(sample, 0).is_null();
            let pts = CMSampleBufferGetPresentationTimeStamp(sample);
            let hd = !objc_getAssociatedObject(layer, &HD).is_null();
            let avc = !objc_getAssociatedObject(layer, &AVC).is_null();
            let valid = plain
                && (!avc || (pts.epoch == 0 && o!(layer, "controlTimebase").is_null()))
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
            if start.is_null() {
                let timestamp = o!(class("NSNumber"),"numberWithDouble:",f64=>time);
                objc_setAssociatedObject(layer, &WHEN, timestamp, 1);
                if valid && (avc || !hd || queued) {
                    objc_setAssociatedObject(layer, &FIRST, sample, 1);
                }
            } else {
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
                    queued
                        && dock_tv::quality::pending_redraw(
                            same,
                            age,
                            delta,
                            original.seconds() - time,
                        )
                } else {
                    dock_tv::quality::opening_redraw(same, age, delta)
                };
                if duplicate {
                    return;
                }
                // Keep one sample through the audio handoff. Its replacement
                // is always forwarded. Only a repeated buffer can be merged.
                let next = if avc && valid && (0.0..dock_tv::quality::AVC_HANDOFF).contains(&age) {
                    if age < 1.2 {
                        let timestamp = o!(class("NSNumber"),"numberWithDouble:",f64=>time);
                        objc_setAssociatedObject(layer, &LAST, timestamp, 1);
                    }
                    sample
                } else if !avc && queued && (0.0..1.2).contains(&age) {
                    sample
                } else {
                    NIL
                };
                objc_setAssociatedObject(layer, &FIRST, next, 1);
            }
        }
        let mut info = Super {
            object: layer,
            parent: base_layer(),
        };
        objc_msgSendSuper(&mut info, cmd, sample);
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
    let screen = o!(o!(host, "window"), "screen");
    if send!(screen, "maximumFramesPerSecond";isize) != 50
        || unsafe { object_getClass(layer) } != base
    {
        return;
    }
    crate::with_tv(|tv| {
        let Some(p) = tv.player.as_ref() else { return };
        let Some(transport) = p.transport.as_ref() else {
            return;
        };
        let avc = transport.avc();
        if !p.live
            || p.software
            || !(avc || p.hd || Transport::aligned(transport))
            || o!(p.decoder, "drawable") != host
        {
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
                if p.hd || avc {
                    objc_setAssociatedObject(
                        layer,
                        if avc { &AVC } else { &HD },
                        o!(class("NSNumber"),"numberWithBool:",bool=>true),
                        1,
                    );
                }
                object_setClass(layer, kind);
            }
        }
    });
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
            &[("enqueueSampleBuffer:", enqueue as *const (), "v@:@")],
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
