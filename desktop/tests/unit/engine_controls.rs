//! Exercise the real video engine controls in an isolated egui context.
//! DOCK_ENGINE_CAPTURES optionally names the output folder for PNGs.
use super::*;
use crate::engine::{self, Engine};
use egui::{pos2, Event, FullOutput, Pos2, RawInput, Shape};
use std::collections::BTreeMap;

fn draw(
    dock: &mut Dock,
    ctx: &Context,
    screen: Vec2,
    width: f32,
    scale: f32,
    events: Vec<Event>,
) -> (FullOutput, Rect, bool) {
    let mut input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)),
        events,
        ..Default::default()
    };
    input
        .viewports
        .get_mut(&egui::ViewportId::ROOT)
        .unwrap()
        .native_pixels_per_point = Some(scale);
    let mut panel = Rect::NOTHING;
    let mut changed = false;
    let output = ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let u = chrome::unit(ctx.screen_rect().size());
            let bounds = Rect::from_min_size(pos2(32., 32.), vec2(width, screen.y - 64.));
            let mut column = ui.new_child(egui::UiBuilder::new().max_rect(bounds));
            column.set_clip_rect(bounds);
            let card = frame(u).show(&mut column, |ui| {
                ui.set_width(ui.available_width());
                // Same spacing as video_settings after its caption.
                ui.spacing_mut().item_spacing = vec2(12., 11.) * u;
                dock.engine_controls(ui)
            });
            panel = card.response.rect;
            changed |= card.inner;
            assert!(
                bounds.expand(1.).contains_rect(panel),
                "{bounds:?} {panel:?}"
            );
        });
    });
    (output, panel, changed)
}

fn labels(
    out: &FullOutput,
    panel: Rect,
    english: bool,
    selected: Engine,
) -> BTreeMap<String, Rect> {
    let mut labels = BTreeMap::new();
    let mut active = Vec::new();
    for shape in &out.shapes {
        match &shape.shape {
            Shape::Text(t) => {
                let name = t.galley.text();
                let label = Rect::from_min_size(t.pos, t.galley.size());
                assert!(
                    panel.expand(1.).contains_rect(label),
                    "outside card: {name} {label:?}"
                );
                assert!(
                    shape
                        .clip_rect
                        .expand(2.)
                        .contains_rect(t.visual_bounding_rect()),
                    "clipped: {name}"
                );
                assert!(labels.insert(name.to_owned(), label).is_none());
            }
            Shape::Rect(r) if r.stroke.color == CYAN => active.push(r.rect),
            _ => {}
        }
    }
    let title = if english {
        "Video player"
    } else {
        "Moteur vidéo"
    };
    let explanation = if english {
        "Automatic uses"
    } else {
        "Automatique utilise"
    };
    let help = labels
        .iter()
        .find(|(s, _)| s.starts_with(explanation))
        .expect("localised explanation")
        .1;
    let auto = format!(
        "{} · {}",
        if english { "Automatic" } else { "Automatique" },
        engine::automatic()
    );
    let choices = [
        (Engine::Auto, auto.as_str()),
        (Engine::Sillage, "Vibe Lib"),
        (Engine::Vlc, "VLC"),
    ];
    assert_eq!(active.len(), 1);
    for (i, (engine, label)) in choices.iter().copied().enumerate() {
        let r = labels[label];
        assert_eq!(
            active[0].contains(r.center()),
            selected == engine,
            "{label}"
        );
        assert!(labels[title].bottom() <= r.top() && r.bottom() <= help.top());
        for (_, other) in &choices[..i] {
            assert!(!r.intersects(labels[*other]), "overlap: {label}, {other}");
        }
    }
    labels
}

#[test]
fn engine_controls_switch_and_restore_in_both_languages() {
    for english in [false, true] {
        for (screen, width, scale) in [
            (vec2(810., 510.), 245., 1.),
            (vec2(1280., 720.), 510., 1.25),
            (vec2(1920., 1080.), 990., 1.5),
            (vec2(3840., 2160.), 1600., 1.),
        ] {
            let ctx = Context::default();
            let mut dock = Dock::new(&ctx);
            dock.desk.home.english = english;
            dock.desk.home.device_language = false;
            assert_eq!(dock.desk.home.engine, Engine::Auto);
            let auto = format!(
                "{} · {}",
                if english { "Automatic" } else { "Automatique" },
                engine::automatic()
            );
            let paint = |d: &mut Dock, events| draw(d, &ctx, screen, width, scale, events);
            for (index, (name, next)) in [
                ("Vibe Lib", Engine::Sillage),
                ("VLC", Engine::Vlc),
                (auto.as_str(), Engine::Auto),
                (auto.as_str(), Engine::Auto),
            ]
            .into_iter()
            .enumerate()
            {
                let before = dock.desk.home.engine;
                let (out, panel, changed) = paint(&mut dock, vec![Event::PointerGone]);
                assert!(!changed);
                let controls = labels(&out, panel, english, before);
                if width == 245. {
                    assert!(
                        controls["VLC"].top() > controls[auto.as_str()].bottom(),
                        "small panel must wrap"
                    );
                }
                if (width == 990. && index < 3) || (width == 245. && index == 0) {
                    if let Some(dir) = std::env::var_os("DOCK_ENGINE_CAPTURES") {
                        let lang = if english { "EN" } else { "FR" };
                        let state = if width == 245. {
                            "Compact"
                        } else {
                            match before {
                                Engine::Auto => "Auto",
                                Engine::Vlc => "VLC",
                                Engine::Sillage => "Vibe Lib",
                            }
                        };
                        let dir = std::path::PathBuf::from(dir);
                        std::fs::create_dir_all(&dir).unwrap();
                        let file = dir.join(format!("Dock-Moteur-{lang}-{state}.png"));
                        capture(&ctx, out, panel.expand(15.), &file);
                    }
                }
                let pos = controls[name].center();
                for pressed in [true, false] {
                    let events = vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ];
                    let (_, _, changed) = paint(&mut dock, events);
                    assert_eq!(changed, !pressed && next != before, "{name} / {width}");
                }
                assert_eq!(dock.desk.home.engine, next);
                // Round trip the profile without touching the actual user's storage.
                let saved = serde_json::to_vec(&dock.desk.home).unwrap();
                dock.desk.home = serde_json::from_slice(&saved).unwrap();
                assert_eq!(dock.desk.home.engine, next);
                assert_eq!(dock.desk.home.english, english);
            }
        }
    }
}

// The panel only uses egui's font atlas, including its white texel. Rasterise
// its real clipped triangles with premultiplied sRGB, no window or GPU.
fn capture(ctx: &Context, out: FullOutput, crop: Rect, path: &std::path::Path) {
    let scale = out.pixels_per_point;
    let atlas = ctx.fonts(|fonts| fonts.image());
    let [tw, th] = atlas.size;
    let texels: Vec<_> = atlas
        .srgba_pixels(None)
        .map(|p| f32::from(p.a()) / 255.)
        .collect();
    let sample = |uv: Pos2| {
        let u = (uv.x * tw as f32 - 0.5).clamp(0., (tw - 1) as f32);
        let v = (uv.y * th as f32 - 0.5).clamp(0., (th - 1) as f32);
        let x = u as usize;
        let y = v as usize;
        let row = |y: usize| {
            texels[y * tw + x] * (1. - u.fract()) + texels[y * tw + (x + 1).min(tw - 1)] * u.fract()
        };
        row(y) * (1. - v.fract()) + row((y + 1).min(th - 1)) * v.fract()
    };
    let edge = |a: Pos2, b: Pos2, p: Pos2| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
    let origin = (crop.min.to_vec2() * scale).floor();
    let mut image = ::image::RgbImage::new(
        (crop.width() * scale).ceil() as u32,
        (crop.height() * scale).ceil() as u32,
    );
    let dest = Rect::from_min_size(
        Pos2::ZERO,
        vec2(image.width() as f32, image.height() as f32),
    );
    let physical = |p: Pos2| (p.to_vec2() * scale - origin).to_pos2();
    for prim in ctx.tessellate(out.shapes, scale) {
        let egui::epaint::Primitive::Mesh(mesh) = prim.primitive else {
            panic!("unexpected paint callback")
        };
        assert_eq!(mesh.texture_id, egui::TextureId::default());
        assert!(mesh.is_valid());
        let clip = dest.intersect(Rect::from_min_max(
            physical(prim.clip_rect.min),
            physical(prim.clip_rect.max),
        ));
        for tri in mesh.indices.chunks_exact(3) {
            let mut verts = [tri[0], tri[1], tri[2]].map(|i| mesh.vertices[i as usize]);
            let mut points = verts.map(|v| physical(v.pos));
            let area = edge(points[0], points[1], points[2]);
            if area.abs() < 1e-6 {
                continue;
            }
            if area < 0. {
                verts.swap(1, 2);
                points.swap(1, 2);
            }
            let [a, b, c] = points;
            let edges = [(b, c), (c, a), (a, b)];
            let bounds = Rect::from_points(&points).intersect(clip);
            for y in bounds.top().floor() as u32..bounds.bottom().ceil() as u32 {
                for x in bounds.left().floor() as u32..bounds.right().ceil() as u32 {
                    let p = pos2(x as f32 + 0.5, y as f32 + 0.5);
                    if !clip.contains(p) {
                        continue;
                    }
                    let w = edges.map(|(i, j)| edge(i, j, p));
                    // Assign a shared edge to exactly one of its two triangles.
                    if edges.iter().zip(w).any(|(&(i, j), e)| {
                        e < 0. || (e == 0. && (i.y < j.y || (i.y == j.y && i.x > j.x)))
                    }) {
                        continue;
                    }
                    let mut uv = Vec2::ZERO;
                    let mut rgba = [0.; 4];
                    for (vert, weight) in verts.iter().zip(w) {
                        let factor = weight / area.abs();
                        uv += vert.uv.to_vec2() * factor;
                        for (out, ch) in rgba.iter_mut().zip(vert.color.to_array()) {
                            *out += f32::from(ch) * factor;
                        }
                    }
                    let coverage = sample(uv.to_pos2());
                    let dst = image.get_pixel_mut(x, y);
                    let keep = 1. - coverage * rgba[3] / 255.;
                    for (pixel, channel) in dst.0.iter_mut().zip(rgba) {
                        *pixel = (channel * coverage + f32::from(*pixel) * keep).round() as u8;
                    }
                }
            }
        }
    }
    assert!(image
        .pixels()
        .any(|pixel| pixel[0] > 210 && pixel[1] > 210 && pixel[2] > 210));
    image.save(path).unwrap();
}
