//! A small, bounded thumbnail queue. Network and image decompression never run on the UI thread.
use crate::apple::*;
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
    destinations: HashMap<String, Vec<Obj>>,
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
    pub fn replace(&mut self, view: Obj, url: &str) {
        for views in self.destinations.values_mut() {
            views.retain(|v| *v != view)
        }
        self.pending.retain(|key| {
            self.destinations
                .get(key)
                .is_some_and(|targets| !targets.is_empty())
        });
        v!(view,"setImage:",Obj=>NIL);
        self.show(view, url);
    }
    pub fn show(&mut self, view: Obj, url: &str) {
        if url.is_empty() {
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
        targets.push(view);
    }
    pub fn tick(&mut self) {
        self.running.retain(|url, rx| {
            let im = match rx.try_recv() {
                Ok(im) => im,
                Err(std::sync::mpsc::TryRecvError::Empty) => return true,
                _ => None,
            };
            if let Some(im) = &im {
                for &v in self.destinations.get(url).into_iter().flatten() {
                    v!(v,"setImage:",Obj=>im.0 as Obj);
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
