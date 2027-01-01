//! Sample the backdrop behind a glass surface before painting its content.
//! All sampling stays on the GPU. The material moves with the background
//! even over live video, art, or a changing wallpaper.
use super::*;
use eframe::{
    egui_glow::CallbackFn,
    glow::{self, HasContext},
};
use egui::{Painter, Rect};
use std::sync::Arc;

const VERTEX: &str = r#"
out vec2 uv;
void main(){
    uv = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
    gl_Position = vec4(uv*2.0-1.0,0.0,1.0);
}"#;
const FRAGMENT: &str = r#"
in vec2 uv;
out vec4 frag;
uniform sampler2D scene;
uniform float corner;
// Offset from the bottom-left of the full surface to the visible crop.
uniform vec4 crop;
void main(){
    vec2 size=vec2(textureSize(scene,0));
    vec2 halfSize=0.5*crop.zw;
    float small=min(halfSize.x,halfSize.y);
    float radius=min(corner,small);
    vec2 p=uv*size+crop.xy-halfSize;
    vec2 q=abs(p)-(halfSize-radius);
    vec2 outer=max(q,vec2(0.0));
    float inner=radius-length(outer)-min(max(q.x,q.y),0.0);
    if(inner < -0.5) discard;
    vec2 normal=sign(p)*(length(outer)>0.0? normalize(outer):
                         (q.x>q.y?vec2(1,0):vec2(0,1)));
    // A broad, soft centre and a sharper curved lip. As the lip turns,
    // compress and refract the picture underneath towards its centre.
    float band=clamp(small*0.28,2.0,max(2.0,radius*0.75));
    float edge=1.0-smoothstep(0.0,band,inner);
    vec2 source=uv-(normal*edge*edge*band*0.65+p*0.018)/size;
    vec2 d=vec2(clamp(small*0.053,1.0,8.0))/size;
    float lod=clamp(log2(small*0.095),0.0,4.0);
    vec3 col=textureLod(scene,source,lod).rgb*0.40;
    col+=(textureLod(scene,source+d,lod).rgb+textureLod(scene,source-d,lod).rgb+
          textureLod(scene,source+vec2(-d.x,d.y),lod).rgb+
          textureLod(scene,source+vec2(d.x,-d.y),lod).rgb)*0.15;
    col=mix(col,textureLod(scene,source,0.65).rgb,edge*0.65);
    float light=dot(col,vec3(0.213,0.715,0.072));
    col=mix(vec3(light),col,1.24);
    // Keep dark artwork visible, even along the centre of a wide Dock.
    col=mix(col,vec3(0.12,0.134,0.16),0.14+0.35*light);
    col+=vec3(0.011,0.012,0.015)*(0.5+p.y/crop.w+edge);
    float glint=abs(dot(normal,vec2(-0.45,0.893)));
    col+=vec3(0.13+0.17*glint)*(1.0-smoothstep(0.0,1.65,inner));
    col*=1.0-0.16*exp(-abs(inner-2.5));
    float a=smoothstep(-0.5,0.5,inner);
    frag=vec4(clamp(col,0.0,1.0)*a,a);
}"#;

pub struct Glass {
    program: glow::Program,
    vao: glow::VertexArray,
    backdrop: glow::Texture,
}
impl Glass {
    pub fn new(gl: &glow::Context) -> Option<Self> {
        // Resources are owned by one main window. An older GL implementation
        // can still draw the translucent material via the normal egui path.
        unsafe {
            let program = program(gl, VERTEX, FRAGMENT)?;
            let Ok(vao) = gl.create_vertex_array() else {
                gl.delete_program(program);
                return None;
            };
            let Ok(backdrop) = gl.create_texture() else {
                gl.delete_program(program);
                gl.delete_vertex_array(vao);
                return None;
            };
            Some(Self {
                program,
                vao,
                backdrop,
            })
        }
    }
    pub fn destroy(self, gl: &glow::Context) {
        unsafe {
            gl.delete_texture(self.backdrop);
            gl.delete_vertex_array(self.vao);
            gl.delete_program(self.program);
        }
    }
    pub fn plate(surface: Option<&Self>, p: &Painter, r: Rect, radius: f32) {
        let Some(&Self {
            program,
            vao,
            backdrop,
        }) = surface
        else {
            chrome::tile_gradient(
                p,
                r,
                radius as u8,
                Some((
                    Color::from_rgba_unmultiplied(34, 39, 48, 86),
                    Color::from_rgba_unmultiplied(27, 31, 39, 96),
                )),
                (Color::from_white_alpha(83), Color::from_white_alpha(52)),
            );
            return;
        };
        p.add(Self::surface_shape(program, vao, backdrop, r, radius));
    }

    // Reserve a position in the paint list first. A card's final height depends
    // on wrapping, language and the selected action (e.g. confirm removal).
    pub(super) fn behind(&self, p: &Painter, slot: egui::layers::ShapeIdx, r: Rect, radius: f32) {
        if p.is_visible() && p.clip_rect().intersects(r) && p.ctx().screen_rect().intersects(r) {
            p.set(
                slot,
                Self::surface_shape(self.program, self.vao, self.backdrop, r, radius),
            );
        }
    }

    fn surface_shape(
        program: glow::Program,
        vao: glow::VertexArray,
        backdrop: glow::Texture,
        r: Rect,
        radius: f32,
    ) -> egui::Shape {
        // egui sets the callback viewport and scissor and restores its own
        // pipeline afterwards. No GL calls are issued on worker threads.
        egui::Shape::Callback(egui::PaintCallback {
            rect: r,
            callback: Arc::new(CallbackFn::new(move |info, painter| {
                let gl = painter.gl();
                let vp = info.viewport_in_pixels();
                let (w, h) = (vp.width_px, vp.height_px);
                if w <= 0 || h <= 0 {
                    return;
                }
                unsafe {
                    gl.active_texture(glow::TEXTURE0);
                    let tex = glow::TEXTURE_2D;
                    gl.bind_texture(tex, Some(backdrop));
                    for param in [glow::TEXTURE_WRAP_S, glow::TEXTURE_WRAP_T] {
                        gl.tex_parameter_i32(tex, param, glow::CLAMP_TO_EDGE as i32);
                    }
                    gl.tex_parameter_i32(
                        tex,
                        glow::TEXTURE_MIN_FILTER,
                        glow::LINEAR_MIPMAP_LINEAR as i32,
                    );
                    gl.tex_parameter_i32(tex, glow::TEXTURE_MAX_LEVEL, 4);
                    gl.copy_tex_image_2d(
                        tex,
                        0,
                        glow::RGBA,
                        vp.left_px,
                        vp.from_bottom_px,
                        w,
                        h,
                        0,
                    );
                    gl.generate_mipmap(tex);
                    gl.bind_vertex_array(Some(vao));
                    gl.use_program(Some(program));
                    gl.uniform_1_f32(
                        gl.get_uniform_location(program, "corner").as_ref(),
                        radius * info.pixels_per_point,
                    );
                    // egui clips the callback viewport to the framebuffer.
                    // Preserve the actual corners when a settings card scrolls
                    // past the window instead of rounding its clipped edge.
                    let scale = info.pixels_per_point;
                    let min = (r.min.to_vec2() * scale).round();
                    let max = (r.max.to_vec2() * scale).round();
                    gl.uniform_4_f32(
                        gl.get_uniform_location(program, "crop").as_ref(),
                        vp.left_px as f32 - min.x,
                        max.y - (vp.top_px + h) as f32,
                        max.x - min.x,
                        max.y - min.y,
                    );
                    gl.draw_arrays(glow::TRIANGLES, 0, 3);
                    gl.bind_texture(tex, None);
                    gl.bind_vertex_array(None);
                }
            })),
        })
    }
}

pub fn program(gl: &glow::Context, vertex: &str, fragment: &str) -> Option<glow::Program> {
    unsafe {
        let prefix = if gl.version().is_embedded {
            "#version 300 es\nprecision highp float;\n"
        } else {
            "#version 150\n"
        };
        let program = gl.create_program().ok()?;
        for (kind, src) in [
            (glow::VERTEX_SHADER, vertex),
            (glow::FRAGMENT_SHADER, fragment),
        ] {
            let Ok(shader) = gl.create_shader(kind) else {
                gl.delete_program(program);
                return None;
            };
            gl.shader_source(shader, &format!("{prefix}{src}"));
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                eprintln!("Shader Vibe Player {}", gl.get_shader_info_log(shader));
                gl.delete_shader(shader);
                gl.delete_program(program);
                return None;
            }
            gl.attach_shader(program, shader);
            gl.delete_shader(shader);
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            gl.delete_program(program);
            return None;
        }
        Some(program)
    }
}
