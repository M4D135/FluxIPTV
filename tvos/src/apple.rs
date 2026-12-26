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
    fn class_addProtocol(class: Obj, protocol: Obj) -> bool;
    fn class_addMethod(class: Obj, sel: Obj, imp: *const (), types: *const c_char) -> bool;
    pub fn objc_autoreleasePoolPush() -> Obj;
    pub fn objc_autoreleasePoolPop(pool: Obj);
}

#[link(name = "UIKit", kind = "framework")]
#[link(name = "AVKit", kind = "framework")]
#[link(name = "AVFoundation", kind = "framework")]
#[link(name = "QuartzCore", kind = "framework")]
#[link(name = "Foundation", kind = "framework")]
extern "C" {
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
    unsafe {
        let c = objc_allocateClassPair(class(parent), CString::new(name).unwrap().as_ptr(), 0);
        assert!(!c.is_null());
        if !protocol.is_empty() {
            class_addProtocol(
                c,
                objc_getProtocol(CString::new(protocol).unwrap().as_ptr()),
            );
        }
        for &(name, imp, types) in methods {
            let cmd = sel_registerName(CString::new(name).unwrap().as_ptr());
            assert!(class_addMethod(
                c,
                cmd,
                imp,
                CString::new(types).unwrap().as_ptr()
            ));
        }
        objc_registerClassPair(c);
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

pub fn label(parent: Obj, frame: Rect, text: &str, size: f64, weight: f64, rgb: u32) -> Obj {
    let label = view(parent, "UILabel", frame);
    v!(label,"setFont:",Obj=>font(size,weight));
    v!(label,"setTextColor:",Obj=>color(rgb));
    v!(label,"setText:",Obj=>string(text));
    label
}

pub fn button(parent: Obj, target: Obj, frame: Rect, title: &str, tag: isize, active: bool) -> Obj {
    let b = o!(class("UIButton"),"buttonWithType:",isize=>1);
    v!(b,"setFrame:",Rect=>frame);
    v!(b,"setTitle:forState:",Obj=>string(title),usize=>0);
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
    let hint = o!(o!(class("NSAttributedString"),"alloc"),"initWithString:attributes:",Obj=>string(placeholder),Obj=>style);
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
    v!(formatter,"setLocale:",Obj=>o!(class("NSLocale"),"localeWithLocaleIdentifier:",Obj=>string("fr_FR")));
    v!(formatter,"setDateFormat:",Obj=>string("EEE HH:mm"));
    let output = rust_string(o!(formatter,"stringFromDate:",Obj=>date));
    v!(formatter, "release");
    output
}
