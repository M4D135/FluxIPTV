//! A small, bounded thumbnail queue. Network and image decompression never run on the UI thread.
use crate::apple::*;
use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;
use reqwest::blocking::Client;
use std::collections::{HashMap, VecDeque};
use std::io::Read;
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;
#[link(name = "ImageIO", kind = "framework")]
extern "C" {
    fn CGImageSourceCreateWithData(data: Obj, options: Obj) -> Obj;
    fn CGImageSourceCreateThumbnailAtIndex(source: Obj, index: usize, options: Obj) -> Obj;
    static kCGImageSourceCreateThumbnailFromImageAlways: Obj;
    static kCGImageSourceThumbnailMaxPixelSize: Obj;
    static kCGImageSourceCreateThumbnailWithTransform: Obj;
    static kCGImageSourceShouldCacheImmediately: Obj;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(p: Obj);
}
struct Thumbnail(usize);
// The worker transfers the retained UIImage reference once to the main queue.
impl Drop for Thumbnail {
    fn drop(&mut self) {
        v!(self.0 as Obj, "release");
    }
}
fn decode(data: &[u8]) -> Option<Thumbnail> {
    unsafe {
        let d = o!(class("NSData"),"dataWithBytesNoCopy:length:freeWhenDone:",*const u8=>data.as_ptr(),usize=>data.len(),bool=>false);
        let source = CGImageSourceCreateWithData(d, NIL);
        if source.is_null() {
            return None;
        }
        let options = o!(class("NSMutableDictionary"), "dictionary");
        let num = |n: isize| o!(class("NSNumber"),"numberWithInteger:",isize=>n);
        for (k, v) in [
            (kCGImageSourceCreateThumbnailFromImageAlways, 1),
            (kCGImageSourceCreateThumbnailWithTransform, 1),
            (kCGImageSourceShouldCacheImmediately, 1),
            (kCGImageSourceThumbnailMaxPixelSize, 512),
        ] {
            v!(options,"setObject:forKey:",Obj=>num(v),Obj=>k);
        }
        let cg = CGImageSourceCreateThumbnailAtIndex(source, 0, options);
        CFRelease(source);
        if cg.is_null() {
            return None;
        }
        let image = o!(o!(class("UIImage"),"alloc"),"initWithCGImage:",Obj=>cg);
        CFRelease(cg);
        (!image.is_null()).then_some(Thumbnail(image as usize))
    }
}
fn download(url: &str) -> Option<Thumbnail> {
    static CLIENT: std::sync::OnceLock<Option<Client>> = std::sync::OnceLock::new();
    let client = CLIENT
        .get_or_init(|| {
            Client::builder()
                .timeout(Duration::from_secs(8))
                .redirect(reqwest::redirect::Policy::limited(3))
                .build()
                .ok()
        })
        .as_ref()?;
    let link = url::Url::parse(url).ok()?;
    if !matches!(link.scheme(), "https" | "http")
        || !link.username().is_empty()
        || link.password().is_some()
    {
        return None;
    }
    let resp = client.get(link).send().ok()?.error_for_status().ok()?;
    let mut buffer = vec![];
    const MAX: u64 = 4 * 1024 * 1024;
    resp.take(MAX + 1).read_to_end(&mut buffer).ok()?;
    if buffer.len() as u64 > MAX {
        return None;
    }
    let pool = unsafe { objc_autoreleasePoolPush() };
    let result = decode(&buffer);
    unsafe { objc_autoreleasePoolPop(pool) };
    result
}
#[derive(Default)]
pub struct Artwork {
    pub hide_posters: bool,
    pending: VecDeque<String>,
    running: HashMap<String, Receiver<Option<Thumbnail>>>,
    // UIKit can tear down part of a screen between queuing a logo and
    // receiving it. Never keep a borrowed UIImageView across run-loop turns.
    destinations: HashMap<String, Vec<Weak<AnyObject>>>,
    cache: VecDeque<(String, Option<Thumbnail>)>,
}
impl Artwork {
    pub fn reset(&mut self) {
        self.destinations.clear();
        self.pending.clear();
    }
    pub fn clear(&mut self) {
        self.reset();
        self.cache.clear();
        self.running.clear();
    }
    pub fn detach(&mut self, root: Obj) {
        self.destinations.retain(|_, views| {
            views.retain(|target| {
                target.load().is_some_and(|live| {
                    let view = Retained::as_ptr(&live).cast_mut().cast();
                    view != root && !send!(view,"isDescendantOfView:",Obj=>root;bool)
                })
            });
            !views.is_empty()
        });
        self.pending
            .retain(|key| self.destinations.contains_key(key));
    }
    pub fn replace(&mut self, view: Obj, url: &str) {
        self.detach(view);
        v!(view,"setImage:",Obj=>NIL);
        self.show(view, url);
    }
    pub fn show(&mut self, view: Obj, url: &str) {
        if url.is_empty() || view.is_null() {
            return;
        }
        if let Some((_, im)) = self.cache.iter().find(|(k, _)| k == url) {
            if let Some(im) = im {
                v!(view,"setImage:",Obj=>im.0 as Obj)
            }
            return;
        }
        let targets = self.destinations.entry(url.into()).or_default();
        if targets.is_empty() && !self.running.contains_key(url) {
            self.pending.push_back(url.into())
        }
        // SAFETY: show is called on the main thread with a live image view
        // owned by its superview. Only the zeroing weak reference escapes.
        targets.push(Weak::new(unsafe { &*view.cast::<AnyObject>() }));
    }
    pub fn tick(&mut self) {
        self.running.retain(|url, rx| {
            let im = match rx.try_recv() {
                Ok(im) => im,
                Err(std::sync::mpsc::TryRecvError::Empty) => return true,
                _ => None,
            };
            // Consume registrations on success and failure. After cache
            // eviction, another request for this URL must be able to start.
            if let (Some(targets), Some(im)) = (self.destinations.remove(url), &im) {
                for live in targets.iter().filter_map(Weak::load) {
                    let view = Retained::as_ptr(&live).cast_mut().cast();
                    v!(view,"setImage:",Obj=>im.0 as Obj);
                }
            }
            self.cache.push_back((url.clone(), im));
            while self.cache.len() > 32 {
                self.cache.pop_front();
            }
            false
        });
        while self.running.len() < 3 {
            let Some(url) = self.pending.pop_front() else {
                break;
            };
            let (tx, rx) = channel();
            self.running.insert(url.clone(), rx);
            std::thread::spawn(move || {
                let _ = tx.send(download(&url));
            });
        }
    }
}

// Exercise the real UIKit shelf with a delayed, local response. The normal
// demo draws its own posters and would never reach the download queue.
#[cfg(target_abi = "sim")]
pub fn check_delivery(tv: &mut crate::Tv) {
    crate::vault::isolated_bundle();
    const LOGO: &str = "fixture:shared-logo";
    let mut items = crate::demo::items();
    for item in &mut items {
        if item.kind == crate::Kind::Live {
            item.url = "fixture:channel".into();
            item.logo = LOGO.into();
        }
    }
    let catalog = crate::Catalog {
        items,
        guide_url: None,
    };
    let index = crate::Index::from_catalog(&catalog, &tv.source_id);
    tv.install(catalog, index);
    let dock = image(tv.control(11), rect(0., 0., 12., 12.), NIL, true);
    tv.art.show(dock, LOGO);
    assert_eq!(tv.art.pending.pop_front().as_deref(), Some(LOGO));
    let (tx, rx) = channel();
    tv.art.running.insert(LOGO.into(), rx);
    for tag in [11, 11, 12, 13, 11] {
        tv.focus_tag(tag);
        let expected = if tag == 11 {
            1 + tv.layout.list.len()
        } else {
            1
        };
        assert_eq!(tv.art.destinations[LOGO].len(), expected);
        assert!(tv.art.pending.is_empty());
    }
    // Even teardown outside update_home must not leave a dangling receiver.
    let transient = o!(class("UIImageView"), "new");
    tv.art.show(transient, LOGO);
    v!(transient, "release");
    assert!(tv.art.destinations[LOGO].last().unwrap().load().is_none());
    let current = tv.art.destinations[LOGO][1].load().unwrap();
    let logo = symbol("star.fill", 0xffffff);
    assert!(!logo.is_null());
    tx.send(Some(Thumbnail(o!(logo, "retain") as usize)))
        .unwrap();
    tv.art.tick();
    assert!(tv.art.destinations.is_empty());
    assert_eq!(o!(dock, "image"), logo);
    assert_eq!(
        o!(Retained::as_ptr(&current).cast_mut().cast(), "image"),
        logo
    );
    tv.art.cache.clear();
    tv.art.show(dock, LOGO);
    assert_eq!(tv.art.pending.front().map(String::as_str), Some(LOGO));
    tv.art.clear();
    tv.demo();
    eprintln!("PASS accueil, logo partagé, vue libérée, relance après éviction");
}
