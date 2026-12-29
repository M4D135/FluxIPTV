//! Interactive six-sided package. Rust constructs the mesh, texture cards,
//! camera, light and optional muted trailer via the tvOS SceneKit ABI.
use super::*;
use case_model::{Format, Pose, Shape};
use desktop::{GOLD, TEAL};
#[link(name = "SceneKit", kind = "framework")]
extern "C" {
    static SCNLightTypeAmbient: Obj;
    static SCNLightTypeOmni: Obj;
    static SCNLightingModelLambert: Obj;
    static SCNLightingModelConstant: Obj;
}
extern "C" {
    fn UIGraphicsBeginImageContextWithOptions(size: Point, opaque: bool, scale: f64);
    fn UIGraphicsGetCurrentContext() -> Obj;
    fn UIGraphicsGetImageFromCurrentImageContext() -> Obj;
    fn UIGraphicsEndImageContext();
}
#[repr(C)]
#[derive(Clone, Copy)]
struct V3 {
    x: f32,
    y: f32,
    z: f32,
}
fn vector(x: f64, y: f64, z: f64) -> V3 {
    V3 {
        x: x as f32,
        y: y as f32,
        z: z as f32,
    }
}
fn rotate(node: Obj, pose: Pose) {
    v!(node,"setEulerAngles:",V3=>vector(pose.pitch.to_radians(),pose.yaw.to_radians(),0.));
}
fn texture(w: f64, h: f64, build: impl FnOnce(Obj)) -> Obj {
    let card = o!(o!(class("UIView"),"alloc"),"initWithFrame:",Rect=>rect(0.,0.,w,h));
    paint(card, 0x141820, 1., 0.);
    build(card);
    unsafe {
        UIGraphicsBeginImageContextWithOptions(Point { x: w, y: h }, true, 1.);
        v!(o!(card,"layer"),"renderInContext:",Obj=>UIGraphicsGetCurrentContext());
        let img = UIGraphicsGetImageFromCurrentImageContext();
        UIGraphicsEndImageContext();
        v!(card, "release");
        img
    }
}
fn material(contents: Obj, lit: bool) -> Obj {
    let m = o!(class("SCNMaterial"), "material");
    v!(m,"setLightingModelName:",Obj=>if lit{SCNLightingModelLambert}else{SCNLightingModelConstant});
    v!(o!(m,"diffuse"),"setContents:",Obj=>contents);
    m
}
fn add(root: Obj, geometry: Obj, x: f64, y: f64, z: f64) -> Obj {
    let n = o!(class("SCNNode"), "node");
    if !geometry.is_null() {
        v!(n,"setGeometry:",Obj=>geometry);
    }
    v!(n,"setPosition:",V3=>vector(x,y,z));
    v!(root,"addChildNode:",Obj=>n);
    n
}
fn stage(host: Obj, shape: &Shape, faces: [Obj; 6]) -> (Obj, Obj) {
    let frame = send!(host,"bounds";Rect);
    let view = o!(o!(class("SCNView"),"alloc"),"initWithFrame:options:",Rect=>frame,Obj=>NIL);
    v!(view,"setBackgroundColor:",Obj=>opacity(0,0.));
    v!(view,"setOpaque:",bool=>false);
    v!(view,"setUserInteractionEnabled:",bool=>false);
    v!(host,"addSubview:",Obj=>view);
    v!(view, "release");
    v!(view,"setPreferredFramesPerSecond:",isize=>if is_hd(){30}else{60});
    let scene = o!(class("SCNScene"), "scene");
    let root = o!(scene, "rootNode");
    let cam = add(root, NIL, 0., 0., 6.35);
    let camera = o!(class("SCNCamera"), "camera");
    v!(camera,"setFieldOfView:",f64=>34.);
    v!(cam,"setCamera:",Obj=>camera);
    v!(view,"setPointOfView:",Obj=>cam);
    for (kind, intensity, position) in unsafe {
        [
            (SCNLightTypeAmbient, 660., (0., 0., 2.)),
            (SCNLightTypeOmni, 570., (-3., 4., 5.)),
            (SCNLightTypeOmni, 240., (4., -2., 4.)),
        ]
    } {
        let n = add(root, NIL, position.0, position.1, position.2);
        let light = o!(class("SCNLight"), "light");
        v!(light,"setType:",Obj=>kind);
        v!(light,"setIntensity:",f64=>intensity);
        v!(n,"setLight:",Obj=>light);
    }
    let body = o!(class("SCNBox"),"boxWithWidth:height:length:chamferRadius:",f64=>shape.width,f64=>shape.height,f64=>shape.depth,f64=>shape.radius);
    v!(body,"setChamferSegmentCount:",isize=>if is_hd(){1}else{4});
    let list = o!(class("NSMutableArray"), "array");
    for face in faces {
        v!(list,"addObject:",Obj=>face);
    }
    v!(body,"setMaterials:",Obj=>list);
    let object = add(root, body, 0., 0., 0.);
    v!(view,"setScene:",Obj=>scene);
    (view, object)
}

pub struct Display {
    view: Obj,
    object: Obj,
    front: Obj,
    cover: Obj,
    stream: Obj,
    url: Obj,
    shape: Shape,
    running: bool,
    side: Obj,
}
impl Display {
    fn start(&mut self) {
        if self.running || self.url.is_null() {
            return;
        }
        if self.stream.is_null() {
            self.stream = o!(o!(class("AVPlayer"),"alloc"),"initWithURL:",Obj=>self.url);
            if self.stream.is_null() {
                return;
            }
            v!(self.stream,"setMuted:",bool=>true);
            v!(o!(self.stream,"currentItem"),"setPreferredPeakBitRate:",f64=>2_000_000.);
            let w = (self.shape.width - 2. * self.shape.bevel) * 0.925;
            let surface = o!(class("SCNPlane"),"planeWithWidth:height:",f64=>w,f64=>w*9./16.);
            v!(surface,"setFirstMaterial:",Obj=>material(self.stream,false));
            let node = add(
                self.object,
                surface,
                0.,
                0.61,
                -self.shape.depth / 2. - 0.003,
            );
            rotate(
                node,
                Pose {
                    yaw: 180.,
                    pitch: 0.,
                },
            );
        }
        v!(self.stream, "play");
        v!(self.view,"setPlaying:",bool=>true);
        v!(self.view,"setRendersContinuously:",bool=>true);
        self.running = true;
    }
    pub fn tick(&mut self) {
        if self.running {
            let item = o!(self.stream, "currentItem");
            let duration = send!(item,"duration";player::Time).seconds();
            if send!(item,"status";isize) == 2
                || duration > 0.
                    && send!(self.stream,"currentTime";player::Time).seconds() >= duration - 0.05
            {
                self.stop();
                v!(self.stream,"seekToTime:",player::Time=>player::Time::at(0.));
            }
        }
        if !self.cover.is_null() {
            let img = o!(self.cover, "image");
            if !img.is_null() {
                v!(o!(self.front,"diffuse"),"setContents:",Obj=>img);
                self.cover = NIL;
            }
        }
    }
    pub fn stop(&mut self) {
        self.running = false;
        v!(self.stream, "pause");
        v!(self.view,"setPlaying:",bool=>false);
        v!(self.view,"setRendersContinuously:",bool=>false);
    }
}
impl Drop for Display {
    fn drop(&mut self) {
        self.stop();
        v!(self.stream, "release");
        v!(self.url, "release");
        v!(self.view,"setScene:",Obj=>NIL);
    }
}

fn video(item: &Item, meta: &MovieInfo) -> Obj {
    let url = if item.url == "demo" {
        resource("mire", "mp4")
    } else if let Some(raw) = &meta.trailer {
        let Ok(parsed) = url::Url::parse(raw) else {
            return NIL;
        };
        if !matches!(parsed.scheme(), "http" | "https")
            || parsed.password().is_some()
            || !parsed.username().is_empty()
            || !matches!(
                parsed.path().rsplit('.').next(),
                Some("mp4" | "m4v" | "mov" | "m3u8")
            )
        {
            return NIL;
        }
        o!(class("NSURL"),"URLWithString:",Obj=>string(raw))
    } else {
        return NIL;
    };
    o!(url, "retain")
}
impl Tv {
    pub fn rotate_box(&mut self, animated: bool) {
        let Some(scene) = self.layout.case_scene.as_mut() else {
            return;
        };
        let inspect = &mut self.desk.inspector;
        inspect.back = inspect.pose.facing_back(inspect.back);
        let duration = if animated && !unsafe { UIAccessibilityIsReduceMotionEnabled() } {
            0.28
        } else {
            0.
        };
        v!(class("SCNTransaction"), "begin");
        v!(class("SCNTransaction"),"setAnimationDuration:",f64=>duration);
        rotate(scene.object, inspect.pose);
        v!(class("SCNTransaction"), "commit");
        v!(scene.side,"setText:",Obj=>ui(if inspect.back{"VERSO"}else{"RECTO"}));
        if inspect.back && self.player.is_none() {
            scene.start();
        } else {
            scene.stop()
        }
    }
    pub fn case_panel(&mut self) {
        self.layout.custom = true;
        let item = if self
            .desk
            .stack
            .last()
            .is_some_and(|(screen, _, _)| *screen == Panel::Episodes)
        {
            self.catalog.items[self.selection].clone()
        } else {
            self.item().clone()
        };
        let demo = item.url == "demo" || item.id == "demo_series";
        let info = self.metadata.clone().unwrap_or_default();
        let format = Format::resolve(&info.release_date, item.year);
        let collector = self.desk.inspector.collector;
        let shape = format.shape(collector);
        let c = self.canvas;
        gradient(
            c,
            rect(0., 0., 1920., 1080.),
            &[(0x0d1522, 0.15), (0x090d14, 0.87)],
            true,
        );
        let title = &item.title;
        let theme = desktop::palette(if item.kind == Kind::Movie { 12 } else { 13 });
        let front_img = texture(500., 700., |card| {
            if demo && !self.art.hide_posters {
                demo::poster(card, &item, rect(0., 0., 500., 700.))
            } else {
                center(literal_lines(
                    card,
                    rect(38., 80., 424., 540.),
                    title,
                    55.,
                    0.46,
                    INK,
                    5,
                ));
            }
            gradient(
                card,
                rect(0., 0., 26., 700.),
                &[(0, 0.95), (0xfafcff, 0.24), (0, 0.)],
                true,
            );
        });
        let front = material(front_img, true);
        let cover = if !self.art.hide_posters && !item.logo.is_empty() {
            let target = image(c, rect(-2., -2., 1., 1.), NIL, true);
            self.art.show(target, &item.logo);
            target
        } else {
            NIL
        };
        let summary = if info.description.is_empty() {
            &item.description
        } else {
            &info.description
        };
        let back_img = texture(500., 700., |card| {
            panel(card, rect(0., 0., 500., 5.), theme, 1., 0.);
            literal_lines(card, rect(22., 20., 455., 40.), title, 28., 0.48, INK, 1);
            if demo {
                let still = panel(card, rect(0., 0., 1920., 1080.), 0, 0., 0.);
                demo::scenery(still, 0);
                scale(still, 0.236);
                v!(still,"setCenter:",Point=>Point{x:250.,y:200.});
            } else {
                panel(card, rect(20., 72., 460., 255.), theme, 0.25, 8.);
                center(literal_lines(
                    card,
                    rect(30., 74., 440., 250.),
                    &item.group,
                    34.,
                    0.42,
                    INK,
                    2,
                ));
            }
            literal_lines(card, rect(23., 342., 454., 170.), summary, 19., 0.1, INK, 7);
            literal_lines(
                card,
                rect(23., 521., 454., 74.),
                &info.cast,
                17.,
                0.15,
                MUTE,
                3,
            );
            literal_lines(
                card,
                rect(23., 615., 454., 44.),
                &info.director,
                20.,
                0.35,
                INK,
                1,
            );
            literal_lines(
                card,
                rect(23., 655., 460., 33.),
                &format!(
                    "DOCK PLAYER        {}         {}",
                    format.label(),
                    info.release_date
                ),
                17.,
                0.37,
                MUTE,
                1,
            );
        });
        let spine = texture(112., 700., |card| {
            paint(card, 0x14161d, 1., 0.);
            let lab = lines(card, rect(-230., 294., 572., 112.), title, 41., 0.5, INK, 1);
            center(lab);
            v!(lab,"setTransform:",Scale=>Scale{a:0.,b:-1.,c:1.,d:0.,tx:0.,ty:0.});
            center(label(
                card,
                rect(0., 627., 112., 62.),
                format.label(),
                31.,
                0.6,
                theme,
            ));
        });
        let edge = texture(100., 100., |card| {
            gradient(
                card,
                rect(0., 0., 100., 100.),
                &[
                    (0x676978, 0.9),
                    (0x12141b, 1.),
                    (0x020304, 1.),
                    (0x12141b, 1.),
                    (0x65697a, 0.85),
                ],
                true,
            );
            panel(card, rect(49., 0., 2., 100.), 0, 1., 0.);
        });
        let faces = [
            front,
            material(edge, true),
            material(back_img, true),
            material(spine, true),
            material(edge, true),
            material(edge, true),
        ];
        let box_view = self.hit(rect(121., 64., 787., 909.), 950, "Tourner le boîtier");
        let (view, object) = stage(box_view, &shape, faces);
        let side = label(c, rect(997., 135., 630., 42.), "", 19., 0.55, theme);
        self.layout.case_scene = Some(Display {
            view,
            object,
            front,
            cover,
            stream: NIL,
            url: video(&item, &info),
            running: false,
            shape,
            side,
        });
        self.rotate_box(false);
        literal_lines(c, rect(997., 186., 813., 116.), title, 48., 0.54, INK, 2);
        lines(
            c,
            rect(997., 317., 810., 48.),
            &format!(
                "{}      ·      {}     {}",
                format.label(),
                item.group,
                info.release_date
            ),
            23.,
            0.28,
            MUTE,
            1,
        );
        literal_lines(c, rect(997., 385., 788., 166.), summary, 24., 0.08, INK, 5);
        let fav = self.library.data.favorites.contains(&self.catalog_key());
        for (i, (tag, text, sys)) in [
            (952, "Regarder", "play.fill"),
            (951, "Retourner", "rotate.3d"),
            (
                955,
                if fav {
                    "Retirer des favoris"
                } else {
                    "Ajouter aux favoris"
                },
                "star.fill",
            ),
            (954, "Ranger", "books.vertical"),
            (
                958,
                if collector {
                    "Étui standard"
                } else {
                    "Étui collector"
                },
                "shippingbox.fill",
            ),
            (953, "Fermer", "xmark"),
        ]
        .into_iter()
        .enumerate()
        {
            self.line_choice(
                rect(
                    995. + (i % 2) as f64 * 389.,
                    594. + (i / 2) as f64 * 89.,
                    363.,
                    71.,
                ),
                text,
                tag,
                sys,
                if tag == 955 && fav { GOLD } else { TEAL },
                false,
            );
        }
        if self.episode.is_none() && self.replay.is_none() && self.matches.len() > 1 {
            self.glyph(
                rect(46., 469., 60., 76.),
                956,
                "Titre précédent",
                "chevron.left",
            );
            self.glyph(
                rect(914., 469., 60., 76.),
                957,
                "Titre suivant",
                "chevron.right",
            );
        }
        let hint = lines(c, rect(80., 986., 1760., 60.), "", 22., 0.18, MUTE, 1);
        center(hint);
        self.layout.summary = Some(hint);
        self.layout.case_gestures[0] = gesture(
            box_view,
            self.root,
            "turnCase:\0",
            "UIPanGestureRecognizer",
            -1,
        );
        for key in [2, 3] {
            let g = gesture(
                box_view,
                self.root,
                "stepCase:\0",
                "UITapGestureRecognizer",
                key,
            );
            v!(g,"setName:",Obj=>string(&key.to_string()));
            self.layout.case_gestures[key as usize - 1] = g;
        }
        self.set_rotation(false);
    }
    pub fn rotating(&self) -> bool {
        self.desk.screen == Panel::Case && send!(self.layout.case_gestures[0],"isEnabled";bool)
    }
    pub fn set_rotation(&self, enabled: bool) {
        for g in self.layout.case_gestures {
            v!(g,"setEnabled:",bool=>enabled);
        }
        let text = match (language::english(),enabled) {
            (false,false) => "OK pour manipuler la jaquette     ·     Droite pour les commandes     ·     Retour pour fermer",
            (false,true) => "Rotation active     ·     Glisser pour tourner     ·     OK ou Retour pour arrêter",
            (true,false) => "OK to rotate the case     ·     Right for controls     ·     Back to close",
            (true,true) => "Rotation active     ·     Swipe to turn     ·     OK or Back to stop",
        };
        if let Some(hint) = self.layout.summary {
            v!(hint,"setText:",Obj=>string(text));
        }
    }
    pub fn box_action(&mut self, tag: isize) {
        if self.desk.screen != Panel::Case {
            if tag == 950 && matches!(self.desk.screen, Panel::Detail | Panel::Episodes) {
                self.desk.inspector = Default::default();
                self.go(Panel::Case, 950);
            }
            return;
        }
        match tag {
            950 => self.set_rotation(!self.rotating()),
            951 => {
                self.desk.inspector.pose.flip();
                self.rotate_box(true)
            }
            952 => self.select(50),
            953 => self.back(),
            954 => self.select(23),
            955 => {
                let key = self.catalog_key();
                self.library.data.favorite(&key);
                self.persist();
                self.draw(955)
            }
            956 | 957 => self.case_neighbor(if tag == 956 { -1 } else { 1 }),
            958 => {
                self.desk.inspector.collector = !self.desk.inspector.collector;
                self.draw(958)
            }
            _ => {}
        }
    }
    fn case_neighbor(&mut self, step: i8) {
        if self.episode.is_some() || self.replay.is_some() {
            return;
        }
        let Some(start) = self.matches.iter().position(|&i| i == self.selection) else {
            return;
        };
        let count = self.matches.len();
        for n in 1..count {
            let pos = (start as isize + isize::from(step) * n as isize).rem_euclid(count as isize)
                as usize;
            let id = self.matches[pos];
            let item = &self.catalog.items[id];
            if item.kind != self.item().kind || !self.library.permits(&self.source_id, item) {
                continue;
            }
            self.selection = id;
            self.metadata = None;
            self.sleeve = Default::default();
            self.fetch_info = None;
            if let Some(source @ Source::Xtream { .. }) =
                self.source.clone().filter(|_| item.kind == Kind::Movie)
            {
                let item = item.clone();
                let (tx, rx) = channel();
                self.fetch_info = Some(rx);
                std::thread::spawn(move || {
                    let _ = tx.send(dock_core::movie_info(&source, &item).ok());
                });
            }
            let slots = self.grid_slots();
            self.desk.page = pos / slots;
            if let Some((_, tag, _)) = self
                .desk
                .stack
                .iter_mut()
                .rev()
                .find(|(screen, _, _)| *screen == Panel::Browse)
            {
                *tag = 100 + (pos % slots) as isize;
            }
            self.desk.inspector = Default::default();
            self.draw(950);
            return;
        }
    }
}
pub extern "C" fn pan(_: Obj, _: Obj, g: Obj) {
    with_tv(|tv| {
        if !tv.rotating() || tv.player.is_some() || tv.focused_tag != 950 {
            return;
        }
        let state = send!(g,"state";isize);
        let inspector = &mut tv.desk.inspector;
        if state == 1 {
            inspector.begin()
        }
        let pos = send!(g,"translationInView:",Obj=>tv.canvas;Point);
        inspector.remote_drag(pos.x, pos.y);
        if state == 3 {
            inspector.finish(unsafe { UIAccessibilityIsReduceMotionEnabled() });
        }
        if state >= 4 {
            inspector.cancel();
        }
        tv.rotate_box(state >= 3);
    })
}
pub extern "C" fn step(_: Obj, _: Obj, g: Obj) {
    with_tv(|tv| {
        if !tv.rotating() || tv.player.is_some() || tv.focused_tag != 950 {
            return;
        }
        let step = if rust_string(o!(g, "name")) == "2" {
            -1
        } else {
            1
        };
        let t = send!(o!(class("NSProcessInfo"),"processInfo"),"systemUptime";f64);
        if tv.desk.inspector.turn(step, (t * 1000.) as u64, false) {
            tv.case_neighbor(step);
        } else {
            tv.rotate_box(true);
        }
    })
}
