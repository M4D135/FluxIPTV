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
    pub wall: backdrop::Wall,
    bank: HashMap<String, TextureHandle>,
    recent: VecDeque<String>,
    cached_bytes: usize,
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
fn demo_cover(slot:usize)->Result<ColorImage,String>{
    static ATLAS:std::sync::OnceLock<Option<image::RgbaImage>>=std::sync::OnceLock::new();
    let atlas=ATLAS.get_or_init(||image::load_from_memory(include_bytes!("../../core/assets/bibliotheque.png")).ok().map(|im|im.into_rgba8())).as_ref().ok_or("Atlas invalide")?;
    let (w,h)=(atlas.width()/4,atlas.height()/2);
    let tile=image::imageops::crop_imm(atlas,(slot%4) as u32*w,(slot/4) as u32*h,w,h).to_image();
    Ok(ColorImage::from_rgba_unmultiplied([w as usize,h as usize],tile.as_raw()))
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
                    if key.starts_with("demo-landscape-")
                        || key.starts_with("https://")
                        || key.starts_with("http://")
                    {
                        self.sources
                            .insert(key.clone(), std::sync::Arc::new(image.clone()));
                    }
                    self.cached_bytes += image.pixels.len() * 4;
                    self.bank.insert(
                        key.clone(),
                        ctx.load_texture("visuel", image, egui::TextureOptions::LINEAR),
                    );
                    self.recent.push_back(key);
                    // A count alone is insufficient with Retina and UHD backgrounds.
                    // System glyphs have their own fixed set and never enter this queue.
                    while self.recent.len() > 84 || self.cached_bytes > 128 * 1024 * 1024 {
                        let Some(key) = self.recent.pop_front() else {
                            break;
                        };
                        self.sources.remove(&key);
                        if let Some(texture) = self.bank.remove(&key) {
                            self.cached_bytes =
                                self.cached_bytes.saturating_sub(texture.byte_size());
                        }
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
    pub fn get(&mut self, ctx: &Context, key: &str) -> Option<(TextureId, Vec2)> {
        self.load(ctx, key, false)
    }
    pub fn thumbnail(&mut self, ctx: &Context, key: &str) -> Option<(TextureId, Vec2)> {
        if let Some(tex) = self.bank.get(key) {
            return Some((tex.id(), tex.size_vec2()));
        }
        self.load(ctx, key, true)
    }
    fn load(&mut self, ctx: &Context, source: &str, small: bool) -> Option<(TextureId, Vec2)> {
        let thumb;
        let key = if small {
            thumb = format!("thumb:{source}");
            &thumb
        } else {
            source
        };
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
        let poster=source.strip_prefix("demo-film-").and_then(|v|v.parse().ok()).and_then(dock_core::media::demo_poster);
        let addr = key.to_owned();
        let data = SCENES
            .iter()
            .chain(DOCK)
            .chain(crate::assets::DEMO)
            .find(|(k, _)| *k == source)
            .map(|(_, b)| *b);
        if data.is_none() && !key.starts_with("https://") && !key.starts_with("http://") {
            return None;
        }
        let size = if small {
            480
        } else if key.starts_with("plate-") {
            700
        } else if key.starts_with("demo-") {
            640
        } else if SCENES.iter().any(|(k, _)| *k == key) {
            let points = ctx.screen_rect().size();
            (points.x.max(points.y * 16. / 9.) * ctx.pixels_per_point())
                .ceil()
                .clamp(1440., 3840.) as u32
        } else {
            240
        };
        self.pending.push((
            key.into(),
            task(ctx, move || match data {
                Some(_) if poster.is_some()=>demo_cover(poster.unwrap()),
                Some(bytes) => decode(bytes, size),
                None => fetch(&addr),
            }),
        ));
        None
    }
}
/// DockPackPlate stretches only the middle of the original artwork. The same
/// texture works on both edges of the screen with its left end turned upwards.
fn plate_mesh(r: egui::Rect, radius: f32, texture: TextureId, src: Vec2) -> egui::Mesh {
    let vertical = r.height() > r.width();
    let (length, width) = if vertical {
        (r.height(), r.width())
    } else {
        (r.width(), r.height())
    };
    let inset = (src.y * 0.5 - 2.).max(1.);
    let cap = (radius * inset * 2. / src.y).min(width * 0.5);
    let stops = |span: f32, pixels: f32| {
        [
            (0., 0.),
            (cap, inset / pixels),
            (span - cap, 1. - inset / pixels),
            (span, 1.),
        ]
    };
    let mut mesh = egui::Mesh::with_texture(texture);
    for (across, v) in stops(width, src.y) {
        for (along, u) in stops(length, src.x) {
            let pos = if vertical {
                egui::pos2(r.right() - across, r.top() + along)
            } else {
                r.min + egui::vec2(along, across)
            };
            mesh.vertices.push(egui::epaint::Vertex {
                pos,
                uv: egui::pos2(u, v),
                color: Color::WHITE,
            });
        }
    }
    for y in 0..3 {
        for x in 0..3 {
            let i = y * 4 + x;
            mesh.add_triangle(i, i + 1, i + 5);
            mesh.add_triangle(i, i + 5, i + 4);
        }
    }
    mesh
}

impl Art {
    pub fn dock_plate(&mut self, p: &egui::Painter, r: egui::Rect, radius: f32, theme: usize) {
        if let Some(pack) = theme.checked_sub(15).and_then(|i| desk::PACKS.get(i)) {
            if let Some((id, src)) = self.get(p.ctx(), &format!("plate-{pack}")) {
                let shadow = egui::epaint::Shadow {
                    offset: [0, 8],
                    blur: 14,
                    spread: 0,
                    color: Color::from_black_alpha(89),
                };
                p.add(shadow.as_shape(r, radius as u8));
                p.add(plate_mesh(r, radius, id, src));
            }
        } else if (5..=14).contains(&theme) {
            skins::plate(p, r, radius, theme);
        } else {
            chrome::glass(p, r, radius, theme);
        }
    }
}

#[test]
fn dock_caps_keep_their_radius_and_turn_with_the_edge() {
    use egui::{pos2, vec2, Rect};
    for pack in desk::PACKS {
        let key = format!("plate-{pack}");
        let bytes = DOCK.iter().find(|(k, _)| *k == key).unwrap().1;
        let image = decode(bytes, 700).unwrap();
        let size = image.size.map(|v| v as f32);
        let mesh = |w, h| {
            plate_mesh(
                Rect::from_min_size(pos2(0., 0.), vec2(w, h)),
                28.,
                TextureId::default(),
                size.into(),
            )
        };
        let a = mesh(482., 90.);
        let b = mesh(1200., 90.);
        let c = mesh(90., 482.);
        assert_eq!(a.indices.len(), 54);
        assert!(a.is_valid());
        assert_eq!(a.vertices[1].pos, b.vertices[1].pos);
        assert!((25.0..28.).contains(&a.vertices[1].pos.x));
        for (h, v) in a.vertices.iter().zip(c.vertices.iter()) {
            assert_eq!(h.uv, v.uv);
            assert_eq!(v.pos, pos2(90. - h.pos.y, h.pos.x));
        }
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
mod portable;
fn symbol_key(n: usize) -> Option<&'static str> {
    Some(match n {
        69 => "xmark",
        70 => "pip.enter",
        71 => "pip.exit",
        72 => "text.alignleft",
        73 => "checkmark.circle",
        74 => "checkmark.circle.fill",
        75 => "paintpalette.fill",
        76 => "photo.on.rectangle.angled",
        77 => "paintbrush",
        78 => "tv",
        79 => "film",
        80 => "film.stack",
        81 => "checkmark",
        82 => "arrow.uturn.backward",
        83 => "equal.circle",
        84 => "timer",
        85 => "list.number",
        86 => "shuffle",
        87 => "circle.lefthalf.filled",
        88 => "rectangle.split.2x1",
        89 => "rectangle.on.rectangle",
        90 => "captions.bubble.fill",
        91 => "calendar.day.timeline.left",
        92 => "gearshape",
        93 => "speaker.slash.fill",
        94 => "arrow.down.right.and.arrow.up.left",
        95 => "arrow.up.arrow.down",
        96 => "arrow.left.arrow.right",
        97 => "character.bubble",
        98 => "chevron.up.chevron.down",
        99 => "rectangle.bottomthird.inset.filled",
        100 => "list.bullet.rectangle",
        101 => "arrow.right",
        102 => "arrow.left",
        103 => "keyboard",
        104 => "arrowtriangle.up.fill",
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
    })
}
impl Art {
    pub fn symbol(&mut self, ctx: &Context, n: usize) -> Option<(TextureId, Vec2)> {
        let key = symbol_key(n)?;
        if let Some(t) = self.bank.get(key) {
            return Some((t.id(), t.size_vec2()));
        }
        #[cfg(target_os = "macos")]
        let native = if cfg!(test) { None } else { system_icon(key) };
        #[cfg(not(target_os = "macos"))]
        let native = None;
        let image = native.or_else(|| portable::icon(key))?;
        let t = ctx.load_texture(key, image, egui::TextureOptions::LINEAR);
        let tex = (t.id(), t.size_vec2());
        self.bank.insert(key.to_string(), t);
        Some(tex)
    }
}

#[test]
fn desktop_controls_and_folder_symbols_have_portable_masks() {
    for n in 0..=104 {
        let key = symbol_key(n).unwrap();
        let mask = portable::icon(key).unwrap_or_else(|| panic!("missing symbol {n} {key}"));
        let visible = mask.pixels.iter().filter(|p| p.a() > 127).count();
        assert!((30..mask.pixels.len()).contains(&visible), "{n} {key}");
    }
    assert!(symbol_key(105).is_none());
}
