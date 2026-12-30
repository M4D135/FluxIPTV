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
fn decode(data: &[u8], max_side: isize) -> Option<Thumbnail> {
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
            (kCGImageSourceThumbnailMaxPixelSize, max_side),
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
fn download(url: &str, max_side: isize) -> Option<Thumbnail> {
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
    let result = decode(&buffer, max_side);
    unsafe { objc_autoreleasePoolPop(pool) };
    result
}
// All requests share the same bounded queue and the same zeroing weak
// references, including the two possible pictures of a wide card.
enum Use {
    Thumbnail,
    Soft,
    Panorama,
    Banner(String),
}
struct Target {
    image: Weak<AnyObject>,
    usage: Use,
}
// Match the Mac soft wall: spread the colours of a 12-pixel-wide poster.
// UIImageView scales this tiny copy. The actual sleeve stays sharp.
fn soft_image(image: Obj) -> Obj {
    extern "C" {
        fn UIGraphicsBeginImageContextWithOptions(size: Point, opaque: bool, scale: f64);
        fn UIGraphicsGetImageFromCurrentImageContext() -> Obj;
        fn UIGraphicsEndImageContext();
    }
    let size = send!(image,"size";Point);
    let h = (12. * size.y / size.x.max(1.)).round().clamp(2., 64.);
    unsafe {
        UIGraphicsBeginImageContextWithOptions(Point { x: 12., y: h }, false, 1.);
        v!(image,"drawInRect:",Rect=>rect(0.,0.,12.,h));
        let copy = UIGraphicsGetImageFromCurrentImageContext();
        UIGraphicsEndImageContext();
        copy
    }
}
impl Target {
    fn deliver(&self, image: Option<&Thumbnail>) -> Option<(Retained<AnyObject>, &str)> {
        let live = self.image.load()?;
        let view = Retained::as_ptr(&live).cast_mut().cast();
        if let Some(im) = image {
            let original = im.0 as Obj;
            let size = send!(original,"size";Point);
            // Near-square logos are not panoramic artwork.
            let wide = size.x >= 1.2 * size.y;
            if matches!(self.usage, Use::Panorama) && !wide {
                return None;
            }
            let soft =
                matches!(self.usage, Use::Soft) || matches!(self.usage, Use::Banner(_)) && !wide;
            let picture = if soft { soft_image(original) } else { original };
            v!(view,"setImage:",Obj=>picture);
            if matches!(self.usage, Use::Panorama) {
                v!(view,"setHidden:",bool=>false);
            }
        } else if let Use::Banner(poster) = &self.usage {
            return Some((live, poster));
        }
        None
    }
}
#[derive(Default)]
pub struct Artwork {
    pub hide_posters: bool,
    // Only the last few provider artwork addresses, never playback URLs.
    scenes: VecDeque<(String, Box<str>)>,
    pending: VecDeque<String>,
    running: HashMap<String, Receiver<Option<Thumbnail>>>,
    // UIKit can tear down part of a screen between queuing a logo and
    // receiving it. Never keep a borrowed UIImageView across run-loop turns.
    destinations: HashMap<String, Vec<Target>>,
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
        self.scenes.clear();
        self.running.clear();
    }
    pub fn detach(&mut self, root: Obj) {
        self.destinations.retain(|_, views| {
            views.retain(|target| {
                target.image.load().is_some_and(|live| {
                    let view = Retained::as_ptr(&live).cast_mut().cast();
                    view != root && !send!(view,"isDescendantOfView:",Obj=>root;bool)
                })
            });
            !views.is_empty()
        });
        self.pending
            .retain(|key| self.destinations.contains_key(key));
    }
    pub fn scene<'a>(&'a self, item: &'a crate::Item) -> Option<&'a str> {
        self.scenes
            .iter()
            .find(|(id, _)| id == &item.id)
            .map(|(_, url)| url.as_ref())
            .or(item.backdrop.as_deref())
    }
    pub fn remember_scene(&mut self, item: &crate::Item, url: &str) {
        self.scenes.retain(|(id, _)| id != &item.id);
        self.scenes.push_front((item.id.clone(), url.into()));
        self.scenes.truncate(64);
    }
    pub fn banner(&mut self, view: Obj, wide: Option<&str>, poster: &str) {
        self.detach(view);
        v!(view,"setImage:",Obj=>NIL);
        if self.hide_posters {
            return;
        }
        if let Some(url) = wide.filter(|s| !s.is_empty() && *s != poster) {
            self.request(view, url, Use::Banner(poster.into()));
        } else {
            self.request(view, poster, Use::Soft);
        }
    }

    /// Keep the sleeve and synopsis visible until a landscape actually arrives.
    pub fn panorama(&mut self, view: Obj, url: &str) {
        self.detach(view);
        v!(view,"setHidden:",bool=>true);
        if !self.hide_posters {
            self.request(view, url, Use::Panorama);
        }
    }
    pub fn show(&mut self, view: Obj, url: &str) {
        self.request(view, url, Use::Thumbnail);
    }
    fn request(&mut self, view: Obj, url: &str, usage: Use) {
        if url.is_empty() || view.is_null() {
            return;
        }
        // SAFETY: UIKit owns the live view during this call on the main thread.
        let target = Target {
            image: Weak::new(unsafe { &*view.cast::<AnyObject>() }),
            usage,
        };
        if let Some((_, im)) = self.cache.iter().find(|(k, _)| k == url) {
            if let Some((live, poster)) = target.deliver(im.as_ref()) {
                self.request(Retained::as_ptr(&live).cast_mut().cast(), poster, Use::Soft);
            }
            return;
        }
        let targets = self.destinations.entry(url.into()).or_default();
        if targets.is_empty() && !self.running.contains_key(url) {
            if matches!(target.usage, Use::Banner(_)) {
                self.pending.push_front(url.into());
            } else {
                self.pending.push_back(url.into());
            }
        }
        targets.push(target);
    }
    pub fn tick(&mut self) {
        let mut fallback = Vec::new();
        let count = self.cache.len();
        self.running.retain(|url, rx| {
            let im = match rx.try_recv() {
                Ok(im) => im,
                Err(std::sync::mpsc::TryRecvError::Empty) => return true,
                _ => None,
            };
            // Consume registrations on success and failure. After cache
            // eviction, another request for this URL must be able to start.
            if let Some(targets) = self.destinations.remove(url) {
                for target in &targets {
                    if let Some((live, poster)) = target.deliver(im.as_ref()) {
                        fallback.push((live, poster.to_owned()));
                    }
                }
            }
            self.cache.push_back((url.clone(), im));
            false
        });
        if self.cache.len() != count {
            self.trim_cache();
        }
        for (live, poster) in fallback {
            self.request(
                Retained::as_ptr(&live).cast_mut().cast(),
                &poster,
                Use::Soft,
            );
        }
        self.start_downloads();
    }
    fn trim_cache(&mut self) {
        // Keep the previous 64 × 512² pixel allowance even with HD banners.
        let mut pixels = 0.;
        let mut keep = 0;
        for (_, im) in self.cache.iter().rev().take(64) {
            if let Some(im) = im {
                let size = send!(im.0 as Obj,"size";Point);
                pixels += size.x * size.y;
            }
            if pixels > 64. * 512. * 512. {
                break;
            }
            keep += 1;
        }
        self.cache.drain(..self.cache.len() - keep);
    }
    fn start_downloads(&mut self) {
        while self.running.len() < 3 {
            let Some(url) = self.pending.pop_front() else {
                break;
            };
            let (tx, rx) = channel();
            self.running.insert(url.clone(), rx);
            let wide = self.destinations.get(&url).is_some_and(|targets| {
                targets
                    .iter()
                    .any(|t| matches!(t.usage, Use::Banner(_) | Use::Panorama))
            });
            std::thread::spawn(move || {
                let _ = tx.send(download(&url, if wide { 1280 } else { 512 }));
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
    assert!(tv.art.destinations[LOGO]
        .last()
        .unwrap()
        .image
        .load()
        .is_none());
    let current = tv.art.destinations[LOGO][1].image.load().unwrap();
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
    let landscape = asset("Backdrops/films-1.jpg");
    assert!(!landscape.is_null());
    let retained = |img: Obj| Thumbnail(o!(img, "retain") as usize);
    let banner = image(tv.canvas, rect(0., 0., 12., 12.), NIL, false);
    let card = image(tv.canvas, rect(0., 0., 12., 12.), NIL, false);
    let art = &mut tv.art;
    art.banner(banner, Some("fixture:late"), LOGO);
    art.panorama(card, "fixture:late");
    assert_eq!(art.pending.pop_front().as_deref(), Some("fixture:late"));
    let (tx, rx) = channel();
    art.running.insert("fixture:late".into(), rx);
    let portrait = symbol("rectangle.portrait.fill", 0xffffff);
    assert!(!portrait.is_null() && send!(portrait,"size";Point).x < send!(portrait,"size";Point).y);
    art.cache.push_back((LOGO.into(), Some(retained(portrait))));
    art.banner(banner, Some("fixture:missing"), LOGO);
    art.panorama(card, LOGO);
    assert!(send!(card,"isHidden";bool));
    assert_eq!(art.pending.pop_front().as_deref(), Some("fixture:missing"));
    let (miss, rx) = channel();
    art.running.insert("fixture:missing".into(), rx);
    miss.send(None).unwrap();
    art.tick();
    let soft = o!(banner, "image");
    assert!(!soft.is_null());
    assert_eq!(send!(soft,"size";Point).x, 12.);
    tx.send(Some(retained(landscape))).unwrap();
    art.tick();
    assert_eq!(o!(banner, "image"), soft);
    assert!(send!(card,"isHidden";bool));
    art.panorama(card, "fixture:late");
    art.banner(banner, Some("fixture:late"), LOGO);
    assert_eq!(o!(banner, "image"), landscape);
    assert!(!send!(card,"isHidden";bool));
    art.hide_posters = true;
    art.banner(banner, Some("fixture:disabled"), LOGO);
    art.panorama(card, "fixture:disabled");
    assert!(o!(banner, "image").is_null() && send!(card,"isHidden";bool));
    assert!(art.pending.is_empty() && art.destinations.is_empty());
    art.hide_posters = false;
    art.clear();
    eprintln!("PASS panorama retardé, image indisponible, repli doux et illustrations masquées");
    tv.demo();
    eprintln!("PASS accueil, logo partagé, vue libérée, relance après éviction");
}

#[cfg(target_abi = "sim")]
pub fn check_scenes(tv: &mut crate::Tv) {
    crate::vault::isolated_bundle();
    let mut items = crate::demo::items();
    let assets = ["films-1", "films-2", "films-nocturne", "favoris-festival"];
    for (n, item) in items
        .iter_mut()
        .filter(|item| item.kind == crate::Kind::Movie)
        .enumerate()
    {
        item.url = "fixture:movie".into();
        item.backdrop = Some(format!("fixture:{}", n % assets.len()).into());
        item.runtime = Some("01:48:00".into());
        item.rating_milli = Some(7500);
    }
    let catalog = crate::Catalog {
        items,
        guide_url: None,
    };
    let index = crate::Index::from_catalog(&catalog, &tv.source_id);
    tv.install(catalog, index);
    for (n, asset_name) in assets.into_iter().enumerate() {
        let scene = asset(&format!("Backdrops/{asset_name}.jpg"));
        assert!(!scene.is_null());
        tv.art.cache.push_back((
            format!("fixture:{n}"),
            Some(Thumbnail(o!(scene, "retain") as usize)),
        ));
    }
    tv.library.settings.look = crate::CatalogLook::Wide;
    tv.switch(12);
    tv.draw(100);
    let card = o!(tv.control(100),"viewWithTag:",isize=>crate::catalogue::PANORAMA);
    assert!(!card.is_null() && !send!(card,"isHidden";bool));
    assert!(!o!(card, "image").is_null());
    eprintln!("PASS vues panoramiques sur les cartes du catalogue");
}
