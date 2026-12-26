//! All Android view and JNI calls stay on the main looper. Provider work is sent to workers.
use super::browse::{clock, *};
use dock_core::{Catalog, Item, Kind, Source};
use dock_playback::Library;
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
const WHITE: i32 = 0xfff0f7ffu32 as i32;
const DIM: i32 = 0xffabc2deu32 as i32;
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
    hud: GlobalRef,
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
        int(env, &hud, "setTextColor", MINT)?;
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
            hud,
        })
    }

    fn line(&self, env: &mut JNIEnv, i: usize, label: &str, selected: bool) -> Result<()> {
        let row = self.rows[i].as_obj();
        let color = if selected {
            INK
        } else if i == 0 {
            MINT
        } else if (2..8).contains(&i) {
            WHITE
        } else {
            DIM
        };
        int(env, row, "setTextColor", color)?;
        int(
            env,
            row,
            "setBackgroundColor",
            if selected {
                MINT
            } else if (2..8).contains(&i) && !label.is_empty() {
                CARD
            } else {
                INK
            },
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

    fn show_hud(&self, env: &mut JNIEnv, play: &Play) -> Result<()> {
        let show = !play.ready || play.paused || Instant::now() < play.show_until;
        int(env, &self.hud, "setVisibility", if show { 0 } else { 8 })?;
        if !show {
            return Ok(());
        }
        let status = if play.paused {
            "Pause"
        } else if !play.ready {
            if play.retries > 0 {
                "Reconnexion…"
            } else {
                "Ouverture…"
            }
        } else if play.item.kind == Kind::Live {
            "Direct"
        } else {
            "Lecture"
        };
        let position = if play.item.kind == Kind::Live {
            String::new()
        } else {
            format!(
                "    {} / {}    ← → 15 s    Menu  Recaler",
                clock(play.position),
                clock(play.duration)
            )
        };
        text(
            env,
            &self.hud,
            &format!(
                "{}   •   {}{}   •   OK  Lecture / Pause    Retour  Quitter",
                play.item.title, status, position
            ),
        )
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

struct Loaded {
    source: Source,
    browser: Browser,
    guide: Option<dock_core::Guide>,
}

struct App {
    view: View,
    timer: i32,
    queue: *mut AInputQueue,
    source: Option<Source>,
    waiting: Pending<Loaded>,
    library: Library,
    file: PathBuf,
    browser: Browser,
    parent: Option<Browser>,
    guide: Option<dock_core::Guide>,
    home: Option<usize>,
    entry: Option<Entry>,
    play: Option<Play>,
    note: String,
}

impl App {
    fn draw(&self, env: &mut JNIEnv) -> Result<()> {
        let v = &self.view;
        let mut lines: [String; WIDTH] = Default::default();
        let mut selected = None;
        lines[0] = "Dock IPTV      /      Android TV".into();
        if self.waiting.is_some() {
            lines[3] = "Ouverture du catalogue…".into();
            lines[9] = "Retour   Annuler le chargement".into();
        } else if let Some(editor) = &self.entry {
            lines[0] = if editor.search {
                "Rechercher dans le catalogue".into()
            } else {
                "Charger une adresse M3U ou Xtream".into()
            };
            lines[1] = if editor.search {
                editor.value.clone()
            } else if editor.value.is_empty() {
                "Lien du fournisseur   •   HTTPS par défaut".into()
            } else {
                format!(
                    "Adresse masquée   •   {} caractères",
                    editor.value.chars().count()
                )
            };
            for row in 0..6 {
                lines[row + 2] = (0..if row == 5 { 5 } else { 13 })
                    .map(|c| {
                        let label = editor.label(row, c);
                        if row == editor.row && c == editor.col {
                            format!("[ {label} ]")
                        } else {
                            label
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("      ");
            }
            selected = Some(editor.row + 2);
            lines[9] = "Choisissez une touche avec OK     ▶ Valider     Retour   Annuler".into();
        } else if let Some(row) = self.home {
            lines[1] = "Votre télévision, vos films et vos séries".into();
            lines[2] = "Ajouter une adresse M3U ou Xtream".into();
            lines[3] = "Ouvrir une adresse depuis le presse-papiers".into();
            lines[4] = "Essayer la démo hors ligne".into();
            if !self.browser.catalog.items.is_empty() {
                lines[5] = "Retrouver mon catalogue".into();
                lines[6] = "Rechercher par titre ou groupe".into();
                lines[7] = "Actualiser le catalogue".into();
            }
            selected = Some(row + 2);
            lines[9] = "↑ ↓  Choisir     OK   Ouvrir     Retour   Fermer".into();
        } else {
            let b = &self.browser;
            let query = if b.query.is_empty() {
                String::new()
            } else {
                format!("   •   {}", b.query)
            };
            lines[0] = format!(
                "Dock IPTV    /    {}{}      {} titres",
                if b.episodes
                    && b.catalog
                        .items
                        .first()
                        .is_some_and(|i| i.kind != Kind::Episode)
                {
                    "Guide TV"
                } else if b.episodes {
                    "Épisodes"
                } else {
                    FILTERS[b.filter]
                },
                query,
                b.matches.len()
            );
            lines[1] = if b.episodes {
                "Choisissez un programme".into()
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
                    .join("     ")
            };
            let first = b.selected / PAGE * PAGE;
            for (row, &i) in b.matches.iter().skip(first).take(PAGE).enumerate() {
                let item = &b.catalog.items[i];
                let key = &item.id;
                let star = if self.library.favorites.contains(key) {
                    "★   "
                } else {
                    ""
                };
                let position = self.library.resume(key);
                let at = if position > 0 {
                    format!("     •   {}", clock(position as i32))
                } else {
                    String::new()
                };
                lines[row + 2] = format!(
                    "{:>3}     {}{}{}    ·    {}",
                    first + row + 1,
                    star,
                    item.title,
                    at,
                    item.group
                );
                if first + row == b.selected {
                    selected = Some(row + 2);
                }
            }
            if b.matches.is_empty() {
                lines[2] = "Aucun résultat dans cette sélection".into();
            }
            if let Some(item) = b.current() {
                lines[8] = item.description.clone();
            }
            lines[9] = if b.episodes {
                "↑ ↓  Choisir     OK  Lire     Retour  Catalogue".into()
            } else {
                "← →  Filtrer     ↑ ↓  Choisir     OK  Lire     Menu  Favori     Info  Guide TV     Retour".into()
            };
        }
        if !self.note.is_empty() {
            lines[8] = self.note.clone();
        }
        for (i, s) in lines.iter().enumerate() {
            v.line(env, i, s, selected == Some(i))?;
        }
        Ok(())
    }

    fn set_timer(&self, active: bool) {
        let delay = libc::timespec {
            tv_sec: 0,
            tv_nsec: if active { 500_000_000 } else { 0 },
        };
        let spec = libc::itimerspec {
            it_interval: delay,
            it_value: delay,
        };
        unsafe {
            libc::timerfd_settime(self.timer, 0, &spec, std::ptr::null_mut());
        }
    }

    fn load(&mut self, source: Source, series: Option<Item>) {
        self.set_timer(true);
        self.waiting = worker(move || {
            let result = if let Some(item) = series {
                dock_core::episodes(&source, &item).map(|items| {
                    Browser::new(
                        Catalog {
                            items,
                            guide_url: None,
                        },
                        true,
                    )
                })
            } else {
                dock_core::load(&source).map(|catalog| Browser::new(catalog, false))
            };
            result.map(|browser| Loaded {
                source,
                browser,
                guide: None,
            })
        });
    }

    fn guide(&mut self) {
        let Some(channel) = self
            .browser
            .current()
            .filter(|c| c.kind == Kind::Live && !self.browser.episodes)
            .cloned()
        else {
            self.note = "Sélectionnez une chaîne du direct pour consulter son guide.".into();
            return;
        };
        let Some(source) = self.source.clone() else {
            self.note = "Cette liste ne fournit pas de guide XMLTV.".into();
            return;
        };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        if let Some(guide) = &self.guide {
            let b = programmes(guide.schedule(&channel), &source, &channel, now);
            if b.matches.is_empty() {
                self.note = "Aucun programme pour cette chaîne.".into();
            } else {
                self.accept(b);
            }
            return;
        }
        let guide_url = self.browser.catalog.guide_url.clone();
        self.set_timer(true);
        self.waiting = worker(move || {
            if matches!(source, Source::Xtream { .. }) {
                if let Ok(schedule) = dock_core::channel_programmes(&source, &channel) {
                    let browser = programmes(&schedule, &source, &channel, now);
                    if !browser.matches.is_empty() {
                        return Ok(Loaded {
                            source,
                            browser,
                            guide: None,
                        });
                    }
                }
            }
            let url = guide_url.ok_or("Guide XMLTV absent.")?;
            let guide = dock_core::load_guide(&url)?;
            let browser = programmes(guide.schedule(&channel), &source, &channel, now);
            Ok(Loaded {
                source,
                browser,
                guide: Some(guide),
            })
        });
    }

    fn submit(&mut self, raw: String) {
        if raw.trim().is_empty() || raw.len() > 32000 {
            self.note = "Adresse vide ou trop longue.".into();
            return;
        }
        match Source::parse(raw.trim()) {
            Ok(Source::Playlist(ref s))
                if !s.starts_with("https://") && !s.starts_with("http://") =>
            {
                self.note = "Une adresse HTTP ou HTTPS est nécessaire.".into()
            }
            Ok(source) => self.load(source, None),
            Err(_) => self.note = "Adresse non reconnue. Vérifiez le lien complet.".into(),
        }
    }

    fn accept(&mut self, new: Browser) {
        if new.episodes {
            self.parent = Some(std::mem::take(&mut self.browser));
        } else {
            self.parent = None;
            self.guide = None;
        }
        self.browser = new;
        self.home = None;
    }

    fn search(&mut self) {
        self.entry = Some(Entry {
            search: true,
            value: self.browser.query.clone(),
            ..Default::default()
        });
    }

    fn key(&mut self, env: &mut JNIEnv, key: i32) -> Result<()> {
        self.note.clear();
        if let Some(ref mut play) = self.play {
            let now = Instant::now();
            let video = &self.view.video;
            match key {
                4 | 86 => return self.stop(env),
                23 | 66 | 85 | 126 | 127 => {
                    let pause = key == 127 || (key != 126 && !play.paused);
                    play.paused = pause;
                    play.changed = now;
                    env.call_method(video, if pause { "pause" } else { "start" }, "()V", &[])?;
                }
                21 | 22 | 89 | 90 | 82 | 183 => {
                    let delta = match key {
                        21 | 89 => -15000,
                        22 | 90 => 15000,
                        _ => 0,
                    };
                    if let Some(at) = play.seek(delta, now) {
                        int(env, video, "seekTo", at)?;
                    }
                }
                _ => {}
            }
            play.show_until = now + Duration::from_secs(4);
            return self.view.show_hud(env, play);
        }
        if self.waiting.is_some() {
            if key == 4 {
                self.waiting = None;
                self.set_timer(false);
                self.note = "Chargement annulé.".into();
            }
            return self.draw(env);
        }
        if let Some(editor) = &mut self.entry {
            let accept = match key {
                19 => {
                    editor.vertical(-1);
                    false
                }
                20 => {
                    editor.vertical(1);
                    false
                }
                21 => {
                    editor.horizontal(-1);
                    false
                }
                22 => {
                    editor.horizontal(1);
                    false
                }
                23 | 66 => editor.apply(),
                67 => {
                    editor.value.pop();
                    false
                }
                4 => {
                    self.entry = None;
                    false
                }
                85 | 126 => true,
                _ => false,
            };
            if accept {
                if let Some(editor) = self.entry.take() {
                    if editor.search {
                        self.browser.selected = 0;
                        self.browser.query = editor.value;
                        self.browser.refresh(&self.library);
                        self.home = None;
                    } else {
                        self.submit(editor.value);
                    }
                }
            }
        } else if let Some(row) = self.home {
            let end = if self.browser.catalog.items.is_empty() {
                2
            } else {
                5
            };
            match key {
                19 => self.home = Some(row.saturating_sub(1)),
                20 => self.home = Some((row + 1).min(end)),
                4 => {
                    env.call_method(&self.view.activity, "finish", "()V", &[])?;
                }
                23 | 66 => match row {
                    0 => self.entry = Some(Entry::default()),
                    1 => self.submit(self.view.clipboard(env)?),
                    2 => {
                        self.source = None;
                        self.accept(Browser::new(demo(), false));
                    }
                    3 => self.home = None,
                    4 => self.search(),
                    _ => {
                        if let Some(s) = self.source.clone() {
                            self.load(s, None)
                        } else {
                            self.accept(Browser::new(demo(), false))
                        }
                    }
                },
                _ => {}
            }
        } else {
            match key {
                4 => {
                    if !self.browser.query.is_empty() {
                        self.browser.query.clear();
                        self.browser.refresh(&self.library);
                    } else if let Some(parent) = self.parent.take() {
                        self.browser = parent;
                    } else {
                        self.home = Some(3);
                    }
                }
                19 => self.browser.step(-1),
                20 => self.browser.step(1),
                92 | 166 => self.browser.step(-(PAGE as isize)),
                93 | 167 => self.browser.step(PAGE as isize),
                21 => self.browser.switch(-1, &self.library),
                22 => self.browser.switch(1, &self.library),
                84 | 185 => self.search(),
                165 | 172 => self.guide(),
                82 | 183 => {
                    if let Some(item) = self.browser.current() {
                        let key = &item.id;
                        self.library.favorite(key);
                        self.note = if self.library.favorites.contains(key) {
                            "Ajouté aux favoris."
                        } else {
                            "Retiré des favoris."
                        }
                        .into();
                        if self.browser.filter == 4 {
                            self.browser.refresh(&self.library);
                        }
                        self.save();
                    }
                }
                23 | 66 | 85 | 126 => {
                    if let Some(item) = self.browser.current().cloned() {
                        if item.kind == Kind::Series
                            && (item.url.is_empty() || self.source.is_none())
                        {
                            if let Some(s) = self.source.clone() {
                                self.load(s, Some(item));
                            } else {
                                self.accept(Browser::new(
                                    Catalog {
                                        items: demo_episodes(),
                                        guide_url: None,
                                    },
                                    true,
                                ));
                            }
                        } else if (item.url == DEMO && self.source.is_none())
                            || item.url.starts_with("https://")
                            || item.url.starts_with("http://")
                        {
                            let pos = if item.kind == Kind::Live || key == 126 {
                                0
                            } else {
                                self.library.resume(&item.id) as i32
                            };
                            let play = Play::new(item, pos, Instant::now());
                            self.view.show_video(env, &play)?;
                            self.play = Some(play);
                            self.set_timer(true);
                            return Ok(());
                        } else if item.url.is_empty() {
                            self.note = "Ce programme n’a pas encore commencé.".into();
                        } else {
                            self.note = "Cette adresse vidéo n’est pas prise en charge.".into();
                        }
                    }
                }
                _ => {}
            }
        }
        self.draw(env)
    }

    fn save(&mut self) {
        if let Some(play) = &self.play {
            if play.item.kind != Kind::Live && play.duration > 0 {
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                self.library.record(
                    &play.item.id,
                    play.position.max(0) as u64,
                    play.duration as u64,
                    now,
                );
            }
        }
        if write_library(&self.library, &self.file).is_err() {
            self.note = "Enregistrement local indisponible.".into();
        }
    }

    fn stop(&mut self, env: &mut JNIEnv) -> Result<()> {
        self.save();
        self.play = None;
        self.set_timer(false);
        env.call_method(&self.view.video, "stopPlayback", "()V", &[])?;
        int(env, &self.view.video, "setVisibility", 8)?;
        int(env, &self.view.hud, "setVisibility", 8)?;
        int(env, &self.view.list, "setVisibility", 0)?;
        if self.browser.filter == 5 {
            self.browser.refresh(&self.library);
        }
        self.draw(env)
    }

    fn tick(&mut self, env: &mut JNIEnv) -> Result<()> {
        if let Some(result) = take_finished(&mut self.waiting) {
            let response = result
                .ok()
                .filter(|new| !new.browser.catalog.items.is_empty());
            self.set_timer(false);
            if let Some(new) = response {
                self.source = Some(new.source);
                if new.guide.is_some() {
                    self.guide = new.guide;
                }
                self.accept(new.browser);
            } else {
                self.note =
                    "Source indisponible ou liste vide. Le catalogue précédent reste accessible."
                        .into();
            }
            return self.draw(env);
        }
        let Some(play) = self.play.as_mut() else {
            return Ok(());
        };
        let now = Instant::now();
        let v = &self.view.video;
        let playing = env.call_method(v, "isPlaying", "()Z", &[])?.z()?;
        let pos = env.call_method(v, "getCurrentPosition", "()I", &[])?.i()?;
        let duration = env.call_method(v, "getDuration", "()I", &[])?.i()?;
        match play.pulse(playing, pos, duration, now) {
            Pulse::Retry => {
                env.call_method(v, "stopPlayback", "()V", &[])?;
                self.view.show_video(env, play)?;
            }
            Pulse::End => {
                play.position = play.duration;
                return self.stop(env);
            }
            Pulse::Abort => {
                self.note = "Lecture interrompue après deux essais de reprise.".into();
                return self.stop(env);
            }
            Pulse::Continue => {}
        }
        self.view.show_hud(env, play)?;
        if playing && now.duration_since(play.last_save) >= Duration::from_secs(30) {
            play.last_save = now;
            self.save();
        }
        Ok(())
    }
}

// ALooper dispatch and all NativeActivity callbacks run on the same thread. No worker
// owns an Android pointer, and no global mutable instance survives destruction.
unsafe fn dispatch(
    a: *mut ANativeActivity,
    action: impl FnOnce(&mut App, &mut JNIEnv) -> Result<()>,
) {
    if (*a).instance.is_null() {
        return;
    }
    let app = &mut *(*a).instance.cast::<App>();
    let Ok(mut env) = JNIEnv::from_raw((*a).env.cast()) else {
        return;
    };
    if env.with_local_frame(96, |env| action(app, env)).is_err() {
        let _ = env.exception_clear();
        app.note = "Android n’a pas pu effectuer cette action.".into();
        let fallback: Result<()> = env.with_local_frame(64, |env| {
            if app.play.is_some() {
                app.stop(env)
            } else {
                app.draw(env)
            }
        });
        if fallback.is_err() {
            let _ = env.exception_clear();
            ANativeActivity_finish(a);
        }
    }
}

unsafe extern "C" fn on_input(_: i32, _: i32, data: *mut c_void) -> i32 {
    let a = data.cast::<ANativeActivity>();
    if (*a).instance.is_null() {
        return 0;
    }
    let queue = (*(*a).instance.cast::<App>()).queue;
    if queue.is_null() {
        return 0;
    }
    let mut event = std::ptr::null_mut();
    while AInputQueue_getEvent(queue, &mut event) >= 0 {
        if AInputQueue_preDispatchEvent(queue, event) != 0 {
            continue;
        }
        let mut handled = false;
        if AInputEvent_getType(event) == AINPUT_EVENT_TYPE_KEY as i32 {
            let code = AKeyEvent_getKeyCode(event);
            handled = matches!(code,4|19..=23|66|67|82|84..=86|89|90|92|93|126|127|165|166|167|172|183|185);
            if handled
                && AKeyEvent_getAction(event) == AKEY_EVENT_ACTION_DOWN as i32
                && (AKeyEvent_getRepeatCount(event) == 0
                    || matches!(code, 19..=22 | 67 | 89 | 90 | 92 | 93))
            {
                dispatch(a, |app, env| app.key(env, code));
            }
        }
        AInputQueue_finishEvent(queue, event, handled as i32);
    }
    1
}

unsafe extern "C" fn bind(a: *mut ANativeActivity, queue: *mut AInputQueue) {
    if (*a).instance.is_null() {
        return;
    }
    (*(*a).instance.cast::<App>()).queue = queue;
    AInputQueue_attachLooper(queue, ALooper_forThread(), -1, Some(on_input), a.cast());
}
unsafe extern "C" fn detach(a: *mut ANativeActivity, queue: *mut AInputQueue) {
    if (*a).instance.is_null() {
        return;
    }
    AInputQueue_detachLooper(queue);
    (*(*a).instance.cast::<App>()).queue = std::ptr::null_mut();
}
unsafe extern "C" fn tick(fd: i32, _: i32, data: *mut c_void) -> i32 {
    let mut count = 0u64;
    if libc::read(fd, (&mut count as *mut u64).cast(), 8) == 8 {
        dispatch(data.cast(), |app, env| app.tick(env));
    }
    1
}
unsafe extern "C" fn pause(a: *mut ANativeActivity) {
    dispatch(a, |app, env| {
        app.set_timer(false);
        if let Some(play) = &mut app.play {
            play.paused = true;
            env.call_method(&app.view.video, "pause", "()V", &[])?;
            app.save();
        }
        Ok(())
    });
}
unsafe extern "C" fn resume(a: *mut ANativeActivity) {
    dispatch(a, |app, env| {
        if let Some(play) = &app.play {
            // The system can release the video surface while the app is hidden.
            app.view.show_video(env, play)?;
        }
        app.set_timer(app.waiting.is_some() || app.play.is_some());
        Ok(())
    });
}
unsafe extern "C" fn destroy(a: *mut ANativeActivity) {
    let app = Box::from_raw((*a).instance.cast::<App>());
    (*a).instance = std::ptr::null_mut();
    if !app.queue.is_null() {
        AInputQueue_detachLooper(app.queue);
    }
    ALooper_removeFd(ALooper_forThread(), app.timer);
    libc::close(app.timer);
}

#[no_mangle]
pub unsafe extern "C" fn ANativeActivity_onCreate(
    a: *mut ANativeActivity,
    _saved: *mut c_void,
    _size: usize,
) {
    let Ok(mut env) = JNIEnv::from_raw((*a).env.cast()) else {
        return;
    };
    let setup: Result<View> = env.with_local_frame(128, |env| {
        let activity = env.new_global_ref(JObject::from_raw((*a).clazz.cast()))?;
        View::new(env, activity)
    });
    let Ok(view) = setup else {
        let _ = env.exception_clear();
        ANativeActivity_finish(a);
        return;
    };
    let file = PathBuf::from(
        CStr::from_ptr((*a).internalDataPath)
            .to_string_lossy()
            .into_owned(),
    )
    .join("library.json");
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let timer = libc::timerfd_create(
        libc::CLOCK_MONOTONIC,
        libc::TFD_CLOEXEC | libc::TFD_NONBLOCK,
    );
    if timer < 0
        || ALooper_addFd(
            ALooper_forThread(),
            timer,
            -1,
            ALOOPER_EVENT_INPUT as i32,
            Some(tick),
            a.cast(),
        ) < 0
    {
        if timer >= 0 {
            libc::close(timer);
        }
        ANativeActivity_finish(a);
        return;
    }
    let app = Box::new(App {
        view,
        timer,
        queue: std::ptr::null_mut(),
        source: None,
        waiting: None,
        library: read_library(&file),
        file,
        browser: Browser::default(),
        parent: None,
        guide: None,
        home: Some(0),
        entry: None,
        play: None,
        note: String::new(),
    });
    (*a).instance = Box::into_raw(app).cast();
    let callbacks = &mut *(*a).callbacks;
    callbacks.onInputQueueCreated = Some(bind);
    callbacks.onInputQueueDestroyed = Some(detach);
    callbacks.onDestroy = Some(destroy);
    callbacks.onPause = Some(pause);
    callbacks.onResume = Some(resume);
    dispatch(a, |app, env| app.draw(env));
}
