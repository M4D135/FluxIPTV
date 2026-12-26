//! Original A/V timing chart, offline only. A 20 ms reference burst and a
//! small blue-white marker share a one-second clock. Never opens audio I/O.
use super::*;
use std::io::Write;
use std::path::Path;
const FPS: u32 = 30;
const HZ: u32 = 48000;
const SEC: u32 = 9;
const W: usize = 640;
const H: usize = 360;
#[link(name = "AVFoundation", kind = "framework")]
extern "C" {
    static AVMediaTypeAudio: Obj;
    static AVVideoWidthKey: Obj;
    static AVVideoHeightKey: Obj;
    static AVVideoCodecKey: Obj;
    static AVVideoCodecTypeH264: Obj;
    static AVFileTypeQuickTimeMovie: Obj;
}
#[link(name = "CoreVideo", kind = "framework")]
extern "C" {
    fn CVPixelBufferCreate(
        alloc: Obj,
        w: usize,
        h: usize,
        format: u32,
        attrs: Obj,
        out: *mut Obj,
    ) -> i32;
}
#[link(name = "CoreMedia", kind = "framework")]
extern "C" {
    fn CMSampleBufferGetDataBuffer(sample: Obj) -> Obj;
    fn CMBlockBufferGetDataLength(block: Obj) -> usize;
    fn CMBlockBufferCopyDataBytes(block: Obj, start: usize, len: usize, output: *mut u8) -> i32;
}
fn wav(path: &Path) {
    let mut f = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .unwrap();
    let len = SEC * HZ * 2;
    f.write_all(b"RIFF").unwrap();
    f.write_all(&(len + 36).to_le_bytes()).unwrap();
    f.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x01\0").unwrap();
    f.write_all(&HZ.to_le_bytes()).unwrap();
    f.write_all(&(HZ * 2).to_le_bytes()).unwrap();
    f.write_all(b"\x02\0\x10\0data").unwrap();
    f.write_all(&len.to_le_bytes()).unwrap();
    let mut pcm = Vec::with_capacity(len as usize);
    for n in 0..SEC * HZ {
        let i = n % HZ;
        let x = if n >= HZ && i < HZ / 50 {
            let phase = std::f64::consts::TAU * f64::from(i) / f64::from(HZ);
            ((1000. * phase).sin() * (25. * phase).sin().powi(2) * 3300.) as i16
        } else {
            0
        };
        pcm.extend_from_slice(&x.to_le_bytes());
    }
    f.write_all(&pcm).unwrap()
}
unsafe fn url(path: &Path) -> Obj {
    let raw = CString::new(path.to_str().unwrap()).unwrap();
    let name = o!(class!("NSString"),"stringWithUTF8String:",*const i8=>raw.as_ptr());
    o!(class!("NSURL"),"fileURLWithPath:",Obj=>name)
}
unsafe fn asset(path: &Path) -> Obj {
    o!(class!("AVURLAsset"),"URLAssetWithURL:options:",Obj=>url(path),Obj=>null_mut())
}
unsafe fn track(asset: Obj, kind: Obj) -> Obj {
    o!(o!(asset,"tracksWithMediaType:",Obj=>kind), "firstObject")
}
unsafe fn pcm(asset: Obj) -> (Obj, Obj) {
    let audio = track(asset, AVMediaTypeAudio);
    assert!(!audio.is_null());
    let reader =
        o!(class!("AVAssetReader"),"assetReaderWithAsset:error:",Obj=>asset,Obj=>null_mut());
    let output = o!(class!("AVAssetReaderTrackOutput"),"assetReaderTrackOutputWithTrack:outputSettings:",Obj=>audio,Obj=>null_mut());
    call!(reader,"addOutput:",Obj=>output;());
    assert!(call!(reader,"startReading";bool));
    (reader, output)
}
unsafe fn draw(n: u32) -> Obj {
    let mut b = null_mut();
    assert_eq!(
        CVPixelBufferCreate(
            null_mut(),
            W,
            H,
            u32::from_be_bytes(*b"BGRA"),
            null_mut(),
            &mut b
        ),
        0
    );
    assert_eq!(CVPixelBufferLockBaseAddress(b, 0), 0);
    let stride = CVPixelBufferGetBytesPerRow(b) / 4;
    let data =
        std::slice::from_raw_parts_mut(CVPixelBufferGetBaseAddress(b) as *mut u32, stride * H);
    data.fill(0xff081321);
    let x = 20 + (n % FPS) as usize * 20;
    for y in 0..H {
        let line = &mut data[stride * y..][..W];
        if (70..290).contains(&y) {
            line[20..21].fill(0xff47bcc5);
            line[x..x + 6].fill(0xff3ce8fb);
        }
        if (130..230).contains(&y) {
            line[270..370].fill(if n >= FPS && n % FPS < 2 {
                0xffedfcff
            } else {
                0xff112e42
            });
        }
        if (314..326).contains(&y) {
            for i in 0..8 {
                line[48 + i * 69..99 + i * 69].fill(if i < (n / FPS) as usize {
                    0xff42dce6
                } else {
                    0xff293a4c
                });
            }
        }
    }
    CVPixelBufferUnlockBaseAddress(b, 0);
    b
}
unsafe fn write(path: &Path) {
    assert!(!path.exists());
    let tmp = path.with_extension("temp.wav");
    wav(&tmp);
    let audio = asset(&tmp);
    let (reader, output) = pcm(audio);
    let format = o!(
        o!(track(audio, AVMediaTypeAudio), "formatDescriptions"),
        "firstObject"
    );
    let writer = o!(class!("AVAssetWriter"),"assetWriterWithURL:fileType:error:",Obj=>url(path),Obj=>AVFileTypeQuickTimeMovie,Obj=>null_mut());
    let settings = o!(class!("NSMutableDictionary"), "dictionary");
    let num = |n: usize| o!(class!("NSNumber"),"numberWithUnsignedInteger:",usize=>n);
    for (k, v) in [
        (AVVideoWidthKey, num(W)),
        (AVVideoHeightKey, num(H)),
        (AVVideoCodecKey, AVVideoCodecTypeH264),
    ] {
        call!(settings,"setObject:forKey:",Obj=>v,Obj=>k;());
    }
    let input = class!("AVAssetWriterInput");
    let v = o!(input,"assetWriterInputWithMediaType:outputSettings:",Obj=>AVMediaTypeVideo,Obj=>settings);
    let a = o!(input,"assetWriterInputWithMediaType:outputSettings:sourceFormatHint:",Obj=>AVMediaTypeAudio,Obj=>null_mut(),Obj=>format);
    let adaptor = o!(class!("AVAssetWriterInputPixelBufferAdaptor"),"assetWriterInputPixelBufferAdaptorWithAssetWriterInput:sourcePixelBufferAttributes:",Obj=>v,Obj=>null_mut());
    for input in [v, a] {
        call!(writer,"addInput:",Obj=>input;());
    }
    assert!(call!(writer,"startWriting";bool));
    let time = |n: u32| Time {
        value: n as i64,
        scale: FPS as i32,
        flags: 1,
        epoch: 0,
    };
    call!(writer,"startSessionAtSourceTime:",Time=>time(0);());
    let mut n = 0;
    let mut done = false;
    let start = std::time::Instant::now();
    while n < SEC * FPS || !done {
        let mut busy = false;
        if !done && call!(a,"isReadyForMoreMediaData";bool) {
            let sample = o!(output, "copyNextSampleBuffer");
            if sample.is_null() {
                assert_eq!(call!(reader,"status";isize), 2);
                call!(a,"markAsFinished";());
                done = true;
            } else {
                assert!(call!(a,"appendSampleBuffer:",Obj=>sample;bool));
                CFRelease(sample);
            }
            busy = true;
        }
        if n < SEC * FPS && call!(v,"isReadyForMoreMediaData";bool) {
            let b = draw(n);
            assert!(
                call!(adaptor,"appendPixelBuffer:withPresentationTime:",Obj=>b,Time=>time(n);bool)
            );
            CFRelease(b);
            n += 1;
            if n == SEC * FPS {
                call!(v,"markAsFinished";());
            }
            busy = true;
        }
        assert!(start.elapsed().as_secs() < 30);
        if !busy {
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
    }
    call!(writer,"endSessionAtSourceTime:",Time=>time(n);());
    assert!(call!(writer,"finishWriting";bool));
    std::fs::remove_file(tmp).unwrap();
}
unsafe fn verify(asset: Obj) {
    let (reader, output) = pcm(asset);
    let mut onsets = vec![];
    loop {
        let sample = o!(output, "copyNextSampleBuffer");
        if sample.is_null() {
            break;
        }
        let pts = CMSampleBufferGetPresentationTimeStamp(sample);
        let b = CMSampleBufferGetDataBuffer(sample);
        if b.is_null() || CMBlockBufferGetDataLength(b) == 0 {
            CFRelease(sample);
            continue;
        }
        let mut bytes = vec![0; CMBlockBufferGetDataLength(b)];
        assert_eq!(
            CMBlockBufferCopyDataBytes(b, 0, bytes.len(), bytes.as_mut_ptr()),
            0
        );
        for (i, p) in bytes.chunks_exact(2).enumerate() {
            if i16::from_le_bytes([p[0], p[1]]).unsigned_abs() > 0 {
                let t = pts.value as f64 / pts.scale as f64 + i as f64 / HZ as f64;
                if onsets.last().is_none_or(|last| t - last > 0.5) {
                    onsets.push(t);
                }
            }
        }
        CFRelease(sample);
    }
    assert_eq!(call!(reader,"status";isize), 2);
    let video = track(asset, AVMediaTypeVideo);
    let reader =
        o!(class!("AVAssetReader"),"assetReaderWithAsset:error:",Obj=>asset,Obj=>null_mut());
    let bgra = o!(class!("NSNumber"),"numberWithUnsignedInt:",u32=>u32::from_be_bytes(*b"BGRA"));
    let options = o!(class!("NSDictionary"),"dictionaryWithObject:forKey:",Obj=>bgra,Obj=>kCVPixelBufferPixelFormatTypeKey);
    let output = o!(class!("AVAssetReaderTrackOutput"),"assetReaderTrackOutputWithTrack:outputSettings:",Obj=>video,Obj=>options);
    call!(reader,"addOutput:",Obj=>output;());
    assert!(call!(reader,"startReading";bool));
    let mut frames = vec![];
    loop {
        let sample = o!(output, "copyNextSampleBuffer");
        if sample.is_null() {
            break;
        }
        let pts = CMSampleBufferGetPresentationTimeStamp(sample);
        let b = CMSampleBufferGetImageBuffer(sample);
        if b.is_null() {
            CFRelease(sample);
            continue;
        }
        assert_eq!(CVPixelBufferLockBaseAddress(b, 1), 0);
        let p = CVPixelBufferGetBaseAddress(b)
            .add(H / 2 * CVPixelBufferGetBytesPerRow(b) + 4 * (W / 2));
        if *p > 180 {
            let t = pts.value as f64 / pts.scale as f64;
            if frames.last().is_none_or(|last| t - last > 0.5) {
                frames.push(t);
            }
        }
        CVPixelBufferUnlockBaseAddress(b, 1);
        CFRelease(sample);
    }
    assert_eq!(frames.len(), (SEC - 1) as usize);
    assert_eq!(frames.len(), onsets.len());
    println!(
        "Source H.264 640×360 30 i/s + PCM 48 kHz mono. Contrôle du fichier source uniquement."
    );
    for (t, a) in frames.iter().zip(onsets) {
        assert!((a - t).abs() < 0.001);
        println!(
            "marqueur {t:.6} s, début non nul de l’impulsion {a:.6} s, différence {:.3} ms",
            (a - t) * 1000.
        );
    }
}
pub fn run(args: &[String]) {
    unsafe {
        let pool = objc_autoreleasePoolPush();
        for path in &args[1..] {
            let path = std::path::absolute(path).unwrap();
            if args[0] == "--pulse" {
                write(&path);
            }
            let media = asset(&path);
            let audio = track(media, AVMediaTypeAudio);
            let video = track(media, AVMediaTypeVideo);
            println!(
                "{} piste vidéo={} piste audio={}",
                path.file_name().unwrap().to_string_lossy(),
                !video.is_null(),
                !audio.is_null()
            );
            if args[0] == "--pulse" {
                verify(media);
            }
        }
        objc_autoreleasePoolPop(pool);
    }
}
