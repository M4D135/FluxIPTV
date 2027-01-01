//! Les appels Android de dessin restent sur le looper de l'activité.
//! Deux bitmaps alternés et une seule fenêtre JNI locale par rafraîchissement.
use super::*;
use crate::video_vibe::{self, PictureBuffer};

use vibe_lib::{MediaSource, Origin, Source};

struct Grant {
    // Conserve l'autorisation Android tant qu'une piste peut ouvrir son fichier.
    _owner: vlc::Document,
    path: PathBuf,
}
impl Origin for Grant {
    fn extension(&self) -> Option<&str> {
        None
    }
    fn open(&self) -> vibe_lib::Result<Box<dyn MediaSource>> {
        let file = std::fs::File::open(&self.path)?;
        if !file.metadata()?.is_file() {
            return Err(std::io::Error::other("Document non repositionnable").into());
        }
        Ok(Box::new(file))
    }
}
pub(super) fn document(env: &mut JNIEnv, d: vlc::Document) -> Result<Source> {
    let fd = d.raw_number(env)?;
    if fd < 0 {
        return Err(jni::errors::Error::NullPtr("document"));
    }
    Ok(Source::File(std::sync::Arc::new(Grant {
        _owner: d,
        path: format!("/proc/self/fd/{fd}").into(),
    })))
}
pub(super) fn source(url: &str) -> Option<Source> {
    if local(url) {
        let data: &'static [u8] = match url.rsplit('/').next()? {
            "cinema" => include_bytes!("../../res/raw/cinema.mp4"),
            "series" => include_bytes!("../../res/raw/series.mp4"),
            _ => return None,
        };
        return Some(video_vibe::clip(data));
    }
    video_vibe::movie(url)
}
struct Surface {
    width: i32,
    height: i32,
    bitmap: [GlobalRef; 2],
}
impl Surface {
    fn new(env: &mut JNIEnv, width: i32, height: i32) -> Result<Self> {
        let config = env
            .get_static_field(
                "android/graphics/Bitmap$Config",
                "ARGB_8888",
                "Landroid/graphics/Bitmap$Config;",
            )?
            .l()?;
        let mut bitmap = || {
            let obj = env
                .call_static_method(
                    "android/graphics/Bitmap",
                    "createBitmap",
                    "(IILandroid/graphics/Bitmap$Config;)Landroid/graphics/Bitmap;",
                    &[width.into(), height.into(), (&config).into()],
                )?
                .l()?;
            if env.call_method(&obj, "getRowBytes", "()I", &[])?.i()? != width * 4
                || env.call_method(&obj, "getByteCount", "()I", &[])?.i()? != width * height * 4
            {
                return Err(jni::errors::Error::NullPtr("stride ARGB_8888"));
            }
            env.new_global_ref(obj)
        };
        Ok(Self {
            width,
            height,
            bitmap: [bitmap()?, bitmap()?],
        })
    }
    fn show(&mut self, env: &mut JNIEnv, view: &JObject, buffer: &mut PictureBuffer) -> Result<()> {
        let image = &self.bitmap[0];
        let bytes: &mut [u8] = bytemuck::cast_slice_mut(&mut buffer.pixels);
        if bytes.is_empty() || bytes.len() != (self.width * self.height * 4) as usize {
            return Err(jni::errors::Error::NullPtr("tampon RGBA"));
        }
        {
            // SAFETY: mémoire RGBA de taille vérifiée, exclusivement empruntée
            // ici. Bitmap.copyPixelsFromBuffer copie immédiatement sans retenir
            // la vue. AutoLocal détruit la référence JNI avant toute réutilisation
            // du Vec, y compris si la copie lève une exception Java.
            let local = unsafe { env.new_direct_byte_buffer(bytes.as_mut_ptr(), bytes.len())? };
            let src = env.auto_local(local);
            env.call_method(
                image,
                "copyPixelsFromBuffer",
                "(Ljava/nio/Buffer;)V",
                &[jni::objects::JValue::Object(src.as_ref())],
            )?;
        }
        env.call_method(
            view,
            "setImageBitmap",
            "(Landroid/graphics/Bitmap;)V",
            &[image.into()],
        )?;
        self.bitmap.swap(0, 1);
        Ok(())
    }
}
pub(super) struct Screen {
    pub engine: vibe_lib::Player,
    frame: PictureBuffer,
    surface: Option<Surface>,
    manager: GlobalRef,
    focus: GlobalRef,
    pub next_hud: Instant,
}
fn volume(member: &crate::house::Member) -> f32 {
    if member.settings.muted {
        0.
    } else {
        (member.library.volume as f32 / 100.).min(1.)
    }
}
impl Screen {
    pub fn format(&self) -> String {
        self.frame.format(&self.engine)
    }
    pub fn settings(&self, member: &crate::house::Member) {
        self.engine.sound(volume(member), member.library.delay_ms);
    }
    pub fn open(
        env: &mut JNIEnv,
        view: &View,
        source: Source,
        position: i32,
        member: &crate::house::Member,
    ) -> Result<Self> {
        vibe_lib::install_android_vm(env.get_java_vm()?);
        let manager = vlc::audio(env, &view.activity)?;
        let focus = vlc::request_focus(env, &manager)?;
        let settings = vibe_lib::Settings {
            start: position.max(0) as u64,
            volume: volume(member),
            delay: member.library.delay_ms,
            ..Default::default()
        };
        let Ok(engine) = vibe_lib::Player::open(source, settings, || {}) else {
            abandon(env, &manager, &focus);
            return Err(jni::errors::Error::NullPtr("Vibe Lib"));
        };
        Ok(Self {
            engine,
            next_hud: Instant::now(),
            frame: Default::default(),
            surface: None,
            manager,
            focus,
        })
    }
    pub fn draw(&mut self, env: &mut JNIEnv, view: &JObject) -> Result<()> {
        let changed = self
            .frame
            .next(&self.engine)
            .map_err(|_| jni::errors::Error::NullPtr("image"))?;
        if !changed {
            return Ok(());
        }
        let (width, height) = (self.frame.width as i32, self.frame.height as i32);
        env.with_local_frame(16, |env| {
            if self
                .surface
                .as_ref()
                .is_none_or(|s| (s.width, s.height) != (width, height))
            {
                self.surface = Some(Surface::new(env, width, height)?);
                int(env, view, "setVisibility", 0)?;
            }
            self.surface
                .as_mut()
                .unwrap()
                .show(env, view, &mut self.frame)
        })
    }
    pub fn close(self, env: &mut JNIEnv, view: &JObject) {
        self.engine.stop();
        abandon(env, &self.manager, &self.focus);
        if env
            .call_method(
                view,
                "setImageDrawable",
                "(Landroid/graphics/drawable/Drawable;)V",
                &[(&JObject::null()).into()],
            )
            .is_err()
        {
            let _ = env.exception_clear();
        }
    }
}
fn abandon(env: &mut JNIEnv, a: &JObject, f: &JObject) {
    if env
        .call_method(
            a,
            "abandonAudioFocusRequest",
            "(Landroid/media/AudioFocusRequest;)I",
            &[f.into()],
        )
        .is_err()
    {
        let _ = env.exception_clear();
    }
}
