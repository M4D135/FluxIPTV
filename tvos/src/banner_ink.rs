//! Measure composed characters with Core Text. Capture the static layers below
//! them once per scene change. No screen readback or video frame processing.
use super::*;
use selection_ink::{letter_value, BYTES, HEIGHT, WIDTH};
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
    fn CGColorGetAlpha(color: Obj) -> f64;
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
    fn CTLineGetTypographicBounds(
        line: Obj,
        ascent: *mut f64,
        descent: *mut f64,
        leading: *mut f64,
    ) -> f64;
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
            if !image.is_null() && send!(image,"size";Point).x == 12. {
                v!(view,"setFrame:",Rect=>wall);
                panel(backdrop, wall, tint, self.shade.strength() * 0.5, 0.);
            } else {
                v!(view,"setFrame:",Rect=>rect(441.6,0.,1612.8,907.2));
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
            }
            if self.shade.strength() > 0. {
                draw(&mut self.pixels, host);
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

            draw(&mut self.pixels, host);
        } else if !new_text {
            return;
        }
        if !self.pixels.is_empty() {
            for &label in labels {
                write(&self.pixels, label, send!(label,"frame";Rect));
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
}
fn draw(pixels: &mut Vec<u8>, backdrop: Obj) {
    pixels.clear();
    pixels.resize(BYTES, 0);
    unsafe {
        let space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        if space.is_null() {
            pixels.clear();
            return;
        }
        // kCGImageAlphaPremultipliedLast, 8 bits per component.
        let ctx = CGBitmapContextCreate(pixels.as_mut_ptr(), WIDTH, HEIGHT, 8, 4 * WIDTH, space, 1);
        CGColorSpaceRelease(space);
        if ctx.is_null() {
            pixels.clear();
            return;
        }
        CGContextTranslateCTM(ctx, 0., HEIGHT as f64);
        CGContextScaleCTM(ctx, 0.2, -0.2);
        v!(o!(backdrop,"layer"),"renderInContext:",Obj=>ctx);
        CGContextRelease(ctx);
    }
}
fn write(pixels: &[u8], label: Obj, frame: Rect) {
    if pixels.is_empty() || frame.w <= 0. || frame.h <= 0. {
        return;
    }
    let value = o!(label, "text");
    let length = send!(value,"length";isize);
    if !(1..=12_000).contains(&length) {
        return;
    }
    let font = o!(label, "font");
    let key = string("NSColor");
    // Preserve the original tracking, paragraph spacing and font.
    let styled = o!(label, "attributedText");
    let source = if styled.is_null() {
        o!(o!(class("NSMutableAttributedString"),"alloc"),"initWithString:",Obj=>value)
    } else {
        o!(styled, "mutableCopy")
    };
    let all = Range { start: 0, length };
    v!(source,"addAttribute:value:range:",Obj=>string("NSFont"),Obj=>font,Range=>all);
    v!(source,"removeAttribute:range:",Obj=>key,Range=>all);
    let setter = unsafe { CTTypesetterCreateWithAttributedString(source) };
    if setter.is_null() {
        v!(source, "release");
        return;
    }
    let bounds = send!(label,"bounds";Rect);
    let sx = frame.w / bounds.w.max(1.);
    let sy = frame.h / bounds.h.max(1.);
    let align = send!(label,"textAlignment";isize);
    let max = send!(label,"numberOfLines";isize);
    let height = send!(font,"lineHeight";f64).ceil().min(bounds.h).max(1.);
    let visible = (bounds.h / height).ceil() as isize;
    let limit = if max == 0 { visible } else { max.min(visible) };
    let mut start = 0;
    let mut ranges = Vec::new();
    for _ in 0..limit {
        if start >= length {
            break;
        }
        let n = if max == 1 {
            length
        } else {
            unsafe { CTTypesetterSuggestLineBreak(setter, start, bounds.w + 0.5) }
        };
        if n <= 0 {
            break;
        }
        ranges.push(Range { start, length: n });
        start += n;
    }
    let mut y = frame.y + sy * ((bounds.h - height * ranges.len() as f64) / 2.).max(0.);
    let mut runs: Vec<(u8, Range)> = Vec::new();
    for range in ranges {
        let line = unsafe { CTTypesetterCreateLine(setter, range) };
        if line.is_null() {
            break;
        }
        let offset = |i| unsafe { CTLineGetOffsetForStringIndex(line, i, std::ptr::null_mut()) };
        let end = range.start + range.length;
        let null = std::ptr::null_mut();
        let width = unsafe { CTLineGetTypographicBounds(line, null, null, null) };
        let scale = if max == 1 && send!(label,"adjustsFontSizeToFitWidth";bool) {
            let min = send!(label,"minimumScaleFactor";f64);
            (bounds.w / width.max(1.)).clamp(min, 1.)
        } else {
            1.
        };
        let free = (bounds.w - width * scale).max(0.);
        let left = frame.x
            + sx * match align {
                1 => free / 2.,
                2 => free,
                4 if offset(range.start) > offset(end) => free,
                _ => 0.,
            };
        let mut cursor = range.start;
        while cursor < end {
            let cell = send!(value,"rangeOfComposedCharacterSequenceAtIndex:",isize=>cursor;Range);
            let next = cell.start + cell.length;
            if next <= cursor {
                break;
            }
            let (a, b) = (offset(cursor), offset(next));
            let shade = letter_value(
                pixels,
                left + a.min(b) * scale * sx,
                y,
                (b - a).abs() * scale * sx,
                height * sy,
            );
            // One attribute per consecutive run, including grapheme clusters,
            // to avoid hundreds of UIKit allocations on a solid panel.
            if let Some((_, run)) = runs.last_mut().filter(|(v, _)| *v == shade) {
                run.length = next - run.start;
            } else {
                runs.push((shade, cell));
            }
            cursor = next;
        }
        unsafe {
            CFRelease(line);
        }
        y += height * sy;
    }
    unsafe {
        CFRelease(setter);
    }
    if let Some((first, _)) = runs.first() {
        let color_at = |v: u8| color(u32::from(v) * 0x010101);
        v!(source,"addAttribute:value:range:",Obj=>key,Obj=>color_at(*first),Range=>all);
        for (shade, run) in runs.into_iter().skip(1) {
            v!(source,"addAttribute:value:range:",Obj=>key,Obj=>color_at(shade),Range=>run);
        }
        v!(label,"setAttributedText:",Obj=>source);
    }
    v!(source, "release");
}

/// A single, downsampled copy of the static room, gradients and glass. It is
/// local to the current layout and discarded when switching screens.
#[derive(Default)]
pub struct SceneInk(Vec<u8>);

impl SceneInk {
    pub fn ready(&self) -> bool {
        !self.0.is_empty()
    }

    pub fn recolor(&self, canvas: Obj, label: Obj) {
        if self.ready() && !label.is_null() {
            let frame = send!(label,"convertRect:toView:",Rect=>send!(label,"bounds";Rect),Obj=>canvas;Rect);
            write(&self.0, label, frame);
        }
    }

    fn refresh(&mut self, canvas: Obj, separate: &[Obj]) {
        let adaptive = class("DockInkLabel");
        let field = class("UITextField");
        let mut stack = vec![canvas];
        let mut labels = Vec::new();
        let mut excluded = Vec::new();
        while let Some(parent) = stack.pop() {
            let children = o!(parent, "subviews");
            for n in 0..send!(children,"count";usize) {
                let v = o!(children,"objectAtIndex:",usize=>n);
                if send!(v,"isHidden";bool) {
                    continue;
                }
                if send!(v,"isKindOfClass:",Obj=>field;bool) {
                    // Input fields, including passwords, never enter the bitmap.
                    let layer = o!(v, "layer");
                    excluded.push((layer, send!(layer,"opacity";f32)));
                } else if send!(v,"isKindOfClass:",Obj=>adaptive;bool) {
                    let bg = o!(o!(v, "backgroundColor"), "CGColor");
                    if !separate.contains(&v)
                        && (bg.is_null() || unsafe { CGColorGetAlpha(bg) } == 0.)
                    {
                        labels.push(v);
                    }
                } else {
                    stack.push(v);
                }
            }
        }
        if labels.is_empty() {
            return;
        }
        // Restore visibility before UIKit commits the main-thread transaction.
        let transaction = class("CATransaction");
        v!(transaction, "begin");
        v!(transaction,"setDisableActions:",bool=>true);
        for &(layer, _) in &excluded {
            v!(layer,"setOpacity:",f32=>0.);
        }
        for &v in &labels {
            v!(v,"setHidden:",bool=>true);
        }
        draw(&mut self.0, canvas);
        for (layer, opacity) in excluded {
            v!(layer,"setOpacity:",f32=>opacity);
        }
        for &v in &labels {
            v!(v,"setHidden:",bool=>false);
        }
        v!(transaction, "commit");
        for label in labels {
            self.recolor(canvas, label);
        }
    }
}

impl Tv {
    pub fn refresh_ink(&mut self) {
        if self.player.is_some()
            || self.preview.is_some()
            || self.layout.inline.is_some()
            || matches!(
                self.desk.screen,
                Panel::Connect | Panel::Authorize | Panel::Pin
            )
        {
            return;
        }
        // SelectionBanner has its own artwork cache. Its text and backdrop
        // change as the focus moves, independently from the surrounding room.
        let separate = if self.library.settings.artwork {
            self.layout.headline.as_slice()
        } else {
            &[]
        };
        self.layout.scene_ink.refresh(self.canvas, separate);
    }
}

#[cfg(target_abi = "sim")]
impl Tv {
    pub fn probe_ink(&mut self) {
        self.home();
        assert!(self.layout.scene_ink.ready());
        let area = rect(0., 0., 1920., 1080.);
        let surface = o!(o!(class("UIView"),"alloc"),"initWithFrame:",Rect=>area);
        paint(surface, 0, 1., 0.);
        panel(surface, rect(960., 0., 960., 1080.), 0xffffff, 1., 0.);
        let holder = panel(surface, rect(120., 380., 1680., 180.), 0, 0., 0.);
        let text = "e\u{301}".repeat(8);
        let caption = label(holder, rect(10., 10., 1660., 160.), &text, 104., 0.4, INK);
        center(caption);
        let original_font = o!(caption, "font");
        let mut scene = SceneInk::default();
        scene.refresh(surface, &[]);
        let styled = o!(caption, "attributedText");
        assert!(!styled.is_null());
        let gray = |index: usize| {
            let ink = o!(styled,"attribute:atIndex:effectiveRange:",Obj=>string("NSColor"),usize=>index,*mut Range=>std::ptr::null_mut());
            let (mut r, mut g, mut b, mut a) = (0., 0., 0., 0.);
            assert!(
                send!(ink,"getRed:green:blue:alpha:",*mut f64=>&mut r,*mut f64=>&mut g,*mut f64=>&mut b,*mut f64=>&mut a;bool)
            );
            assert_eq!(r, g);
            assert_eq!(r, b);
            assert_eq!(a, 1.);
            assert!(r == 0. || r == 1.);
            (r * 255.).round() as u8
        };
        let shades: Vec<_> = (0..16).map(gray).collect();
        assert!(shades[..8].iter().all(|v| *v == 255), "{shades:?}");
        assert!(shades[8..].iter().all(|v| *v == 0), "{shades:?}");
        assert_eq!(rust_string(o!(caption, "text")), text);
        assert!(send!(original_font,"isEqual:",Obj=>o!(caption,"font");bool));
        v!(surface, "release");
        eprintln!("PASS contraste tvOS par graphème, centrage dans une sous-vue, police conservée, noir et blanc purs {shades:?}");
    }
}
