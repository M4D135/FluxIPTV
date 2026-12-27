//! Physical sleeve proportions and touchpad gestures follow the Swift case inspector.
mod shell;
use super::*;
use egui::{
    epaint::{ClippedShape, Primitive, Vertex},
    pos2, vec2, Mesh, Pos2, Rect, Shape, Stroke, TextureId,
};

#[derive(Default, Clone, Copy, Debug, PartialEq)]
struct Pose {
    yaw: f32,
    pitch: f32,
}

#[derive(Default)]
pub struct Inspector {
    pose: Pose,
    start: Pose,
    drag: Vec2,
    dx: f32,
    settle: Option<Pose>,
}

impl Inspector {
    fn begin(&mut self) {
        self.start = self.pose;
        self.drag = Vec2::ZERO;
        self.dx = 0.;
        self.settle = None;
    }
    fn delta(&mut self, d: Vec2) {
        if !d.x.is_finite() || !d.y.is_finite() {
            return;
        }
        let v = (self.drag + d).clamp(Vec2::splat(-32000.), Vec2::splat(32000.));
        self.dx = v.x - self.drag.x;
        self.drag = v;
        self.pose = Pose {
            yaw: self.start.yaw + v.x * 1.35,
            pitch: (self.start.pitch + v.y * 0.62).clamp(-75., 75.),
        };
    }
    fn finish(&mut self, still: bool) {
        if self.drag.x.abs() >= 9. && self.drag.x.abs() >= 0.65 * self.drag.y.abs() {
            let bias = if self.drag.x.abs() >= 35. {
                30. * self.drag.x.signum()
            } else {
                0.
            };
            let inertia = if still {
                0.
            } else {
                (self.dx * 2.2).clamp(-24., 24.)
            };
            self.settle = Some(Pose {
                yaw: ((self.pose.yaw + bias + inertia) / 180.).round() * 180.,
                pitch: 0.,
            });
        }
    }
    pub fn three_quarters(&mut self) {
        self.pose = Pose {
            yaw: 34.,
            pitch: -9.,
        };
        self.settle = None;
    }
    pub fn show_back(&mut self) {
        let target = self.settle.unwrap_or(self.pose);
        if target.yaw.to_radians().cos() >= 0. {
            self.flip()
        }
    }
    pub fn back(&self) -> bool {
        self.settle.unwrap_or(self.pose).yaw.to_radians().cos() < 0.
    }
    pub fn flip(&mut self) {
        let now = self.settle.unwrap_or(self.pose);
        self.settle = Some(Pose {
            yaw: (now.yaw / 180.).round() * 180. + 180.,
            pitch: 0.,
        });
    }
    pub fn interact(&mut self, ui: &mut Ui, still: bool) {
        self.interact_in(ui, still, area(ui.ctx().screen_rect()))
    }
    pub fn interact_in(&mut self, ui: &mut Ui, still: bool, rect: Rect) {
        let r = ui
            .interact(rect, ui.id().with("sleeve"), egui::Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::Grab)
            .on_hover_text("Cliquer pour retourner · Glisser pour tourner · R pour retourner");
        if r.drag_started() {
            self.begin()
        }
        if r.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            self.delta(r.drag_delta());
        }
        if r.drag_stopped() {
            self.finish(still)
        }
        if r.clicked() || (!ui.ctx().wants_keyboard_input() && ui.input(|s| s.key_pressed(Key::R)))
        {
            self.flip()
        }
        if let Some(target) = self.settle {
            let d = target.yaw - self.pose.yaw;
            if still || d.abs() + self.pose.pitch.abs() < 0.3 {
                self.pose = Pose {
                    yaw: target.yaw.rem_euclid(360.),
                    pitch: 0.,
                };
                self.settle = None;
            } else {
                let t = 1. - (-ui.input(|i| i.stable_dt).clamp(0.001, 0.07) * 20.).exp();
                self.pose.yaw += d * t;
                self.pose.pitch *= 1. - t;
                ui.ctx().request_repaint();
            }
        }
    }
    pub fn paint(&self, p: &egui::Painter, print: Artwork<'_>, screen: Rect) {
        self.paint_in(p, print, area(screen));
    }
    pub fn paint_in(&self, p: &egui::Painter, print: Artwork<'_>, area: Rect) {
        let tape = match print.format {
            1 => false,
            2 => true,
            _ => vhs(print.release),
        };
        let body = Body::get(tape, print.collector);
        let (x, y, z) = (body.x, 1.5, body.z);
        let scale = area.height().min(area.width() * y / x) * 0.5 / y;
        let centre = area.center();
        let projected = |a, b, c| centre + self.pose.project(a, b, c, z) * scale;
        let shell = body.mesh(self.pose, centre, scale);
        // Keep the soft shadow fitted to the box, including when it turns edge on.
        let bounds = shell.calc_bounds();
        let shadow = egui::epaint::Shadow {
            offset: [0, (scale * 0.015).round() as i8],
            blur: (scale * 0.16).clamp(1., 255.) as u8,
            spread: 0,
            color: Color::from_black_alpha(135),
        };
        p.add(shadow.as_shape(bounds, (scale * body.bevel) as u8));
        p.add(shell);
        let quad = |a, b, c, d, height: f32| {
            [
                projected(a, -height, c),
                projected(b, -height, d),
                projected(b, height, d),
                projected(a, height, c),
            ]
        };
        let width = x - body.bevel - 0.007;
        let height = y - body.bevel - 0.007;
        let front = quad(-width, width, z, z, height);
        let back = quad(width, -width, -z, -z, height);
        let side = z - body.bevel;
        for q in [
            quad(-x, -x, -side, side, height),
            quad(x, x, side, -side, height),
        ] {
            if visible(&q) {
                let band = Surface { q, p };
                band.label(0.5, 0.08, if tape { "VHS" } else { "DVD" }, 0.038);
                band.spine(print.title, true);
                for v in [0.86, 0.87, 0.88, 0.89, 0.90] {
                    band.rect(0.12, v, 0.88, v + 0.004, Color::from_gray(135));
                }
            }
        }
        for (is_back, q) in [(true, back), (false, front)] {
            if !visible(&q) {
                continue;
            }
            let face = Surface { q, p };
            let dark = Color::from_gray(17);
            p.add(Shape::convex_polygon(
                q.to_vec(),
                dark,
                Stroke::new(1.2, Color::from_gray(128)),
            ));
            if is_back {
                face.rect(0.03, 0.02, 0.97, 0.98, Color::from_rgb(28, 38, 53));
                if let Some((id, size)) = print.motion.or(print.image) {
                    face.photo(id, size, 0.055, 0.065, 0.945, 0.399);
                }
                face.label(
                    0.5,
                    0.447,
                    &print.title.chars().take(31).collect::<String>(),
                    0.044,
                );
                face.label(
                    0.5,
                    0.522,
                    if tape {
                        "VHS    •    VIDÉO"
                    } else {
                        "DVD    •    VIDÉO"
                    },
                    0.03,
                );
                face.synopsis(print.summary);
                face.rect(0.06, 0.89, 0.94, 0.893, Color::from_gray(130));
                face.label(0.5, 0.933, "DOCK IPTV", 0.028);
            } else {
                for i in 0_i32..14 {
                    face.rect(
                        i as f32 * 0.005,
                        0.,
                        (i + 1) as f32 * 0.005,
                        1.,
                        Color::from_gray(20 + ((7 - i).abs() * 5) as u8),
                    );
                }
                if let Some((id, size)) = print.image {
                    // The mould already provides the margins. Only the hinge
                    // sits inside the flat printable area.
                    face.photo(id, size, 0.056, 0., 1., 1.)
                } else {
                    face.label(
                        0.52,
                        0.5,
                        &print.title.chars().take(28).collect::<String>(),
                        0.047,
                    );
                }
                face.spine(print.title, false);
            }
        }
    }
}

// Four immutable moulds share the same dimensions as the original cases.
// Artwork remains independent of the plastic so video can update every frame.
struct Body {
    x: f32,
    z: f32,
    bevel: f32,
    triangles: Vec<shell::Triangle>,
}
impl Body {
    fn get(tape: bool, collector: bool) -> &'static Self {
        static BODIES: [std::sync::OnceLock<Body>; 4] = [const { std::sync::OnceLock::new() }; 4];
        BODIES[2 * usize::from(tape) + usize::from(collector)].get_or_init(|| {
            let (x, bevel, radius) = if tape {
                (0.93, 0.055, 0.085)
            } else {
                (1.07, 0.035, 0.055)
            };
            let z = match (tape, collector) {
                (true, true) => 0.34,
                (true, false) => 0.22,
                (false, true) => 0.20,
                _ => 0.11,
            };
            Body {
                x,
                z,
                bevel,
                triangles: shell::premium(4, z, x, 1.5, bevel, radius),
            }
        })
    }
    fn mesh(&self, pose: Pose, centre: Pos2, scale: f32) -> Mesh {
        let mut mesh = Mesh::default();
        let (s, c) = pose.yaw.to_radians().sin_cos();
        let (t, k) = pose.pitch.to_radians().sin_cos();
        let rotate = |[x, y, z]: [f32; 3]| {
            let dz = z * c - x * s;
            [x * c + z * s, -y * k - dz * t, dz * k - y * t]
        };
        for tri in &self.triangles {
            let positions = tri.vertices.map(|v| {
                let [x, y, z] = rotate(v.position);
                centre + vec2(x, y) * (scale * (7. - self.z) / (7. - z))
            });
            let a = positions[1] - positions[0];
            let b = positions[2] - positions[0];
            if a.x * b.y >= a.y * b.x {
                continue;
            }
            let start = mesh.vertices.len() as u32;
            for (pos, v) in positions.into_iter().zip(tri.vertices) {
                let [x, y, z] = rotate(v.normal);
                let diffuse = (-0.55 * x - 0.78 * y + 0.29 * z).max(0.);
                let rim = 1. - z.abs().min(1.);
                let gloss = (-0.38 * x - 0.61 * y + 0.695 * z).clamp(0., 1.).powi(24);
                let base = match tri.surface {
                    shell::Surface::Spine => 26.,
                    shell::Surface::Edge if v.position[2].abs() < 0.001 => 3.,
                    _ => 12.,
                };
                let l = (base + 42. * diffuse + 31. * rim * rim + 125. * gloss) as u8;
                mesh.colored_vertex(pos, Color::from_rgb(l, l + 1, l + 4));
            }
            mesh.add_triangle(start, start + 1, start + 2);
        }
        mesh
    }
}
fn area(r: Rect) -> Rect {
    Rect::from_min_size(
        r.min + vec2(r.width() * (754.5 / 1440.), r.height() * (28.5 / 900.)),
        vec2(r.width() * (448.5 / 1440.), r.height() * (629. / 900.)),
    )
}

fn vhs(release: &str) -> bool {
    release
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| s.len() == 4)
        .filter_map(|s| s.parse::<u16>().ok())
        .find(|n| (1800..2200).contains(n))
        .is_some_and(|n| n < 2000)
}

impl Pose {
    fn project(self, x: f32, y: f32, z: f32, depth: f32) -> Vec2 {
        let (s, c) = self.yaw.to_radians().sin_cos();
        let (t, k) = self.pitch.to_radians().sin_cos();
        let dz = z * c - x * s;
        vec2(x * c + z * s, y * k - dz * t) * ((7. - depth) / (7. - dz * k - y * t))
    }
}
pub struct Artwork<'a> {
    pub format: usize,
    pub collector: bool,
    pub title: &'a str,
    pub release: &'a str,
    pub summary: &'a str,
    pub image: Option<(TextureId, Vec2)>,
    pub motion: Option<(TextureId, Vec2)>,
}
fn visible(q: &[Pos2; 4]) -> bool {
    let a = q[1] - q[0];
    let b = q[3] - q[0];
    a.x * b.y - a.y * b.x > 0.01
}
struct Surface<'a> {
    q: [Pos2; 4],
    p: &'a egui::Painter,
}
impl Surface<'_> {
    fn at(&self, u: f32, v: f32) -> Pos2 {
        self.q[0]
            .lerp(self.q[1], u)
            .lerp(self.q[3].lerp(self.q[2], u), v)
    }
    fn rect(&self, a: f32, b: f32, c: f32, d: f32, color: Color) {
        self.p.add(Shape::convex_polygon(
            vec![self.at(a, b), self.at(c, b), self.at(c, d), self.at(a, d)],
            color,
            Stroke::NONE,
        ));
    }
    fn photo(&self, id: TextureId, dims: Vec2, a: f32, b: f32, c: f32, d: f32) {
        let mut mesh = Mesh::with_texture(id);
        let ratio = (c - a) * 0.7 / (d - b);
        let crop = (dims.x / dims.y) / ratio;
        let size = vec2((1. / crop).min(1.), crop.min(1.));
        const N: u32 = 8;
        for j in 0..=N {
            for i in 0..=N {
                let u = i as f32 / N as f32;
                let v = j as f32 / N as f32;
                let uv = pos2(0.5, 0.5) + (vec2(u, v) - Vec2::splat(0.5)) * size;
                mesh.vertices.push(Vertex {
                    pos: self.at(a + u * (c - a), b + v * (d - b)),
                    uv,
                    color: Color::WHITE,
                });
                if i < N && j < N {
                    let n = j * (N + 1) + i;
                    mesh.add_triangle(n, n + 1, n + N + 1);
                    mesh.add_triangle(n + 1, n + N + 2, n + N + 1);
                }
            }
        }
        self.p.add(mesh);
    }
    fn text(&self, layout: std::sync::Arc<egui::Galley>, map: impl Fn(Pos2) -> Pos2) {
        let ctx = self.p.ctx();
        let shape = Shape::galley(Pos2::ZERO, layout, Color::WHITE);
        for prim in ctx.tessellate(
            vec![ClippedShape {
                clip_rect: Rect::EVERYTHING,
                shape,
            }],
            ctx.pixels_per_point(),
        ) {
            if let Primitive::Mesh(mut mesh) = prim.primitive {
                for v in &mut mesh.vertices {
                    v.pos = map(v.pos)
                }
                self.p.add(mesh);
            }
        }
    }
    fn label(&self, u: f32, v: f32, s: &str, rel: f32) {
        let galley = self
            .p
            .layout_no_wrap(s.to_owned(), chrome::bold(600. * rel), Color::WHITE);
        let size = galley.size();
        let sx = 0.88 / size.x.max(420.);
        self.text(galley, |p| {
            self.at(
                u + (p.x - size.x * 0.5) * sx,
                v + (p.y - size.y * 0.5) / 600.,
            )
        });
    }
    fn spine(&self, title: &str, side: bool) {
        let galley = self.p.layout_no_wrap(
            title.chars().take(80).collect(),
            chrome::bold(15.),
            Color::WHITE,
        );
        let size = galley.size();
        self.text(galley, |p| {
            self.at(
                if side {
                    0.5 + (p.y - size.y * 0.5) / 50.
                } else {
                    0.023 + (p.y - size.y * 0.5) / 410.
                },
                0.5 - (p.x - size.x * 0.5) / size.x.max(544.) * 0.94,
            )
        });
    }
    fn synopsis(&self, s: &str) {
        let mut job = egui::text::LayoutJob::simple(
            s.chars().take(500).collect(),
            egui::FontId::proportional(15.),
            Color::WHITE,
            376.,
        );
        job.wrap.max_rows = 9;
        let galley = self.p.layout_job(job);
        self.text(galley, |p| self.at(0.064 + p.x / 436., 0.59 + p.y / 600.));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shell_covers_front_sides_back_without_degenerate_faces() {
        for tape in [false, true] {
            let regular = Body::get(tape, false);
            let collector = Body::get(tape, true);
            assert!(collector.z > regular.z);
            assert!(std::ptr::eq(collector, Body::get(tape, true)));
            for yaw in [0., 34., 90., 180., 270.] {
                let mesh = collector.mesh(Pose { yaw, pitch: -9. }, Pos2::ZERO, 180.);
                assert!(mesh.is_valid() && !mesh.indices.is_empty());
                for tri in mesh.indices.chunks_exact(3) {
                    let pos = |n: usize| mesh.vertices[tri[n] as usize].pos;
                    let a = pos(1) - pos(0);
                    let b = pos(2) - pos(0);
                    assert!(a.x * b.y < a.y * b.x);
                }
            }
        }
    }
    #[test]
    fn mac_sheet_matches_original_case_frame_at_both_pixel_densities() {
        for scale in [1., 2.] {
            let frame = area(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.) * scale));
            assert!((frame.min.to_vec2() / scale - vec2(754.5, 28.5)).length() < 0.01);
            assert!((frame.size() / scale - vec2(448.5, 629.)).length() < 0.01);
        }
    }

    #[test]
    fn year_boundary() {
        for y in [
            "1895",
            "1984",
            "1999",
            "1999-12-31",
            "23/04/1999",
            "1994–2004",
        ] {
            assert!(vhs(y))
        }
        for y in [
            "2000",
            "2000-01-01",
            "2011",
            "2026",
            "2100",
            "",
            "0",
            "Inconnue",
            "19999",
        ] {
            assert!(!vhs(y))
        }
    }
    #[test]
    fn pad_rotation() {
        let mut r = Inspector::default();
        for (x, yaw) in [(10., 13.5), (20., 40.5), (40., 94.5)] {
            r.delta(vec2(x, 0.));
            assert_eq!(r.pose.yaw, yaw)
        }
        r.finish(false);
        assert_eq!(r.settle.unwrap().yaw, 180.);
        for (x, expected) in [(-75., 0.), (75., 360.), (15., 180.), (45., 360.)] {
            r.pose = Pose {
                yaw: 180.,
                pitch: 0.,
            };
            r.begin();
            r.delta(vec2(x, 0.));
            r.finish(true);
            assert_eq!(r.settle.unwrap().yaw, expected);
        }
    }
    #[test]
    fn tilt_and_invalid_motion() {
        let mut r = Inspector::default();
        r.delta(vec2(f32::NAN, f32::INFINITY));
        assert_eq!(r.pose, Pose::default());
        r.delta(vec2(0., 500.));
        r.finish(false);
        assert_eq!(r.pose.pitch, 75.);
        assert!(r.settle.is_none());
        r.delta(vec2(0., -1000.));
        assert_eq!(r.pose.pitch, -75.);
    }
    #[test]
    fn orientation() {
        for yaw in [0., 180., 360.] {
            let pose = Pose { yaw, pitch: 0. };
            let q = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
                .map(|(x, y)| pose.project(x, y, 0.11, 0.11).to_pos2());
            assert_eq!(visible(&q), yaw != 180.);
        }
    }
}
