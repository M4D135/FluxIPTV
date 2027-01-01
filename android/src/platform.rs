//! All Android view and JNI calls stay on the main looper. Provider work is sent to workers.
use super::browse::{clock, *};
use super::{
    backup,
    cache::{self, Header},
    dock::{Bar, Key, Tile},
    house::*,
    import::{Catalogue, FirstLayout, Layout},
    vlc,
};
use dock_core::{Catalog, Item, Kind, Source};
use dock_playback::{Action, Sample, Watch};
use std::collections::BTreeSet;
use zeroize::Zeroizing;
mod art;
mod menu;
mod native;
mod player;
mod vibe;
use super::{network, remote};
mod preview;
use super::preview::{Preview, Take};
mod provider;
mod timeline;
mod web;
use menu::{Field, Menu, Page};

use jni::{
    errors::Result,
    objects::{GlobalRef, JObject, JString, JValue},
    JNIEnv,
};
use ndk_sys::*;
use std::ffi::{c_void, CStr};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const INK: i32 = 0xff0a1220u32 as i32;
const CARD: i32 = 0xff15263bu32 as i32;
const MINT: i32 = 0xff78ead0u32 as i32;
const WIDTH: usize = PAGE + 4;
const MATCH: i32 = -1;

fn int(env: &mut JNIEnv, obj: &JObject, method: &str, n: i32) -> Result<()> {
    env.call_method(obj, method, "(I)V", &[n.into()])?;
    Ok(())
}

fn text(env: &mut JNIEnv, obj: &JObject, line: &str) -> Result<()> {
    let value = env.new_string(line)?;
    env.call_method(
        obj,
        "setText",
        "(Ljava/lang/CharSequence;)V",
        &[(&value).into()],
    )?;
    Ok(())
}

fn component(env: &mut JNIEnv, ctx: &JObject, class: &str) -> Result<GlobalRef> {
    let obj = env.new_object(class, "(Landroid/content/Context;)V", &[ctx.into()])?;
    env.new_global_ref(obj)
}

fn add(env: &mut JNIEnv, parent: &JObject, child: &JObject, params: &JObject) -> Result<()> {
    env.call_method(
        parent,
        "addView",
        "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V",
        &[child.into(), params.into()],
    )?;
    Ok(())
}

fn frame<'a>(env: &mut JNIEnv<'a>, width: i32, height: i32, gravity: i32) -> Result<JObject<'a>> {
    env.new_object(
        "android/widget/FrameLayout$LayoutParams",
        "(III)V",
        &[width.into(), height.into(), gravity.into()],
    )
}

struct View {
    activity: GlobalRef,
    rows: Vec<GlobalRef>,
    list: GlobalRef,
    video: GlobalRef,
    picture: GlobalRef,
    hud: GlobalRef,
    surfaces: vlc::Surfaces,
    floating: vlc::Surfaces,
    density: f32,
    web: Option<web::Surface>,
    native: native::Panel,
}

impl View {
    fn new(env: &mut JNIEnv, activity: GlobalRef) -> Result<Self> {
        let ctx = activity.as_obj();
        let window = env
            .call_method(ctx, "getWindow", "()Landroid/view/Window;", &[])?
            .l()?;
        // Use the ordinary view hierarchy, retaining NativeActivity's input queue.
        env.call_method(
            &window,
            "takeSurface",
            "(Landroid/view/SurfaceHolder$Callback2;)V",
            &[JValue::Object(&JObject::null())],
        )?;
        let root = component(env, ctx, "android/widget/FrameLayout")?;
        int(env, &root, "setBackgroundColor", INK)?;
        let video = component(env, ctx, "android/widget/VideoView")?;
        int(env, &video, "setVisibility", 8)?;
        let params = frame(env, MATCH, MATCH, 17)?;
        add(env, &root, &video, &params)?;
        let picture=component(env,ctx,"android/widget/ImageView")?;
        int(env,&picture,"setVisibility",8)?;
        int(env,&picture,"setBackgroundColor",0xff000000u32 as i32)?;
        add(env,&root,&picture,&params)?;
        let surface = component(env, ctx, "android/view/SurfaceView")?;
        let sub = component(env, ctx, "android/view/SurfaceView")?;
        env.call_method(&sub, "setZOrderMediaOverlay", "(Z)V", &[true.into()])?;
        let holder = env
            .call_method(&sub, "getHolder", "()Landroid/view/SurfaceHolder;", &[])?
            .l()?;
        int(env, &holder, "setFormat", -3)?;
        for v in [&surface, &sub] {
            int(env, v, "setVisibility", 8)?;
            let params = frame(env, MATCH, MATCH, 17)?;
            add(env, &root, v, &params)?;
        }
        let web = match web::Surface::create(env, ctx, &root) {
            Ok(surface) => Some(surface),
            Err(_) => {
                env.exception_clear()?;
                None
            }
        };
        // Unlike SurfaceView these two views can be shown *over* the local
        // catalogue then expanded in place, without detaching VLC's output.
        let floating = vlc::Surfaces {
            video: component(env, ctx, "android/view/TextureView")?,
            sub: component(env, ctx, "android/view/TextureView")?,
            root: root.clone(),
            texture: true,
        };
        env.call_method(&floating.sub, "setOpaque", "(Z)V", &[false.into()])?;
        for v in [&floating.video, &floating.sub] {
            int(env, v, "setVisibility", 8)?;
            let params = frame(env, MATCH, MATCH, 17)?;
            add(env, &root, v, &params)?;
        }
        let list = component(env, ctx, "android/widget/LinearLayout")?;
        int(env, &list, "setOrientation", 1)?;
        let resources = env
            .call_method(
                ctx,
                "getResources",
                "()Landroid/content/res/Resources;",
                &[],
            )?
            .l()?;
        let metrics = env
            .call_method(
                resources,
                "getDisplayMetrics",
                "()Landroid/util/DisplayMetrics;",
                &[],
            )?
            .l()?;
        let density = env.get_field(metrics, "density", "F")?.f()?;
        let px = |dp: f32| ((dp * density) as i32).into();
        env.call_method(
            &list,
            "setPadding",
            "(IIII)V",
            &[px(40.), px(22.), px(40.), px(22.)],
        )?;
        let params = frame(env, MATCH, MATCH, 17)?;
        add(env, &root, &list, &params)?;
        let mut rows = Vec::new();
        for n in 0..WIDTH {
            let row = component(env, ctx, "android/widget/TextView")?;
            int(env, &row, "setGravity", 0x13)?;
            env.call_method(&row, "setSingleLine", "(Z)V", &[true.into()])?;
            let end = env
                .get_static_field(
                    "android/text/TextUtils$TruncateAt",
                    "END",
                    "Landroid/text/TextUtils$TruncateAt;",
                )?
                .l()?;
            env.call_method(
                &row,
                "setEllipsize",
                "(Landroid/text/TextUtils$TruncateAt;)V",
                &[(&end).into()],
            )?;
            let size = match n {
                0 => 24f32,
                1 | 8 | 9 => 15.,
                _ => 18.,
            };
            env.call_method(&row, "setTextSize", "(F)V", &[size.into()])?;
            env.call_method(
                &row,
                "setPadding",
                "(IIII)V",
                &[px(14.), 0.into(), px(12.), 0.into()],
            )?;
            let params = env.new_object(
                "android/widget/LinearLayout$LayoutParams",
                "(IIF)V",
                &[MATCH.into(), 0.into(), 1f32.into()],
            )?;
            env.call_method(
                &params,
                "setMargins",
                "(IIII)V",
                &[0.into(), px(2.), 0.into(), px(2.)],
            )?;
            add(env, &list, &row, &params)?;
            rows.push(row);
        }
        let hud = component(env, ctx, "android/widget/TextView")?;
        int(env, &hud, "setBackgroundColor", 0xdd081529u32 as i32)?;
        int(env, &hud, "setTextColor", -1)?;
        int(env, &hud, "setGravity", 17)?;
        int(env, &hud, "setVisibility", 8)?;
        env.call_method(&hud, "setTextSize", "(F)V", &[16f32.into()])?;
        env.call_method(
            &hud,
            "setPadding",
            "(IIII)V",
            &[px(28.), px(14.), px(28.), px(14.)],
        )?;
        let params = frame(env, MATCH, -2, 80)?;
        add(env, &root, &hud, &params)?;
        env.call_method(
            ctx,
            "setContentView",
            "(Landroid/view/View;)V",
            &[root.as_obj().into()],
        )?;
        Ok(Self {
            activity,
            rows,
            list,
            video,
            picture,
            hud,
            density,
            web,
            native: Default::default(),
            floating,
            surfaces: vlc::Surfaces {
                texture: false,
                video: surface,
                sub,
                root,
            },
        })
    }

    fn line(
        &self,
        env: &mut JNIEnv,
        i: usize,
        label: &str,
        selected: bool,
        config: &Settings,
        overlay: bool,
    ) -> Result<()> {
        let row = self.rows[i].as_obj();
        let mint = if config.contrast {
            0xffffff00u32 as i32
        } else {
            [
                MINT,
                0xffffbf66u32 as i32,
                0xffbdaaffu32 as i32,
                0xff7ac6ffu32 as i32,
            ][config.theme.min(3) as usize]
        };
        let ink = if config.contrast {
            0xff000000u32 as i32
        } else {
            INK
        };
        let size = match i {
            0 => 24f32,
            1 | 8 | 9 => 15.,
            _ => 18.,
        };
        env.call_method(
            row,
            "setTextSize",
            "(F)V",
            &[(size * config.size.clamp(100, 160) as f32 / 100.).into()],
        )?;
        let bg = if selected {
            mint
        } else if (2..8).contains(&i) && !label.is_empty() {
            if config.contrast {
                ink
            } else {
                CARD
            }
        } else if overlay {
            0xd4071021u32 as i32
        } else {
            ink
        };
        int(
            env,
            row,
            "setTextColor",
            crate::ink::native(bg as u32) as i32,
        )?;
        let shape = env.new_object("android/graphics/drawable/GradientDrawable", "()V", &[])?;
        int(env, &shape, "setColor", bg)?;
        env.call_method(
            &shape,
            "setCornerRadius",
            "(F)V",
            &[(9. * self.density).into()],
        )?;
        env.call_method(
            row,
            "setBackground",
            "(Landroid/graphics/drawable/Drawable;)V",
            &[(&shape).into()],
        )?;
        text(env, row, label)
    }

    fn show_video(&self, env: &mut JNIEnv, play: &Play) -> Result<()> {
        int(env, &self.list, "setVisibility", 8)?;
        int(env, &self.video, "setVisibility", 0)?;
        let uri = env.new_string(&play.item.url)?;
        let uri = env
            .call_static_method(
                "android/net/Uri",
                "parse",
                "(Ljava/lang/String;)Landroid/net/Uri;",
                &[(&uri).into()],
            )?
            .l()?;
        env.call_method(
            &self.video,
            "setVideoURI",
            "(Landroid/net/Uri;)V",
            &[(&uri).into()],
        )?;
        if play.position > 0 {
            int(env, &self.video, "seekTo", play.position)?;
        }
        env.call_method(
            &self.video,
            if play.paused { "pause" } else { "start" },
            "()V",
            &[],
        )?;
        self.show_hud(env, play)
    }

    fn show_hud(&self, env: &mut JNIEnv, p: &Play) -> Result<()> {
        int(env, &self.hud, "setVisibility", 0)?;
        text(
            env,
            &self.hud,
            &format!("{}   •   Ouverture…", p.item.title),
        )
    }
    fn copy(&self, env: &mut JNIEnv, value: &str) -> Result<()> {
        let service = env.new_string("clipboard")?;
        let manager = env
            .call_method(
                &self.activity,
                "getSystemService",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[(&service).into()],
            )?
            .l()?;
        let label = env.new_string("Bibliothèque Vibe Player")?;
        let txt = env.new_string(value)?;
        let clip = env
            .call_static_method(
                "android/content/ClipData",
                "newPlainText",
                "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;",
                &[(&label).into(), (&txt).into()],
            )?
            .l()?;
        env.call_method(
            manager,
            "setPrimaryClip",
            "(Landroid/content/ClipData;)V",
            &[(&clip).into()],
        )?;
        Ok(())
    }
    fn clipboard(&self, env: &mut JNIEnv) -> Result<String> {
        let service = env.new_string("clipboard")?;
        let manager = env
            .call_method(
                &self.activity,
                "getSystemService",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[(&service).into()],
            )?
            .l()?;
        let clip = env
            .call_method(
                manager,
                "getPrimaryClip",
                "()Landroid/content/ClipData;",
                &[],
            )?
            .l()?;
        if clip.is_null() || env.call_method(&clip, "getItemCount", "()I", &[])?.i()? <= 0 {
            return Ok(String::new());
        }
        let item = env
            .call_method(
                clip,
                "getItemAt",
                "(I)Landroid/content/ClipData$Item;",
                &[0.into()],
            )?
            .l()?;
        let raw = env
            .call_method(item, "getText", "()Ljava/lang/CharSequence;", &[])?
            .l()?;
        if raw.is_null() {
            return Ok(String::new());
        }
        let value = JString::from(
            env.call_method(raw, "toString", "()Ljava/lang/String;", &[])?
                .l()?,
        );
        let s: String = env.get_string(&value)?.into();
        Ok(s)
    }
}

mod activity;
mod picker;
use crate::storage::{Class, Location, Origin, Scan};
enum Loaded {
    Backup(backup::Preview),
    Written,
    Folder(Scan, bool),
    Catalog(Catalogue),
    Episodes(Browser),
    Programme(crate::epg::Download),
    GuideSetting(u8, Option<String>, cache::Prepared, bool),
    Movie(
        String,
        dock_core::MovieInfo,
        Option<Box<dock_core::enrichment::Extra>>,
    ),
}
struct App {
    view: View,
    timer: i32,
    queue: *mut AInputQueue,
    source: Option<std::sync::Arc<Source>>,
    waiting: Pending<Loaded>,
    loading: &'static str,
    house: House,
    dir: PathBuf,
    browser: Browser,
    parent: Option<Browser>,
    scope: String,
    grid: Option<crate::epg::grid::Grid>,
    guide: crate::epg::Cache,
    guide_background: Pending<Loaded>,
    guide_pending_id: String,
    guide_retry: crate::epg::Retries,
    guide_tick: i64,
    guide_url: Option<String>,
    selection: Selection,
    menu: Vec<Menu>,
    entry: Option<Entry>,
    field: Field,
    login: (Zeroizing<String>, Zeroizing<String>),
    play: Option<Play>,
    note: String,
    held: bool,
    bind_key: Option<usize>,
    touch: remote::Touch,
    pending_backup: Option<backup::Preview>,
    picking: Option<picker::Request>,
    scan: Option<Scan>,
    previous_scan: Option<Scan>,
    movie: Option<(String, dock_core::MovieInfo)>,
    lookup: Option<std::sync::Arc<()>>,
    core: Option<vlc::Core>,
    player: Option<vlc::Player>,
    vibe: Option<vibe::Screen>,
    vibe_tried: bool,
    preview: Preview,
    closing: Pending<()>,
    permit: Pending<bool>,
    relay_pending: Pending<std::sync::Arc<network::relay::Relay>>,
    relay_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    opening: bool,
    suspended: bool,
    watch: Watch,
    clock: Instant,
    sample: Option<Sample>,
    sleep: Option<Instant>,
    engine: Engine,
    alternatives: Vec<String>,
    recovery: crate::versions::Recovery,
    recent_zap: Option<PendingZap>,
    digits: Digits,
    blocked: bool,
    landing: Landing,
    art: std::collections::BTreeMap<String, String>,
    bar: Bar,
    staged_bar: Option<Bar>,
    inactive: bool,
    restoring: Option<cache::RestoreMarker>,
    layout: Option<(cache::RestoreMarker, FirstLayout)>,
    shelf: Option<usize>,
    art_order: std::collections::VecDeque<String>,
    images: art::Images,
    picker: bool,
    document_uri: Option<String>,
    document_pending: Option<vlc::DocumentRequest>,
    format: usize,
    options: cache::SourceOptions,
}
fn epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
impl App {
    fn new(view: View, timer: i32, dir: PathBuf) -> Self {
        let loaded = House::open(&dir);
        let blocked = loaded.is_err();
        let mut app = Self {
            view,
            timer,
            queue: std::ptr::null_mut(),
            source: None,
            waiting: None,
            loading: "",
            house: loaded.unwrap_or_default(),
            dir,
            browser: Default::default(),
            parent: None,
            scope: String::new(),
            grid: None,
            guide: Default::default(),
            guide_background: None,
            guide_pending_id: String::new(),
            guide_retry: Default::default(),
            guide_tick: 0,
            guide_url: None,
            selection: Default::default(),
            menu: Vec::new(),
            entry: None,
            field: Field::Search,
            login: Default::default(),
            play: None,
            note: String::new(),
            held: false,
            bind_key: None,
            touch: Default::default(),
            pending_backup: None,
            picking: None,
            scan: None,
            previous_scan: None,
            movie: None,
            lookup: None,
            core: None,
            player: None,
            vibe: None,
            vibe_tried: false,
            preview: Preview::Idle,
            closing: None,
            permit: None,
            relay_pending: None,
            relay_cancel: None,
            opening: false,
            suspended: false,
            watch: Default::default(),
            clock: Instant::now(),
            sample: None,
            sleep: None,
            engine: Engine::Auto,
            alternatives: vec![],
            recovery: Default::default(),
            recent_zap: None,
            digits: Default::default(),
            blocked,
            landing: Landing::default(),
            art: Default::default(),
            bar: Bar::default(),
            staged_bar: None,
            inactive: false,
            restoring: None,
            layout: None,
            shelf: None,
            art_order: Default::default(),
            images: Default::default(),
            picker: false,
            document_uri: None,
            document_pending: None,
            format: 0,
            options: Default::default(),
        };
        app.home();
        app
    }
    fn scene_update(&self) -> Option<Instant> {
        self.view
            .web
            .as_ref()
            .filter(|w| {
                !w.broken.get()
                    && self.play.is_none()
                    && self.waiting.is_none()
                    && self.entry.is_none()
            })
            .and_then(|w| w.next_update())
    }
    fn timer_mode(&self) {
        if self.inactive {
            return self.set_timer(false);
        }
        let active = self.waiting.is_some()
            || self.closing.is_some()
            || self.play.is_some()
            || self.preview.timed()
            || self.layout.is_some()
            || self.grid.is_some()
            || self.guide_background.is_some()
            || !self.browser.broadcasts.is_empty()
            || self.images.active();
        // An idle slideshow needs one wake-up at its actual deadline, not
        // repeated video polling during a 15-minute interval.
        if !active {
            if let Some(deadline) = self.scene_update() {
                let delay = deadline
                    .saturating_duration_since(Instant::now())
                    .max(Duration::from_millis(1));
                self.program_timer(delay, Duration::ZERO);
                return;
            }
        }
        self.set_timer(active);
    }
    fn starting_vlc(&self) -> bool {
        self.player.as_ref().is_some_and(|v| !v.active)
            && self.play.as_ref().is_some_and(|p| !p.paused && !p.ready)
    }
    fn set_timer(&self, active: bool) {
        if active && self.vibe.is_some() && self.play.as_ref().is_some_and(|p| !p.paused) {
            let frame = Duration::from_micros(16_667);
            return self.program_timer(frame,frame);
        }
        // Pick up Playing and the first track's cadence promptly. Return to
        // the usual low-frequency sampling as soon as setup is done.
        if active && self.document_pending.is_some() {
            // A warm VLC core can finish before the SAF worker. Try again on
            // the next frame, then use the normal opening poll for slow media.
            return self.program_timer(Duration::from_millis(12), Duration::from_millis(50));
        }
        if active && self.starting_vlc() {
            let delay = Duration::from_millis(100);
            return self.program_timer(delay, delay);
        }
        let delay = Duration::from_nanos(crate::import::poll_nanos(
            active,
            self.waiting.is_some() || self.opening,
        ) as u64);
        self.program_timer(delay, delay);
    }
    fn program_timer(&self, after: Duration, repeat: Duration) {
        let stamp = |d: Duration| libc::timespec {
            tv_sec: d.as_secs() as _,
            tv_nsec: d.subsec_nanos() as _,
        };
        let spec = libc::itimerspec {
            it_interval: stamp(repeat),
            it_value: stamp(after),
        };
        unsafe {
            libc::timerfd_settime(self.timer, 0, &spec, std::ptr::null_mut());
        }
    }

    fn save(&mut self) {
        if self.play.is_none() {
            self.root().sidebar.take();
            self.browser.sidebar.take();
        }
        if self.blocked {
            return;
        }
        if let Some(p) = self.play.as_ref().filter(|p| {
            p.ready
                && (self.document_uri.as_ref() != Some(&p.item.url)
                    || self.scan.as_ref().is_some_and(|s| {
                        self.house
                            .current
                            .locations
                            .iter()
                            .any(|r| r.tree == s.root.tree)
                    }))
                && (p.item.kind == Kind::Live || !self.landing.pending())
        }) {
            self.house.current.record(
                &p.item,
                p.position.max(0) as u64,
                p.duration.max(0) as u64,
                epoch(),
            );
        }
        if self.house.save(&self.dir).is_err() {
            self.note = "Enregistrement des profils indisponible.".into();
        }
    }
    fn refresh(&mut self) {
        self.selection
            .apply(&mut self.browser, &self.house.current, &self.scope);
    }
    fn root(&self) -> &Browser {
        self.parent.as_ref().unwrap_or(&self.browser)
    }
    fn leave_details(&mut self) {
        if let Some(b) = self.parent.take() {
            self.browser = b;
            self.timer_mode();
        }
    }
    fn draw(&mut self, env: &mut JNIEnv) -> Result<()> {
        if self.inactive {
            return Ok(());
        }
        if self.grid.is_none() {
            self.view.native.hide(env, &self.view.surfaces.root)?;
        }
        self.preview_focus(env)?;
        self.artwork(env)?;
        let member = &self.house.current;
        let overlay = self.play.is_some();
        let v = &self.view;
        if overlay {
            // Promoted VLC previews use TextureViews above the WebView.
            // Alpha changes preserve their decoder and surface attachments.
            v.preview_alpha(env, if self.grid.is_some() { 0. } else { 1. })?;
        }
        if self.play.is_some()
            && self.grid.is_none()
            && self.menu.is_empty()
            && self.entry.is_none()
            && self.waiting.is_none()
        {
            if let Some(w) = &v.web {
                int(env, &w.view, "setVisibility", 8)?;
            }
            int(env, &v.list, "setVisibility", 8)?;
            return self.hud(env);
        }
        int(env, &v.hud, "setVisibility", 8)?;
        int(env, &v.list, "setVisibility", 0)?;
        let mut lines: [String; WIDTH] = Default::default();
        let mut selected = None;
        lines[0] = format!("Vibe Player    /    {}", member.name);
        if let Some(grid) = self.grid.as_ref() {
            if self.web_draw(env, &lines, None)? {
                return Ok(());
            }
            let guide = crate::epg::native::GuideView {
                grid,
                browser: &self.browser,
                cache: &self.guide,
                member,
                now: epoch() as i64,
                label: web::programme_time,
                note: &self.note,
            };
            if v.native.render(env, v, guide).is_ok() {
                return Ok(());
            }
            // A vendor widget failure must not tear down the current decoder.
            env.exception_clear()?;
            self.grid = None;
            self.note = "Affichage du guide indisponible.".into();
            self.timer_mode();
            return self.draw(env);
        }
        if self.blocked {
            lines[3] = "Profils illisibles. Les données existantes sont conservées.".into();
            lines[9] = "Retour   Fermer".into();
        } else if self.waiting.is_some() {
            lines[3] = self.loading.into();
            if self.loading != "Écriture de la sauvegarde…" {
                lines[9] = "Retour   Annuler le chargement".into();
            }
        } else if let Some(editor) = &self.entry {
            lines[0] = self.field.title().into();
            lines[1] = if editor.value.is_empty() {
                "Saisir avec la télécommande     •     Menu  Coller".into()
            } else if !editor.search && self.field.masked() {
                format!(
                    "Saisie protégée   •   {} caractères",
                    editor.value.chars().count()
                )
            } else {
                editor.value.clone()
            };
            for row in 0..6 {
                lines[row + 2] = (0..if row == 5 { 5 } else { 13 })
                    .map(|c| {
                        let s = editor.label(row, c);
                        if row == editor.row && c == editor.col {
                            format!("[ {s} ]")
                        } else {
                            s
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("      ");
            }
            selected = Some(editor.row + 2);
            lines[9] = "OK   Saisir     ▶   Valider     Menu   Coller     Retour   Annuler".into();
        } else if let Some(menu) = self.menu.last() {
            lines[0] = format!("{}     /     {}", member.name, menu.title);
            let first = menu.selected / PAGE * PAGE;
            lines[1] = format!(
                "{}      {} / {}",
                menu.subtitle,
                menu.selected + 1,
                menu.rows.len()
            );
            for (n, (label, _)) in menu.rows.iter().skip(first).take(PAGE).enumerate() {
                lines[n + 2] = label.clone();
            }
            selected = Some(menu.selected % PAGE + 2);
            lines[9] = if matches!(menu.page, Page::Categories) {
                crate::locale::label(
                    member.settings.language,
                    "↑ ↓   Choisir    Retour   Terminer",
                )
            } else {
                "↑ ↓   Choisir    ← →   Page    OK   Valider    Retour   Fermer"
            }
            .into();
            lines[8] = menu.hint.clone();
        } else {
            let b = &self.browser;
            let section = if b.episodes {
                if b.catalog
                    .items
                    .first()
                    .is_some_and(|i| i.kind == Kind::Episode)
                {
                    "Épisodes"
                } else {
                    "Guide TV"
                }
            } else {
                FILTERS[b.filter]
            };
            lines[0] = format!(
                "{}    /    {}      {} titres     {}",
                member.name,
                section,
                b.matches.len(),
                b.query
            );
            lines[1] = if b.episodes {
                self.parent
                    .as_ref()
                    .and_then(Browser::current)
                    .map(|i| member.title(i).to_string())
                    .unwrap_or_default()
            } else {
                FILTERS
                    .iter()
                    .enumerate()
                    .map(|(i, f)| {
                        if i == b.filter {
                            format!("[ {f} ]")
                        } else {
                            f.to_string()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("       ")
            };
            let first = b.selected / PAGE * PAGE;
            for (n, &i) in b.matches.iter().skip(first).take(PAGE).enumerate() {
                let item = &b.catalog.items[i];
                let star = if member.library.favorites.contains(&item.id) {
                    "★  "
                } else {
                    ""
                };
                let seen = if member.completed(&item.id) {
                    "✓  "
                } else {
                    ""
                };
                let at = member.resume(&item.id);
                let marker = if at > 0 {
                    format!("   ▶ {}", clock(at.min(i32::MAX as u64) as i32))
                } else if let Some(f) = member.follows.get(&item.id) {
                    if f.new.is_empty() {
                        "   •   Suivie".into()
                    } else {
                        format!("   •   {} nouveaux", f.new.len())
                    }
                } else {
                    String::new()
                };
                let title = if member.settings.spoilers
                    && !member.completed(&item.id)
                    && item.kind == Kind::Episode
                {
                    format!("Épisode {}", first + n + 1)
                } else {
                    member.title(item).to_owned()
                };
                let group = if let Some(now) = self.guide.current(item, epoch() as i64) {
                    &now.title
                } else {
                    &item.group
                };
                lines[2 + n] = format!(
                    "{:>3}     {star}{seen}{title}{marker}    ·    {group}",
                    first + n + 1
                );
                if n + first == b.selected {
                    selected = Some(n + 2)
                }
            }
            if let Some(i) = b.current() {
                let info = if member.settings.spoilers && !member.completed(&i.id) {
                    ""
                } else {
                    &i.description
                };
                lines[8] = format!(
                    "{}   •   {}    {}",
                    dock_core::language_name(dock_core::language(i)),
                    dock_core::country_name(dock_core::country(i)),
                    info
                );
            } else {
                lines[2] = "Aucun résultat dans cette sélection".into()
            }
            if let Some(tool) = b.toolbar {
                lines[1] = crate::locale::label(member.settings.language, tool.label()).to_string();
                selected = Some(1);
            }
            lines[9] = if b.batch.active {
                format!(
                    "{} sélectionnés    OK   Sélectionner    Menu   Actions",
                    b.batch.selected.len()
                )
            } else if b.episodes {
                "OK   Lire    Menu   Actions    Retour   Catalogue".into()
            } else {
                "← →   Filtrer    OK   Ouvrir    Menu   Actions    Rouge   Favori    Jaune   Recherche    Retour   Accueil".into()
            };
        }
        if !self.note.is_empty() {
            lines[8] = self.note.clone();
        }
        if self.web_draw(env, &lines, selected)? {
            return Ok(());
        }
        for (i, s) in lines.iter().enumerate() {
            v.line(env, i, s, selected == Some(i), &member.settings, overlay)?;
        }
        Ok(())
    }
    // Also called before the first frame after onResume. A completed file
    // pick must go straight to the catalogue, never back to "Loading".
    fn poll_loaded(&mut self, env: &mut JNIEnv) -> Result<bool> {
        if let Some(result) = take_finished(&mut self.waiting) {
            self.lookup = None;
            match result {
                Ok(data) => self.loaded(env, data)?,
                Err(e) => {
                    self.restoring = None;
                    if self.loading == provider::GUIDE_LOADING
                        && (crate::epg::throttled(&e)
                            || matches!(self.source.as_deref(), Some(Source::Playlist(_))))
                    {
                        self.guide_retry.failed(None, Instant::now());
                    }
                    self.note = e;
                }
            }
            return Ok(true);
        }
        Ok(false)
    }
    fn tick(&mut self, env: &mut JNIEnv) -> Result<()> {
        if self.inactive {
            return Ok(());
        }
        if self.poll_loaded(env)? {
            self.timer_mode();
            return self.draw(env);
        }
        if self.poll_programmes() {
            self.draw(env)?;
        }
        if self.play.is_none()
            && !self.browser.broadcasts.is_empty()
            && self.menu.is_empty()
            && self.entry.is_none()
            && self.waiting.is_none()
        {
            let now = epoch() as i64;
            if now != self.guide_tick {
                if let (Some(source), Some(ch)) = (
                    self.source.as_deref(),
                    self.parent.as_ref().and_then(Browser::current),
                ) {
                    let changed = self.browser.update_guide(source, ch, now);
                    let refresh = changed || now.div_euclid(30) != self.guide_tick.div_euclid(30);
                    self.guide_tick = now;
                    if refresh {
                        self.draw(env)?;
                    }
                }
            }
        }
        if let Some((_, layout)) = self.layout.as_mut().filter(|_| self.waiting.is_none()) {
            let web = self
                .view
                .web
                .as_ref()
                .filter(|w| !w.broken.get() && self.play.is_none());
            let status = layout.poll(web.map(|w| {
                let read = |env: &mut JNIEnv, name: &str| {
                    env.call_method(&w.view, name, "()I", &[])
                        .and_then(|v| v.i())
                        .unwrap_or_else(|_| {
                            let _ = env.exception_clear();
                            0
                        })
                };
                read(env, "getProgress") == 100 && read(env, "getContentHeight") > 0
            }));
            if status != Layout::Waiting {
                if status == Layout::Native {
                    if let Some(w) = web {
                        w.broken.set(true);
                    }
                    self.draw(env)?;
                }
                self.layout = None;
                self.timer_mode();
            }
        }
        if self.images_ready() && self.play.is_none()
            || self.scene_update().is_some_and(|due| Instant::now() >= due)
        {
            self.draw(env)?;
        }
        if take_finished(&mut self.closing).is_some() {
            self.timer_mode();
        }
        if self.play.is_some() {
            let starting = self.starting_vlc();
            self.play_tick(env)?;
            if starting != self.starting_vlc() {
                self.timer_mode();
            }
        } else if self.preview.timed() && self.preview_tick(env).is_err() {
            env.exception_clear()?;
            self.abort_preview(env)?;
        }
        Ok(())
    }
}
