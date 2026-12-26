//! Run on macOS with rustc --edition 2021 checks/screens.rs.
//! Both images are rendered with the same RGB profile. No clipping, cropping,
//! masks, downscaling or adjustment for the clock, text, player or focus.
use std::{ffi::c_void, path::Path};
type Ref = *mut c_void;
#[repr(C)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}
#[link(name = "ImageIO", kind = "framework")]
extern "C" {
    fn CGImageSourceCreateWithData(data: Ref, options: Ref) -> Ref;
    fn CGImageSourceCreateImageAtIndex(source: Ref, n: usize, options: Ref) -> Ref;
}
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGImageGetWidth(image: Ref) -> usize;
    fn CGImageGetHeight(image: Ref) -> usize;
    fn CGColorSpaceCreateDeviceRGB() -> Ref;
    fn CGBitmapContextCreate(
        bytes: *mut u8,
        width: usize,
        height: usize,
        bits: usize,
        stride: usize,
        space: Ref,
        info: u32,
    ) -> Ref;
    fn CGContextDrawImage(context: Ref, area: Rect, image: Ref);
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFDataCreate(allocator: Ref, bytes: *const u8, len: isize) -> Ref;
    fn CFRelease(r: Ref);
}
fn pixels(path: &Path) -> (usize, usize, Vec<u8>) {
    let data = std::fs::read(path).expect("image");
    let nil = std::ptr::null_mut();
    unsafe {
        let d = CFDataCreate(nil, data.as_ptr(), data.len() as isize);
        let source = CGImageSourceCreateWithData(d, nil);
        assert!(!source.is_null());
        let image = CGImageSourceCreateImageAtIndex(source, 0, nil);
        assert!(!image.is_null());
        let (w, h) = (CGImageGetWidth(image), CGImageGetHeight(image));
        assert!(w * h <= 8192 * 4096);
        let mut bytes = vec![0; 4 * w * h];
        let space = CGColorSpaceCreateDeviceRGB();
        let ctx = CGBitmapContextCreate(bytes.as_mut_ptr(), w, h, 8, w * 4, space, 1);
        assert!(!ctx.is_null());
        CGContextDrawImage(
            ctx,
            Rect {
                x: 0.,
                y: 0.,
                w: w as f64,
                h: h as f64,
            },
            image,
        );
        for p in [ctx, space, image, source, d] {
            CFRelease(p);
        }
        (w, h, bytes)
    }
}
fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    assert!(args.len() >= 4, "screens ORIGINAL CANDIDATE IMAGE...");
    println!("ecran,largeur,hauteur,ecart_absolu_moyen_RGB_sur_255,ecart_quadratique_RGB_sur_255,pixels_differents_pct");
    for name in &args[3..] {
        let (w, h, a) = pixels(&Path::new(&args[1]).join(name));
        let (x, y, b) = pixels(&Path::new(&args[2]).join(name));
        assert_eq!((w, h), (x, y));
        let (mut abs, mut squared, mut different) = (0u64, 0u64, 0u64);
        for (p, q) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
            different += u64::from(p[..3] != q[..3]);
            for i in 0..3 {
                let d = p[i].abs_diff(q[i]) as u64;
                abs += d;
                squared += d * d
            }
        }
        let n = (w * h * 3) as f64;
        println!(
            "{},{},{},{:.3},{:.3},{:.3}",
            name.to_string_lossy(),
            w,
            h,
            abs as f64 / n,
            (squared as f64 / n).sqrt(),
            different as f64 * 300. / n
        );
    }
}
