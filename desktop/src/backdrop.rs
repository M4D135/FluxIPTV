//! SelectionBanner and SelectionShade. Compose once, outside the paint loop.
//! The background is always 16:9. The window crops it around its centre.
use super::*;
use egui::{ColorImage, TextureHandle};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shade {
    #[default]
    None,
    Light,
    Medium,
    Strong,
}
impl Shade {
    pub const LEVELS: [(Self, &'static str, &'static str); 4] = [
        (Self::None, "Automatique", "Automatic"),
        (Self::Light, "Léger", "Light"),
        (Self::Medium, "Moyen", "Medium"),
        (Self::Strong, "Fort", "Strong"),
    ];
    fn strength(self) -> f32 {
        match self {
            Self::None => 0.,
            Self::Light => 0.4,
            Self::Medium => 0.7,
            Self::Strong => 1.,
        }
    }
    fn veil(self, light: f32, header: bool) -> f32 {
        let (minimum, gain, maximum) = if header {
            (0.08, 0.8, 0.5)
        } else {
            (0.16, 0.9, 0.62)
        };
        let base = self.strength() * (minimum + gain * (light - 0.3)).clamp(minimum, maximum);
        let ceiling = match (self, header) {
            (Self::Light, false) => 0.50,
            (Self::Light, true) => 0.60,
            (Self::Medium, false) => 0.42,
            (Self::Medium, true) => 0.55,
            _ => 1.,
        };
        if light > ceiling {
            base.max(1. - ceiling / light)
        } else {
            base
        }
    }
}
#[derive(Default)]
pub struct Wall {
    job: Pending<(String, Shade, ColorImage)>,
    ready: Option<(String, Shade, TextureHandle, Arc<ColorImage>)>,
    pub visible: bool,
}
impl Wall {
    pub fn show(
        &mut self,
        ctx: &Context,
        key: &str,
        shade: Shade,
        source: &Arc<ColorImage>,
    ) -> Option<(egui::TextureId, Vec2)> {
        if let Some(Ok((id, level, img))) = finished(&mut self.job) {
            if id == key && level == shade {
                let img = Arc::new(img);
                self.ready = Some((
                    id,
                    level,
                    ctx.load_texture(
                        "Fond de sélection",
                        img.clone(),
                        egui::TextureOptions::LINEAR,
                    ),
                    img,
                ));
            }
        }
        if let Some((id, level, tex, _)) = &self.ready {
            if id == key && *level == shade {
                self.visible = true;
                return Some((tex.id(), tex.size_vec2()));
            }
        }
        if self.job.is_none() {
            let id = key.to_owned();
            let input = source.clone();
            self.job = Some(task(ctx, move || Ok((id, shade, compose(&input, shade)))));
        }
        None
    }
}
/// SelectionInk in the Mac app samples the already shaded image under each
/// glyph. Map window coordinates back through the same centred aspect fill.
fn dark_letter(image: &ColorImage, wall: egui::Rect, glyph: egui::Rect) -> bool {
    static LINEAR: std::sync::LazyLock<[f32; 256]> = std::sync::LazyLock::new(|| {
        std::array::from_fn(|i| {
            let c = i as f32 / 255.;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        })
    });
    if !wall.is_positive() {
        return false;
    }
    let size = egui::vec2(image.width() as f32, image.height() as f32);
    let scale = (size / wall.size()).min_elem();
    let at = (glyph.center() - wall.center()) * scale + size * 0.5;
    let dx = glyph.width() * scale * 0.27;
    let dy = glyph.height() * scale * 0.24;
    let light = |x: f32, y: f32| {
        let p = image[(
            ((at.x + x) as usize).min(image.width() - 1),
            ((at.y + y) as usize).min(image.height() - 1),
        )];
        0.2126 * LINEAR[p.r() as usize]
            + 0.7152 * LINEAR[p.g() as usize]
            + 0.0722 * LINEAR[p.b() as usize]
    };
    (light(-dx, -dy) + light(dx, -dy) + light(-dx, dy) + light(dx, dy) + 2. * light(0., 0.)) / 6.
        > 0.179
}
impl Wall {
    pub fn banner(&self, p: &egui::Painter, origin: egui::Pos2, mut text: Arc<egui::Galley>) {
        if let (true, Some((_, _, _, image))) = (self.visible, &self.ready) {
            let wall = p.ctx().screen_rect();
            let clip = p.clip_rect();
            for row in &mut Arc::make_mut(&mut text).rows {
                let v = &mut row.visuals;
                // epaint emits a textured quad per visible glyph. Preserve the
                // original shaping, line breaks, and cached white text.
                for quad in v.mesh.vertices[v.glyph_vertex_range.clone()].chunks_exact_mut(4) {
                    let bounds = egui::Rect::from_two_pos(quad[0].pos, quad[3].pos)
                        .union(egui::Rect::from_two_pos(quad[1].pos, quad[2].pos))
                        .translate(origin.to_vec2());
                    if clip.intersects(bounds) && dark_letter(image, wall, bounds) {
                        for pt in quad {
                            pt.color = Color::BLACK;
                        }
                    }
                }
            }
        }
        p.galley(origin, text, Color::WHITE);
    }
}
fn ramp(x: f32, a: f32, b: f32) -> f32 {
    ((x - a) / (b - a)).clamp(0., 1.)
}
fn edge(y: f32) -> f32 {
    if y < 0.4 {
        0.89 - 0.77 * ramp(y, 0.08, 0.135)
    } else {
        0.12 + 0.58 * ramp(y, 0.40, 0.57) + 0.19 * ramp(y, 0.57, 0.88)
    }
}
fn light(im: &ColorImage, header: bool) -> f32 {
    let (top, width, height) = if header {
        (0.03, 0.71, 0.13)
    } else {
        (0.17, 0.39, 0.25)
    };
    let mut total = 0.;
    let mut brightest = 0.0_f32;
    for i in 0..12 {
        for j in 0..6 {
            let x = (im.width() as f32 * (0.29 + width * (i as f32 + 0.5) / 12.)) as usize;
            let y = (im.height() as f32 * (top + height * (j as f32 + 0.5) / 6.)) as usize;
            let p = im[(x, y)];
            let value =
                (0.2126 * p.r() as f32 + 0.7152 * p.g() as f32 + 0.0722 * p.b() as f32) / 255.;
            total += value;
            brightest = brightest.max(value);
        }
    }
    (total / 72. + brightest) / 2.
}
fn compose(src: &ColorImage, level: Shade) -> ColorImage {
    let [sw, sh] = src.size;
    let wide = sw > sh;
    let [w, h] = if wide { [640, 360] } else { [192, 108] };
    let mut buf = ColorImage::new([w, h], Color::BLACK);
    let mut sum = [0_u32; 3];
    for c in &src.pixels {
        for i in 0..3 {
            sum[i] += u32::from(c[i]);
        }
    }
    let strength = level.strength();
    let tint: [f32; 3] = std::array::from_fn(|i| {
        sum[i] as f32 / src.pixels.len() as f32 * (0.70 - 0.36 * strength) + [3., 3., 4.][i]
    });
    // Never enlarge poster lettering behind the catalogue. Mix a thumbnail instead.
    let tiny = if wide {
        None
    } else {
        let mut pixels = image::RgbImage::new(sw as u32, sh as u32);
        for (c, p) in src.pixels.iter().zip(pixels.pixels_mut()) {
            *p = image::Rgb([c.r(), c.g(), c.b()]);
        }
        let thumb = image::imageops::thumbnail(&pixels, 12, (12 * sh / sw).clamp(1, 48) as u32);
        Some(image::imageops::resize(
            &thumb,
            w as u32,
            (w * sh / sw).clamp(h, w * 4) as u32,
            image::imageops::FilterType::Triangle,
        ))
    };
    let scale = (0.70 * w as f32 / sw as f32).max(0.84 * h as f32 / sh as f32);
    for (n, p) in buf.pixels.iter_mut().enumerate() {
        let x = (n % w) as f32 + 0.5;
        let y = (n / w) as f32 + 0.5;
        let (rgb, weight) = if let Some(im) = &tiny {
            (
                im.get_pixel((n % w) as u32, (n / w) as u32).0,
                1. - 0.50 * strength,
            )
        } else {
            let ix = (((x - 0.65 * w as f32) / scale + 0.5 * sw as f32) as usize).min(sw - 1);
            let iy = ((y / scale) as usize).min(sh - 1);
            let c = src[(ix, iy)];
            (
                [c.r(), c.g(), c.b()],
                ramp(x / w as f32, 0.30, 0.66) * ramp(y / h as f32, 0.84, 0.48),
            )
        };
        let [r, g, b] =
            std::array::from_fn(|i| (tint[i] + weight * (rgb[i] as f32 - tint[i])).round() as u8);
        *p = Color::from_rgb(r, g, b);
    }
    let side = level.veil(light(&buf, false), false);
    let head = level.veil(light(&buf, true), true);
    let hold = if level == Shade::Strong { 0.58 } else { 0.79 };
    for (n, p) in buf.pixels.iter_mut().enumerate() {
        let x = ((n % w) as f32 + 0.5) / w as f32;
        let y = ((n / w) as f32 + 0.5) / h as f32;
        let k = (1. - side * ramp(x, 0.86, 0.86 * hold))
            * (1. - head * ramp(y, 0.26, 0.26 * 0.54))
            * (1. - 0.58 * strength * ramp(y, 0.52, 1.));
        let mask = (1. - 0.92 * ramp(x, 0.198, 0.175)) * (1. - edge(y));
        let [r, g, b] = std::array::from_fn(|i| {
            let v = p[i] as f32 * k;
            let ink = v.min([18., 23., 32.][i]);
            (ink + (v - ink) * mask).round() as u8
        });
        *p = Color::from_rgb(r, g, b);
    }
    buf
}

#[cfg(test)]
#[path = "../tests/unit/backdrop.rs"]
mod tests;
