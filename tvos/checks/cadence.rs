//! Offline macOS comparison of two videos of the same numbered 160x90 chart.
//! Match luminance in the burnt-in timecode, independently of decoder counters.
use std::ffi::{c_void, CString};
use std::ptr::null_mut;
type Obj = *mut c_void;
#[repr(C)]
#[derive(Copy, Clone)]
struct Time {
    value: i64,
    scale: i32,
    flags: u32,
    epoch: i64,
}
#[link(name = "objc")]
extern "C" {
    fn objc_msgSend();
    fn objc_getClass(name: *const i8) -> Obj;
    fn sel_registerName(name: *const i8) -> Obj;
    fn objc_autoreleasePoolPush() -> Obj;
    fn objc_autoreleasePoolPop(pool: Obj);
}
#[link(name = "AVFoundation", kind = "framework")]
extern "C" {
    static AVMediaTypeVideo: Obj;
}
#[link(name = "CoreVideo", kind = "framework")]
extern "C" {
    static kCVPixelBufferPixelFormatTypeKey: Obj;
    fn CVPixelBufferGetBaseAddress(b: Obj) -> *const u8;
    fn CVPixelBufferGetWidth(b: Obj) -> usize;
    fn CVPixelBufferGetHeight(b: Obj) -> usize;
    fn CVPixelBufferGetBytesPerRow(b: Obj) -> usize;
    fn CVPixelBufferLockBaseAddress(b: Obj, f: usize) -> i32;
    fn CVPixelBufferUnlockBaseAddress(b: Obj, f: usize) -> i32;
}
#[link(name = "CoreMedia", kind = "framework")]
extern "C" {
    fn CMSampleBufferGetImageBuffer(b: Obj) -> Obj;
    fn CMSampleBufferGetPresentationTimeStamp(b: Obj) -> Time;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(r: Obj);
}
macro_rules! class {
    ($name:literal) => {
        objc_getClass(concat!($name, "\0").as_ptr().cast())
    };
}
macro_rules! call {
    ($obj:expr, $selector:literal $(, $ty:ty => $arg:expr)* ; $ret:ty) => {{
        let send: unsafe extern "C" fn(Obj, Obj, $($ty),*) -> $ret =
            std::mem::transmute(objc_msgSend as *const ());
        send($obj,sel_registerName(concat!($selector,"\0").as_ptr().cast()),$($arg),*)
    }};
}
macro_rules! o {
    ($obj:expr, $selector:literal $(, $ty:ty => $arg:expr)*) => { call!($obj,$selector $(,$ty=>$arg)*;Obj) };
}
struct Frame {
    time: f64,
    signature: Vec<u8>,
}
unsafe fn frame(sample: Obj) -> Frame {
    let t = CMSampleBufferGetPresentationTimeStamp(sample);
    let b = CMSampleBufferGetImageBuffer(sample);
    assert!(!b.is_null());
    let (w, h) = (CVPixelBufferGetWidth(b), CVPixelBufferGetHeight(b));
    assert!(w >= 160 && h >= 90 && w * 9 == 16 * h);
    assert_eq!(CVPixelBufferLockBaseAddress(b, 1), 0);
    let (row, ptr) = (
        CVPixelBufferGetBytesPerRow(b),
        CVPixelBufferGetBaseAddress(b),
    );
    assert!(!ptr.is_null());
    let mut signature = Vec::new();
    // VideoToolbox may expose padding to a 16-line boundary (90 -> 96)
    // before/after a video filter. Keep all sampling geometries and match
    // without requiring any particular timing or assumed source order.
    for variant in 0..if w == 160 { 1 } else { 3 } {
        for y in 6..34 {
            for x in 0..104 {
                let yy = if variant == 2 { y - 6 } else { y };
                let xx = if variant == 1 {
                    (160 + ((2 * x + 1) * 15)) * w / 5120
                } else {
                    (2 * x + 1) * w / 320
                };
                let px = ptr.add(((2 * yy + 1) * h / 180) * row + xx * 4);
                let value = *px as u16 * 3 + *px.add(1) as u16 * 6 + *px.add(2) as u16;
                signature.push((value / 10) as u8);
            }
        }
    }
    CVPixelBufferUnlockBaseAddress(b, 1);
    Frame {
        time: t.value as f64 / t.scale as f64,
        signature,
    }
}
fn read(path: &str, limit: usize) -> Vec<Frame> {
    let file = CString::new(std::fs::canonicalize(path).unwrap().to_str().unwrap()).unwrap();
    unsafe {
        let pool = objc_autoreleasePoolPush();
        let name = o!(class!("NSString"),"stringWithUTF8String:",*const i8=>file.as_ptr());
        let url = o!(class!("NSURL"),"fileURLWithPath:",Obj=>name);
        let asset = o!(class!("AVURLAsset"),"URLAssetWithURL:options:",Obj=>url,Obj=>null_mut());
        let track = o!(
            o!(asset,"tracksWithMediaType:",Obj=>AVMediaTypeVideo),
            "firstObject"
        );
        assert!(!track.is_null(), "no video track");
        let bgra =
            o!(class!("NSNumber"),"numberWithUnsignedInt:",u32=>u32::from_be_bytes(*b"BGRA"));
        let options = o!(class!("NSDictionary"),"dictionaryWithObject:forKey:",Obj=>bgra,Obj=>kCVPixelBufferPixelFormatTypeKey);
        let output = o!(class!("AVAssetReaderTrackOutput"),"assetReaderTrackOutputWithTrack:outputSettings:",Obj=>track,Obj=>options);
        let reader =
            o!(class!("AVAssetReader"),"assetReaderWithAsset:error:",Obj=>asset,Obj=>null_mut());
        call!(reader,"addOutput:",Obj=>output;());
        assert!(call!(reader,"startReading";bool));
        let mut frames = vec![];
        while frames.len() < limit {
            let sample = o!(output, "copyNextSampleBuffer");
            if sample.is_null() {
                assert_eq!(call!(reader,"status";isize), 2);
                break;
            }
            frames.push(frame(sample));
            CFRelease(sample);
        }
        call!(reader,"cancelReading";());
        objc_autoreleasePoolPop(pool);
        frames
    }
}
fn distance(a: &Frame, b: &Frame) -> u32 {
    a.signature
        .chunks_exact(b.signature.len())
        .map(|view| {
            view.iter()
                .zip(&b.signature)
                .map(|(&x, &y)| x.abs_diff(y) as u32)
                .sum()
        })
        .min()
        .unwrap()
}
mod pulse;
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if matches!(
        args.first().map(String::as_str),
        Some("--theatre" | "--pulse" | "--tracks" | "--scenes" | "--scenes-hd")
    ) {
        std::thread::spawn(move || pulse::run(&args))
            .join()
            .unwrap();
        return;
    }
    assert!(args.len() >= 2, "cadence mire.mp4 capture.mov ...");
    let source = read(&args[0], 250);
    assert_eq!(source.len(), 250);
    assert!((source[120].time - source[0].time - 10.).abs() < 0.001);
    for f in &args[1..] {
        let captured = read(f, 1200);
        let mut ordered = vec![];
        let mut rows = String::from("time,index,chart,mae,next_mae\n");
        for im in &captured {
            let mut candidates = source
                .iter()
                .enumerate()
                .map(|(i, other)| (distance(im, other), i))
                .collect::<Vec<_>>();
            candidates.select_nth_unstable(1);
            let (loss, id) = candidates[0];
            let mae = loss as f64 / source[0].signature.len() as f64;
            let next = candidates[1].0 as f64 / source[0].signature.len() as f64;
            rows.push_str(&format!(
                "{:.4},{id},{:.4},{mae:.3},{next:.3}\n",
                im.time, source[id].time
            ));
            if mae < 16. && next > mae + 0.05 && ordered.last().is_none_or(|&(_, prev)| prev != id)
            {
                ordered.push((im.time, id))
            }
        }
        let output = std::path::Path::new(f).with_extension("csv");
        std::fs::write(&output, rows).unwrap();
        assert!(ordered.len() >= 8, "insufficient matching frames");
        let first = ordered[0];
        let last = ordered.last().unwrap();
        let mut gaps = 0;
        let mut backwards = 0;
        let mut delays = vec![];
        for pair in ordered.windows(2) {
            let [(a, i), (b, j)] = *pair else {
                unreachable!()
            };
            backwards += usize::from(j < i);
            gaps += j.saturating_sub(i + 1);
            delays.push(((b - a) * 1000.).round() as usize);
        }
        delays.sort_unstable();
        println!("{} capture={} changements={} source={}..{} manquantes={} inversions={} delai_med_ms={} p95_ms={} max_ms={} duree_reelle_s={:.3} duree_source_s={:.3}",output.file_stem().unwrap().to_string_lossy(),captured.len(),ordered.len(),first.1,last.1,gaps,backwards,delays[delays.len()/2],delays[delays.len()*95/100],delays.last().unwrap(),last.0-first.0,source[last.1].time-source[first.1].time);
    }
}
