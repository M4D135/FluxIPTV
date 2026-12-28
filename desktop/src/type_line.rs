//! Single-line shelf typography. On macOS let Core Text choose the optical
//! size, fallback glyphs and weight of the system font, as SwiftUI does.
use super::*;
use egui::{Align2, FontId, Painter, Rect};
#[derive(Clone, Copy)]
pub struct Line {
    pub size: f32,
    pub weight: f32,
    pub tracking: f32,
}
impl Line {
    pub fn paint(
        self,
        p: &Painter,
        at: egui::Pos2,
        align: Align2,
        text: &str,
        color: Color,
        width: f32,
    ) -> Rect {
        let width = width.max(1.);
        #[cfg(all(target_os = "macos", not(test)))]
        if let Some(r) = apple::paint(p, at, align, text, self, color, width) {
            return r;
        }
        let font = if self.weight >= 0.3 {
            chrome::bold(self.size)
        } else {
            FontId::proportional(self.size)
        };
        let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font, color);
        job.sections[0].format.extra_letter_spacing = self.tracking;
        job.wrap.max_width = width;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let galley = p.layout_job(job);
        let r = align.anchor_size(at, galley.size());
        p.galley(r.min, galley, color);
        r
    }
}
#[cfg(all(target_os = "macos", not(test)))]
mod apple {
    use super::*;
    use objc2::{class, msg_send, msg_send_id, rc::Retained, runtime::AnyObject};
    use objc2_foundation::NSString;
    use std::{collections::VecDeque, ffi::c_void, ptr};
    type Ref = *const c_void;
    #[link(name = "CoreText", kind = "framework")]
    extern "C" {
        static kCTFontAttributeName: *const AnyObject;
        static kCTKernAttributeName: *const AnyObject;
        fn CTLineCreateWithAttributedString(s: &AnyObject) -> Ref;
        fn CTLineGetTypographicBounds(
            line: Ref,
            ascent: *mut f64,
            descent: *mut f64,
            leading: *mut f64,
        ) -> f64;
        fn CTLineCreateTruncatedLine(line: Ref, width: f64, kind: u32, token: Ref) -> Ref;
        fn CTLineGetOffsetForStringIndex(line: Ref, index: isize, secondary: *mut f64) -> f64;
        fn CTLineDraw(line: Ref, ctx: Ref);
    }
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGBitmapContextCreate(
            bytes: *mut u8,
            w: usize,
            h: usize,
            bits: usize,
            stride: usize,
            space: Ref,
            info: u32,
        ) -> Ref;
        fn CGContextSetTextPosition(ctx: Ref, x: f64, y: f64);
        fn CGContextScaleCTM(ctx: Ref, x: f64, y: f64);
        fn CGContextSetShouldSmoothFonts(ctx: Ref, smooth: bool);
        fn CGContextFlush(ctx: Ref);
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(obj: Ref);
    }
    struct Owned(Ref);
    impl Owned {
        fn new(raw: Ref) -> Option<Self> {
            (!raw.is_null()).then(|| Self(raw))
        }
    }
    impl Drop for Owned {
        fn drop(&mut self) {
            unsafe { CFRelease(self.0) }
        }
    }
    #[derive(Clone)]
    struct Run {
        texture: egui::TextureHandle,
        spans: std::sync::Arc<[f32]>,
        size: Vec2,
    }
    type Cache = VecDeque<(egui::Id, Run)>;
    pub(super) fn paint(
        p: &Painter,
        at: egui::Pos2,
        align: Align2,
        text: &str,
        line: Line,
        color: Color,
        width: f32,
    ) -> Option<Rect> {
        let ctx = p.ctx();
        let scale = ctx.pixels_per_point();
        let cache = egui::Id::new("core-text-labels");
        let key = cache.with((
            text,
            line.size.to_bits(),
            line.weight.to_bits(),
            line.tracking.to_bits(),
            scale.to_bits(),
            width.to_bits(),
        ));
        // Cache by content (including screen scale), not by position or tint.
        let hit = ctx.data_mut(|d| {
            let entries = d.get_temp_mut_or_default::<Cache>(cache);
            let i = entries.iter().position(|(id, _)| *id == key)?;
            entries.remove(i).map(|(_, run)| run)
        });
        let run = if let Some(run) = hit {
            run
        } else {
            if text.is_empty() || text.len() > 4096 || text.contains(['\n', '\r']) {
                return None;
            }
            let (image, size, spans) = render(text, line, scale, width.min(4096. / scale))?;
            Run {
                texture: ctx.load_texture("system label", image, egui::TextureOptions::LINEAR),
                spans,
                size,
            }
        };
        let rect = align.anchor_size(at, run.size);
        let min = (rect.min.to_vec2() * scale).round().to_pos2() / scale - Vec2::splat(2. / scale);
        let dst = Rect::from_min_size(min, run.texture.size_vec2() / scale);
        ink::register(ctx, run.texture.id(), run.spans.clone());
        p.image(
            run.texture.id(),
            dst,
            Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            color,
        );
        ctx.data_mut(|d| {
            let entries = d.get_temp_mut_or_default::<Cache>(cache);
            if entries.len() >= 64 {
                entries.pop_front();
            }
            entries.push_back((key, run));
        });
        Some(rect)
    }
    fn render(
        text: &str,
        line: Line,
        scale: f32,
        width: f32,
    ) -> Option<(egui::ColorImage, Vec2, std::sync::Arc<[f32]>)> {
        let s = scale as f64;
        // Eframe paints on the main AppKit thread. All attributed strings
        // live through line creation. The context borrows the alpha plane
        // until its explicit drop and no platform object escapes this call.
        unsafe {
            let font: *mut AnyObject = msg_send![class!(NSFont),systemFontOfSize:line.size as f64 weight:line.weight as f64];
            let kern: *mut AnyObject =
                msg_send![class!(NSNumber),numberWithDouble:line.tracking as f64];
            if font.is_null() || kern.is_null() {
                return None;
            }
            let attrs: Retained<AnyObject> = msg_send_id![class!(NSMutableDictionary), new];
            let _: () = msg_send![&*attrs,setObject:font forKey:kCTFontAttributeName];
            let _: () = msg_send![&*attrs,setObject:kern forKey:kCTKernAttributeName];
            let make = |value: &str| {
                let raw: objc2::rc::Allocated<AnyObject> =
                    msg_send_id![class!(NSAttributedString), alloc];
                let string: Retained<AnyObject> =
                    msg_send_id![raw,initWithString:&*NSString::from_str(value) attributes:&*attrs];
                Owned::new(CTLineCreateWithAttributedString(&string))
            };
            let mut glyphs = make(text)?;
            let (mut a, mut d) = (0., 0.);
            let mut w = CTLineGetTypographicBounds(glyphs.0, &mut a, &mut d, ptr::null_mut());
            if w > width as f64 {
                // CTLineTruncationType.kCTLineTruncationEnd preserves the
                // recognizable beginning of a shortcut or source name.
                const TRUNCATE_END: u32 = 1;
                let dots = make("…")?;
                glyphs = Owned::new(CTLineCreateTruncatedLine(
                    glyphs.0,
                    width as f64,
                    TRUNCATE_END,
                    dots.0,
                ))?;
                w = CTLineGetTypographicBounds(glyphs.0, &mut a, &mut d, ptr::null_mut());
            }
            let (pw, ph) = (
                (w * s).ceil() as usize,
                (a * s).ceil() as usize + (d * s).ceil() as usize,
            );
            if pw == 0 || pw > 4096 || ph == 0 || ph > 512 {
                return None;
            }
            let (tw, th) = (pw + 4, ph + 4);
            // Real Core Text advances preserve kerning, ligatures and RTL runs.
            let mut offsets = vec![0, tw];
            let mut index = 0;
            for ch in text.chars() {
                index += ch.len_utf16();
                let x = CTLineGetOffsetForStringIndex(glyphs.0, index as isize, ptr::null_mut());
                if x > 0. && x < w - 0.5 {
                    offsets.push((x * s + 2.).round() as usize);
                }
            }
            offsets.sort_unstable();
            offsets.dedup();
            let spans = offsets
                .into_iter()
                .map(|x| x as f32 / tw as f32)
                .collect::<std::sync::Arc<[_]>>();
            let mut alpha = vec![0u8; tw * th];
            // kCGImageAlphaOnly, one byte per pixel, no colour space.
            let ctx = Owned::new(CGBitmapContextCreate(
                alpha.as_mut_ptr(),
                tw,
                th,
                8,
                tw,
                ptr::null(),
                7,
            ))?;
            CGContextScaleCTM(ctx.0, s, s);
            CGContextSetShouldSmoothFonts(ctx.0, false);
            CGContextSetTextPosition(ctx.0, 2. / s, ((d * s).ceil() + 2.) / s);
            CTLineDraw(glyphs.0, ctx.0);
            CGContextFlush(ctx.0);
            drop(ctx);
            let pixels = alpha.into_iter().map(Color::from_white_alpha).collect();
            Some((
                egui::ColorImage {
                    size: [tw, th],
                    pixels,
                },
                egui::vec2(pw as f32, ph as f32) / scale,
                spans,
            ))
        }
    }
}
