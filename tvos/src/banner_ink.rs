//! Measure one Core Text line at a time, as in SelectionBanner.swift. Only
//! the backdrop of the title being browsed is rasterized, once per image.
use super::*;
use selection_ink::{dark_letter, BYTES, HEIGHT, WIDTH};
#[repr(C)]
#[derive(Clone, Copy)]
struct Range {
    start: isize,
    length: isize,
}
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    static kCGColorSpaceSRGB: Obj;
    fn CGColorSpaceCreateWithName(name: Obj) -> Obj;
    fn CGColorSpaceRelease(space: Obj);
    fn CGBitmapContextCreate(
        bytes: *mut u8,
        width: usize,
        height: usize,
        bits: usize,
        row: usize,
        space: Obj,
        format: u32,
    ) -> Obj;
    fn CGContextDrawImage(context: Obj, rect: Rect, image: Obj);
    fn CGContextSetInterpolationQuality(context: Obj, quality: i32);
    fn CGContextTranslateCTM(context: Obj, x: f64, y: f64);
    fn CGContextScaleCTM(context: Obj, x: f64, y: f64);
    fn CGContextRelease(context: Obj);
}
#[link(name = "CoreText", kind = "framework")]
extern "C" {
    fn CTTypesetterCreateWithAttributedString(text: Obj) -> Obj;
    fn CTTypesetterSuggestLineBreak(setter: Obj, start: isize, width: f64) -> isize;
    fn CTTypesetterCreateLine(setter: Obj, range: Range) -> Obj;
    fn CTLineGetOffsetForStringIndex(line: Obj, index: isize, secondary: *mut f64) -> f64;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(value: Obj);
}
#[derive(Default)]
pub struct BannerInk {
    pub shade: selection_ink::Shade,
    last: Option<Obj>,
    wall: Option<Obj>,
    pixels: Vec<u8>,
}
impl BannerInk {
    pub fn update(&mut self, view: Obj, labels: &[Obj], new_text: bool) {
        let image = o!(view, "image");
        if self.last != Some(image) {
            self.last = Some(image);
            let host = o!(view, "superview");
            if let Some(wall) = self.wall.take() {
                v!(wall, "removeFromSuperview");
            }
            let tint = self.tint(image, view, host);
            let backdrop = panel(host, rect(0., 0., 1920., 1080.), 0, 0., 0.);
            self.wall = Some(backdrop);
            // The original wide wall fades into its tint from 30% to 66%
            // of the width and over the bottom 36% of the picture.

            let ink = 0x121620;
            let wall = rect(0., 0., 1920., 1080.);
            positioned_gradient(
                backdrop,
                wall,
                &[(tint, 1.), (tint, 1.), (tint, 0.)],
                &[0., 0.30, 0.66],
                true,
            );
            positioned_gradient(
                backdrop,
                wall,
                &[(tint, 0.), (tint, 0.), (tint, 1.)],
                &[0., 0.48, 0.84],
                false,
            );
            if self.shade.strength() > 0. {
                self.draw(host);
                let [side, head, foot, hold] = self.shade.masks(&self.pixels);
                positioned_gradient(
                    backdrop,
                    rect(0., 0., 1920. * 0.86, 1080.),
                    &[(0, side), (0, side), (0, 0.)],
                    &[0., hold, 1.],
                    true,
                );
                positioned_gradient(
                    backdrop,
                    rect(0., 0., 1920., 1080. * 0.26),
                    &[(0, head), (0, head), (0, 0.)],
                    &[0., 0.54, 1.],
                    false,
                );
                gradient(
                    backdrop,
                    rect(0., 1080. * 0.52, 1920., 1080. * 0.48),
                    &[(0, 0.), (0, foot)],
                    false,
                );
            }
            positioned_gradient(
                backdrop,
                wall,
                &[(ink, 0.92), (ink, 0.92), (ink, 0.)],
                &[0., 0.175, 0.198],
                true,
            );
            positioned_gradient(
                backdrop,
                wall,
                &[
                    (ink, 0.89),
                    (ink, 0.89),
                    (ink, 0.12),
                    (ink, 0.12),
                    (ink, 0.70),
                    (ink, 0.89),
                    (ink, 0.89),
                ],
                &[0., 0.08, 0.135, 0.40, 0.57, 0.88, 1.],
                false,
            );

            self.draw(host);
        } else if !new_text {
            return;
        }
        if !self.pixels.is_empty() {
            for &label in labels {
                self.write(label);
            }
        }
    }
    // SelectionBanner.meanColour samples the complete image in sRGB. A
    // crop of its visible part would change the tint with the window size.
    fn tint(&self, image: Obj, view: Obj, host: Obj) -> u32 {
        const SIDE: usize = 8;
        let mut pixels = [0u8; SIDE * SIDE * 4];
        unsafe {
            let space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
            if space.is_null() {
                return 0x11131b;
            }
            let ctx = CGBitmapContextCreate(pixels.as_mut_ptr(), SIDE, SIDE, 8, SIDE * 4, space, 5);
            CGColorSpaceRelease(space);
            if ctx.is_null() {
                return 0x11131b;
            }
            CGContextSetInterpolationQuality(ctx, 3);
            let image = o!(image, "CGImage");
            let edge = SIDE as f64;
            if !image.is_null() {
                CGContextDrawImage(ctx, rect(0., 0., edge, edge), image);
            } else {
                // Vector artwork and the solid placeholder share the image
                // view's frame. Sample them before overlaying the fade.
                let area = send!(view,"frame";Rect);
                CGContextScaleCTM(ctx, edge / area.w.max(1.), edge / area.h.max(1.));
                CGContextTranslateCTM(ctx, -area.x, -area.y);
                v!(o!(host,"layer"),"renderInContext:",Obj=>ctx);
            }
            CGContextRelease(ctx);
        }
        let channel = |i: usize, bias: f64| -> u32 {
            let sum = pixels.chunks_exact(4).map(|p| f64::from(p[i])).sum::<f64>();
            (sum * self.shade.tint() / (SIDE * SIDE) as f64 + bias * 255.).round() as u32
        };
        (channel(0, 0.012) << 16) | (channel(1, 0.012) << 8) | channel(2, 0.016)
    }
    fn draw(&mut self, backdrop: Obj) {
        self.pixels.resize(BYTES, 0);
        unsafe {
            let space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
            if space.is_null() {
                self.pixels.clear();
                return;
            }
            // kCGImageAlphaPremultipliedLast, 8 bits per component.
            let ctx = CGBitmapContextCreate(
                self.pixels.as_mut_ptr(),
                WIDTH,
                HEIGHT,
                8,
                4 * WIDTH,
                space,
                1,
            );
            CGColorSpaceRelease(space);
            if ctx.is_null() {
                self.pixels.clear();
                return;
            }
            CGContextTranslateCTM(ctx, 0., HEIGHT as f64);
            CGContextScaleCTM(ctx, 0.2, -0.2);
            v!(o!(backdrop,"layer"),"renderInContext:",Obj=>ctx);
            CGContextRelease(ctx);
        }
    }
    fn write(&self, label: Obj) {
        let value = o!(label, "text");
        let length = send!(value,"length";isize);
        // Keep pathological metadata off the synchronous typesetter.
        if !(1..=12_000).contains(&length) {
            return;
        }
        let font = o!(label, "font");
        let attributes = o!(class("NSMutableDictionary"), "dictionary");
        let key = string("NSColor");
        v!(attributes,"setObject:forKey:",Obj=>font,Obj=>string("NSFont"));
        v!(attributes,"setObject:forKey:",Obj=>color(0xffffff),Obj=>key);
        let source = o!(o!(class("NSMutableAttributedString"),"alloc"),"initWithString:attributes:",Obj=>value,Obj=>attributes);
        let setter = unsafe { CTTypesetterCreateWithAttributedString(source) };
        if setter.is_null() {
            v!(source, "release");
            return;
        }
        let frame = send!(label,"frame";Rect);
        let max = send!(label,"numberOfLines";isize);
        let height = send!(font,"lineHeight";f64).ceil().min(frame.h);
        let mut start = 0;
        let mut ranges = Vec::new();
        for _ in 0..max {
            if start >= length {
                break;
            }
            let n = if max == 1 {
                length
            } else {
                unsafe { CTTypesetterSuggestLineBreak(setter, start, frame.w + 0.5) }
            };
            if n == 0 {
                break;
            }
            ranges.push(Range { start, length: n });
            start += n;
        }
        let mut y = frame.y + ((frame.h - height * ranges.len() as f64) / 2.).max(0.);
        let black = color(0);
        let mut dark = Vec::new();
        for range in ranges {
            let line = unsafe { CTTypesetterCreateLine(setter, range) };
            if line.is_null() {
                break;
            }
            let offset =
                |i| unsafe { CTLineGetOffsetForStringIndex(line, i, std::ptr::null_mut()) };
            let end = range.start + range.length;
            let scale = if max == 1 {
                (frame.w / offset(end).max(1.)).clamp(0.55, 1.)
            } else {
                1.
            };
            let mut cursor = range.start;
            while cursor < end {
                let cell =
                    send!(value,"rangeOfComposedCharacterSequenceAtIndex:",isize=>cursor;Range);
                let next = cell.start + cell.length;
                if next <= cursor {
                    break;
                }
                let (a, b) = (offset(cursor), offset(next));
                if dark_letter(
                    &self.pixels,
                    frame.x + a.min(b) * scale,
                    y,
                    (b - a).abs() * scale,
                    height,
                ) {
                    dark.push(cell);
                }
                cursor = next;
            }
            unsafe {
                CFRelease(line);
            }
            y += height;
        }
        unsafe {
            CFRelease(setter);
        }
        for range in dark {
            v!(source,"addAttribute:value:range:",Obj=>key,Obj=>black,Range=>range);
        }
        v!(label,"setAttributedText:",Obj=>source);
        v!(source, "release");
    }
}
