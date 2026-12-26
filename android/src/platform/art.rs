//! Artwork transfers stay out of the web renderer and the disk cache. Cancel
//! remaining posters as soon as the user requests playback or leaves the app.
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use reqwest::{blocking::Client, redirect::Policy, Url};
use std::io::Read;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
type Batch = Vec<(String, String)>;
#[derive(Default)]
pub(super) struct Images {
    pending: Pending<Batch>,
    stop: Arc<AtomicBool>,
}
impl Images {
    pub fn active(&self) -> bool {
        self.pending.is_some()
    }
    pub fn cancel(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.pending = None;
    }
}
impl Drop for Images {
    fn drop(&mut self) {
        self.cancel();
    }
}
fn fetch(client: &Client, env: &mut JNIEnv, url: &str) -> Option<String> {
    let url = Url::parse(url).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let body = client.get(url).send().ok()?.error_for_status().ok()?;
    const MAX: u64 = 128 * 1024;
    if body.content_length().is_some_and(|s| s > MAX) {
        return None;
    }
    let mut bytes = Vec::new();
    body.take(MAX + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() > MAX as usize {
        return None;
    }
    let mime = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if bytes.starts_with(&[255, 216, 255]) {
        "jpeg"
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        "webp"
    } else {
        return None;
    };
    let size = env.with_local_frame(16, |env| -> Result<(i32, i32)> {
        let array = env.byte_array_from_slice(&bytes)?;
        let opts = env.new_object("android/graphics/BitmapFactory$Options", "()V", &[])?;
        env.set_field(&opts, "inJustDecodeBounds", "Z", true.into())?;
        env.call_static_method(
            "android/graphics/BitmapFactory",
            "decodeByteArray",
            "([BIILandroid/graphics/BitmapFactory$Options;)Landroid/graphics/Bitmap;",
            &[
                (&array).into(),
                0.into(),
                (bytes.len() as i32).into(),
                (&opts).into(),
            ],
        )?;
        Ok((
            env.get_field(&opts, "outWidth", "I")?.i()?,
            env.get_field(&opts, "outHeight", "I")?.i()?,
        ))
    });
    let Ok((w, h)) = size else {
        let _ = env.exception_clear();
        return None;
    };
    if w < 1 || h < 1 || w > 4096 || h > 4096 || i64::from(w) * i64::from(h) > 4000000 {
        return None;
    }
    Some(format!(
        "data:image/{mime};base64,{}",
        STANDARD.encode(bytes)
    ))
}
impl App {
    pub(super) fn artwork(&mut self, env: &mut JNIEnv) -> Result<()> {
        if self.play.is_some()
            || self.waiting.is_some()
            || self.entry.is_some()
            || self.view.web.is_none()
            || self.source.is_none()
            || !self.house.current.settings.visuals
        {
            return Ok(());
        }
        if self.images.active() {
            return Ok(());
        }
        let b = &self.browser;
        let mut batch = Batch::new();
        let mut consider = |it: &Item| {
            if batch.len() < 4
                && provider::remote(&it.logo)
                && it.logo.len() < 8192
                && !self.art.contains_key(&it.id)
                && !batch.iter().any(|(id, _)| id == &it.id)
            {
                batch.push((it.id.clone(), it.logo.clone()));
            }
        };
        match self.menu.last().map(|m| (&m.page, m.selected)) {
            None => {
                let cols = crate::scene::lanes(b);
                let page = cols
                    * if cols == 5 && crate::scene::room(b) == 0 {
                        4
                    } else if cols == 5 {
                        3
                    } else {
                        2
                    };
                for &i in b.matches.iter().skip(b.selected / page * page).take(page) {
                    consider(&b.catalog.items[i]);
                }
            }
            Some((Page::Dock, slot)) => {
                if let Some(tile) = self.bar.tiles.get(slot.saturating_sub(1)) {
                    for &i in tile.shelf(self.shelf).1 {
                        if let Some(it) = b.catalog.items.get(i) {
                            consider(it);
                        }
                    }
                }
                for n in self.bar.tiles.iter().filter_map(Tile::art) {
                    if let Some(it) = b.catalog.items.get(n) {
                        consider(it);
                    }
                }
            }
            Some((Page::Item, _)) => {
                if let Some(it) = b.current() {
                    consider(it);
                }
            }
            _ => {}
        }
        if batch.is_empty() {
            return Ok(());
        }
        let vm = env.get_java_vm()?;
        let token = Arc::new(AtomicBool::new(false));
        self.images.stop = token.clone();
        self.images.pending = worker(move || {
            let mut e = vm
                .attach_current_thread()
                .map_err(|_| "Images indisponibles.")?;
            let client = Client::builder()
                .user_agent("Dock IPTV")
                .timeout(Duration::from_secs(3))
                .redirect(Policy::none())
                .build()
                .map_err(|_| "Images indisponibles.")?;
            let mut entries = Vec::new();
            for (id, url) in batch {
                if token.load(Ordering::Relaxed) {
                    break;
                }
                entries.push((id, fetch(&client, &mut e, &url).unwrap_or_default()));
            }
            Ok(entries)
        });
        self.timer_mode();
        Ok(())
    }
    pub(super) fn images_ready(&mut self) -> bool {
        let Some(result) = take_finished(&mut self.images.pending) else {
            return false;
        };
        self.timer_mode();
        let Ok(rows) = result else { return false };
        for (id, data) in rows {
            self.art.insert(id.clone(), data);
            self.art_order.push_back(id);
            if self.art_order.len() > 64 {
                if let Some(first) = self.art_order.pop_front() {
                    self.art.remove(&first);
                }
            }
        }
        true
    }
}
