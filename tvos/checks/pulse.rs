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
unsafe fn draw(n: u32, scenes: bool, scale: usize) -> Obj {
    let mut b = null_mut();
    assert_eq!(
        CVPixelBufferCreate(
            null_mut(),
            W * scale,
            H * scale,
            u32::from_be_bytes(*b"BGRA"),
            null_mut(),
            &mut b
        ),
        0
    );
    assert_eq!(CVPixelBufferLockBaseAddress(b, 0), 0);
    let stride = CVPixelBufferGetBytesPerRow(b) / 4;
    let data = std::slice::from_raw_parts_mut(
        CVPixelBufferGetBaseAddress(b) as *mut u32,
        stride * H * scale,
    );
    if scenes {
        scene(data, stride, n, scale);
        CVPixelBufferUnlockBaseAddress(b, 0);
        return b;
    }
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
const SCENE_FPS: u32 = 12;
/// Two inverse rows code the actual frame number so an overlay or an
/// entirely black capture cannot be interpreted as a valid timecode.
fn scene(data: &mut [u32], stride: usize, n: u32, scale: usize) {
    let fps = SCENE_FPS * scale as u32;
    let second = n / fps;
    let accent = [
        0xff4fe6dc, 0xfffcab54, 0xffb3a5ff, 0xffff6d92, 0xff6ba5ff, 0xffe6d180,
    ][(second / 60) as usize];
    data.fill(0xff0a1422);
    let mut bar = |x: usize, y: usize, w: usize, h: usize, c: u32| {
        let (x, y, w, h) = (scale * x, scale * y, scale * w, scale * h);
        for row in y..y + h {
            data[row * stride + x..row * stride + x + w].fill(c)
        }
    };
    for i in 0..14 {
        let on = (n & (1 << (13 - i))) != 0;
        for r in 0..2 {
            bar(
                42 + 40 * i,
                63 + 25 * r,
                35,
                22,
                if on == (r == 0) {
                    0xfffafafa
                } else {
                    0xff191919
                },
            );
        }
    }
    const SEG: [u8; 10] = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];
    let num = [
        second / 600,
        second / 60 % 10,
        second % 60 / 10,
        second % 10,
        n % fps / 10,
        n % fps % 10,
    ];
    for (i, d) in num.iter().enumerate() {
        let x = 92 + 76 * i + if i >= 2 { 12 } else { 0 } + if i >= 4 { 12 } else { 0 };
        for (k, (dx, dy, w, h)) in [
            (5, 0, 44, 8),
            (49, 5, 8, 42),
            (49, 52, 8, 42),
            (5, 92, 44, 8),
            (0, 52, 8, 42),
            (0, 5, 8, 42),
            (5, 46, 44, 8),
        ]
        .into_iter()
        .enumerate()
        {
            if SEG[*d as usize] & (1 << k) != 0 {
                bar(
                    x + dx,
                    139 + dy,
                    w,
                    h,
                    if i < 4 { 0xfff0f5ff } else { accent },
                );
            }
        }
    }
    for x in [249, 411] {
        bar(x - 6, 166, 9, 10, accent);
        bar(x - 6, 201, 9, 10, accent);
    }
    for i in 0..6 {
        bar(
            43 + i * 93,
            278,
            86,
            10,
            if i == (second / 60) as usize {
                accent
            } else {
                0xff314257
            },
        );
    }
}
// Source of the historical tvOS comparison: the bundled cinema backdrop.
// Encode the full picture as a silent clip. The UI continues to decode a real
// video and the capture needs no overlays, cropping or masking.
#[link(name = "ImageIO", kind = "framework")]
extern "C" {
    fn CGImageSourceCreateWithURL(url: Obj, options: Obj) -> Obj;
    fn CGImageSourceCreateImageAtIndex(source: Obj, n: usize, options: Obj) -> Obj;
}
#[repr(C)]
struct Bounds {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGColorSpaceCreateDeviceRGB() -> Obj;
    fn CGBitmapContextCreate(
        bytes: Obj,
        w: usize,
        h: usize,
        bits: usize,
        stride: usize,
        space: Obj,
        info: u32,
    ) -> Obj;
    fn CGContextDrawImage(ctx: Obj, r: Bounds, image: Obj);
}
unsafe fn stage() -> Obj {
    let source = CGImageSourceCreateWithURL(
        url(&std::path::absolute("Backdrops/films-1.jpg").unwrap()),
        null_mut(),
    );
    assert!(!source.is_null());
    let image = CGImageSourceCreateImageAtIndex(source, 0, null_mut());
    assert!(!image.is_null());
    let mut buffer = null_mut();
    let (w, h) = (1920, 1080);
    assert_eq!(
        CVPixelBufferCreate(
            null_mut(),
            w,
            h,
            u32::from_be_bytes(*b"BGRA"),
            null_mut(),
            &mut buffer
        ),
        0
    );
    assert_eq!(CVPixelBufferLockBaseAddress(buffer, 0), 0);
    let rgb = CGColorSpaceCreateDeviceRGB();
    let ctx = CGBitmapContextCreate(
        CVPixelBufferGetBaseAddress(buffer) as Obj,
        w,
        h,
        8,
        CVPixelBufferGetBytesPerRow(buffer),
        rgb,
        0x2002,
    );
    assert!(!ctx.is_null());
    CGContextDrawImage(
        ctx,
        Bounds {
            x: 0.,
            y: 0.,
            w: w as f64,
            h: h as f64,
        },
        image,
    );
    for o in [ctx, rgb, image, source] {
        CFRelease(o)
    }
    CVPixelBufferUnlockBaseAddress(buffer, 0);
    buffer
}
unsafe fn write(path: &Path, scenes: bool, scale: usize) {
    assert!(!path.exists());
    let theatre = scale == 3;
    let fps = if theatre {
        4
    } else if scenes {
        SCENE_FPS * scale as u32
    } else {
        FPS
    };
    let frames = if theatre {
        30 * fps
    } else if scenes {
        360 * fps
    } else {
        SEC * FPS
    };
    let tmp = path.with_extension("temp.wav");
    let (reader, output, format) = if scenes {
        (null_mut(), null_mut(), null_mut())
    } else {
        wav(&tmp);
        let audio = asset(&tmp);
        let (reader, output) = pcm(audio);
        (
            reader,
            output,
            o!(
                o!(track(audio, AVMediaTypeAudio), "formatDescriptions"),
                "firstObject"
            ),
        )
    };
    let writer = o!(class!("AVAssetWriter"),"assetWriterWithURL:fileType:error:",Obj=>url(path),Obj=>AVFileTypeQuickTimeMovie,Obj=>null_mut());
    let settings = o!(class!("NSMutableDictionary"), "dictionary");
    let num = |n: usize| o!(class!("NSNumber"),"numberWithUnsignedInteger:",usize=>n);
    for (k, v) in [
        (AVVideoWidthKey, num(W * scale)),
        (AVVideoHeightKey, num(H * scale)),
        (AVVideoCodecKey, AVVideoCodecTypeH264),
    ] {
        call!(settings,"setObject:forKey:",Obj=>v,Obj=>k;());
    }
    let input = class!("AVAssetWriterInput");
    let v = o!(input,"assetWriterInputWithMediaType:outputSettings:",Obj=>AVMediaTypeVideo,Obj=>settings);
    let a = if scenes {
        null_mut()
    } else {
        o!(input,"assetWriterInputWithMediaType:outputSettings:sourceFormatHint:",Obj=>AVMediaTypeAudio,Obj=>null_mut(),Obj=>format)
    };
    let adaptor = o!(class!("AVAssetWriterInputPixelBufferAdaptor"),"assetWriterInputPixelBufferAdaptorWithAssetWriterInput:sourcePixelBufferAttributes:",Obj=>v,Obj=>null_mut());
    for input in [v, a].into_iter().filter(|v| !v.is_null()) {
        call!(writer,"addInput:",Obj=>input;());
    }
    assert!(call!(writer,"startWriting";bool));
    let time = |n: u32| Time {
        value: n as i64,
        scale: fps as i32,
        flags: 1,
        epoch: 0,
    };
    call!(writer,"startSessionAtSourceTime:",Time=>time(0);());
    let mut n = 0;
    let mut done = scenes;
    let still = theatre.then(|| stage());
    let start = std::time::Instant::now();
    while n < frames || !done {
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
        if n < frames && call!(v,"isReadyForMoreMediaData";bool) {
            let b = still.unwrap_or_else(|| draw(n, scenes, scale));
            assert!(
                call!(adaptor,"appendPixelBuffer:withPresentationTime:",Obj=>b,Time=>time(n);bool)
            );
            if still.is_none() {
                CFRelease(b);
            }
            n += 1;
            if n == frames {
                call!(v,"markAsFinished";());
            }
            busy = true;
        }
        assert!(start.elapsed().as_secs() < 180);
        if !busy {
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
    }
    call!(writer,"endSessionAtSourceTime:",Time=>time(n);());
    assert!(call!(writer,"finishWriting";bool));
    if let Some(b) = still {
        CFRelease(b)
    }
    if !scenes {
        std::fs::remove_file(tmp).unwrap();
    }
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
            let scale = if args[0] == "--scenes-hd" { 2 } else { 1 };
            if args[0] == "--theatre" {
                write(&path, true, 3);
            }
            if matches!(args[0].as_str(), "--pulse" | "--scenes" | "--scenes-hd") {
                write(&path, args[0].starts_with("--scenes"), scale);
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
            if args[0].starts_with("--scenes") {
                assert!(audio.is_null() && !video.is_null());
                let d = call!(media,"duration";Time);
                assert_eq!(d.value / d.scale as i64, 360);
                println!(
                    "H.264 muet, {}×{}, {} i/s, 6 minutes, {} images marquées.",
                    W * scale,
                    H * scale,
                    12 * scale,
                    4320 * scale
                );
            }
            if args[0] == "--pulse" {
                verify(media);
            }
        }
        objc_autoreleasePoolPop(pool);
    }
}
