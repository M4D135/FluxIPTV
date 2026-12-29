//! Artwork transfers stay out of the web renderer and the disk cache. Cancel
//! remaining posters as soon as the user requests playback or leaves the app.
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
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
fn fetch(client: &network::Http, env: &mut JNIEnv, url: &str) -> Option<String> {
    let (_, bytes) = client.fetch(url).ok()?;
    let mime = network::image_format(&bytes)?;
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
    // Inline images are shown in a local document. Never pass an 8 MiB
    // provider image through JNI again on every navigation key.
    if bytes.len() > 128 * 1024 || w.max(h) > 960 {
        let thumb = env.with_local_frame(20, |env| -> Result<Vec<u8>> {
            let array = env.byte_array_from_slice(&bytes)?;
            let opts = env.new_object("android/graphics/BitmapFactory$Options", "()V", &[])?;
            let mut sample = 1;
            while w.max(h) / sample > 512 {
                sample *= 2;
            }
            env.set_field(&opts, "inSampleSize", "I", sample.into())?;
            let bitmap = env
                .call_static_method(
                    "android/graphics/BitmapFactory",
                    "decodeByteArray",
                    "([BIILandroid/graphics/BitmapFactory$Options;)Landroid/graphics/Bitmap;",
                    &[
                        (&array).into(),
                        0.into(),
                        (bytes.len() as i32).into(),
                        (&opts).into(),
                    ],
                )?
                .l()?;
            if bitmap.is_null() {
                return Ok(vec![]);
            }
            let codec = env
                .get_static_field(
                    "android/graphics/Bitmap$CompressFormat",
                    "WEBP",
                    "Landroid/graphics/Bitmap$CompressFormat;",
                )?
                .l()?;
            let out = env.new_object("java/io/ByteArrayOutputStream", "()V", &[])?;
            let ok = env
                .call_method(
                    &bitmap,
                    "compress",
                    "(Landroid/graphics/Bitmap$CompressFormat;ILjava/io/OutputStream;)Z",
                    &[(&codec).into(), 78.into(), (&out).into()],
                )?
                .z()?;
            env.call_method(&bitmap, "recycle", "()V", &[])?;
            if !ok {
                return Ok(vec![]);
            }
            let bytes = env.call_method(&out, "toByteArray", "()[B", &[])?.l()?;
            env.convert_byte_array(jni::objects::JByteArray::from(bytes))
        });
        let Ok(bytes) = thumb else {
            let _ = env.exception_clear();
            return None;
        };
        return (!bytes.is_empty() && bytes.len() <= 128 * 1024)
            .then(|| format!("data:image/webp;base64,{}", STANDARD.encode(bytes)));
    }
    Some(format!(
        "data:image/{mime};base64,{}",
        STANDARD.encode(bytes)
    ))
}
impl App {
    pub(super) fn artwork(&mut self, env: &mut JNIEnv) -> Result<()> {
        if self.grid.is_some()
            || self.play.is_some()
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
            None if b.episodes && b.current().is_some_and(|it| it.kind == Kind::Episode) => {
                if let Some(show) = self.parent.as_ref().and_then(Browser::current) {
                    consider(show);
                }
                // Prioritise the current still. The existing four-image batch and
                // cancellation rules also apply when scrolling through episodes.
                for ep in b
                    .current()
                    .into_iter()
                    .chain(&b.catalog.items[b.episode_range()])
                {
                    if !self.house.current.settings.spoilers || self.house.current.completed(&ep.id)
                    {
                        consider(ep);
                    }
                }
            }
            None => {
                let page =
                    crate::browse_grid::Grid::for_settings(b, &self.house.current.settings).count();
                for &i in b.matches.iter().skip(b.selected / page * page).take(page) {
                    consider(&b.catalog.items[i]);
                }
            }
            Some((&Page::Fan(folder), selected)) => {
                let start = selected / PAGE * PAGE;
                for row in std::iter::once(selected).chain(start..start + PAGE) {
                    if let Some(item) = self
                        .bar
                        .fan_item(folder, row)
                        .1
                        .and_then(|i| self.root().catalog.items.get(i))
                        .filter(|it| self.house.current.visible(it, &self.scope))
                    {
                        consider(item);
                    }
                }
            }
            Some((Page::Library, _)) => {
                for &i in self.bar.resume.iter().chain(&self.bar.additions) {
                    if let Some(it) = b.catalog.items.get(i) {
                        consider(it);
                    }
                }
            }
            Some((Page::Dock | Page::Quick, slot)) => {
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
                if let Some(it) = b.effective(&self.house.current, &self.scope) {
                    consider(it);
                    if let Some(details) = b.extra_for(it, &self.house.current) {
                        let mut add = |name: String, url: &str| {
                            if !url.is_empty() {
                                consider(&Item {
                                    id: name,
                                    logo: url.into(),
                                    ..Default::default()
                                })
                            }
                        };
                        if it.logo.is_empty() {
                            add(format!("poster:{}", it.id), &details.art)
                        }
                        add(format!("back:{}", it.id), &details.backdrop);
                        for (actor, url) in details.credits.iter().take(10) {
                            add(format!("cast:{}:{actor}", it.id), url);
                        }
                    }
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
        let origin = self.source.as_deref().and_then(network::origin);
        self.images.pending = worker(move || {
            let mut e = vm
                .attach_current_thread()
                .map_err(|_| "Images indisponibles.")?;
            let client = network::Http::auxiliary(origin, network::IMAGE);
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
