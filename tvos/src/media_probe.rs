//! Only in simulator builds. Decode the PCM source offline and sample frames
//! from AVPlayerItemVideoOutput. No microphone, rendered audio or global tap.
use super::*;
use player::Time;
#[link(name = "AVFoundation", kind = "framework")]
extern "C" {
    static AVMediaTypeAudio: Obj;
}
#[link(name = "CoreVideo", kind = "framework")]
extern "C" {
    static kCVPixelBufferPixelFormatTypeKey: Obj;
    fn CVPixelBufferGetBaseAddress(b: Obj) -> *const u8;
    fn CVPixelBufferGetWidth(b: Obj) -> usize;
    fn CVPixelBufferGetHeight(b: Obj) -> usize;
    fn CVPixelBufferGetBytesPerRow(b: Obj) -> usize;
    fn CVPixelBufferLockBaseAddress(b: Obj, flags: usize) -> i32;
    fn CVPixelBufferUnlockBaseAddress(b: Obj, flags: usize) -> i32;
}
#[link(name = "CoreMedia", kind = "framework")]
extern "C" {
    fn CMSampleBufferGetPresentationTimeStamp(sample: Obj) -> Time;
    fn CMSampleBufferGetDataBuffer(sample: Obj) -> Obj;
    fn CMBlockBufferGetDataLength(block: Obj) -> usize;
    fn CMBlockBufferCopyDataBytes(block: Obj, start: usize, len: usize, output: *mut u8) -> i32;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(r: Obj);
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Range {
    start: Time,
    duration: Time,
}
pub fn repeat(url: Obj) -> Obj {
    let asset = o!(class("AVURLAsset"),"URLAssetWithURL:options:",Obj=>url,Obj=>NIL);
    let duration = send!(asset,"duration";Time);
    let composition = o!(class("AVMutableComposition"), "composition");
    for i in 0..3 {
        let at = Time::at(i as f64 * duration.seconds());
        let range = Range {
            start: Time::at(0.),
            duration,
        };
        assert!(
            send!(composition,"insertTimeRange:ofAsset:atTime:error:",Range=>range,Obj=>asset,Time=>at,Obj=>NIL;bool)
        );
    }
    o!(class("AVPlayerItem"),"playerItemWithAsset:",Obj=>composition)
}
fn pcm(asset: Obj) -> Vec<f64> {
    let track = o!(
        o!(asset,"tracksWithMediaType:",Obj=>AVMediaTypeAudio),
        "firstObject"
    );
    assert!(!track.is_null());
    let reader = o!(class("AVAssetReader"),"assetReaderWithAsset:error:",Obj=>asset,Obj=>NIL);
    let output = o!(class("AVAssetReaderTrackOutput"),"assetReaderTrackOutputWithTrack:outputSettings:",Obj=>track,Obj=>NIL);
    v!(reader,"addOutput:",Obj=>output);
    assert!(send!(reader,"startReading";bool));
    let mut markers = vec![];
    loop {
        let sample = o!(output, "copyNextSampleBuffer");
        if sample.is_null() {
            break;
        }
        unsafe {
            let time = CMSampleBufferGetPresentationTimeStamp(sample).seconds();
            let block = CMSampleBufferGetDataBuffer(sample);
            if !block.is_null() && CMBlockBufferGetDataLength(block) > 0 {
                let mut bytes = vec![0; CMBlockBufferGetDataLength(block)];
                assert_eq!(
                    CMBlockBufferCopyDataBytes(block, 0, bytes.len(), bytes.as_mut_ptr()),
                    0
                );
                if let Some(i) = bytes.chunks_exact(2).position(|pair| pair != [0, 0]) {
                    let t = time + i as f64 / 48000.;
                    if markers.last().is_none_or(|last| t - last > 0.5) {
                        markers.push(t);
                    }
                }
            }
            CFRelease(sample);
        }
    }
    assert_eq!(markers.len(), 8);
    markers
}
pub struct Probe {
    output: Obj,
    markers: Vec<f64>,
    last: f64,
    count: u32,
}
impl Probe {
    pub fn new(decoder: Obj) -> Self {
        let media = o!(decoder, "currentItem");
        let markers = pcm(o!(media, "asset"));
        let bgra = o!(class("NSNumber"),"numberWithUnsignedInt:",u32=>u32::from_be_bytes(*b"BGRA"));
        let attributes = o!(class("NSDictionary"),"dictionaryWithObject:forKey:",Obj=>bgra,Obj=>kCVPixelBufferPixelFormatTypeKey);
        let output = o!(o!(class("AVPlayerItemVideoOutput"),"alloc"),"initWithPixelBufferAttributes:",Obj=>attributes);
        v!(media,"addOutput:",Obj=>output);
        Self {
            output,
            markers,
            last: -1.,
            count: 0,
        }
    }
    pub fn inspect(&mut self, decoder: Obj) {
        assert!(send!(decoder,"isMuted";bool) && send!(decoder,"volume";f32) == 0.);
        let clock = send!(decoder,"currentTime";Time);
        if !send!(self.output,"hasNewPixelBufferForItemTime:",Time=>clock;bool) {
            return;
        }
        let mut stamp = Time::default();
        let b = o!(self.output,"copyPixelBufferForItemTime:itemTimeForDisplay:",Time=>clock,*mut Time=>&mut stamp);
        if b.is_null() {
            return;
        }
        let flash = unsafe {
            assert_eq!(CVPixelBufferLockBaseAddress(b, 1), 0);
            let p = CVPixelBufferGetBaseAddress(b).add(
                CVPixelBufferGetHeight(b) / 2 * CVPixelBufferGetBytesPerRow(b)
                    + 4 * (CVPixelBufferGetWidth(b) / 2),
            );
            let bright = *p > 180 && *p.add(1) > 180;
            CVPixelBufferUnlockBaseAddress(b, 1);
            CFRelease(b);
            bright
        };
        let sec = stamp.seconds();
        if flash && sec - self.last > 0.5 {
            let i = (sec.round() as usize).saturating_sub(1);
            if let Some(&pulse) = self.markers.get(i) {
                eprintln!("REPERE n={} impulsion_source={pulse:.6} image_decodee={sec:.6} horloge={:.6} delta_image_source_ms={:.3}",i+1,clock.seconds(),(sec-pulse)*1000.);
                self.last = sec;
                self.count += 1;
            }
        }
        if clock.seconds() > 8.3 && self.count > 0 {
            eprintln!("CONTROLE {}/8 repères détectés, AVPlayer muet, volume local nul, PCM lu hors ligne",self.count);
            self.count = 0;
        }
    }
}
impl Drop for Probe {
    fn drop(&mut self) {
        v!(self.output, "release");
    }
}
pub extern "C" fn sample(_: Obj, _: Obj, _: Obj) {
    with_tv(|tv| {
        if let Some(p) = tv.player.as_mut() {
            p.probe_tick()
        }
    })
}
