//! Rust ownership for the VideoLAN Android decoder. No stream URL is logged.
//! View attachment happens on the UI looper. Native teardown may wait for a
//! socket, so release in order on an attached worker before opening a new URL.
use crate::{
    browse::{worker, Pending, Play},
    house::{Engine, Member},
};
use dock_core::Kind;
mod descriptor;
mod display;
use crate::network::relay::Relay;
use descriptor::Descriptor;
use dock_playback::Sample;
use jni::{
    errors::{Error, Result},
    objects::{GlobalRef, JClass, JIntArray, JObject, JObjectArray, JString},
    sys::{jint, jlong, jobject},
    JNIEnv, NativeMethod,
};
use std::sync::Arc;
use std::{fs, path::Path};

unsafe extern "system" fn description(
    mut env: JNIEnv,
    _: JClass,
    name: JString,
    long: JString,
) -> jobject {
    let call = || -> Result<jobject> {
        let d = env.alloc_object("org/videolan/libvlc/RendererDiscoverer$Description")?;
        env.set_field(&d, "name", "Ljava/lang/String;", (&name).into())?;
        env.set_field(&d, "longName", "Ljava/lang/String;", (&long).into())?;
        Ok(d.into_raw())
    };
    let mut call = call;
    call().unwrap_or(std::ptr::null_mut())
}
unsafe extern "system" fn renderer(
    mut env: JNIEnv,
    _: JClass,
    name: JString,
    ty: JString,
    icon: JString,
    flags: jint,
    id: jlong,
) -> jobject {
    env.new_object(
        "org/videolan/libvlc/RendererItem",
        "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;IJ)V",
        &[
            (&name).into(),
            (&ty).into(),
            (&icon).into(),
            flags.into(),
            id.into(),
        ],
    )
    .map(JObject::into_raw)
    .unwrap_or(std::ptr::null_mut())
}
fn class<'l>(env: &mut JNIEnv<'l>, context: &JObject, short: &str) -> Result<JClass<'l>> {
    load_class(env, context, &format!("org.videolan.libvlc.{short}"))
}
pub(crate) fn load_class<'l>(
    env: &mut JNIEnv<'l>,
    context: &JObject,
    key: &str,
) -> Result<JClass<'l>> {
    let loader = env
        .call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()?;
    let key = env.new_string(key)?;
    let class = env
        .call_method(
            loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[(&key).into()],
        )?
        .l()?;
    Ok(class.into())
}
fn register(env: &mut JNIEnv, ctx: &JObject) -> Result<()> {
    let c = class(env, ctx, "RendererDiscoverer")?;
    env.register_native_methods(c,&[
   NativeMethod{name:"createDescriptionFromNative".into(),sig:"(Ljava/lang/String;Ljava/lang/String;)Lorg/videolan/libvlc/RendererDiscoverer$Description;".into(),fn_ptr:description as *mut _},
   NativeMethod{name:"createItemFromNative".into(),sig:"(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;IJ)Lorg/videolan/libvlc/RendererItem;".into(),fn_ptr:renderer as *mut _}
 ])
}
fn string(env: &mut JNIEnv, s: JObject) -> Result<String> {
    if s.is_null() {
        return Ok(String::new());
    }
    let v = JString::from(s);
    let t = env.get_string(&v)?.into();
    Ok(t)
}
pub fn available(env: &mut JNIEnv, ctx: &JObject) -> Result<bool> {
    let app = env
        .call_method(
            ctx,
            "getApplicationInfo",
            "()Landroid/content/pm/ApplicationInfo;",
            &[],
        )?
        .l()?;
    let val = env
        .get_field(app, "nativeLibraryDir", "Ljava/lang/String;")?
        .l()?;
    let dir = string(env, val)?;
    Ok(["libvlc.so", "libvlcjni.so", "libc++_shared.so"]
        .iter()
        .all(|l| Path::new(&dir).join(l).is_file()))
}
pub fn distrust(dir: &Path) -> u8 {
    fs::read(dir.join("vlc-start.2"))
        .ok()
        .and_then(|b| b.first().copied())
        .unwrap_or_default()
}
pub fn risk(dir: &Path) {
    let _ = fs::write(dir.join("vlc-start.2"), [distrust(dir).saturating_add(1)]);
}
pub fn safe(dir: &Path) {
    let _ = fs::remove_file(dir.join("vlc-start.2"));
}
fn audio(env: &mut JNIEnv, ctx: &JObject) -> Result<GlobalRef> {
    let service = env.new_string("audio")?;
    let manager = env
        .call_method(
            ctx,
            "getSystemService",
            "(Ljava/lang/String;)Ljava/lang/Object;",
            &[(&service).into()],
        )?
        .l()?;
    if manager.is_null() {
        return Err(Error::NullPtr("audio"));
    }
    env.new_global_ref(manager)
}
fn digital(env: &mut JNIEnv, a: &JObject) -> Result<bool> {
    let devices = JObjectArray::from(
        env.call_method(
            a,
            "getDevices",
            "(I)[Landroid/media/AudioDeviceInfo;",
            &[2.into()],
        )?
        .l()?,
    );
    for i in 0..env.get_array_length(&devices)? {
        let row = env.get_object_array_element(&devices, i)?;
        let d = env.auto_local(row);
        let output = env.call_method(&d, "getType", "()I", &[])?.i()?;
        if matches!(output, 9 | 10 | 29) {
            let array = JIntArray::from(env.call_method(&d, "getEncodings", "()[I", &[])?.l()?);
            let mut codecs = vec![0; env.get_array_length(&array)? as usize];
            env.get_int_array_region(&array, 0, &mut codecs)?;
            if codecs.iter().any(|c| matches!(c, 5..=8 | 18 | 19)) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}
fn request_focus(env: &mut JNIEnv, manager: &JObject) -> Result<GlobalRef> {
    let builder = env.new_object(
        "android/media/AudioFocusRequest$Builder",
        "(I)V",
        &[1.into()],
    )?;
    let attrs = env.new_object("android/media/AudioAttributes$Builder", "()V", &[])?;
    for (method, n) in [("setUsage", 1), ("setContentType", 3)] {
        env.call_method(
            &attrs,
            method,
            "(I)Landroid/media/AudioAttributes$Builder;",
            &[n.into()],
        )?;
    }
    let attributes = env
        .call_method(attrs, "build", "()Landroid/media/AudioAttributes;", &[])?
        .l()?;
    env.call_method(
        &builder,
        "setAudioAttributes",
        "(Landroid/media/AudioAttributes;)Landroid/media/AudioFocusRequest$Builder;",
        &[(&attributes).into()],
    )?;
    let focus = env
        .call_method(builder, "build", "()Landroid/media/AudioFocusRequest;", &[])?
        .l()?;
    let accepted = env
        .call_method(
            manager,
            "requestAudioFocus",
            "(Landroid/media/AudioFocusRequest;)I",
            &[(&focus).into()],
        )?
        .i()?;
    if accepted != 1 {
        return Err(Error::NullPtr("audio focus"));
    }
    env.new_global_ref(focus)
}
pub struct Core(GlobalRef, pub bool);
impl Core {
    pub fn create(env: &mut JNIEnv, ctx: &JObject, spdif: bool) -> Result<Self> {
        register(env, ctx)?;
        let opts = env.new_object("java/util/ArrayList", "()V", &[])?;
        let mut args = vec![
            "--http-reconnect",
            "--android-display-chroma",
            "RV32",
            "--verbose=-1",
        ];
        let digital = if spdif {
            let a = audio(env, ctx)?;
            digital(env, &a)?
        } else {
            false
        };
        if digital {
            args.push("--spdif")
        }
        for arg in args {
            let text = env.new_string(arg)?;
            env.call_method(&opts, "add", "(Ljava/lang/Object;)Z", &[(&text).into()])?;
        }
        let c = class(env, ctx, "LibVLC")?;
        let lib = env.new_object(
            c,
            "(Landroid/content/Context;Ljava/util/List;)V",
            &[ctx.into(), (&opts).into()],
        )?;
        let name = env.new_string("Dock Player")?;
        let agent = env.new_string("http.agent")?;
        let agent = env
            .call_static_method(
                "java/lang/System",
                "getProperty",
                "(Ljava/lang/String;)Ljava/lang/String;",
                &[(&agent).into()],
            )?
            .l()?;
        if !agent.is_null() {
            env.call_method(
                &lib,
                "setUserAgent",
                "(Ljava/lang/String;Ljava/lang/String;)V",
                &[(&name).into(), (&agent).into()],
            )?;
        }
        Ok(Self(env.new_global_ref(lib)?, spdif))
    }
    pub fn close(self, env: &mut JNIEnv) {
        if let Ok(vm) = env.get_java_vm() {
            std::thread::spawn(move || {
                if let Ok(mut e) = vm.attach_current_thread() {
                    release(&mut e, &self.0, "release");
                }
            });
        }
    }
}
fn release(env: &mut JNIEnv, obj: &JObject, method: &str) {
    if env.call_method(obj, method, "()V", &[]).is_err() {
        let _ = env.exception_clear();
    }
}
pub struct Surfaces {
    pub video: GlobalRef,
    pub sub: GlobalRef,
    pub root: GlobalRef,
    pub texture: bool,
}
pub struct Player {
    player: GlobalRef,
    descriptor: Option<Descriptor>,
    media: Option<GlobalRef>,
    document: Option<GlobalRef>,
    out: GlobalRef,
    focus: Option<(GlobalRef, GlobalRef)>,
    dimensions: (i32, i32),
    cadence: Option<crate::cadence::Cadence>,
    speed: u32,
    delays: [i32; 2],
    pub audio_and_stream_losses: Option<(u32, u32)>,
    pub active: bool,
    pub pending_tracks: [u8; 2],
    pub texture: bool,
}
impl Player {
    pub fn open(
        env: &mut JNIEnv,
        core: &Core,
        ctx: &JObject,
        views: &Surfaces,
        play: &Play,
        member: &Member,
        engine: Engine,
        relay: Option<Arc<Relay>>,
        closing: &mut Pending<()>,
    ) -> Result<Self> {
        let descriptor = relay.map(|r| Descriptor::new(env, ctx, r)).transpose()?;
        let class = class(env, ctx, "MediaPlayer")?;
        let player = env.new_object(
            class,
            "(Lorg/videolan/libvlc/interfaces/ILibVLC;)V",
            &[(&core.0).into()],
        )?;
        let out = env
            .call_method(
                &player,
                "getVLCVout",
                "()Lorg/videolan/libvlc/interfaces/IVLCVout;",
                &[],
            )?
            .l()?;
        let mut p = Self {
            player: env.new_global_ref(player)?,
            descriptor,
            media: None,
            document: None,
            out: env.new_global_ref(out)?,
            focus: None,
            dimensions: (0, 0),
            cadence: display::cadence(env, views),
            speed: 100,
            delays: [0; 2],
            audio_and_stream_losses: None,
            active: false,
            pending_tracks: [5; 2],
            texture: views.texture,
        };
        if let Err(e) = p.start(env, core, ctx, views, play, member, engine) {
            let _ = env.exception_clear();
            *closing = p.close(env);
            return Err(e);
        }
        Ok(p)
    }
    fn start(
        &mut self,
        env: &mut JNIEnv,
        core: &Core,
        ctx: &JObject,
        views: &Surfaces,
        play: &Play,
        m: &Member,
        engine: Engine,
    ) -> Result<()> {
        for (method, view) in [
            ("setVideoView", &views.video),
            ("setSubtitlesView", &views.sub),
        ] {
            env.call_method(
                &self.out,
                method,
                if views.texture {
                    "(Landroid/view/TextureView;)V"
                } else {
                    "(Landroid/view/SurfaceView;)V"
                },
                &[view.into()],
            )?;
        }
        self.resize(env, views)?;
        env.call_method(&self.out, "attachViews", "()V", &[])?;
        let c = class(env, ctx, "Media")?;
        let media = if let Some(source) = self.descriptor.as_ref() {
            let file = source.file(env)?;
            env.new_object(
                c,
                "(Lorg/videolan/libvlc/interfaces/ILibVLC;Ljava/io/FileDescriptor;)V",
                &[(&core.0).into(), (&file).into()],
            )?
        } else {
            let uri = env.new_string(&play.item.url)?;
            let uri = env
                .call_static_method(
                    "android/net/Uri",
                    "parse",
                    "(Ljava/lang/String;)Landroid/net/Uri;",
                    &[(&uri).into()],
                )?
                .l()?;

            if play.item.url.starts_with("content://") {
                let resolver = env
                    .call_method(
                        ctx,
                        "getContentResolver",
                        "()Landroid/content/ContentResolver;",
                        &[],
                    )?
                    .l()?;
                let mode = env.new_string("r")?;
                let parcel = env
                    .call_method(
                        &resolver,
                        "openFileDescriptor",
                        "(Landroid/net/Uri;Ljava/lang/String;)Landroid/os/ParcelFileDescriptor;",
                        &[(&uri).into(), (&mode).into()],
                    )?
                    .l()?;
                self.document = Some(env.new_global_ref(&parcel)?);
                let file = env
                    .call_method(
                        &parcel,
                        "getFileDescriptor",
                        "()Ljava/io/FileDescriptor;",
                        &[],
                    )?
                    .l()?;
                env.new_object(
                    c,
                    "(Lorg/videolan/libvlc/interfaces/ILibVLC;Ljava/io/FileDescriptor;)V",
                    &[(&core.0).into(), (&file).into()],
                )?
            } else {
                env.new_object(
                    c,
                    "(Lorg/videolan/libvlc/interfaces/ILibVLC;Landroid/net/Uri;)V",
                    &[(&core.0).into(), (&uri).into()],
                )?
            }
        };
        self.media = Some(env.new_global_ref(&media)?);
        let (hardware, force, sharpen) = engine.vlc_options(play.item.kind, m.library.enhance);
        env.call_method(
            &media,
            "setHWDecoderEnabled",
            "(ZZ)V",
            &[hardware.into(), force.into()],
        )?;
        let prefs = &m.settings;
        let cache = prefs
            .cache
            .saturating_add(u32::from(play.retries) * 1000)
            .min(10000);
        let mode = if self.descriptor.is_some() {
            "file"
        } else {
            "network"
        };
        let mut opts = vec![format!(":{mode}-caching={cache}")];
        if play.position > 0 && play.item.kind != Kind::Live {
            opts.push(format!(":start-time={:.3}", play.position as f64 / 1000.))
        }
        if sharpen {
            opts.extend([":video-filter=sharpen".into(), ":sharpen-sigma=0.12".into()]);
        }
        for (key, v) in [
            ("audio-language", &prefs.audio),
            ("sub-language", &prefs.sub),
        ] {
            if (2..=3).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_lowercase()) {
                opts.push(format!(":{key}={v}"))
            }
        }
        if prefs.sub_mode == "off" {
            opts.push(":no-spu".into())
        }
        for opt in opts {
            let s = env.new_string(opt)?;
            env.call_method(&media, "addOption", "(Ljava/lang/String;)V", &[(&s).into()])?;
        }
        env.call_method(
            &self.player,
            "setMedia",
            "(Lorg/videolan/libvlc/interfaces/IMedia;)V",
            &[(&media).into()],
        )?;
        if views.texture || prefs.muted {
            self.mute(env)?;
        }
        if !views.texture {
            self.acquire_audio(env, ctx)?;
        }
        env.call_method(&self.player, "play", "()V", &[])?;
        Ok(())
    }
    pub fn mute(&self, env: &mut JNIEnv) -> Result<()> {
        if env
            .call_method(&self.player, "setVolume", "(I)I", &[0i32.into()])?
            .i()?
            != 0
        {
            return Err(jni::errors::Error::NullPtr("Volume VLC"));
        }
        Ok(())
    }
    pub fn acquire_audio(&mut self, env: &mut JNIEnv, ctx: &JObject) -> Result<()> {
        let manager = audio(env, ctx)?;
        let focus = request_focus(env, &manager)?;
        self.focus = Some((manager, focus));
        Ok(())
    }
    pub fn resize(&mut self, env: &mut JNIEnv, views: &Surfaces) -> Result<()> {
        let area = if self.texture {
            &views.video
        } else {
            &views.root
        };
        let w = env.call_method(area, "getWidth", "()I", &[])?.i()?;
        let h = env.call_method(area, "getHeight", "()I", &[])?.i()?;
        if w > 0 && h > 0 && (w, h) != self.dimensions {
            self.dimensions = (w, h);
            env.call_method(&self.out, "setWindowSize", "(II)V", &[w.into(), h.into()])?;
            if let Some(cadence) = &mut self.cadence {
                cadence.refresh();
            }
        }
        Ok(())
    }
    pub fn settings(&mut self, env: &mut JNIEnv, m: &Member) -> Result<()> {
        let s = &m.settings;
        // Do not reconfigure a fresh media clock at its default speed and
        // offsets, nor touch it again on a volume or aspect ratio change.
        let delays = [m.library.delay_ms, s.subtitle_delay];
        for (i, method) in ["setAudioDelay", "setSpuDelay"].into_iter().enumerate() {
            let delay = delays[i];
            if self.delays[i] == delay && (self.active || delay == 0) {
                continue;
            }
            if env
                .call_method(
                    &self.player,
                    method,
                    "(J)Z",
                    &[(i64::from(delay) * 1000).into()],
                )?
                .z()?
            {
                self.delays[i] = delay;
            }
        }
        env.call_method(
            &self.player,
            "setVolume",
            "(I)I",
            &[(if s.muted {
                0
            } else {
                m.library.volume.min(200) as i32
            })
            .into()],
        )?;
        let speed = s.speed.clamp(50, 200);
        if self.speed != speed || (!self.active && speed != 100) {
            env.call_method(
                &self.player,
                "setRate",
                "(F)V",
                &[(speed as f32 / 100.).into()],
            )?;
            self.speed = speed;
            if let Some(cadence) = &mut self.cadence {
                cadence.refresh();
            }
        }
        let aspect = match s.zoom {
            2 => JObject::from(env.new_string("16:9")?),
            3 => JObject::from(env.new_string("4:3")?),
            _ => JObject::null(),
        };
        env.call_method(
            &self.player,
            "setAspectRatio",
            "(Ljava/lang/String;)V",
            &[(&aspect).into()],
        )?;
        env.call_method(
            &self.player,
            "setScale",
            "(F)V",
            &[(if s.zoom == 1 { 1.25f32 } else { 0f32 }).into()],
        )?;
        self.active = true;
        Ok(())
    }
    pub fn has_video(&self, env: &mut JNIEnv) -> Result<bool> {
        Ok(env
            .call_method(&self.player, "getVideoTracksCount", "()I", &[])?
            .i()?
            > 0)
    }
    pub fn sample(&mut self, env: &mut JNIEnv, clock: u64, live: bool) -> Result<(Sample, i32)> {
        let state = env
            .call_method(&self.player, "getPlayerState", "()I", &[])?
            .i()?;
        let position = env
            .call_method(&self.player, "getTime", "()J", &[])?
            .j()?
            .max(0) as u64;
        let duration = env
            .call_method(&self.player, "getLength", "()J", &[])?
            .j()?
            .max(0) as u64;
        let seekable = env
            .call_method(&self.player, "isSeekable", "()Z", &[])?
            .z()?;
        let mut sample = Sample {
            clock,
            position,
            frames: 0,
            audio: 0,
            lost: 0,
            duration,
            live,
            playing: state == 3,
            seekable,
        };
        self.audio_and_stream_losses = None;
        if let Some(media) = &self.media {
            let stats = env
                .call_method(
                    media,
                    "getStats",
                    "()Lorg/videolan/libvlc/interfaces/IMedia$Stats;",
                    &[],
                )?
                .l()?;
            if !stats.is_null() {
                sample.frames = env.get_field(&stats, "displayedPictures", "I")?.i()?.max(0) as u64;
                sample.lost = env.get_field(&stats, "lostPictures", "I")?.i()?.max(0) as u64;
                sample.audio = env.get_field(&stats, "playedAbuffers", "I")?.i()?.max(0) as u64;
                let lost = env.get_field(&stats, "lostAbuffers", "I")?.i()?;
                let breaks = env.get_field(&stats, "demuxDiscontinuity", "I")?.i()?;
                if lost >= 0 && breaks >= 0 {
                    self.audio_and_stream_losses = Some((lost as u32, breaks as u32));
                }
            }
        }
        Ok((sample, state))
    }
    pub fn seek(&self, env: &mut JNIEnv, at: i32) -> Result<()> {
        env.call_method(
            &self.player,
            "setTime",
            "(JZ)J",
            &[(at.max(0) as i64).into(), false.into()],
        )?;
        Ok(())
    }
    pub fn pause(&self, env: &mut JNIEnv, paused: bool) -> Result<()> {
        env.call_method(
            &self.player,
            if paused { "pause" } else { "play" },
            "()V",
            &[],
        )?;
        Ok(())
    }
    pub fn tracks(&self, env: &mut JNIEnv, sub: bool) -> Result<Vec<(i32, String)>> {
        let method = if sub {
            "getSpuTracks"
        } else {
            "getAudioTracks"
        };
        let tracks = env
            .call_method(
                &self.player,
                method,
                "()[Lorg/videolan/libvlc/MediaPlayer$TrackDescription;",
                &[],
            )?
            .l()?;
        if tracks.is_null() {
            return Ok(vec![]);
        }
        let now = env
            .call_method(
                &self.player,
                if sub { "getSpuTrack" } else { "getAudioTrack" },
                "()I",
                &[],
            )?
            .i()?;
        let array = JObjectArray::from(tracks);
        let mut choices = vec![];
        for i in 0..env.get_array_length(&array)?.min(128) {
            let row = env.get_object_array_element(&array, i)?;
            let track = env.auto_local(row);
            let id = env.get_field(&track, "id", "I")?.i()?;
            let value = env.get_field(&track, "name", "Ljava/lang/String;")?.l()?;
            let name = if id < 0 {
                "Désactivé".into()
            } else {
                string(env, value)?
            };
            choices.push((
                id,
                format!("{}  {}", if id == now { "✓" } else { "  " }, name),
            ));
        }
        Ok(choices)
    }
    // Tracks can appear a few ticks after the first frame. A missing list
    // must not interrupt playback, and a manual selection cancels retries.
    pub fn restore_tracks(
        &mut self,
        env: &mut JNIEnv,
        member: &Member,
        item: &dock_core::Item,
        series: Option<&dock_core::Item>,
    ) {
        for sub in [false, true] {
            let lane = sub as usize;
            if self.pending_tracks[lane] == 0 {
                continue;
            }
            self.pending_tracks[lane] -= 1;
            let Some(saved) = (!member.settings.private)
                .then(|| member.tracks.get(item, series, sub))
                .flatten()
            else {
                self.pending_tracks[lane] = 0;
                continue;
            };
            let restored = env.with_local_frame(160, |env| -> Result<bool> {
                let list = self.tracks(env, sub)?;
                if let Some(id) = saved.resolve(&list) {
                    self.track(env, sub, id)
                } else {
                    Ok(false)
                }
            });
            match restored {
                Ok(true) => self.pending_tracks[lane] = 0,
                Err(_) => {
                    let _ = env.exception_clear();
                }
                _ => {}
            }
        }
    }
    pub fn track(&self, env: &mut JNIEnv, sub: bool, id: i32) -> Result<bool> {
        env.call_method(
            &self.player,
            if sub { "setSpuTrack" } else { "setAudioTrack" },
            "(I)Z",
            &[id.into()],
        )?
        .z()
    }
    pub fn bytes_read(&self) -> Option<u64> {
        self.descriptor.as_ref().map(Descriptor::received)
    }
    pub fn close(self, env: &mut JNIEnv) -> Pending<()> {
        if let Some(fd) = &self.descriptor {
            fd.revoke();
        }
        release(env, &self.out, "detachViews");
        if let Some((a, f)) = &self.focus {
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
        let vm = env.get_java_vm().ok()?;
        worker(move || {
            let mut e = vm
                .attach_current_thread()
                .map_err(|_| "Arrêt interrompu.")?;
            release(&mut e, &self.player, "stop");
            release(&mut e, &self.player, "release");
            if let Some(media) = self.media {
                release(&mut e, &media, "release");
            }
            if let Some(fd) = self.document {
                release(&mut e, &fd, "close");
            }
            drop(self.descriptor);
            Ok(())
        })
    }
}
