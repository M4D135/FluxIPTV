//! Runtime glue for arm64 tvOS. Each send spells the exact Objective-C ABI.
//! UIKit owns subviews. Long-lived players, the window and CF values have an explicit owner.
use std::ffi::{c_char, c_void, CStr, CString};
use std::ptr;

pub type Obj = *mut c_void;
pub const NIL: Obj = ptr::null_mut();

#[link(name = "objc")]
extern "C" {
    pub fn objc_msgSend();
    fn objc_getClass(name: *const c_char) -> Obj;
    fn sel_registerName(name: *const c_char) -> Obj;
    fn objc_getProtocol(name: *const c_char) -> Obj;
    fn objc_allocateClassPair(parent: Obj, name: *const c_char, extra: usize) -> Obj;
    fn objc_registerClassPair(class: Obj);
    fn objc_disposeClassPair(class: Obj);
    fn class_addProtocol(class: Obj, protocol: Obj) -> bool;
    fn class_addMethod(class: Obj, sel: Obj, imp: *const (), types: *const c_char) -> bool;
    pub fn objc_autoreleasePoolPush() -> Obj;
    pub fn objc_autoreleasePoolPop(pool: Obj);
}

#[link(name = "AVKit", kind = "framework")]
extern "C" {}
#[link(name = "QuartzCore", kind = "framework")]
extern "C" {
    pub static kCAGradientLayerRadial: Obj;
}
#[link(name = "Foundation", kind = "framework")]
extern "C" {}
#[link(name = "UIKit", kind = "framework")]
extern "C" {
    pub fn UIAccessibilityIsReduceMotionEnabled() -> bool;
    pub fn UIAccessibilityIsReduceTransparencyEnabled() -> bool;
    pub fn UIApplicationMain(
        argc: i32,
        argv: *mut *mut c_char,
        principal: Obj,
        delegate: Obj,
    ) -> i32;
}

macro_rules! send {
    ($obj:expr, $selector:literal $(, $ty:ty => $arg:expr)* ; $ret:ty) => {{
        let call: unsafe extern "C" fn(Obj, Obj, $($ty),*) -> $ret =
            unsafe { std::mem::transmute(objc_msgSend as *const ()) };
        unsafe { call($obj, sel(concat!($selector, "\0")), $($arg),*) }
    }};
}

macro_rules! o {
    ($obj:expr, $selector:literal $(, $ty:ty => $arg:expr)*) => {
        send!($obj, $selector $(, $ty => $arg)*; Obj)
    };
}
macro_rules! v {
    ($obj:expr, $selector:literal $(, $ty:ty => $arg:expr)*) => {
        send!($obj, $selector $(, $ty => $arg)*; ())
    };
}

pub fn sel(s: &'static str) -> Obj {
    assert!(s.ends_with('\0'));
    unsafe { sel_registerName(s.as_ptr().cast()) }
}

pub fn class(name: &str) -> Obj {
    unsafe { objc_getClass(CString::new(name).unwrap().as_ptr()) }
}

pub fn register(parent: &str, name: &str, protocol: &str, methods: &[(&str, *const (), &str)]) {
    assert!(try_register(parent, name, protocol, methods));
}

pub fn try_register(
    parent: &str,
    name: &str,
    protocol: &str,
    methods: &[(&str, *const (), &str)],
) -> bool {
    unsafe {
        let base = class(parent);
        if base.is_null() {
            return false;
        }
        let c = objc_allocateClassPair(base, CString::new(name).unwrap().as_ptr(), 0);
        if c.is_null() {
            return false;
        }
        if !protocol.is_empty() {
            class_addProtocol(
                c,
                objc_getProtocol(CString::new(protocol).unwrap().as_ptr()),
            );
        }
        for &(name, imp, types) in methods {
            let cmd = sel_registerName(CString::new(name).unwrap().as_ptr());
            if !class_addMethod(c, cmd, imp, CString::new(types).unwrap().as_ptr()) {
                objc_disposeClassPair(c);
                return false;
            }
        }
        objc_registerClassPair(c);
        true
    }
}

pub fn string(s: &str) -> Obj {
    let utf8 = CString::new(s).unwrap_or_default();
    o!(class("NSString"), "stringWithUTF8String:", *const c_char => utf8.as_ptr())
}

pub fn rust_string(value: Obj) -> String {
    let p = send!(value, "UTF8String"; *const c_char);
    if p.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(p).to_string_lossy().into_owned() }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

pub fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect { x, y, w, h }
}

pub fn color(rgb: u32) -> Obj {
    let c = |shift: u32| ((rgb >> shift) & 255) as f64 / 255.0;
    o!(class("UIColor"), "colorWithRed:green:blue:alpha:", f64=>c(16), f64=>c(8), f64=>c(0), f64=>1.0)
}

pub fn font(size: f64, weight: f64) -> Obj {
    o!(class("UIFont"), "systemFontOfSize:weight:", f64=>size, f64=>weight)
}

pub fn view(parent: Obj, name: &str, frame: Rect) -> Obj {
    let child = o!(o!(class(name),"alloc"),"initWithFrame:",Rect=>frame);
    v!(parent,"addSubview:",Obj=>child);
    v!(child, "release");
    child
}

pub fn language_choice(preference: Option<usize>) {
    use dock_tv::language;
    let key = string("fluxiptv.interface.language");
    let prefs = o!(class("NSUserDefaults"), "standardUserDefaults");
    let old = rust_string(o!(prefs,"stringForKey:",Obj=>key));
    let choice = preference
        .and_then(|n| language::MODES.get(n).copied())
        .unwrap_or(if crate::testing() { "fr" } else { &old });
    let langs = o!(class("NSLocale"), "preferredLanguages");
    let codes = (0..send!(langs,"count";usize))
        .map(|i| rust_string(o!(langs,"objectAtIndex:",usize=>i)))
        .collect::<Vec<_>>();
    language::configure(choice, &codes);
    if preference.is_some() && !crate::testing() {
        v!(prefs,"setObject:forKey:",Obj=>string(choice),Obj=>key);
    }
}
pub fn ui(text: &str) -> Obj {
    string(&dock_tv::language::caption(text))
}
pub fn label(parent: Obj, frame: Rect, text: &str, size: f64, weight: f64, rgb: u32) -> Obj {
    // Keep UIKit-owned captions, status colors and accent badges outside the
    // adaptive palette. Only our neutral labels participate in scene sampling.
    let [r, g, b] = [16, 8, 0].map(|shift| (rgb >> shift) & 255);
    let class = if r.max(g).max(b) - r.min(g).min(b) <= 32 {
        "DockInkLabel"
    } else {
        "UILabel"
    };
    let label = view(parent, class, frame);
    v!(label,"setFont:",Obj=>font(size,weight));
    v!(label,"setTextColor:",Obj=>color(rgb));
    v!(label,"setText:",Obj=>ui(text));
    label
}

pub fn button(parent: Obj, target: Obj, frame: Rect, title: &str, tag: isize, active: bool) -> Obj {
    let b = o!(class("UIButton"),"buttonWithType:",isize=>1);
    v!(b,"setFrame:",Rect=>frame);
    v!(b,"setTitle:forState:",Obj=>ui(title),usize=>0);
    v!(b,"setTitleColor:forState:",Obj=>color(if active {0x102034} else {0xe5edff}),usize=>0);
    v!(b,"setTitleColor:forState:",Obj=>color(0x102034),usize=>8);
    v!(b,"setBackgroundColor:",Obj=>color(if active {0x68e4d3} else {0x25364e}));
    v!(o!(b,"layer"),"setCornerRadius:",f64=>frame.h/2.);
    let title_label = o!(b, "titleLabel");
    v!(title_label,"setFont:",Obj=>font(28.,0.22));
    v!(title_label,"setLineBreakMode:",isize=>4);
    v!(b,"setTag:",isize=>tag);
    v!(b,"addTarget:action:forControlEvents:",Obj=>target,Obj=>sel("selectItem:\0"),usize=>1<<13);
    v!(parent,"addSubview:",Obj=>b);
    b
}

pub fn field(parent: Obj, frame: Rect, placeholder: &str, text: &str, secure: bool) -> Obj {
    let f = view(parent, "UITextField", frame);
    let style = o!(class("NSDictionary"),"dictionaryWithObject:forKey:",Obj=>color(0x768395),Obj=>string("NSColor"));
    let hint = o!(o!(class("NSAttributedString"),"alloc"),"initWithString:attributes:",Obj=>ui(placeholder),Obj=>style);
    v!(f,"setAttributedPlaceholder:",Obj=>hint);
    v!(hint, "release");
    v!(f,"setBorderStyle:",isize=>3);
    v!(f,"setAutocapitalizationType:",isize=>0);
    v!(f,"setAutocorrectionType:",isize=>1);
    v!(f,"setSecureTextEntry:",bool=>secure);
    v!(f,"setText:",Obj=>string(text));
    f
}

pub fn resource(name: &str, ext: &str) -> Obj {
    o!(o!(class("NSBundle"),"mainBundle"),"URLForResource:withExtension:",Obj=>string(name),Obj=>string(ext))
}
pub fn local_time(seconds: i64) -> String {
    let date = o!(class("NSDate"),"dateWithTimeIntervalSince1970:",f64=>seconds as f64);
    let formatter = o!(class("NSDateFormatter"), "new");
    v!(formatter,"setLocale:",Obj=>o!(class("NSLocale"),"localeWithLocaleIdentifier:",Obj=>string(if dock_tv::language::english(){"en_US"}else{"fr_FR"})));
    v!(formatter,"setDateFormat:",Obj=>string("EEE HH:mm"));
    let output = rust_string(o!(formatter,"stringFromDate:",Obj=>date));
    v!(formatter, "release");
    output
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}
#[repr(C)]
pub struct Scale {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub tx: f64,
    pub ty: f64,
}
pub fn scale(view: Obj, f: f64) {
    v!(view,"setTransform:",Scale=>Scale{a:f,b:0.,c:0.,d:f,tx:0.,ty:0.});
}
pub fn paint(view: Obj, rgb: u32, alpha: f64, radius: f64) {
    v!(view,"setBackgroundColor:",Obj=>o!(color(rgb),"colorWithAlphaComponent:",f64=>alpha));
    v!(o!(view,"layer"),"setCornerRadius:",f64=>radius);
}
pub fn panel(parent: Obj, frame: Rect, rgb: u32, alpha: f64, radius: f64) -> Obj {
    let boxview = view(parent, "UIView", frame);
    v!(boxview,"setUserInteractionEnabled:",bool=>false);
    paint(boxview, rgb, alpha, radius);
    boxview
}
pub fn image(parent: Obj, frame: Rect, im: Obj, fit: bool) -> Obj {
    let v = view(parent, "UIImageView", frame);
    v!(v,"setImage:",Obj=>im);
    v!(v,"setContentMode:",isize=>if fit{1}else{2});
    v!(v,"setClipsToBounds:",bool=>true);
    v
}
/// Settings float over the room with a 26-point defocus in the Swift
/// layout. Only bundled, still backdrops come through here. Render at a
/// quarter of the screen width, independent of the video composition.
pub fn defocused_room(name: &str, original: Obj) -> Option<Obj> {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGImageRelease(image: Obj);
    }
    if original.is_null() || unsafe { UIAccessibilityIsReduceTransparencyEnabled() } {
        return None;
    }
    // UIKit calls this on the main thread. NSCache can evict both pictures
    // under memory pressure, and redraws when moving focus are cheap.
    static CACHE: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let cache = *CACHE.get_or_init(|| {
        let c = o!(class("NSCache"), "new");
        v!(c,"setCountLimit:",usize=>2);
        c as usize
    }) as Obj;
    let key = string(name);
    let cached = o!(cache,"objectForKey:",Obj=>key);
    if !cached.is_null() {
        return Some(cached);
    }
    let picture = o!(original, "CGImage");
    if picture.is_null() {
        return None;
    }
    let input = o!(class("CIImage"),"imageWithCGImage:",Obj=>picture);
    if input.is_null() {
        return None;
    }
    let extent = send!(input,"extent";Rect);
    if extent.w <= 0. || extent.h <= 0. {
        return None;
    }
    let scale = (480. / extent.w).max(270. / extent.h);
    let small = o!(input,"imageByApplyingTransform:",[f64;6]=>[scale,0.,0.,scale,0.,0.]);
    // Do not let the fallback theme bleed through transparent edges of
    // the blur. Clamp before filtering and crop to the original extent.
    let extended = o!(small, "imageByClampingToExtent");
    let blurred = o!(extended,"imageByApplyingGaussianBlurWithSigma:",f64=>6.5);
    let context = o!(class("CIContext"),"contextWithOptions:",Obj=>NIL);
    if blurred.is_null() || context.is_null() {
        return None;
    }
    let cg = o!(context,"createCGImage:fromRect:",Obj=>blurred,Rect=>send!(small,"extent";Rect));
    if cg.is_null() {
        return None;
    }
    let result = o!(class("UIImage"),"imageWithCGImage:",Obj=>cg);
    unsafe {
        CGImageRelease(cg);
    }
    if result.is_null() {
        return None;
    }
    v!(cache,"setObject:forKey:",Obj=>result,Obj=>key);
    #[cfg(target_abi = "sim")]
    if crate::testing() {
        eprintln!("PASS flou Réglages, rayon 26 points");
    }
    Some(result)
}

pub fn asset(path: &str) -> Obj {
    o!(class("UIImage"),"imageNamed:",Obj=>string(path))
}
pub fn symbol(name: &str, tint: u32) -> Obj {
    let im = o!(class("UIImage"),"systemImageNamed:",Obj=>string(name));
    o!(im,"imageWithTintColor:renderingMode:",Obj=>color(tint),isize=>1)
}
pub fn lines(parent: Obj, area: Rect, s: &str, size: f64, weight: f64, rgb: u32, n: isize) -> Obj {
    let l = label(parent, area, s, size, weight, rgb);
    v!(l,"setNumberOfLines:",isize=>n);
    v!(l,"setAdjustsFontSizeToFitWidth:",bool=>true);
    v!(l,"setMinimumScaleFactor:",f64=>0.78);
    l
}
/// Provider titles and names must survive coincidental matches in en.json.
pub fn literal_lines(
    parent: Obj,
    area: Rect,
    s: &str,
    size: f64,
    weight: f64,
    rgb: u32,
    n: isize,
) -> Obj {
    let l = lines(parent, area, "", size, weight, rgb, n);
    v!(l,"setText:",Obj=>string(s));
    l
}
/// Apply UIKit line spacing and letter spacing while retaining the label's
/// font, tint, and explicit line limit.
pub fn typography(label: Obj, tracking: f64, spacing: f64) {
    let style = o!(class("NSMutableParagraphStyle"), "new");
    v!(style,"setLineSpacing:",f64=>spacing);
    let attrs = o!(class("NSMutableDictionary"), "dictionary");
    for (key, value) in [
        ("NSParagraphStyle", style),
        (
            "NSKern",
            o!(class("NSNumber"),"numberWithDouble:",f64=>tracking),
        ),
        ("NSFont", o!(label, "font")),
        ("NSColor", o!(label, "textColor")),
    ] {
        v!(attrs,"setObject:forKey:",Obj=>value,Obj=>string(key));
    }
    let text = o!(o!(class("NSAttributedString"),"alloc"),"initWithString:attributes:",Obj=>o!(label,"text"),Obj=>attrs);
    v!(label,"setAttributedText:",Obj=>text);
    v!(text, "release");
    v!(style, "release");
}
pub fn local_day(sec: i64) -> String {
    let d = o!(class("NSDate"),"dateWithTimeIntervalSince1970:",f64=>sec as f64);
    let fmt = o!(class("NSDateFormatter"), "new");
    v!(fmt,"setLocale:",Obj=>o!(class("NSLocale"),"localeWithLocaleIdentifier:",Obj=>string(if dock_tv::language::english(){"en_US"}else{"fr_FR"})));
    v!(fmt,"setDateFormat:",Obj=>string("EEEE d MMMM"));
    let s = rust_string(o!(fmt,"stringFromDate:",Obj=>d));
    v!(fmt, "release");
    s
}
pub fn day_offset(sec: i64, delta: isize) -> i64 {
    let day = o!(class("NSDate"),"dateWithTimeIntervalSince1970:",f64=>sec as f64);
    let next = o!(o!(class("NSCalendar"),"currentCalendar"),"dateByAddingUnit:value:toDate:options:",usize=>16,isize=>delta,Obj=>day,usize=>0);
    send!(next,"timeIntervalSince1970";f64) as i64
}
pub fn gesture(host: Obj, target: Obj, selector: &'static str, kind: &str, key: isize) -> Obj {
    let g = o!(o!(class(kind),"alloc"),"initWithTarget:action:",Obj=>target,Obj=>sel(selector));
    if key >= 0 {
        let number = o!(class("NSNumber"),"numberWithInteger:",isize=>key);
        v!(g,"setAllowedPressTypes:",Obj=>o!(class("NSArray"),"arrayWithObject:",Obj=>number));
        v!(g,"setAllowedTouchTypes:",Obj=>o!(class("NSArray"),"array"));
    }
    v!(host,"addGestureRecognizer:",Obj=>g);
    v!(g, "release");
    g
}

pub fn opacity(rgb: u32, alpha: f64) -> Obj {
    o!(color(rgb),"colorWithAlphaComponent:",f64=>alpha)
}
pub fn stroke(v: Obj, rgb: u32, alpha: f64, w: f64) {
    let layer = o!(v, "layer");
    v!(layer,"setBorderWidth:",f64=>w);
    v!(layer,"setBorderColor:",Obj=>o!(opacity(rgb,alpha),"CGColor"));
}
/// Original FluxDock halo. The layer belongs to its tile and only its
/// visibility and transform change when the focus moves.
pub fn dock_halo(button: Obj, side: f64, tint: u32) {
    let diameter = side * 1.52;
    let area = rect(0., 0., diameter, diameter);
    let dot = panel(button, area, 0, 0., 0.);
    v!(dot,"setHidden:",bool=>true);
    v!(dot,"setTag:",isize=>-44);
    let layer = o!(class("CAGradientLayer"), "layer");
    v!(layer,"setFrame:",Rect=>area);
    v!(layer,"setType:",Obj=>kCAGradientLayerRadial);
    let colors = o!(class("NSMutableArray"), "array");
    let positions = o!(class("NSMutableArray"), "array");
    for (place, a) in [(0.52, 0.85), (0.75, 0.35), (1., 0.)] {
        v!(colors,"addObject:",Obj=>o!(opacity(tint,a),"CGColor"));
        v!(positions,"addObject:",Obj=>o!(class("NSNumber"),"numberWithDouble:",f64=>place));
    }
    v!(layer,"setColors:",Obj=>colors);
    v!(layer,"setLocations:",Obj=>positions);
    v!(layer,"setStartPoint:",Point=>Point{x:0.5,y:0.5});
    v!(layer,"setEndPoint:",Point=>Point{x:1.,y:1.});
    v!(o!(dot,"layer"),"addSublayer:",Obj=>layer);
}
pub fn gradient(host: Obj, frame: Rect, stops: &[(u32, f64)], horizontal: bool) {
    positioned_gradient(host, frame, stops, &[], horizontal)
}
pub fn positioned_gradient(
    host: Obj,
    frame: Rect,
    stops: &[(u32, f64)],
    locations: &[f64],
    horizontal: bool,
) {
    let layer = o!(class("CAGradientLayer"), "layer");
    v!(layer,"setFrame:",Rect=>frame);
    if !locations.is_empty() {
        debug_assert_eq!(locations.len(), stops.len());
        let positions = o!(class("NSMutableArray"), "array");
        for &at in locations {
            v!(positions,"addObject:",Obj=>o!(class("NSNumber"),"numberWithDouble:",f64=>at));
        }
        v!(layer,"setLocations:",Obj=>positions);
    }
    let colors = o!(class("NSMutableArray"), "array");
    for &(rgb, a) in stops {
        v!(colors,"addObject:",Obj=>o!(opacity(rgb,a),"CGColor"));
    }
    v!(layer,"setColors:",Obj=>colors);
    if horizontal {
        v!(layer,"setStartPoint:",Point=>Point{x:0.,y:0.5});
        v!(layer,"setEndPoint:",Point=>Point{x:1.,y:0.5});
    }
    v!(o!(host,"layer"),"addSublayer:",Obj=>layer);
}
pub fn chrome(parent: Obj, area: Rect, tint: u32, alpha: f64, radius: f64, blur: bool) -> Obj {
    material(parent, area, tint, alpha, radius, blur, false)
}

/// Keep the moving image sharp behind the larger overlays. Reserve live
/// glass for the individual controls, avoiding a second blur over the video.
/// Reduce Transparency makes this surface opaque, including on Apple TV HD.
pub fn playback_glass(parent: Obj, area: Rect, tint: u32, alpha: f64, radius: f64) -> Obj {
    glass(parent, area, tint, alpha, radius, false)
}

/// The dock sits over artwork. Use clear glass there and regular glass under text.
pub fn dock_glass(parent: Obj, area: Rect, radius: f64, blur: bool) -> Obj {
    let light = !crate::is_hd() && !unsafe { UIAccessibilityIsReduceTransparencyEnabled() };
    let tint = if area.h > 200. && area.w > area.h {
        0x140b0b
    } else {
        0x171217
    };
    let alpha = if light && area.h > 200. && area.w > area.h {
        0.075
    } else if light {
        0.13
    } else if radius > 40. {
        0.42
    } else {
        0.39
    };
    let pane = material(parent, area, tint, alpha, radius, blur, light);
    if light {
        let bounds = rect(0., 0., area.w, area.h);
        let sheen = panel(pane, bounds, 0, 0., radius);
        v!(sheen,"setClipsToBounds:",bool=>true);
        positioned_gradient(
            sheen,
            bounds,
            &[
                (0xe5f2ff, 0.12),
                (0xf5fbff, 0.034),
                (0x15213d, 0.025),
                (0xb6d6ff, 0.08),
            ],
            &[0., 0.17, 0.80, 1.],
            false,
        );
        let rim = panel(pane, bounds, 0, 0., radius);
        positioned_gradient(
            rim,
            bounds,
            &[
                (0xffffff, 0.52),
                (0xcbdeff, 0.16),
                (0xffffff, 0.08),
                (0xe3f2ff, 0.35),
            ],
            &[0., 0.22, 0.66, 1.],
            false,
        );
        let mask = o!(class("CALayer"), "layer");
        v!(mask,"setFrame:",Rect=>bounds);
        v!(mask,"setCornerRadius:",f64=>radius);
        v!(mask,"setBorderWidth:",f64=>1.35);
        v!(mask,"setBorderColor:",Obj=>o!(color(0xffffff),"CGColor"));
        v!(o!(rim,"layer"),"setMask:",Obj=>mask);
    }
    pane
}

fn material(
    parent: Obj,
    area: Rect,
    tint: u32,
    alpha: f64,
    radius: f64,
    blur: bool,
    clear: bool,
) -> Obj {
    let effect_class = class("UIGlassEffect");
    if !blur
        || unsafe { UIAccessibilityIsReduceTransparencyEnabled() }
        || crate::is_hd()
        || effect_class.is_null()
        || !send!(effect_class,"respondsToSelector:",Obj=>sel("effectWithStyle:\0");bool)
    {
        return glass(parent, area, tint, alpha, radius, blur);
    }
    let effect = o!(effect_class,"effectWithStyle:",isize=>if clear {1} else {0});
    if effect.is_null() {
        return glass(parent, area, tint, alpha, radius, blur);
    }
    let pane = panel(parent, area, tint, 0., radius);
    let bounds = rect(0., 0., area.w, area.h);
    effect_view(pane, effect, bounds, radius);
    panel(pane, bounds, tint, alpha * 0.42, radius);
    #[cfg(target_abi = "sim")]
    if crate::testing() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| eprintln!("Matière native UIGlassEffect active"));
    }
    pane
}
fn effect_view(pane: Obj, effect: Obj, bounds: Rect, radius: f64) {
    let back = o!(o!(class("UIVisualEffectView"),"alloc"),"initWithEffect:",Obj=>effect);
    v!(back,"setFrame:",Rect=>bounds);
    v!(back,"setUserInteractionEnabled:",bool=>false);
    v!(o!(back,"layer"),"setCornerRadius:",f64=>radius);
    v!(back,"setClipsToBounds:",bool=>true);
    v!(pane,"addSubview:",Obj=>back);
    v!(back, "release");
    v!(pane,"setClipsToBounds:",bool=>true);
}
pub fn glass(parent: Obj, area: Rect, tint: u32, alpha: f64, radius: f64, blur: bool) -> Obj {
    let opaque = unsafe { UIAccessibilityIsReduceTransparencyEnabled() };
    let blur = blur && !opaque;
    let pane = panel(
        parent,
        area,
        tint,
        if opaque {
            1.
        } else if blur {
            0.
        } else {
            alpha
        },
        radius,
    );
    if blur {
        let effect = o!(class("UIBlurEffect"),"effectWithStyle:",isize=>2);
        effect_view(pane, effect, rect(0., 0., area.w, area.h), radius);
        panel(pane, rect(0., 0., area.w, area.h), tint, alpha, radius);
    }
    stroke(pane, 0xffffff, 0.22, 1.3);
    pane
}
pub fn center(text: Obj) {
    v!(text,"setTextAlignment:",isize=>1);
}
pub fn shadow(view: Obj) {
    let layer = o!(view, "layer");
    v!(layer,"setShadowColor:",Obj=>o!(color(0),"CGColor"));
    v!(layer,"setShadowOpacity:",f32=>0.74);
    v!(layer,"setShadowRadius:",f64=>9.);
}
pub fn time_clock() -> String {
    let time = local_time(crate::now());
    time.split_whitespace().last().unwrap_or("").into()
}

/// The lightweight browsing sleeve rests at -8 degrees, with the same
/// 0.28 perspective, diagonal reflection and shadow as MediaDetailCaseBox.
pub fn sleeve_finish(poster: Obj, w: f64, h: f64, radius: f64, flat: bool) {
    let layer = o!(poster, "layer");
    let (sin, cos) = 8_f64.to_radians().sin_cos();
    // Project on the original sheet plane. Keeping Z on that plane avoids
    // intersecting the full-screen background and clipping adjacent labels.
    let turn = [
        cos,
        0.,
        0.,
        -0.28 * sin / h,
        0.,
        1.,
        0.,
        0.,
        0.,
        0.,
        1.,
        0.,
        0.,
        0.,
        0.,
        1.,
    ];
    v!(layer,"setTransform:",[f64;16]=>turn);
    if !flat {
        v!(layer,"setShadowColor:",Obj=>o!(color(0),"CGColor"));
        v!(layer,"setShadowOpacity:",f32=>0.55);
        v!(layer,"setShadowRadius:",f64=>14.);
        v!(layer,"setShadowOffset:",Point=>Point{x:12.,y:14.});
    }
    let gloss = panel(poster, rect(0., 0., w, h), 0, 0., radius);
    v!(gloss,"setClipsToBounds:",bool=>true);
    positioned_gradient(
        gloss,
        rect(0., 0., w, h),
        &[
            (0xffffff, 0.16),
            (0xffffff, 0.),
            (0xffffff, 0.),
            (0xffffff, 0.045),
        ],
        &[0., 0.16, 0.82, 1.],
        true,
    );
    let highlight = o!(o!(o!(gloss, "layer"), "sublayers"), "lastObject");
    v!(highlight,"setStartPoint:",Point=>Point{x:0.,y:0.});
    v!(highlight,"setEndPoint:",Point=>Point{x:1.,y:1.});
    stroke(gloss, 0xffffff, 0.40, 1.2);
}

pub fn reading_scrim(c: Obj) {
    positioned_gradient(
        c,
        rect(0., 0., 1920., 1080.),
        &[(0, 0.86), (0, 0.73), (0, 0.22), (0, 0.12)],
        &[0., 0.38, 0.72, 1.],
        true,
    );
    gradient(c, rect(0., 540., 1920., 540.), &[(0, 0.), (0, 0.48)], false);
}

pub fn set_jiggle(view: Obj, active: bool) {
    if view.is_null() {
        return;
    }
    let layer = o!(view, "layer");
    let key = string("dock-jiggle");
    if !active {
        v!(layer,"removeAnimationForKey:",Obj=>key);
        return;
    }
    if !o!(layer,"animationForKey:",Obj=>key).is_null() {
        return;
    }
    let angle = if unsafe { UIAccessibilityIsReduceMotionEnabled() } {
        0.025
    } else {
        0.065
    };
    let anim = o!(
        class("CABasicAnimation"),
        "animationWithKeyPath:",
        Obj => string("transform.rotation.z")
    );
    let num = class("NSNumber");
    v!(anim,"setFromValue:",Obj=>o!(num,"numberWithDouble:",f64=>-angle));
    v!(anim,"setToValue:",Obj=>o!(num,"numberWithDouble:",f64=>angle));
    v!(anim,"setDuration:",f64=>0.095);
    v!(anim,"setAutoreverses:",bool=>true);
    v!(anim,"setRepeatCount:",f32=>1.0e9_f32);
    v!(layer,"addAnimation:forKey:",Obj=>anim,Obj=>key);
}
