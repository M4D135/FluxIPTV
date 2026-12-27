use super::*;
pub use crate::assets::{DOCK, SCENES};
use egui::{ColorImage, TextureHandle, TextureId};
use std::collections::{HashMap, VecDeque};
use std::io::Read;
const LIMIT: u64 = 5 * 1024 * 1024;
type Fetch = (String, Receiver<Result<ColorImage, String>>);
#[derive(Default)]
pub struct Art {
    sources: HashMap<String, std::sync::Arc<ColorImage>>,
    wall: backdrop::Wall,
    bank: HashMap<String, TextureHandle>,
    frosts: HashMap<String, TextureHandle>,
    recent: VecDeque<String>,
    pending: Vec<Fetch>,
    miss: HashMap<String, Instant>,
}
fn decode(bytes: &[u8], size: u32) -> Result<ColorImage, String> {
    let mut r = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| "Format")?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(6400);
    limits.max_image_height = Some(6400);
    limits.max_alloc = Some(90_000_000);
    r.limits(limits);
    let im = r
        .decode()
        .map_err(|_| "Image")?
        .thumbnail(size, size)
        .to_rgba8();
    Ok(ColorImage::from_rgba_unmultiplied(
        [im.width() as usize, im.height() as usize],
        im.as_raw(),
    ))
}
fn fetch(url: &str) -> Result<ColorImage, String> {
    let mut buf = Vec::new();
    let response = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(7))
        .referer(false)
        .redirect(reqwest::redirect::Policy::limited(3))
        .build()
        .map_err(|_| "Réseau")?
        .get(url)
        .send()
        .and_then(|v| v.error_for_status())
        .map_err(|_| "Image manquante")?;
    response
        .take(LIMIT + 1)
        .read_to_end(&mut buf)
        .map_err(|_| "Taille")?;
    if buf.len() > LIMIT as usize {
        return Err("Taille".into());
    }
    decode(&buf, 340)
}
impl Art {
    pub fn poll(&mut self, ctx: &Context) {
        for i in (0..self.pending.len()).rev() {
            let img = match self.pending[i].1.try_recv() {
                Ok(v) => v,
                Err(std::sync::mpsc::TryRecvError::Empty) => continue,
                _ => Err("Interrompu".into()),
            };
            let (key, _) = self.pending.swap_remove(i);
            match img {
                Ok(image) => {
                    if SCENES.iter().any(|(k, _)| *k == key) || key.starts_with("demo-landscape-") {
                        self.frosts
                            .insert(key.clone(), liquid::frosted(ctx, &image));
                    }
                    if key.starts_with("demo-landscape-")
                        || key.starts_with("https://")
                        || key.starts_with("http://")
                    {
                        self.sources
                            .insert(key.clone(), std::sync::Arc::new(image.clone()));
                    }
                    self.bank.insert(
                        key.clone(),
                        ctx.load_texture("visuel", image, egui::TextureOptions::LINEAR),
                    );
                    self.recent.push_back(key);
                    if self.recent.len() > 84 {
                        let key = self.recent.pop_front().unwrap();
                        self.sources.remove(&key);
                        self.frosts.remove(&key);
                        self.bank.remove(&key);
                    }
                }
                Err(_) => {
                    if self.miss.len() > 2048 {
                        self.miss.clear()
                    }
                    self.miss.insert(key, Instant::now());
                }
            }
        }
    }
    pub fn backdrop(
        &mut self,
        ctx: &Context,
        key: &str,
        shade: backdrop::Shade,
    ) -> Option<(TextureId, Vec2)> {
        self.wall.show(ctx, key, shade, self.sources.get(key)?)
    }
    pub fn frost(
        &self,
        key: &str,
        region: egui::Rect,
        sz: Vec2,
    ) -> Option<(TextureId, egui::Rect)> {
        let id = self.frosts.get(key)?.id();
        let k = region.size() / sz;
        Some((
            id,
            egui::Rect::from_center_size(region.center(), sz * k.max_elem()),
        ))
    }
    pub fn get(&mut self, ctx: &Context, key: &str) -> Option<(TextureId, Vec2)> {
        if key.is_empty() {
            return None;
        }
        if let Some(t) = self.bank.get(key) {
            return Some((t.id(), t.size_vec2()));
        }
        if self.pending.len() >= 6
            || self.pending.iter().any(|(s, _)| s == key)
            || self
                .miss
                .get(key)
                .is_some_and(|t| t.elapsed().as_secs() < 120)
        {
            return None;
        }
        let addr = key.to_owned();
        let data = SCENES
            .iter()
            .chain(DOCK)
            .chain(crate::assets::DEMO)
            .find(|(k, _)| *k == key)
            .map(|(_, b)| *b);
        if data.is_none() && !key.starts_with("https://") && !key.starts_with("http://") {
            return None;
        }
        let size = if key.starts_with("demo-") {
            640
        } else if SCENES.iter().any(|(k, _)| *k == key) {
            1440
        } else {
            240
        };
        self.pending.push((
            key.into(),
            task(ctx, move || match data {
                Some(bytes) => decode(bytes, size),
                None => fetch(&addr),
            }),
        ));
        None
    }
}
pub fn paint(p: &egui::Painter, r: egui::Rect, tex: (TextureId, Vec2), cover: bool) {
    let (id, sz) = tex;
    let scale = r.size() / sz;
    let fit = sz
        * if cover {
            scale.x.max(scale.y)
        } else {
            scale.x.min(scale.y)
        };
    p.with_clip_rect(r).image(
        id,
        egui::Rect::from_center_size(r.center(), fit),
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
        Color::WHITE,
    );
}

/// Ask the operating system for the glyphs shipped with the original interface.
/// The symbols stay in the application process, no font or symbol is distributed.
#[cfg(target_os = "macos")]
fn system_icon(name: &str) -> Option<ColorImage> {
    use objc2_app_kit::{
        NSBitmapImageFileType, NSBitmapImageRep, NSImage, NSImageSymbolConfiguration,
    };
    use objc2_foundation::{NSDictionary, NSString};
    // Called on the main AppKit thread. All retained objects live until the RGBA copy.
    unsafe {
        let glyph = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            &NSString::from_str(name),
            None,
        )?;
        let config = NSImageSymbolConfiguration::configurationWithPointSize_weight(96., 0.23);
        let glyph = glyph.imageWithSymbolConfiguration(&config)?;
        let tiff = glyph.TIFFRepresentation()?;
        let bitmap = NSBitmapImageRep::imageRepWithData(&tiff)?;
        let png = bitmap
            .representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())?;
        let mut image = decode(png.bytes(), 182).ok()?;
        for p in &mut image.pixels {
            *p = Color::from_white_alpha(p.a());
        }
        Some(image)
    }
}
pub const FOLDERS: [(&str, &str); 26] = [
    ("folder.fill", "Dossier"),
    ("star.fill", "Étoile"),
    ("heart.fill", "Cœur"),
    ("film.fill", "Film"),
    ("tv.fill", "Télévision"),
    ("popcorn.fill", "Pop-corn"),
    ("theatermasks.fill", "Théâtre"),
    ("sparkles", "Étincelles"),
    ("flame.fill", "Flamme"),
    ("bolt.fill", "Éclair"),
    ("moon.stars.fill", "Nuit"),
    ("sun.max.fill", "Soleil"),
    ("face.smiling.fill", "Sourire"),
    ("figure.and.child.holdinghands", "Enfants"),
    ("gamecontroller.fill", "Jeux"),
    ("music.note", "Musique"),
    ("sportscourt.fill", "Sport"),
    ("trophy.fill", "Trophée"),
    ("globe.europe.africa.fill", "Monde"),
    ("newspaper.fill", "Actualités"),
    ("leaf.fill", "Nature"),
    ("pawprint.fill", "Animaux"),
    ("car.fill", "Voitures"),
    ("airplane", "Voyages"),
    ("book.fill", "Livres"),
    ("crown.fill", "Couronne"),
];
impl Art {
    pub fn symbol(&mut self, ctx: &Context, n: usize) -> Option<(TextureId, Vec2)> {
        let key = match n {
            69 => "xmark",
            70 => "pip.enter",
            71 => "pip.exit",
            _ => [
                "house.fill",
                "tv.fill",
                "film.fill",
                "square.stack.3d.up.fill",
                "magnifyingglass",
                "star.fill",
                "gearshape.fill",
                "chevron.left",
                "arrow.clockwise",
                "list.bullet",
                "chevron.right",
                "play.fill",
                "pause.fill",
                "person.crop.circle",
                "speaker.wave.2.fill",
                "sidebar.left",
                "globe",
                "rectangle.stack",
                "plus",
                "ellipsis",
                "square.grid.2x2",
                "square.stack",
                "paintpalette",
                "gauge.with.dots.needle.67percent",
                "dock.rectangle",
                "keyboard",
                "play.rectangle",
                "wifi",
                "speaker.wave.2",
                "books.vertical",
                "waveform.path.ecg",
                "gobackward.15",
                "goforward.15",
                "captions.bubble",
                "arrow.up.left.and.arrow.down.right",
                "star",
                "chevron.right",
                "forward.end.fill",
                "backward.end.fill",
                "folder",
                "clock.arrow.circlepath",
                "calendar",
                "clock",
            ]
            .get(n)
            .copied()
            .or_else(|| FOLDERS.get(n.checked_sub(43)?).map(|p| p.0))?,
        };
        if let Some(t) = self.bank.get(key) {
            return Some((t.id(), t.size_vec2()));
        }
        #[cfg(target_os = "macos")]
        if !cfg!(test) {
            let t = ctx.load_texture(key, system_icon(key)?, egui::TextureOptions::LINEAR);
            let tex = (t.id(), t.size_vec2());
            self.bank.insert(key.to_string(), t);
            return Some(tex);
        }
        let _ = ctx;
        None
    }
}
