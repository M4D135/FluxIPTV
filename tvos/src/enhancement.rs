//! Optional SDR enhancement. The composition belongs to one AVPlayerItem.
//! Its callback only reads atomics and immutable geometry, never player state.
use crate::apple::*;
use block2::RcBlock;
use dock_tv::quality::{enhanced_size, vlc_standard_range};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver},
    Arc,
};

#[link(name = "AVFoundation", kind = "framework")]
extern "C" {
    static AVMediaCharacteristicContainsHDRVideo: Obj;
    static AVMediaTypeVideo: Obj;
}
#[link(name = "CoreMedia", kind = "framework")]
extern "C" {
    fn CMFormatDescriptionGetMediaSubType(desc: Obj) -> u32;
    fn CMFormatDescriptionGetExtension(desc: Obj, key: Obj) -> Obj;
}
#[link(name = "CoreVideo", kind = "framework")]
extern "C" {
    static kCVImageBufferFieldCountKey: Obj;
}
#[link(name = "CoreImage", kind = "framework")]
extern "C" {
    static kCIInputScaleKey: Obj;
    static kCIInputAspectRatioKey: Obj;
    static kCIInputSharpnessKey: Obj;
}

pub fn hot() -> bool {
    send!(o!(class("NSProcessInfo"), "processInfo"),"thermalState";isize) >= 2
}

pub fn vlc_eligible(decoder: Obj, hd: bool) -> Option<bool> {
    let track = o!(o!(decoder, "videoTracks"), "firstObject");
    let video = o!(track, "video");
    let den = send!(video,"frameRateDenominator";u32);
    let num = send!(video,"frameRate";u32);
    let size = send!(decoder,"videoSize";Point);
    let code = send!(track,"codec";u32);
    if den == 0 || num == 0 || size.x <= 0. || size.y <= 0. || code == 0 {
        return None;
    }
    Some(
        !hot()
            && vlc_standard_range(code, send!(track,"profile";i32))
            && enhanced_size(size.x, size.y, num as f64 / den as f64, hd).is_some(),
    )
}

fn apply(request: Obj, output: Point, active: bool) -> bool {
    let source = o!(request, "sourceImage");
    let bounds = send!(source,"extent";Rect);
    if bounds.w <= 0. || bounds.h <= 0. {
        v!(request,"finishWithImage:context:",Obj=>source,Obj=>NIL);
        return false;
    }
    let sx = output.x / bounds.w;
    let sy = output.y / bounds.h;
    let mut image = NIL;
    if active {
        let parameters = o!(class("NSMutableDictionary"), "dictionary");
        let number = |x| o!(class("NSNumber"),"numberWithDouble:",f64=>x);
        v!(parameters,"setObject:forKey:",Obj=>number(sy),Obj=>kCIInputScaleKey);
        v!(parameters,"setObject:forKey:",Obj=>number(sx/sy),Obj=>kCIInputAspectRatioKey);
        let enlarged = o!(source,"imageByApplyingFilter:withInputParameters:",Obj=>string("CILanczosScaleTransform"),Obj=>parameters);
        let params = o!(class("NSDictionary"),"dictionaryWithObject:forKey:",Obj=>number(0.22),Obj=>kCIInputSharpnessKey);
        let sharp = o!(enlarged,"imageByApplyingFilter:withInputParameters:",Obj=>string("CISharpenLuminance"),Obj=>params);
        image = o!(sharp,"imageByCroppingToRect:",Rect=>rect(0.,0.,output.x,output.y));
    }
    let enhanced = !image.is_null();
    if !enhanced {
        // Changing the render size during a seek invalidates AVPlayer's
        // buffers. Keep the output and skip both filters instead.
        image =
            o!(source,"imageByApplyingTransform:",Scale=>Scale{a:sx,b:0.,c:0.,d:sy,tx:0.,ty:0.});
    }
    v!(request,"finishWithImage:context:",Obj=>image,Obj=>NIL);
    enhanced
}

// A retained asset goes to the worker. A finished, immutable composition
// comes back once. Neither is accessed concurrently through this wrapper.
struct Retained(Obj);
unsafe impl Send for Retained {}
impl Drop for Retained {
    fn drop(&mut self) {
        v!(self.0, "release");
    }
}
fn build(asset: &Retained, hd: bool, enabled: Arc<AtomicBool>) -> Option<Retained> {
    let tracks = o!(asset.0,"tracksWithMediaType:",Obj=>AVMediaTypeVideo);
    let track = o!(tracks, "firstObject");
    if track.is_null()
        || send!(track,"hasMediaCharacteristic:",Obj=>AVMediaCharacteristicContainsHDRVideo;bool)
    {
        return None;
    }
    let t = send!(track,"preferredTransform";Scale);
    if (t.a, t.b, t.c, t.d, t.tx, t.ty) != (1., 0., 0., 1., 0., 0.) {
        return None;
    }
    let desc = o!(o!(track, "formatDescriptions"), "firstObject");
    if desc.is_null()
        || unsafe { CMFormatDescriptionGetMediaSubType(desc) } != u32::from_be_bytes(*b"avc1")
    {
        return None;
    }
    let fields = unsafe { CMFormatDescriptionGetExtension(desc, kCVImageBufferFieldCountKey) };
    if send!(fields,"intValue";i32) == 2 {
        return None;
    }
    let size = send!(track,"naturalSize";Point);
    let fps = send!(track,"nominalFrameRate";f32);
    let (x, y) = enhanced_size(size.x, size.y, fps as f64, hd)?;
    let output = Point {
        x: x as f64,
        y: y as f64,
    };
    let report = crate::arg("--test-video");
    let counted = AtomicBool::new(false);
    let handler = RcBlock::new(move |request: Obj| {
        let processed = apply(request, output, enabled.load(Ordering::Relaxed));
        if report && processed && !counted.swap(true, Ordering::Relaxed) {
            eprintln!("PASS image Apple traitée par Lanczos et netteté");
        }
    });
    let comp = o!(class("AVMutableVideoComposition"),"videoCompositionWithAsset:applyingCIFiltersWithHandler:",Obj=>asset.0,Obj=>RcBlock::as_ptr(&handler).cast());
    if comp.is_null() {
        return None;
    }
    v!(comp,"setRenderSize:",Point=>output);
    Some(Retained(o!(comp, "retain")))
}

#[derive(Default)]
pub struct Native {
    pending: Option<Receiver<Option<Retained>>>,
    enabled: Arc<AtomicBool>,
    last: Option<(u64, f64, i64)>,
}

impl Native {
    pub fn disable(&mut self) {
        self.enabled.store(false, Ordering::Relaxed);
        self.pending = None;
        self.last = None;
    }
    /// Called only after the first frame and any resume seek. A slow metadata
    /// request cannot hold the UI thread, block playback or target a new item.
    pub fn prepare(&mut self, media: Obj, hd: bool) -> Option<bool> {
        if hot() {
            self.disable();
            return Some(false);
        }
        if let Some(rx) = &self.pending {
            let comp = match rx.try_recv() {
                Ok(c) => c,
                Err(mpsc::TryRecvError::Disconnected) => None,
                Err(mpsc::TryRecvError::Empty) => return None,
            };
            self.pending = None;
            let Some(comp) = comp else {
                return Some(false);
            };
            self.enabled.store(true, Ordering::Relaxed);
            v!(media,"setVideoComposition:",Obj=>comp.0);
            if crate::arg("--test-video") {
                let size = send!(comp.0,"renderSize";Point);
                eprintln!("FILTRE Apple Lanczos et netteté {}×{}", size.x, size.y);
            }
            return Some(true);
        }
        if !o!(media, "videoComposition").is_null() {
            self.enabled.store(true, Ordering::Relaxed);
            return Some(true);
        }
        let asset = o!(media, "asset");
        if !send!(asset,"isKindOfClass:",Obj=>class("AVURLAsset");bool) {
            return Some(false);
        }
        let ext = rust_string(o!(o!(asset, "URL"), "pathExtension")).to_ascii_lowercase();
        if !matches!(ext.as_str(), "mp4" | "m4v" | "mov") {
            return Some(false);
        }
        let asset = Retained(o!(asset, "retain"));
        let enabled = self.enabled.clone();
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        let _ = std::thread::Builder::new().spawn(move || {
            let pool = unsafe { objc_autoreleasePoolPush() };
            let _ = tx.send(build(&asset, hd, enabled));
            drop(asset);
            unsafe { objc_autoreleasePoolPop(pool) };
        });
        None
    }
    pub fn over_budget(&mut self, media: Obj, now: u64, position: f64, playing: bool) -> bool {
        if !playing {
            self.last = None;
            return false;
        }
        if self
            .last
            .is_some_and(|(t, _, _)| now.saturating_sub(t) < 2000)
        {
            return false;
        }
        if hot() {
            return true;
        }
        let event = o!(o!(o!(media, "accessLog"), "events"), "lastObject");
        let lost = send!(event,"numberOfDroppedVideoFrames";isize) as i64;
        self.last
            .replace((now, position, lost))
            .is_some_and(|(then, pos, old)| {
                let progress = position - pos;
                (progress - (now - then) as f64 / 1000.).abs() < 1. && lost.saturating_sub(old) >= 3
            })
    }
}
