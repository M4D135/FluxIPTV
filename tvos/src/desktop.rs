use super::*;
use presentation::{destination, space};

#[derive(Default)]
pub struct Layout {
    // Owned by the root view while the TV picker is in front of the catalogue.
    pub picker_background: Obj,
    pub grid_host: Obj,
    // These controls belong to this canvas. A redraw resets both references.
    pub dock_return: Obj,
    pub last_arrow: Option<Instant>,
    pub dock_hold: Option<window::DockHold>,
    pub highlighted: Obj,
    pub dock_plate: Obj,
    pub library_panel: Obj,
    pub shelf_guide: Obj,
    pub zone_parts: [Obj; 4],
    pub custom: bool,
    pub space: usize,
    pub picture: Option<&'static str>,
    pub wall_second: i64,
    pub case_gestures: [Obj; 3],
    pub case_scene: Option<inspector::Display>,
    pub inline: Option<player::Preview>,
    pub countdown: Option<Obj>,
    pub list: Vec<usize>,
    pub fan: Option<fan::OpenFan>,
    pub folder_links: Vec<usize>,
    pub dock: Vec<(isize, Obj, Obj, Obj)>,
    pub plate: Option<Rect>,
    vivid: bool,
    pub clock: Option<Obj>,
    pub clock_min: i64,
    pub headline: Vec<Obj>,
    pub rating: Option<(Obj, Obj)>,
    pub ink: banner_ink::BannerInk,
    pub scene_ink: banner_ink::SceneInk,
    pub summary: Option<Obj>,
    pub guide_preview: Option<[Obj; 3]>,
    pub scene: Option<(Instant, usize, Obj)>,
    pub art: Option<Obj>,
    pub focus_index: Option<usize>,
    pub pending_meta: Option<Receiver<(usize, Option<MovieInfo>)>>,
}
pub const TEAL: u32 = 0x65e5e3;
pub const GOLD: u32 = 0xffbc53;
pub fn palette(tag: isize) -> u32 {
    match tag {
        9 => 0x34cffb,
        11 => 0x32c9f8,
        12 => 0xe88831,
        13 => 0xc23abf,
        10 => 0x44c4ac,
        16 => 0x929ab2,
        14 => 0xe8c31a,
        _ => 0x5987c7,
    }
}
// FluxDockCell applies saturation and brightness to the colour tile, not
// to the glass plate. Resolve the system tint once when creating the tile
// so moving focus never allocates a filter or rasterises the whole dock.
fn vivid_tint(tag: isize, active: bool) -> u32 {
    let source = match tag {
        11 => o!(class("UIColor"), "systemCyanColor"),
        12 => o!(class("UIColor"), "systemOrangeColor"),
        13 => o!(class("UIColor"), "systemPurpleColor"),
        14 => o!(class("UIColor"), "systemYellowColor"),
        10 => color(0x4ddbb8),
        16 => color(0x9eadcc),
        _ => return palette(tag),
    };
    let (mut r, mut g, mut b, mut a) = (0., 0., 0., 0.);
    if !send!(source,"getRed:green:blue:alpha:",*mut f64=>&mut r,*mut f64=>&mut g,*mut f64=>&mut b,*mut f64=>&mut a;bool)
    {
        return palette(tag);
    }
    let gray = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let (saturation, brightness) = if active { (1., 0.04) } else { (0.82, -0.05) };
    let channel = |v: f64| {
        ((gray + (v - gray) * saturation + brightness).clamp(0., 1.) * 255.).round() as u32
    };
    (channel(r) << 16) | (channel(g) << 8) | channel(b)
}

fn vivid_destination(surface: Obj, side: f64, home: bool, tag: isize, active: bool, name: &str) {
    let area = rect(0., 0., side, side);
    let radius = side * if home { 27. / 96. } else { 15. / 50. };
    let tint = vivid_tint(tag, active);
    paint(surface, 0, 0.55, radius);
    v!(surface,"setClipsToBounds:",bool=>true);
    gradient(surface, area, &[(tint, 0.98), (tint, 0.62)], false);

    // One-point gradient stroke. The transparent interior of the mask
    // leaves the tinted gradient and SF Symbol unobscured.
    let rim = panel(surface, area, 0, 0., radius);
    gradient(rim, area, &[(0xffffff, 0.55), (0xffffff, 0.05)], false);
    let mask = o!(class("CALayer"), "layer");
    v!(mask,"setFrame:",Rect=>area);
    v!(mask,"setCornerRadius:",f64=>radius);
    v!(mask,"setBorderWidth:",f64=>1.);
    v!(mask,"setBorderColor:",Obj=>o!(color(0xffffff),"CGColor"));
    v!(o!(rim,"layer"),"setMask:",Obj=>mask);

    let config = class("UIImageSymbolConfiguration");
    let size = side * if home { 44. / 96. } else { 25. / 50. };
    let font = o!(config,"configurationWithPointSize:weight:",f64=>size,isize=>5);
    let white = o!(config,"configurationWithHierarchicalColor:",Obj=>color(0xffffff));
    let style = o!(font,"configurationByApplyingConfiguration:",Obj=>white);
    let icon =
        o!(class("UIImage"),"systemImageNamed:withConfiguration:",Obj=>string(name),Obj=>style);
    let label = image(surface, area, icon, true);
    v!(label,"setContentMode:",isize=>4);
    v!(label,"setTintColor:",Obj=>color(0xffffff));
}

pub fn tile(host: Obj, item: &Item, area: Rect, art: &mut artwork::Artwork) {
    render_tile(host, item, area, art, false)
}

// The same eight inks and shortened title as CatalogSleeveArtwork.SleevePrint.
fn printed_cover(card: Obj, item: &Item, w: f64, h: f64) {
    use dock_core::sleeve::{ink, printed_name, release_year, INKS};
    let (title, _) = printed_name(&item.title);
    let (a, b) = INKS[ink(title)];
    gradient(card, rect(0., 0., w, h), &[(a, 1.), (b, 1.)], false);
    let glyph = if item.kind == Kind::Series {
        "square.stack.3d.up.fill"
    } else {
        "film.fill"
    };
    let icon = image(
        card,
        rect(w * 0.33, w * 0.18, w * 0.34, w * 0.30),
        symbol(glyph, INK),
        true,
    );
    v!(icon,"setAlpha:",f64=>0.16);
    if w < 74. {
        return;
    }
    gradient(
        card,
        rect(0., h * 0.42, w, h * 0.58),
        &[(0, 0.), (0, 0.5)],
        false,
    );
    let inset = w * 0.09;
    let mut bottom = h - inset;
    if let Some(year) = release_year(item) {
        let size = (w * 0.075).max(10.);
        bottom -= size * 1.25;
        literal_lines(
            card,
            rect(inset, bottom, w - 2. * inset, size * 1.25),
            &year.to_string(),
            size,
            0.18,
            0xc0c0c0,
            1,
        );
        bottom -= w * 0.025;
    }
    let size = (w * 0.105).max(12.);
    let mut area = rect(
        inset,
        0.,
        w - 2. * inset,
        (bottom - w * 0.42).min(size * 5.),
    );
    let name = literal_lines(card, area, title, size, 0.44, INK, 4);
    let measured = send!(name,"sizeThatFits:",Point=>Point{x:area.w,y:area.h};Point);
    area.h = area.h.min(measured.y.ceil());
    area.y = bottom - area.h;
    v!(name,"setFrame:",Rect=>area);
}

// The wide home shelf and compact channel grid use different logo insets.
fn render_tile(host: Obj, item: &Item, area: Rect, art: &mut artwork::Artwork, home: bool) {
    let live = item.kind == Kind::Live;
    let card = panel(host, area, 0x0d111b, 1., if live { 12. } else { 5. });
    v!(card,"setClipsToBounds:",bool=>true);
    if live {
        v!(card,"setTag:",isize=>-120);
    }
    let colors = if live && !home {
        [(0x1a1f29, 1.), (0x0a0d12, 1.)]
    } else {
        [(0x242938, 0.82), (0x090b0f, 0.96)]
    };
    gradient(card, rect(0., 0., area.w, area.h), &colors, false);
    stroke(card, 0xffffff, 0.11, 1.);
    let art_enabled = live || !art.hide_posters;
    let local_art = item.url == "demo" || item.id == "demo_series";
    if !live && area.h >= area.w * 1.3 && !local_art && item.logo.is_empty() && art_enabled {
        printed_cover(card, item, area.w, area.h);
    } else if art_enabled && local_art {
        let r = if live && home {
            rect(area.w * 0.23, area.h * 0.22, area.w * 0.54, area.h * 0.56)
        } else if live {
            rect(area.w * 0.26, area.h * 0.26, area.w * 0.48, area.h * 0.48)
        } else {
            rect(0., 0., area.w, area.h)
        };
        demo::poster(card, item, r);
    } else if art_enabled && !item.logo.is_empty() {
        let r = if live && home {
            rect(area.w * 0.23, area.h * 0.22, area.w * 0.54, area.h * 0.56)
        } else if live {
            rect(area.w * 0.26, area.h * 0.25, area.w * 0.48, area.h * 0.5)
        } else {
            rect(0., 0., area.w, area.h)
        };
        let im = image(card, r, NIL, live);
        art.show(im, &item.logo);
    } else {
        let text = literal_lines(
            card,
            rect(8., area.h * 0.22, area.w - 16., area.h * 0.56),
            &item.title,
            if live { 23. } else { 18. },
            0.42,
            INK,
            4,
        );
        center(text)
    }
}
// Keep the spacing uniform in edit mode. The lifted button receives a
// little extra space, independent of the magnification preference.
const LIFT: f64 = 0.14;

fn slide_neighbor(b: Obj, old: Point, vertical: bool) {
    let end = send!(b,"center";Point);
    let layer = o!(b, "layer");
    let shown = o!(layer, "presentationLayer");
    let start = if shown.is_null() {
        old
    } else {
        send!(shown,"position";Point)
    };
    let (path, from, to) = if vertical {
        ("position.y", start.y, end.y)
    } else {
        ("position.x", start.x, end.x)
    };
    if (from - to).abs() < 0.5 {
        return;
    }
    let motion = o!(class("CABasicAnimation"),"animationWithKeyPath:",Obj=>string(path));
    v!(motion,"setFromValue:",Obj=>o!(class("NSNumber"),"numberWithDouble:",f64=>from));
    v!(motion,"setToValue:",Obj=>o!(class("NSNumber"),"numberWithDouble:",f64=>to));
    v!(motion,"setDuration:",f64=>0.16);
    v!(layer,"addAnimation:forKey:",Obj=>motion,Obj=>string("dock-slide"));
}

impl Tv {
    pub fn hit(&mut self, frame: Rect, tag: isize, title: &str) -> Obj {
        let b = o!(class("UIButton"),"buttonWithType:",isize=>0);
        v!(b,"setFrame:",Rect=>frame);
        v!(b,"setAccessibilityLabel:",Obj=>ui(title));
        v!(b,"setIsAccessibilityElement:",bool=>true);
        v!(b,"addTarget:action:forControlEvents:",Obj=>self.root,Obj=>sel("selectItem:\0"),usize=>1<<13);
        v!(self.canvas,"addSubview:",Obj=>b);
        self.add_control(b, tag);
        b
    }
    pub fn glyph(&mut self, r: Rect, tag: isize, text: &str, sys: &str) -> Obj {
        let b = self.hit(r, tag, text);
        let detail = matches!(self.desk.screen, Panel::Detail | Panel::Episodes);
        let plate = panel(
            b,
            rect(0., 0., r.w, r.h),
            0xffffff,
            if detail { 0.06 } else { 0.10 },
            if detail {
                14.
            } else if matches!(tag, 34 | 60 | 464 | 465) {
                16.
            } else {
                r.h * 0.46
            },
        );
        stroke(plate, 0xffffff, if detail { 0.22 } else { 0.16 }, 1.3);
        let side = if detail {
            if tag == 8 {
                21.
            } else if tag == 50 {
                25.
            } else {
                28.
            }
        } else {
            r.h * 0.51
        };
        image(
            b,
            rect((r.w - side) / 2., (r.h - side) / 2., side, side),
            symbol(sys, if detail && tag == 51 { 0xffdb0d } else { INK }),
            true,
        );
        b
    }
    pub fn dashboard(&mut self) {
        self.layout.custom = true;
        let c = self.canvas;
        crate::vibe::welcome(c);
        let title = label(c, rect(72., 38., 206., 42.), "VIBE PLAYER", 24., 0.62, INK);
        typography(title, 1.7, 0.);
        shadow(title);
        panel(c, rect(272., 49., 1., 20.), 0xffffff, 0.4, 0.);
        let source = self.hit(rect(285., 34., 655., 50.), 17, "Sources");
        lines(
            source,
            rect(6., 0., 642., 50.),
            &self.source_name,
            22.,
            0.23,
            0xe6e5e8,
            1,
        );
        let clock = lines(c, rect(1260., 33., 582., 50.), "", 22., 0.24, INK, 1);
        v!(clock,"setTextAlignment:",isize=>2);
        self.layout.clock = Some(clock);
        self.tick_clock();
        self.banner = lines(c, rect(72., 159., 1760., 88.), "", 56., 0.43, INK, 1);
        self.subhead = lines(c, rect(73., 238., 1670., 42.), "", 23., 0.12, 0xe8e8ec, 1);
        shadow(self.banner);
        shadow(self.subhead);
        self.dock(true);
        self.layout.summary = Some(lines(c, rect(72., 270., 1700., 44.), "", 22., 0.34, INK, 1));
        // A sparse shelf can end far to the left of the selected dock icon.
        // Bridge the otherwise empty space for both clicks and touch swipes.
        let guide = o!(class("UIFocusGuide"), "new");
        v!(c,"addLayoutGuide:",Obj=>guide);
        v!(guide,"setEnabled:",bool=>false);
        for (a, b, offset) in [
            (o!(guide, "leftAnchor"), o!(c, "leftAnchor"), 32.),
            (o!(guide, "rightAnchor"), o!(c, "rightAnchor"), -32.),
            (o!(guide, "topAnchor"), o!(c, "topAnchor"), 810.),
            (o!(guide, "bottomAnchor"), o!(c, "topAnchor"), 838.),
        ] {
            let rule = o!(a,"constraintEqualToAnchor:constant:",Obj=>b,f64=>offset);
            v!(rule,"setActive:",bool=>true);
        }
        self.layout.shelf_guide = guide;
        v!(guide, "release");
        // Recreate the same shelf before restoring focus from a detail or player.
        match self.focused_tag {
            700..=711 => self.update_home(self.desk.shelf_tab.max(9)),
            290 | 24 | 17 => self.update_home(9),
            _ => {}
        }
    }
    fn tick_clock(&mut self) {
        if let Some(clock) = self.layout.clock {
            let time = now();
            if time / 60 != self.layout.clock_min {
                self.layout.clock_min = time / 60;
                let date = format!("{}   {}", local_day(time), time_clock());
                v!(clock,"setText:",Obj=>string(&date));
                self.layout.scene_ink.recolor(self.canvas, clock);
            }
        }
    }
    pub fn tick_desktop(&mut self) {
        if let Some(fan) = self.layout.fan.as_mut() {
            fan.art.tick();
        }
        self.slide_tick();
        if let Some(art) = self.layout.art.filter(|_| self.library.settings.artwork) {
            self.layout.ink.update(art, &self.layout.headline, false);
        }
        self.tick_clock();
        if let Some(scene) = self.layout.case_scene.as_mut() {
            scene.tick();
        }
        if let Some((at, id, image)) = self.layout.scene {
            if at.elapsed().as_millis() >= if is_hd() { 650 } else { 360 } {
                self.layout.scene = None;
                let item = &self.catalog.items[id];
                if !self.art.hide_posters {
                    let scene = self.art.scene(item).map(str::to_owned);
                    self.art.banner(image, scene.as_deref(), &item.logo);
                }
                if item.kind == Kind::Movie && self.layout.pending_meta.is_none() {
                    if let Some(src @ Source::Xtream { .. }) = self.source.clone() {
                        let item = item.clone();
                        let (tx, rx) = channel();
                        self.layout.pending_meta = Some(rx);
                        std::thread::spawn(move || {
                            let _ = tx.send((id, dock_core::movie_info(&src, &item).ok()));
                        });
                    }
                }
            }
        }
        if let Some(rx) = &self.layout.pending_meta {
            match rx.try_recv() {
                Ok((id, m)) => {
                    self.layout.pending_meta = None;
                    if self.layout.focus_index == Some(id) {
                        if let Some(m) = m {
                            let item = &self.catalog.items[id];
                            if let (Some(image), Some(wide)) =
                                (self.layout.art, m.backdrop.as_deref())
                            {
                                if !self.art.hide_posters && self.art.scene(item) != Some(wide) {
                                    self.art.remember_scene(item, wide);
                                    self.art.banner(image, Some(wide), &item.logo);
                                    self.update_panorama(id, wide);
                                }
                            }
                            self.headline(id, Some(&m));
                        }
                    } else if let (Some(next), Some(image)) =
                        (self.layout.focus_index, self.layout.art)
                    {
                        self.layout.scene = Some((Instant::now(), next, image));
                    }
                }
                Err(TryRecvError::Disconnected) => self.layout.pending_meta = None,
                _ => {}
            }
        }
    }
    fn library_shelf(&mut self) {
        let container = view(self.canvas, "UIView", rect(0., 0., 1920., 810.));
        self.layout.library_panel = container;
        v!(container,"setUserInteractionEnabled:",bool=>false);
        label(
            container,
            rect(72., 99., 1290., 90.),
            "Bibliothèque",
            62.,
            0.53,
            INK,
        );
        self.line_choice(
            rect(
                if self.library.child { 1605. } else { 1265. },
                115.,
                244.,
                64.,
            ),
            "Profils",
            24,
            "person.2.fill",
            INK,
            false,
        );
        if !self.library.child {
            self.line_choice(
                rect(1535., 115., 316., 64.),
                "Ajouter une source",
                290,
                "plus",
                INK,
                false,
            );
        }
        let filters = [1, 2, 3].map(|tab| {
            self.library
                .group_filter
                .get(&format!("{}-{tab}", self.source_id))
        });
        let allowed = |i: usize| {
            let item = &self.catalog.items[i];
            let slot = match item.kind {
                Kind::Live => 0,
                Kind::Movie => 1,
                _ => 2,
            };
            self.library.permits(&self.source_id, item)
                && filters[slot].is_none_or(|f| editions::matches_filter(f, self.index.locales[i]))
        };
        let resume: Vec<_> = self
            .library
            .recent
            .iter()
            .filter_map(|key| {
                let &i = self.index.lookup.get(key)?;
                let progress = self.library.library_progress(key)?;
                allowed(i).then_some((i, progress))
            })
            .take(4)
            .collect();
        let latest: Vec<_> = self
            .index
            .latest
            .iter()
            .copied()
            .filter(|&i| allowed(i))
            .take(8)
            .collect();
        let live = latest.is_empty();
        let latest = if live {
            self.index
                .home_live
                .iter()
                .copied()
                .filter(|&i| allowed(i))
                .take(4)
                .collect()
        } else {
            latest
        };
        self.layout.list.clear();
        if !resume.is_empty() {
            label(
                container,
                rect(72., 190., 1300., 46.),
                "À reprendre",
                30.,
                0.46,
                INK,
            );
            for (n, (i, progress)) in resume.iter().copied().enumerate() {
                let item = self.catalog.items[i].clone();
                let b = self.hit(
                    rect(72. + n as f64 * 450., 244., 426., 194.),
                    700 + n as isize,
                    &item.title,
                );
                self.layout.list.push(i);
                render_tile(b, &item, rect(0., 0., 426., 194.), &mut self.art, true);
                panel(b, rect(0., 138., 426., 56.), 0, 0.78, 5.);
                literal_lines(b, rect(14., 139., 398., 49.), &item.title, 23., 0.4, INK, 1);
                panel(b, rect(5., 188., 416. * progress, 5.), TEAL, 1., 2.);
            }
        }
        let top = if resume.is_empty() { 211. } else { 449. };
        let (w, h, gap) = if live {
            (426., 218., 450.)
        } else if resume.is_empty() {
            (202., 303., 225.)
        } else {
            (197., 295., 225.)
        };
        label(
            container,
            rect(72., top, 1400., 49.),
            if live {
                "Télévision"
            } else {
                "Ajouts récents"
            },
            32.,
            0.5,
            INK,
        );
        for (n, i) in latest.into_iter().enumerate() {
            let item = self.catalog.items[i].clone();
            let columns = if live { 4 } else { 8 };
            let y = top + 55. + (n / columns) as f64 * (h + 20.);
            if y + h > 804. {
                break;
            }
            let b = self.hit(
                rect(72. + (n % columns) as f64 * gap, y, w, h),
                700 + self.layout.list.len() as isize,
                &item.title,
            );
            self.layout.list.push(i);
            render_tile(b, &item, rect(0., 0., w, h), &mut self.art, true);
        }
    }

    pub fn update_home(&mut self, tag: isize) {
        if self.banner.is_null() {
            return;
        }
        if !self.layout.library_panel.is_null()
            && (matches!(tag, 9 | 290 | 17 | 24) || (700..712).contains(&tag))
        {
            return;
        }
        if (700..712).contains(&tag) {
            if let Some(&id) = self.layout.list.get((tag - 700) as usize) {
                let item = &self.catalog.items[id];
                v!(self.banner,"setText:",Obj=>string(&item.title));
                v!(self.subhead,"setText:",Obj=>string(&item.group));
                self.layout.scene_ink.recolor(self.canvas, self.banner);
                self.layout.scene_ink.recolor(self.canvas, self.subhead);
            }
            return;
        }
        if tag == 17 {
            return;
        }
        let library = matches!(tag, 9 | 290 | 24);
        self.desk.shelf_tab = if library { 9 } else { tag };
        if !self.layout.library_panel.is_null() {
            v!(self.layout.library_panel, "removeFromSuperview");
            self.layout.library_panel = NIL;
        }
        for item in [
            self.banner,
            self.subhead,
            self.layout.summary.unwrap_or(NIL),
        ] {
            v!(item,"setHidden:",bool=>library);
        }
        let (heading, subtitle, caption) = if (510..=514).contains(&tag) {
            let Some(list) = self
                .layout
                .folder_links
                .get((tag - 510) as usize)
                .and_then(|&i| self.library.lists.get(i))
            else {
                return;
            };
            (list.name.clone(), language::text("Favoris").into(), "")
        } else if tag >= 500 {
            if let Some(item) = self
                .desk
                .quick
                .get((tag - 500) as usize)
                .and_then(|i| self.catalog.items.get(*i))
            {
                (item.title.clone(), item.group.clone(), "")
            } else {
                return;
            }
        } else {
            let d = destination(tag);
            let count = |n: usize, one: &str, many: &str| {
                format!("{n} {}", language::text(if n == 1 { one } else { many }))
            };
            let (subtitle, row) = match tag {
                11 => (
                    count(self.desk.counts[1], "chaîne en direct", "chaînes en direct"),
                    "En direct",
                ),
                12 => (count(self.desk.counts[2], "film", "films"), "À découvrir"),
                13 => (count(self.desk.counts[3], "série", "séries"), "À découvrir"),
                14 => (
                    count(
                        self.library.data.favorites.len(),
                        "titre favori",
                        "titres favoris",
                    ),
                    "Favoris",
                ),
                16 => ("Sources, apparence, lecture et télécommande".into(), ""),
                10 => (
                    count(self.desk.counts[0], "titre à explorer", "titres à explorer"),
                    "",
                ),
                17 => (
                    count(
                        self.sources.entries.len(),
                        "source enregistrée sur cette Apple TV",
                        "sources enregistrées sur cette Apple TV",
                    ),
                    "",
                ),
                24 => (format!("Profil actif   ·   {}", self.library.name), ""),
                _ => ("Raccourcis et dossiers du dock".into(), ""),
            };
            (
                match tag {
                    11 => "Télévision",
                    _ => d.0,
                }
                .to_string(),
                subtitle,
                row,
            )
        };
        v!(self.banner,"setText:",Obj=>if tag>=500{string(&heading)}else{ui(&heading)});
        v!(self.subhead,"setText:",Obj=>if tag>=500{string(&subtitle)}else{ui(&subtitle)});
        let previous = self.layout.picture;
        self.layout.space = space(tag);
        self.layout.picture = self.background_name(space(tag), now());
        v!(self.wall,"setImage:",Obj=>self.background(space(tag)));
        if let Some(label) = self.layout.summary {
            v!(label,"setText:",Obj=>ui(caption));
        }
        self.preview_target = None;
        self.preview = None;
        self.buttons.retain(|&(t, b)| {
            if (700..712).contains(&t) || matches!(t, 290 | 24) {
                // Focus can rebuild the shelf while the dock still needs
                // the same logos. Withdraw just this button's image views.
                self.art.detach(b);
                v!(b, "removeFromSuperview");
                false
            } else {
                true
            }
        });
        if library {
            return self.library_shelf();
        }
        let kind = match tag {
            11 => Some(Kind::Live),
            12 => Some(Kind::Movie),
            13 => Some(Kind::Series),
            _ => None,
        };
        let personal = &self.library.current;
        let mut rows: Vec<_> = if matches!(tag, 12 | 13) {
            let source = &self.index.home_titles[(tag - 12) as usize];
            catalog_cards::discover(source.len(), now().div_euclid(86400))
                .map(|pos| source[pos])
                .filter(|&i| personal.permits(&self.source_id, &self.catalog.items[i]))
                .take(6)
                .collect()
        } else if tag == 14 || kind.is_some() {
            self.catalog
                .items
                .iter()
                .enumerate()
                .filter(|(i, item)| {
                    (if tag == 14 {
                        personal.data.favorites.contains(&self.index.keys[*i])
                    } else {
                        kind == Some(item.kind)
                    }) && (!personal.child && personal.hidden.is_empty()
                        || personal.permits(&self.source_id, item))
                })
                .take(48)
                .map(|(i, _)| i)
                .collect()
        } else {
            vec![]
        };
        let live = tag == 11;
        // Both shelves span the same six columns. The TV shelf has room
        // for two 16:9 rows including channel names and guide information.
        if live {
            let mut ranks = std::collections::HashMap::new();
            for &id in &rows {
                let rank = ranks.len();
                ranks
                    .entry(self.catalog.items[id].group.as_str())
                    .or_insert(rank);
            }
            rows.sort_by_key(|&id| {
                (
                    !personal.data.favorites.contains(&self.index.keys[id]),
                    ranks[self.catalog.items[id].group.as_str()],
                )
            });
        }
        rows.truncate(if live { 12 } else { 6 });
        self.layout.list = rows.clone();
        let instant = now();
        for (n, &id) in rows.iter().enumerate() {
            let item = self.catalog.items[id].clone();
            let (w, h) = if live { (272., 153.) } else { (274., 411.) };
            let (column, row) = (n % 6, n / 6);
            let visible = (rows.len() - row * 6).min(6);
            let left = (1920. - (visible as f64 * (w + 26.) - 26.)) / 2.;
            let b = self.hit(
                rect(
                    left + column as f64 * (w + 26.),
                    if live { 338. + row as f64 * 213. } else { 337. },
                    w,
                    h + if live { 49.25 } else { 0. },
                ),
                700 + n as isize,
                &item.title,
            );
            render_tile(b, &item, rect(0., 0., w, h), &mut self.art, true);
            if live {
                let info = epg::on_air(self.guide.rows(id, &item), instant);
                if self.library.data.favorites.contains(&self.index.keys[id]) {
                    let star = panel(b, rect(w - 39., 9., 30., 30.), 0, 0.75, 15.);
                    image(
                        star,
                        rect(7., 7., 16., 16.),
                        symbol("star.fill", GOLD),
                        true,
                    );
                }
                if let Some(fraction) = info.progress {
                    panel(b, rect(5., h - 5., w - 10., 5.), INK, 0.24, 2.5);
                    panel(
                        b,
                        rect(5., h - 5., (w - 10.) * fraction.clamp(0.02, 1.), 5.),
                        TEAL,
                        1.,
                        2.5,
                    );
                }
                let detail = info
                    .current
                    .filter(|p| !p.title.trim().is_empty())
                    .map_or(item.group.as_str(), |p| p.title.as_str());
                v!(b,"setAccessibilityLabel:",Obj=>string(&format!("{}, {detail}",item.title)));
                shadow(literal_lines(
                    b,
                    rect(4., h + 7., w - 8., 22.5),
                    &item.title,
                    18.,
                    0.22,
                    INK,
                    1,
                ));
                shadow(literal_lines(
                    b,
                    rect(4., h + 30.5, w - 8., 18.75),
                    detail,
                    15.,
                    0.08,
                    0xceced2,
                    1,
                ));
            }
        }
        if self.layout.scene_ink.ready() {
            if self.layout.picture != previous {
                self.refresh_ink();
            } else {
                self.layout.scene_ink.recolor(self.canvas, self.banner);
                self.layout.scene_ink.recolor(self.canvas, self.subhead);
                if let Some(label) = self.layout.summary {
                    self.layout.scene_ink.recolor(self.canvas, label);
                }
            }
        }
    }
    #[cfg(target_abi = "sim")]
    pub fn probe_dock_material(&mut self) {
        let theme = if arg("--vivid") {
            "Couleurs"
        } else if arg("--floating") {
            "Sans fond"
        } else {
            "Verre"
        };
        self.library.settings.theme = THEMES.iter().position(|v| v.0 == theme).unwrap();
        if arg("--compact") {
            self.switch(12);
        } else {
            self.home();
        }
        assert_eq!(self.theme().0, theme);
        if arg("--compact") {
            assert_eq!(self.dock_tags(), DESTINATIONS);
        } else {
            assert_eq!(self.dock_tags(), [9, 12, 13, 11, 10, 14, 16]);
        }
        if theme == "Couleurs" {
            assert!(self.layout.vivid);
            for (tag, _, surface, _) in &self.layout.dock {
                let icon = o!(o!(*surface, "subviews"), "lastObject");
                assert!(send!(icon,"isKindOfClass:",Obj=>class("UIImageView");bool));
                assert!(!o!(icon, "image").is_null());
                assert!(send!(o!(icon,"tintColor"),"isEqual:",Obj=>color(0xffffff);bool));
                assert_ne!(vivid_tint(*tag, true), vivid_tint(*tag, false));
            }
            if arg("--compact") {
                assert_eq!(self.desk.current, 12);
                let indicator = o!(self.control(12),"viewWithTag:",isize=>-54);
                assert!(!indicator.is_null());
                assert!(
                    send!(o!(indicator,"backgroundColor"),"isEqual:",Obj=>color(0xffffff);bool)
                );
                eprintln!(
                    "PASS Couleurs compact, six symboles blancs et indicateur blanc des films"
                );
            }
        }
        let area = self.layout.plate.unwrap();
        let children = o!(self.canvas, "subviews");
        let plate = (0..send!(children,"count";usize))
            .map(|i| o!(children,"objectAtIndex:",usize=>i))
            .find(|&v| {
                let r = send!(v,"frame";Rect);
                r.x == area.x && r.y == area.y && r.w == area.w && r.h == area.h
            });
        if theme == "Sans fond" {
            assert!(plate.is_none());
            eprintln!("PASS dock Sans fond sans plaque, six destinations");
            return;
        }
        let pane = plate.expect("Plaque du dock");
        let effect_view = o!(o!(pane, "subviews"), "firstObject");
        assert!(send!(effect_view,"isKindOfClass:",Obj=>class("UIVisualEffectView");bool));
        assert!(!send!(effect_view,"isHidden";bool) && send!(effect_view,"alpha";f64) > 0.);
        let material = if is_hd() {
            "UIBlurEffect"
        } else {
            "UIGlassEffect"
        };
        let effect = o!(effect_view, "effect");
        assert!(send!(effect,"isKindOfClass:",Obj=>class(material);bool));
        eprintln!(
            "PASS dock {theme} avec plaque {material} de {} × {} et six destinations",
            area.w, area.h
        );
    }

    pub fn dock(&mut self, home: bool) {
        let s = &self.library.settings;
        let c = self.canvas;
        let edge = if home || self.desk.temp_dock {
            0
        } else {
            s.edge % 5
        };
        let vertical = edge == 2 || edge == 3;
        let mut order = if let Some(mv) = &self.desk.dock_move {
            move_dock_slot(&mv.original, mv.start_slot, mv.slot)
        } else {
            s.dock_destinations(home, self.desk.counts[1] > 0)
        };
        if home {
            order.insert(0, 9);
        }
        let mut quick = vec![];
        for id in
            self.library
                .pinned
                .iter()
                .chain(
                    self.library
                        .recent
                        .iter()
                        .take(if s.show_recent { 3 } else { 0 }),
                )
        {
            if let Some(&idx) = self.index.lookup.get(id) {
                if self
                    .library
                    .permits(&self.source_id, &self.catalog.items[idx])
                    && !quick.contains(&idx)
                {
                    quick.push(idx)
                }
            }
        }
        self.desk.quick = quick;
        let count = self.desk.quick.len();
        let folders = self.library.lists.iter().any(|e| e.pinned);
        let max = if vertical { 8 } else { 12 };
        let limit = if folders || count > max - order.len() {
            max - order.len() - 1
        } else {
            max - order.len()
        };
        // Keep a direct folder anchor even on a side dock, plus More for overflow.
        self.layout.folder_links = self
            .library
            .lists
            .iter()
            .enumerate()
            .filter_map(|(i, l)| l.pinned.then_some(i))
            .take(limit)
            .collect();
        let limit = limit - self.layout.folder_links.len();
        let active_folder = self.desk.current == 14
            && self
                .desk
                .list
                .is_some_and(|i| self.layout.folder_links.contains(&i));
        for i in 0..self.layout.folder_links.len() {
            order.push(510 + i as isize)
        }
        for i in 0..count.min(limit) {
            order.push(500 + i as isize)
        }
        if count > limit || folders {
            order.push(69);
        }
        let skin = self.dock_skin();
        let n = order.len() as f64;
        let plate = if home {
            let width = (1248. + (n - 6.) * 154.).min(1760.);
            rect(960. - width / 2., 824., width, 218.)
        } else if vertical {
            rect(
                if edge == 2 { 44. } else { 1750. },
                540. - (n * 106. + 20.) / 2.,
                126.,
                n * 106. + 20.,
            )
        } else {
            let width = n * 105. + 18.;
            rect(
                960. - width / 2.,
                if edge == 1 { 39. } else { 915. },
                width,
                126.,
            )
        };
        self.layout.plate = Some(plate);
        self.layout.vivid = skin.0 == "Couleurs";
        if skin.0 != "Sans fond" {
            let bar = surface::plate(
                c,
                plate,
                if home { 59. } else { 33. },
                skin,
                surface::Surface::Dock,
            );
            self.layout.dock_plate = bar;
            if self.desk.temp_dock {
                v!(o!(bar,"layer"),"setZPosition:",f64=>12.);
            }
            if home && is_hd() {
                stroke(bar, INK, 0.075, 1.);
            }
            if !skin.3.is_empty() && !vertical {
                let b = image(
                    bar,
                    rect(0., 0., plate.w, plate.h),
                    asset(&format!("DockPacks/plate-{}.heic", skin.3)),
                    false,
                );
                v!(b,"setAlpha:",f64=>0.60);
                v!(o!(b,"layer"),"setCornerRadius:",f64=>if home{59.}else{33.});
            }
        }
        for (i, &tag) in order.iter().enumerate() {
            let (title, sys, native) = destination(tag);
            let folder = if (510..=514).contains(&tag) {
                let idx = self.layout.folder_links[(tag - 510) as usize];
                let l = &self.library.lists[idx];
                let icons = presentation::FOLDER_ICONS;
                Some((idx, l.name.clone(), icons[l.icon % icons.len()]))
            } else {
                None
            };
            let item = if (500..=509).contains(&tag) {
                self.desk
                    .quick
                    .get((tag - 500) as usize)
                    .map(|&id| self.catalog.items[id].clone())
            } else {
                None
            };
            let title = item.as_ref().map_or(title, |v| &v.title);
            let title = folder.as_ref().map_or(title, |f| &f.1);
            let (w, side) = if home {
                catalog_cards::home_dock_sizes(plate.w, order.len())
            } else {
                (100., 68.)
            };
            let h = if home { 180. } else { 110. };
            let x = if vertical {
                plate.x + (plate.w - w) / 2.
            } else {
                plate.x + plate.w * (i as f64 + 0.5) / n - w / 2.
            };
            let y = if vertical {
                plate.y + plate.h * (i as f64 + 0.5) / n - h / 2.
            } else {
                plate.y + (plate.h - h) / 2.
            };
            let b = self.hit(rect(x, y, w, h), tag, title);
            if self.desk.temp_dock {
                v!(o!(b,"layer"),"setZPosition:",f64=>13.);
            }
            let floating = skin.0 == "Sans fond";
            if !floating {
                dock_halo(b, side, palette(tag));
            }
            let surface = panel(
                b,
                rect(
                    (w - side) / 2.,
                    if home { 72. - side / 2. } else { 6. },
                    side,
                    side,
                ),
                palette(tag),
                0.4,
                side * 0.285,
            );
            let icon = if !skin.3.is_empty() && !native.is_empty() {
                asset(&format!("DockPacks/{}-{native}.heic", skin.3))
            } else {
                NIL
            };
            let active = match &folder {
                Some((idx, _, _)) => active_folder && self.desk.list == Some(*idx),
                None => !active_folder && self.desk.current == tag,
            };
            let name = match tag {
                11 => "tv.fill",
                12 => "film.fill",
                13 => "square.stack.3d.up.fill",
                _ => folder.as_ref().map_or(sys, |f| f.2),
            };
            if let Some(it) = &item {
                v!(surface,"setClipsToBounds:",bool=>true);
                let width = if it.kind == Kind::Live {
                    side
                } else {
                    side * 2. / 3.
                };
                render_tile(
                    surface,
                    it,
                    rect((side - width) / 2., 0., width, side),
                    &mut self.art,
                    true,
                );
            } else if !icon.is_null() {
                image(surface, rect(0., 0., side, side), icon, true);
            } else if floating {
                paint(surface, 0, 0.4, side * 0.285);
                let tint = if active { palette(tag) } else { INK };
                image(
                    surface,
                    rect(side * 0.21, side * 0.21, side * 0.58, side * 0.58),
                    symbol(name, tint),
                    true,
                );
            } else if self.layout.vivid && matches!(tag, 10..=14 | 16) {
                vivid_destination(surface, side, home, tag, active, name);
            } else {
                gradient(
                    surface,
                    rect(0., 0., side, side),
                    &[(palette(tag), 0.52), (palette(tag), 0.18)],
                    false,
                );
                v!(surface,"setClipsToBounds:",bool=>true);
                stroke(surface, 0xffffff, 0.31, 1.5);
                image(
                    surface,
                    rect(side * 0.17, side * 0.17, side * 0.66, side * 0.66),
                    symbol(name, 0xffffff),
                    true,
                );
            }
            let l = lines(
                b,
                rect(-3., h - 37., w + 6., 32.),
                title,
                if home { 19.5 } else { 18. },
                0.32,
                if surface::dock_ink(skin) != INK {
                    surface::dock_ink(skin)
                } else if self.layout.vivid {
                    0xffffff
                } else if active {
                    palette(tag)
                } else {
                    INK
                },
                1,
            );
            if folder.is_some() || item.is_some() {
                v!(l,"setText:",Obj=>string(title));
                v!(b,"setAccessibilityLabel:",Obj=>string(title));
            }
            center(l);
            if self.layout.vivid {
                v!(l,"setTextColor:",Obj=>opacity(0xffffff,0.88));
            }
            if active && self.layout.vivid {
                let mark = match edge {
                    1 => rect(w / 2. - 8., -6.5, 16., 3.5),
                    2 => rect(-6.5, h / 2. - 8., 3.5, 16.),
                    3 => rect(w + 3., h / 2. - 8., 3.5, 16.),
                    _ => rect(w / 2. - 8., h + 3., 16., 3.5),
                };
                let indicator = panel(b, mark, 0xffffff, 1., 1.75);
                v!(indicator,"setTag:",isize=>-54);
            } else if active {
                panel(b, rect(w / 2. - 8., h - 1., 16., 3.), palette(tag), 1., 1.5);
            }
            self.layout.dock.push((tag, b, surface, l))
        }
    }
    pub fn highlight(&mut self) {
        let button = self.focus;
        let tag = self.focused_tag;
        let home = self.desk.screen == Panel::Home;
        let s = &self.library.settings;
        let selected = self.layout.dock.iter().position(|v| v.1 == button);
        // The dock geometry only depends on the selected dock item. A move
        // inside the catalogue changes two focus rings, not the whole scene.
        let previous = self.layout.highlighted;
        self.layout.highlighted = button;
        let incremental = self.desk.screen == Panel::Browse && !previous.is_null();
        let update_dock = !incremental
            || selected.is_some()
            || self.layout.dock.iter().any(|entry| entry.1 == previous);
        if let Some(r) = self.layout.plate.filter(|_| update_dock) {
            let floating = self.dock_skin().0 == "Sans fond";
            let mut weights = Vec::new();
            for i in 0..self.layout.dock.len() {
                if let Some(mv) = &self.desk.dock_move {
                    weights.push(if self.layout.dock[i].0 == mv.tag {
                        1. + LIFT
                    } else {
                        1.
                    });
                    continue;
                }
                let delta = selected.map_or(3, |at| at.abs_diff(i));
                let zoom = [0., 0.56, 1., 1.2, 1.35][s.loupe % 5]
                    * if home {
                        0.67
                    } else if floating {
                        0.42
                    } else {
                        1.
                    };
                weights.push(
                    1. + zoom
                        * if delta == 0 {
                            if home {
                                0.41
                            } else {
                                0.34
                            }
                        } else if delta == 1 {
                            if home {
                                0.30
                            } else {
                                0.21
                            }
                        } else {
                            0.
                        },
                );
            }
            let vertical = !home && r.h > r.w;
            let span = if vertical {
                r.h - 20.
            } else {
                r.w - if home { 27. } else { 18. }
            };
            let unit = span / weights.iter().sum::<f64>();
            let mut pos = if vertical {
                r.y + 10.
            } else {
                r.x + if home { 11. } else { 9. }
            };
            for (i, &(t, b, surface, l)) in self.layout.dock.iter().enumerate() {
                let z = weights[i];
                let (cell, side) = if home {
                    catalog_cards::home_dock_sizes(r.w, self.layout.dock.len())
                } else {
                    (100., 68.)
                };
                if vertical {
                    v!(b,"setCenter:",Point=>Point{x:r.x+r.w/2.,y:pos+unit*z*0.5});
                } else {
                    v!(b,"setCenter:",Point=>Point{x:pos+unit*z*0.5,y:r.y+r.h/2.});
                }
                pos += unit * z;
                let jiggling = self.desk.dock_move.as_ref().is_some_and(|m| m.tag == t);
                set_jiggle(b, jiggling);
                let layer = o!(b, "layer");
                v!(layer,"setZPosition:",f64=>if jiggling {15.} else if self.desk.temp_dock {13.} else {0.});
                let selected = b == button;
                let lifted = jiggling || (selected && s.focus % 3 == 2);
                let edge = if home || self.desk.temp_dock {
                    0
                } else {
                    s.edge % 5
                };
                let rise = if lifted { side * 0.1 } else { 0. };
                let mut surface_center = Point {
                    x: cell / 2.,
                    y: if home {
                        72. - side * 0.75 * (z - 1.)
                    } else {
                        40. - side * 0.53 * (z - 1.)
                    },
                };
                match edge {
                    1 => surface_center.y += rise,
                    2 => surface_center.x += rise,
                    3 => surface_center.x -= rise,
                    _ => surface_center.y -= rise,
                }
                let vivid = self.layout.vivid && matches!(t, 10..=14 | 16);
                if vivid {
                    v!(layer,"setShadowColor:",Obj=>o!(color(0),"CGColor"));
                    v!(layer,"setShadowRadius:",f64=>5.);
                    v!(layer,"setShadowOffset:",Point=>Point{x:0.,y:3.});
                    v!(layer,"setShadowOpacity:",f32=>0.35);
                } else {
                    v!(layer,"setShadowColor:",Obj=>o!(color(if lifted{0}else{palette(t)}),"CGColor"));
                    v!(layer,"setShadowRadius:",f64=>if home{16.}else{6.});
                    v!(layer,"setShadowOpacity:",f32=>if lifted{0.6}else if home{0.22}else if self.desk.current==t{0.30}else{0.12});
                }
                let halo = o!(b,"viewWithTag:",isize=>-44);
                v!(halo,"setHidden:",bool=>!(selected && s.focus%3==1));
                for view in [surface, halo] {
                    v!(view,"setCenter:",Point=>surface_center);
                    scale(view, z);
                }
                if jiggling || (selected && s.focus.is_multiple_of(3)) {
                    stroke(surface, settings::COLORS[s.color % 8].1, 1., 4.);
                } else if vivid {
                    stroke(surface, 0, 0., 0.);
                } else {
                    stroke(surface, INK, 0.31, 1.);
                }
                v!(l,"setCenter:",Point=>Point{x:surface_center.x,y:if home{157.-24.*(z-1.)}else{89.}});
                let font_size = if home { 19.5 + (z - 1.) * 10. } else { 18. };
                v!(l,"setFont:",Obj=>font(font_size,if selected{0.40}else{0.2}));
                if vivid || floating {
                    continue;
                }
                let focused_alpha = if selected && s.focus % 3 == 1 {
                    0.42
                } else if self.desk.current == t {
                    0.36
                } else {
                    0.13
                };
                v!(surface,"setBackgroundColor:",Obj=>opacity(palette(t),focused_alpha));
            }
        }
        for &(t, b) in &self.buttons {
            if incremental && b != previous && b != button {
                continue;
            }
            if self.layout.dock.iter().any(|v| v.1 == b) {
                continue;
            }
            let focused = button == b;
            if self.desk.screen == Panel::AddSource && (3200..=3203).contains(&t) {
                paint(b, INK, if focused { 0.98 } else { 0.09 }, 24.);
                for (id, ink) in [(-332, INK), (-333, 0xc3cfdd)] {
                    let text = o!(b,"viewWithTag:",isize=>id);
                    v!(text,"setTextColor:",Obj=>color(if focused{0x101b29}else{ink}));
                }
                continue;
            }
            if self.desk.screen == Panel::Connect && (291..=295).contains(&t) {
                // UIKit supplies the light field fill on focus.
                v!(o!(b,"layer"),"setCornerRadius:",f64=>36.5);
                v!(b,"setTransform:",Scale=>Scale{a:if focused{1.006}else{1.},b:0.,c:0.,d:if focused{1.09}else{1.},tx:0.,ty:if focused{-1.}else{0.}});
                continue;
            }
            let is_card = (100..desk::BROWSE_TILE_END).contains(&t) || (700..712).contains(&t);
            let channel = is_card && !o!(b,"viewWithTag:",isize=>-120).is_null();
            let live = channel || home;
            if is_card && !live && !s.look.is_sleeve() {
                let surface = o!(b,"viewWithTag:",isize=>catalogue::CARD_SURFACE);
                if !surface.is_null() {
                    v!(surface,"setBackgroundColor:",Obj=>opacity(0,if focused {0.62} else {0.46}));
                    stroke(surface, INK, if focused { 0. } else { 0.10 }, 1.);
                }
            }
            if channel && !home {
                v!(b,"setBackgroundColor:",Obj=>opacity(0x090b11,if focused{1.}else{0.}));
            }
            let l = o!(b, "layer");
            v!(l,"setZPosition:",f64=>if focused{7.}else{0.});
            v!(l,"setCornerRadius:",f64=>if is_card{if live{18.}else{13.}}else{14.});
            let frame = if is_card {
                o!(b,"viewWithTag:",isize=>-121)
            } else {
                NIL
            };
            stroke(
                if frame.is_null() { b } else { frame },
                settings::COLORS[s.color % 8].1,
                1.,
                if focused {
                    if is_card {
                        5.
                    } else {
                        4.
                    }
                } else {
                    0.
                },
            );
            if t != 950 && matches!(self.desk.screen, Panel::Detail | Panel::Episodes) {
                paint(
                    b,
                    if focused { 0xd60918 } else { 0x050505 },
                    if focused { 0.91 } else { 0.45 },
                    14.,
                );
            }
            if is_card {
                scale(
                    b,
                    if focused {
                        if home {
                            1.07
                        } else if live || s.sleeve_names && s.look == CatalogLook::Sleeves {
                            1.06
                        } else if s.look == CatalogLook::Sleeves && s.edge % 5 == 4 {
                            1.15
                        } else {
                            s.look.scale()
                        }
                    } else {
                        1.
                    },
                )
            }
        }
        self.preview_target = None;
        let id = if (100..desk::BROWSE_TILE_END).contains(&tag) && self.desk.screen == Panel::Browse
        {
            self.browse_item_for_tag(tag)
        } else if (700..712).contains(&tag) && home {
            self.layout.list.get((tag - 700) as usize).copied()
        } else {
            None
        };
        if let Some(id) = id {
            if self
                .preview
                .as_ref()
                .is_some_and(|old| old.showing(&self.catalog.items[id]))
            {
                return;
            }
            self.preview = None;
            if self.catalog.items[id].kind == Kind::Live {
                if s.preview_on(is_hd()) {
                    self.preview_target = Some((Instant::now(), id, button))
                }
            } else if !home && self.layout.focus_index != Some(id) {
                // Preserve the enriched text and the artwork already displayed.
                self.headline(id, None)
            }
        }
        if matches!(self.desk.screen, Panel::Detail | Panel::Episodes) {
            let hint=match tag{950=>"Boîtier 3D     ·     OK pour examiner les deux faces".into(),57=>format!("Enchaîner les épisodes   ·   {}",if self.library.settings.autoplay{"Activé"}else{"Désactivé"}),53=>format!("Lecteur   ·   {}",ENGINES[self.library.engine%3]),51=>"Ajouter aux favoris ou retirer le titre".into(),26=>"Lire la description complète".into(),23=>"Favoris, listes et dock".into(),52=>"Recommencer au début".into(),59=>"Marquer comme vu ou non vu".into(),280=>"Accès enfants".into(),28=>"Recherche en ligne".into(),27=>if self.sleeve.show{"Revoir la jaquette".into()}else{"Bande-annonce".into()},_=>"Directions : choisir   ·   Valider : ouvrir   ·   Lecture : regarder   ·   Retour : fermer".into()};
            if let Some(note) = self.layout.summary {
                v!(note,"setText:",Obj=>ui(&hint));
            }
        }
        if self.desk.screen == Panel::Guide {
            self.programme_preview(tag);
        }
        if self.desk.screen == Panel::Episodes {
            self.clip_focus(tag);
        }
        if self.desk.screen == Panel::Settings
            && (800..810).contains(&tag)
            && self.desk.section != (tag - 800) as usize
        {
            self.settings_section((tag - 800) as usize);
        }
    }

    pub(crate) fn dock_button(&self, tag: isize) -> Obj {
        self.layout
            .dock
            .iter()
            .find(|&&(t, _, _, _)| t == tag)
            .or_else(|| self.layout.dock.first())
            .map_or(NIL, |&(_, b, _, _)| b)
    }

    pub(crate) fn show_temp_dock_in_place(&mut self) {
        if self.desk.temp_dock && !self.layout.dock.is_empty() {
            return;
        }
        self.desk.temp_dock = true;
        if self.layout.dock.is_empty() {
            self.dock(false);
        }
        if !self.layout.zone_parts[1].is_null() {
            v!(self.layout.zone_parts[1],"setHidden:",bool=>false);
        }
        v!(self.menu,"setEnabled:",bool=>true);
    }

    pub(crate) fn hide_temp_dock_in_place(&mut self) {
        if !self.desk.temp_dock {
            return;
        }
        self.desk.temp_dock = false;
        if !self.layout.dock_plate.is_null() {
            v!(self.layout.dock_plate, "removeFromSuperview");
            self.layout.dock_plate = NIL;
        }
        for (_, b, _, _) in self.layout.dock.drain(..) {
            set_jiggle(b, false);
            self.art.detach(b);
            self.buttons.retain(|&(_, btn)| btn != b);
            v!(b, "removeFromSuperview");
        }
        self.layout.plate = None;
        if !self.layout.zone_parts[1].is_null() && self.library.settings.edge % 5 == 4 {
            v!(self.layout.zone_parts[1],"setHidden:",bool=>true);
        }
        v!(self.menu,"setEnabled:",bool=>self.desk.screen != Panel::Home);
    }

    pub(crate) fn close_temp_dock(&mut self) {
        if !self.desk.temp_dock {
            return;
        }
        self.desk.dock_move = None;
        let target = if self.desk.screen == Panel::Browse {
            self.remembered_browse_tile()
        } else if self.desk.screen == Panel::Settings {
            800 + self.desk.section as isize
        } else {
            self.focused_tag
        };
        let btn = self.control(target);
        if !btn.is_null() {
            self.focus_view(btn);
            self.hide_temp_dock_in_place();
        } else {
            self.desk.temp_dock = false;
            self.draw(target);
        }
    }

    pub(crate) fn begin_dock_move(&mut self, tag: isize, holding: bool) -> bool {
        if !DESTINATIONS.contains(&tag) || self.layout.dock.is_empty() {
            return false;
        }
        if let Some(mv) = self.desk.dock_move.as_mut() {
            if mv.tag == tag {
                mv.holding = holding;
                mv.dragged = false;
                mv.pan_slot = mv.slot;
                self.highlight();
                return true;
            }
            self.finish_dock_move(true);
        }
        let original: Vec<isize> = self
            .layout
            .dock
            .iter()
            .map(|e| e.0)
            .filter(|t| DESTINATIONS.contains(t))
            .collect();
        let Some(slot) = original.iter().position(|&t| t == tag) else {
            return false;
        };
        self.desk.dock_move = Some(desk::DockMove {
            tag,
            original,
            start_slot: slot,
            slot,
            pan_slot: slot,
            holding,
            dragged: false,
        });
        v!(self.menu,"setEnabled:",bool=>true);
        let btn = self.dock_button(tag);
        self.focus_view(btn);
        self.highlight();
        true
    }

    pub(crate) fn move_dock_to_slot(&mut self, target_slot: usize) {
        let Some((tag, len, cur_slot)) = self
            .desk
            .dock_move
            .as_ref()
            .map(|m| (m.tag, m.original.len(), m.slot))
        else {
            return;
        };
        if len == 0 {
            return;
        }
        let next_slot = target_slot.min(len - 1);
        if next_slot == cur_slot {
            return;
        }
        let base = usize::from(self.layout.dock.first().is_some_and(|e| e.0 == 9));
        let Some(pos) = self.layout.dock.iter().position(|e| e.0 == tag) else {
            return;
        };
        let insert_at = (base + next_slot).min(self.layout.dock.len() - 1);
        let mut neighbors = Vec::new();
        if !unsafe { UIAccessibilityIsReduceMotionEnabled() } {
            for &(t, button, _, _) in &self.layout.dock[pos.min(insert_at)..=pos.max(insert_at)] {
                if t != tag {
                    neighbors.push((button, send!(button,"center";Point)));
                }
            }
        }
        let entry = self.layout.dock.remove(pos);
        self.layout.dock.insert(insert_at, entry);
        if let Some(mv) = self.desk.dock_move.as_mut() {
            mv.slot = next_slot;
        }
        self.highlight();
        let vertical = self.layout.plate.is_some_and(|r| r.h > r.w);
        for (button, from) in neighbors {
            slide_neighbor(button, from, vertical);
        }
    }

    pub(crate) fn drag_dock_by(&mut self, state: isize, delta: Point) {
        let Some(r) = self.layout.plate else {
            return;
        };
        let home = self.desk.screen == Panel::Home;
        let vertical = !home && r.h > r.w;
        let axis = if vertical { delta.y } else { delta.x };
        if !matches!(state, 1..=3) || !axis.is_finite() {
            return;
        }
        let Some(mv) = self.desk.dock_move.as_mut().filter(|mv| mv.holding) else {
            return;
        };
        if state == 1 {
            mv.pan_slot = mv.slot;
        }
        // translationInView is cumulative. Use slot units only for the reorder,
        // keeping the exact sub-slot position on the touch surface.
        let stride = if home {
            135.
        } else if vertical {
            106.
        } else {
            105.
        };
        let raw = mv.pan_slot as f64 + axis / stride;
        let bound = raw.clamp(0., mv.original.len().saturating_sub(1) as f64);
        let next = bound.round() as usize;
        let tag = mv.tag;
        mv.dragged |= next != mv.pan_slot || axis.abs() > 28.;
        if next != mv.slot {
            self.move_dock_to_slot(next);
        }
        let button = self.dock_button(tag);
        if button.is_null() {
            return;
        }
        let base = usize::from(self.layout.dock.first().is_some_and(|e| e.0 == 9));
        let span = if vertical {
            r.h - 20.
        } else {
            r.w - if home { 27. } else { 18. }
        };
        let unit = span / (self.layout.dock.len() as f64 + LIFT);
        let over = (raw - bound).clamp(-1., 1.) * 9.;
        let pos = unit * (base as f64 + bound + (1. + LIFT) * 0.5) + over;
        let center = if vertical {
            Point {
                x: r.x + r.w / 2.,
                y: r.y + 10. + pos,
            }
        } else {
            Point {
                x: r.x + if home { 11. } else { 9. } + pos,
                y: r.y + r.h / 2.,
            }
        };
        v!(button,"setCenter:",Point=>center);
    }

    pub(crate) fn finish_dock_move(&mut self, save: bool) {
        let Some(mv) = self.desk.dock_move.take() else {
            return;
        };
        if save {
            let visible: Vec<isize> = self
                .layout
                .dock
                .iter()
                .map(|e| e.0)
                .filter(|t| DESTINATIONS.contains(t))
                .collect();
            if self
                .library
                .settings
                .apply_dock_order(&visible, &mv.original)
            {
                self.persist();
            }
        } else {
            let base = usize::from(self.layout.dock.first().is_some_and(|e| e.0 == 9));
            for (idx, &want) in mv.original.iter().enumerate() {
                if let Some(pos) = self.layout.dock.iter().position(|e| e.0 == want) {
                    let entry = self.layout.dock.remove(pos);
                    let dest = (base + idx).min(self.layout.dock.len());
                    self.layout.dock.insert(dest, entry);
                }
            }
        }
        for &(_, b, _, _) in &self.layout.dock {
            set_jiggle(b, false);
            v!(o!(b,"layer"),"removeAnimationForKey:",Obj=>string("dock-slide"));
        }
        let home = self.desk.screen == Panel::Home;
        v!(self.menu,"setEnabled:",bool=>!home || self.desk.temp_dock);
        let btn = self.dock_button(mv.tag);
        self.focus_view(btn);
        self.highlight();
    }

    pub(crate) fn start_dock_reorder_from_settings(&mut self) {
        if self.desk.screen != Panel::Settings {
            self.desk.stack.clear();
            self.desk.screen = Panel::Settings;
            self.desk.section = 3;
            self.desk.current = 16;
        }
        if self.library.settings.edge % 5 == 4 {
            self.desk.temp_dock = true;
        }
        if self.layout.dock.is_empty() || self.desk.section != 3 {
            self.desk.section = 3;
            self.draw(16);
        }
        let target = self
            .dock_entry_tag()
            .filter(|t| DESTINATIONS.contains(t))
            .unwrap_or(16);
        self.begin_dock_move(target, false);
    }
}
