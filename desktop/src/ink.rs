//! Contrast is decided immediately before drawing each run, after the video,
//! artwork, blur, tint and selection. No framebuffer readback to the CPU.
use super::*;
use eframe::{
    egui_glow::CallbackFn,
    glow::{self, HasContext},
};
use egui::{
    epaint::{Mesh, Tessellator},
    Rect, Shape, TextureId,
};
use std::{collections::HashMap, sync::Arc};

const VERTEX: &str = r#"
in vec4 xyuv;
in vec4 bounds;
in float opacity;
uniform sampler2D scene;
uniform vec4 viewport;
uniform float scale;
out vec2 uv;
flat out vec3 ink;
float luminance(vec2 pos){
    vec2 sampleAt=clamp(pos,vec2(.5),viewport.zw-.5);
    vec3 srgb=textureLod(scene,vec2(sampleAt.x,viewport.w-sampleAt.y)/vec2(textureSize(scene,0)),0.).rgb;
    vec3 linear=mix(srgb/12.92,pow((srgb+.055)/1.055,vec3(2.4)),greaterThan(srgb,vec3(.04045)));
    return dot(linear,vec3(.2126,.7152,.0722));
}
void main() {
    vec2 center=bounds.xy*scale-viewport.xy;
    vec2 d=max(bounds.zw*.26*scale,vec2(.5));
    float a=luminance(center), b=luminance(center-d), c=luminance(center+d);
    float e=luminance(center+vec2(d.x,-d.y)), f=luminance(center+vec2(-d.x,d.y));
    float low=min(a,min(min(b,c),min(e,f))), high=max(a,max(max(b,c),max(e,f)));

    // On a split background choose ink for the majority, outline for the rest.
    const float mid=.179128785;
    bool light=int(a<mid)+int(b<mid)+int(c<mid)+int(e<mid)+int(f<mid)>=3;
    float split=light?smoothstep(.15,.26,high):1.-smoothstep(.085,.18,low);
    ink=vec3(light?1.:0.,opacity,split);
    uv=xyuv.zw;
    vec2 p=(xyuv.xy*scale-viewport.xy)/viewport.zw;
    gl_Position=vec4(p.x*2.-1.,1.-p.y*2.,0.,1.);
}
"#;
const FRAGMENT: &str = r#"
uniform sampler2D maskTex;
in vec2 uv;
flat in vec3 ink;
out vec4 frag;
void main(){
    float coverage=texture(maskTex,uv).a;
    float edge=0.;
    if(ink.z>.001 && coverage<.99){
        vec2 d=.92/vec2(textureSize(maskTex,0));
        float a=texture(maskTex,uv+d).a, b=texture(maskTex,uv-d).a;
        float c=texture(maskTex,uv+vec2(d.x,-d.y)).a, e=texture(maskTex,uv+vec2(-d.x,d.y)).a;
        edge=max(max(a,b),max(c,e))*ink.z*(1.-coverage)*.9;
    }
    frag=vec4(vec3(ink.x*coverage+(1.-ink.x)*edge),coverage+edge)*ink.y;
}
"#;

type Spans = HashMap<TextureId, Arc<[f32]>>;
fn span_id() -> egui::Id {
    egui::Id::new("core-text-spans")
}
#[cfg(all(target_os = "macos", not(test)))]
pub fn register(ctx: &Context, id: TextureId, spans: Arc<[f32]>) {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Spans>(span_id())
            .insert(id, spans);
    });
}

#[derive(Clone, Copy)]
pub struct Ink {
    program: glow::Program,
    vao: glow::VertexArray,
    buffer: glow::Buffer,
    scene: glow::Texture,
    viewport: glow::UniformLocation,
    scale: glow::UniformLocation,
}

impl Ink {
    pub fn install(ctx: &Context, gl: &glow::Context) -> Option<Self> {
        let program = liquid::program(gl, VERTEX, FRAGMENT)?;
        // All resource creation, paint callbacks and destruction run on the
        // main GL context. The same small scratch texture is reused each frame.
        let ink = unsafe {
            let vao = gl.create_vertex_array().ok()?;
            let buffer = gl.create_buffer().ok()?;
            let scene = gl.create_texture().ok()?;
            let viewport = gl.get_uniform_location(program, "viewport")?;
            let scale = gl.get_uniform_location(program, "scale")?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            for (name, width, offset) in [("xyuv", 4, 0), ("bounds", 4, 16), ("opacity", 1, 32)] {
                let location = gl.get_attrib_location(program, name)?;
                gl.vertex_attrib_pointer_f32(location, width, glow::FLOAT, false, 36, offset);
                gl.enable_vertex_attrib_array(location);
            }
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            gl.use_program(Some(program));
            gl.uniform_1_i32(gl.get_uniform_location(program, "maskTex").as_ref(), 0);
            gl.uniform_1_i32(gl.get_uniform_location(program, "scene").as_ref(), 1);
            gl.use_program(None);
            gl.bind_texture(glow::TEXTURE_2D, Some(scene));
            for name in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, name, glow::LINEAR as i32);
            }
            gl.bind_texture(glow::TEXTURE_2D, None);
            Self {
                program,
                vao,
                buffer,
                scene,
                viewport,
                scale,
            }
        };
        let capacity = Arc::new(std::sync::Mutex::new([0, 0]));
        ctx.on_end_pass(
            "adaptive-ink",
            Arc::new(move |ctx| {
                let spans = ctx
                    .data_mut(|d| d.remove_temp::<Spans>(span_id()))
                    .unwrap_or_default();
                let scale = ctx.pixels_per_point();
                let size = ctx.fonts(|f| f.font_image_size());
                let mut tess =
                    Tessellator::new(scale, ctx.tessellation_options(|o| *o), size, Vec::new());
                let mut layers = ctx.memory(|m| m.layer_ids().collect::<Vec<_>>());
                let base = egui::LayerId::background();
                if !layers.contains(&base) {
                    layers.push(base);
                }
                let screen = ctx.screen_rect();
                ctx.graphics_mut(|g| {
                    for layer in layers {
                        let Some(list) = g.get_mut(layer) else {
                            continue;
                        };
                        for i in 0..list.next_idx().0 {
                            list.mutate_shape(egui::layers::ShapeIdx(i), |s| {
                                let clip = screen.intersect(s.clip_rect);
                                if clip.is_positive() {
                                    ink.adapt(&mut s.shape, clip, &spans, &mut tess, &capacity);
                                }
                            });
                        }
                    }
                });
            }),
        );
        Some(ink)
    }
    pub fn destroy(self, gl: &glow::Context) {
        unsafe {
            gl.delete_buffer(self.buffer);
            gl.delete_vertex_array(self.vao);
            gl.delete_texture(self.scene);
            gl.delete_program(self.program);
        }
    }

    fn adapt(
        self,
        shape: &mut Shape,
        clip: Rect,
        spans: &Spans,
        tess: &mut Tessellator,
        capacity: &Arc<std::sync::Mutex<[i32; 2]>>,
    ) {
        let mut mesh = Mesh::default();
        let mut decoration = None;
        match shape {
            Shape::Vec(group) => {
                for s in group {
                    self.adapt(s, clip, spans, tess, capacity);
                }
                return;
            }
            Shape::Text(text) => {
                tess.set_clip_rect(clip);
                tess.tessellate_text(text, &mut mesh);
                // Paint the selection patch first so its colour participates in
                // the measurement. Font atlas (0,0) is reserved for solid ink.
                if !text.underline.is_empty()
                    || text.galley.rows.iter().any(|r| {
                        r.visuals.glyph_vertex_range.len() != r.visuals.mesh.vertices.len()
                    })
                {
                    let mut base = std::mem::take(&mut mesh);
                    let solid = |v: &egui::epaint::Vertex| v.uv == egui::epaint::WHITE_UV;
                    mesh.vertices
                        .extend(base.vertices.iter().copied().filter(|v| !solid(v)));
                    base.indices.retain(|&i| solid(&base.vertices[i as usize]));
                    if base.indices.len() % 3 != 0 {
                        return;
                    }
                    decoration = Some(Shape::mesh(base));
                }
            }
            Shape::Mesh(run) if run.vertices.len() == 4 => {
                let Some(edges) = spans.get(&run.texture_id) else {
                    return;
                };
                let r = run.calc_bounds();
                if !clip.intersects(r) {
                    return;
                }
                mesh.texture_id = run.texture_id;
                for pair in edges.windows(2) {
                    let [a, b] = [pair[0], pair[1]];
                    let mut cell = r;
                    cell.min.x = r.left() + a * r.width();
                    cell.max.x = r.left() + b * r.width();
                    mesh.add_rect_with_uv(
                        cell,
                        Rect::from_min_max(egui::pos2(a, 0.), egui::pos2(b, 1.)),
                        run.vertices[0].color,
                    );
                }
            }
            _ => return,
        }
        let rect = mesh.calc_bounds().expand(1.).intersect(clip);
        if !rect.is_positive() || mesh.vertices.len() % 4 != 0 {
            return;
        }
        let id = mesh.texture_id;
        let mut vertices = Vec::with_capacity(mesh.indices.len());
        for v in mesh.vertices.chunks_exact(4) {
            let mut bounds = Rect::from_two_pos(v[0].pos, v[3].pos);
            bounds.extend_with(v[1].pos);
            bounds.extend_with(v[2].pos);
            if !bounds.intersects(clip) {
                continue;
            }
            let a = v[0].color.a();
            if a == 0 {
                continue;
            }
            let opacity = (f32::from(a) / 110.).min(1.);
            let c = bounds.center();
            for i in [0, 1, 2, 2, 1, 3] {
                let w = v[i];
                vertices.push([
                    w.pos.x,
                    w.pos.y,
                    w.uv.x,
                    w.uv.y,
                    c.x,
                    c.y,
                    bounds.width(),
                    bounds.height(),
                    opacity,
                ]);
            }
        }
        if vertices.is_empty() {
            return;
        }
        let capacity = capacity.clone();
        *shape = Shape::Callback(egui::PaintCallback {
            rect,
            callback: Arc::new(CallbackFn::new(move |info, p| {
                let Some(mask) = p.texture(id) else { return };
                let gl = p.gl();
                let v = info.viewport_in_pixels();
                let (w, h) = (v.width_px, v.height_px);
                if w <= 0 || h <= 0 {
                    return;
                }
                // The viewport and scissor already exclude neighbouring cards.
                unsafe {
                    let tex = glow::TEXTURE_2D;
                    gl.active_texture(glow::TEXTURE1);
                    gl.bind_texture(tex, Some(self.scene));
                    let mut cap = capacity.lock().unwrap_or_else(|e| e.into_inner());
                    if cap[0] < w || cap[1] < h {
                        cap[0] = w.max(cap[0]);
                        cap[1] = h.max(cap[1]);
                        gl.tex_image_2d(
                            tex,
                            0,
                            glow::RGBA8 as i32,
                            cap[0],
                            cap[1],
                            0,
                            glow::RGBA,
                            glow::UNSIGNED_BYTE,
                            glow::PixelUnpackData::Slice(None),
                        );
                    }
                    gl.copy_tex_sub_image_2d(tex, 0, 0, 0, v.left_px, v.from_bottom_px, w, h);
                    gl.active_texture(glow::TEXTURE0);
                    gl.bind_texture(tex, Some(mask));
                    gl.bind_vertex_array(Some(self.vao));
                    gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
                    gl.buffer_data_u8_slice(
                        glow::ARRAY_BUFFER,
                        bytemuck::cast_slice(&vertices),
                        glow::STREAM_DRAW,
                    );
                    gl.use_program(Some(self.program));
                    gl.uniform_4_f32(
                        Some(&self.viewport),
                        v.left_px as f32,
                        v.top_px as f32,
                        w as f32,
                        h as f32,
                    );
                    gl.uniform_1_f32(Some(&self.scale), info.pixels_per_point);
                    gl.draw_arrays(glow::TRIANGLES, 0, vertices.len() as i32);
                    gl.bind_vertex_array(None);
                    gl.bind_buffer(glow::ARRAY_BUFFER, None);
                    gl.bind_texture(tex, None);
                    gl.active_texture(glow::TEXTURE1);
                    gl.bind_texture(tex, None);
                    gl.active_texture(glow::TEXTURE0);
                }
            })),
        });
        if let Some(base) = decoration {
            *shape = Shape::Vec(vec![base, std::mem::replace(shape, Shape::Noop)]);
        }
    }
}

/// Reproducible GPU check. Every row uses the real font renderer. The last
/// one has a selection-style patch, and one word crossing the colour boundary.
pub(super) fn chart(ctx: &Context, spectrum: bool) {
    let p = ctx.layer_painter(egui::LayerId::background());
    let screen = ctx.screen_rect();
    if spectrum {
        let cell = screen.size() / egui::vec2(24., 12.);
        for col in 0..24 {
            for row in 0..12 {
                let v = (row as f32 + 1.) / 8.;
                let bg = egui::ecolor::Hsva::new(
                    col as f32 / 24.,
                    if row < 8 { 1. } else { (12 - row) as f32 / 5. },
                    v.min(1.),
                    1.,
                );
                let rect = Rect::from_min_size(
                    screen.min + cell * egui::vec2(col as f32, row as f32),
                    cell,
                );
                p.rect_filled(rect, 0., Color::from(bg));
                p.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "H",
                    chrome::bold(cell.min_elem() * 0.72),
                    Color::WHITE,
                );
            }
        }
        return;
    }
    let w = screen.width() / 16.;
    for n in 0..16 {
        let gray = Color::from_gray(17 * n);
        let x = screen.left() + w * n as f32;
        let r = Rect::from_min_size(egui::pos2(x, screen.top()), egui::vec2(w, screen.height()));
        p.rect_filled(r, 0., gray);
        let at = |y| egui::pos2(r.center().x, screen.height() * y);
        let size = w * 0.68;
        p.text(
            at(0.20),
            egui::Align2::CENTER_CENTER,
            "H",
            chrome::bold(size),
            Color::WHITE,
        );
        type_line::Line {
            size,
            weight: 0.4,
            tracking: 0.,
        }
        .paint(
            &p,
            at(0.43),
            egui::Align2::CENTER_CENTER,
            "H",
            Color::BLACK,
            w,
        );
        let mut job =
            egui::text::LayoutJob::simple_singleline("H".into(), chrome::bold(size), MUTED);
        job.sections[0].format.background = gray;
        let galley = p.layout_job(job);
        let pos = at(0.65) - galley.size() * 0.5;
        p.galley(pos, galley, Color::WHITE);
    }
    p.text(
        egui::pos2(screen.center().x, screen.height() * 0.86),
        egui::Align2::CENTER_CENTER,
        "Vibe Player",
        chrome::bold(w * 1.3),
        Color::WHITE,
    );
}

/// Check actual framebuffer pixels, including selection and Core Text. Ignore
/// the antialiased edge by taking a percentile inside the ink of each H.
pub(super) fn check_chart(
    image: &egui::ColorImage,
    spectrum: bool,
) -> Result<(usize, f32), String> {
    let [width, height] = image.size;
    let linear = |x: u8| {
        let c = f32::from(x) / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let mut lowest = f32::MAX;
    let (cols, rows) = if spectrum { (24, 12) } else { (16, 3) };
    let delta = if spectrum {
        (width / cols).min(height / rows) * 35 / 100
    } else {
        (width / 44).min(height / 12)
    };
    for row in 0..rows {
        let y = if spectrum {
            (row * 2 + 1) * height / (2 * rows)
        } else {
            (height as f32 * [0.20, 0.43, 0.65][row]) as usize
        };
        for col in 0..cols {
            let x = (col * 2 + 1) * width / (2 * cols);
            let bg = image[(
                x,
                if spectrum {
                    row * height / rows + 2
                } else {
                    height / 20
                },
            )];
            let l = linear(bg.r()) * 0.2126 + linear(bg.g()) * 0.7152 + linear(bg.b()) * 0.0722;
            let expected = if l < 0.17912878 {
                Color::WHITE
            } else {
                Color::BLACK
            };
            let mut opaque = 0;
            for y in y - delta..y + delta {
                for x in x - delta..x + delta {
                    opaque += usize::from(image[(x, y)] == expected);
                }
            }
            if opaque < (delta * delta / 6).max(1) {
                return Err(format!("Encre absente ou inversée, rangée {row} colonne {col}, fond {bg:?}, attendu {expected:?}"));
            }
            let ratio = if expected == Color::WHITE {
                1.05 / (l + 0.05)
            } else {
                (l + 0.05) / 0.05
            };
            if ratio < 4.5 {
                return Err(format!("Contraste insuffisant, rapport {ratio}"));
            }
            lowest = lowest.min(ratio);
        }
    }
    Ok((cols * rows, lowest))
}
