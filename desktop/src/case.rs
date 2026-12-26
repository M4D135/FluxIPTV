//! Physical sleeve proportions and touchpad gestures follow the Swift case inspector.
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
        let tape = vhs(print.release);
        let x = if tape { 0.93 } else { 1.07 };
        let z = if tape { 0.22 } else { 0.11 };
        let y = 1.5;
        let half = area.height().min(area.width() * y / x) * 0.5;
        let scale = half / y;
        let centre = area.center();
        let projected = |a, b, c| centre + self.pose.project(a, b, c, z) * scale;
        let quad = |a, b, c, d| {
            [
                projected(a, -y, c),
                projected(b, -y, d),
                projected(b, y, d),
                projected(a, y, c),
            ]
        };
        let front = quad(-x, x, z, z);
        let back = quad(x, -x, -z, -z);
        let faces = [
            quad(-x, -x, -z, z),
            quad(x, x, z, -z),
            [back[1], back[0], front[1], front[0]],
            [front[3], front[2], back[3], back[2]],
        ];
        for (i, q) in faces.iter().enumerate() {
            if visible(q) {
                let shade = [56, 29, 77, 18][i];
                p.add(Shape::convex_polygon(
                    q.to_vec(),
                    Color::from_gray(shade),
                    Stroke::new(0.9, Color::from_gray(97)),
                ));
                if i < 2 {
                    let band = Surface { q: *q, p };
                    band.label(0.5, 0.08, if tape { "VHS" } else { "DVD" }, 0.038);
                    for v in [0.86, 0.87, 0.88, 0.89, 0.90] {
                        band.rect(0.12, v, 0.88, v + 0.004, Color::from_gray(135));
                    }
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
                    face.photo(id, size, 0.073, 0.012, 0.99, 0.988)
                } else {
                    face.label(
                        0.52,
                        0.5,
                        &print.title.chars().take(28).collect::<String>(),
                        0.047,
                    );
                }
                face.spine(print.title);
            }
        }
    }
}

fn area(r: Rect) -> Rect {
    Rect::from_min_size(
        r.min + vec2(r.width() * 0.524, r.height() * 0.032),
        vec2(r.width() * 0.3114, r.height() * 0.698),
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
    fn spine(&self, title: &str) {
        let galley = self.p.layout_no_wrap(
            title.chars().take(80).collect(),
            chrome::bold(15.),
            Color::WHITE,
        );
        let size = galley.size();
        self.text(galley, |p| {
            self.at(
                0.038 + (p.y - size.y * 0.5) / 430.,
                0.5 - (p.x - size.x * 0.5) / size.x.max(600.) * 0.94,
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
