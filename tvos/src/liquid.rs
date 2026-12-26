//! Optional macOS-style dock. A single native glass surface sits behind the
//! tiles. On Apple TV HD the same layout uses a static tint, with no blur.
use super::*;

pub struct Dock {
    edge: usize,
    hd: bool,
    reduced: bool,
    opaque: bool,
    dots: Vec<Obj>,
    last: Option<usize>,
    ready: bool,
}

fn access() -> (bool, bool) {
    let motion = unsafe { UIAccessibilityIsReduceMotionEnabled() };
    let opaque = unsafe { UIAccessibilityIsReduceTransparencyEnabled() };
    if cfg!(target_abi = "sim") && arg("--glass-static") {
        (true, true)
    } else {
        (motion, opaque)
    }
}

fn accent(tag: isize) -> u32 {
    match tag {
        11 => 0x42c8ff,
        12 => 0xff9958,
        13 => 0xeb80ff,
        10 => 0x39dfc9,
        16 => 0xc3c6d5,
        14 => 0xffcf41,
        _ => 0x81aeff,
    }
}

fn pane(canvas: Obj, area: Rect, hd: bool, opaque: bool) {
    let radius = GLASS_BAR * 0.36;
    let pane = panel(
        canvas,
        area,
        0x69717d,
        if opaque {
            1.
        } else if hd {
            0.65
        } else {
            0.
        },
        radius,
    );
    let bounds = rect(0., 0., area.w, area.h);
    v!(pane,"setClipsToBounds:",bool=>true);
    v!(o!(pane,"layer"),"setCornerCurve:",Obj=>string("continuous"));
    let mut native = false;
    if !hd && !opaque {
        let material = class("UIGlassEffect");
        let effect = if send!(material,"respondsToSelector:",Obj=>sel("effectWithStyle:\0");bool) {
            let native_effect = o!(material,"effectWithStyle:",isize=>0);
            v!(native_effect,"setTintColor:",Obj=>opacity(0x687382,0.42));
            native = !native_effect.is_null();
            native_effect
        } else {
            NIL
        };
        let effect = if native {
            effect
        } else {
            o!(class("UIBlurEffect"),"effectWithStyle:",isize=>2)
        };
        let back = o!(o!(class("UIVisualEffectView"),"alloc"),"initWithEffect:",Obj=>effect);
        v!(back,"setUserInteractionEnabled:",bool=>false);
        v!(back,"setFrame:",Rect=>bounds);
        v!(o!(back,"layer"),"setCornerRadius:",f64=>radius);
        v!(pane,"addSubview:",Obj=>back);
        v!(back, "release");
        panel(
            pane,
            bounds,
            0xa0acb9,
            if native { 0.12 } else { 0.33 },
            radius,
        );
    }
    gradient(
        pane,
        bounds,
        &[(0xf3f8ff, 0.21), (0x8997a9, 0.06), (0x8e9eb3, 0.19)],
        false,
    );
    stroke(pane, 0xf5fbff, 0.46, 1.);
    let glint = if area.h < area.w {
        rect(18., 0., area.w - 36., 1.4)
    } else {
        rect(0., 18., 1.4, area.h - 36.)
    };
    gradient(
        pane,
        glint,
        &[
            (0xffffff, 0.),
            (0xffffff, 0.85),
            (0xffffff, 0.60),
            (0xffffff, 0.),
        ],
        area.h < area.w,
    );
    if arg("--test-glass") {
        eprintln!(
            "DOCK hauteur {:.0} verre natif {native} profil HD {hd} opaque {opaque}",
            area.h.min(area.w)
        );
    }
}

fn bubble(host: Obj, text: &str, edge: usize, hd: bool) -> Obj {
    let w = (text.chars().count() as f64 * 12. + 38.).clamp(69., 440.);
    let base = panel(host, rect(0., 0., w, 44.), 0xe2e4e9, 0.99, 15.);
    let tip = match edge {
        1 => rect(w / 2. - 6., -4., 12., 12.),
        2 => rect(-4., 16., 12., 12.),
        3 => rect(w - 8., 16., 12., 12.),
        _ => rect(w / 2. - 6., 36., 12., 12.),
    };
    let arrow = panel(base, tip, 0xe2e4e9, 1., 2.);
    let d = std::f64::consts::FRAC_1_SQRT_2;
    v!(arrow,"setTransform:",Scale=>Scale{a:d,b:d,c:-d,d,tx:0.,ty:0.});
    center(lines(
        base,
        rect(12., 0., w - 24., 44.),
        text,
        22.,
        0.22,
        0x101116,
        1,
    ));
    if !hd {
        shadow(base)
    }
    v!(base,"setHidden:",bool=>true);
    base
}

impl Tv {
    pub fn test_glass(&mut self) {
        self.switch(16);
        self.settings_section(3);
        let theme = self.library.settings.theme;
        let order = self.library.settings.order.clone();
        assert!(!self.library.settings.liquid_glass);
        self.select(244);
        assert!(self.library.settings.liquid_glass && self.layout.liquid.is_some());
        self.select(244);
        assert!(!self.library.settings.liquid_glass && self.layout.liquid.is_none());
        self.select(244);
        assert_eq!(self.library.settings.theme, theme);
        assert_eq!(self.library.settings.order, order);
        if arg("--glass-max") {
            self.select(235);
            self.select(235);
            assert_eq!(self.library.settings.loupe, 4);
        }
        if arg("--test-focus") {
            self.home();
        } else if arg("--glass-settings") {
            self.draw(244);
        } else if arg("--glass-edge") {
            self.select(234);
            self.select(234);
            self.draw(16)
        } else if arg("--glass-browse") {
            self.switch(12);
            self.draw(13);
        } else {
            self.home();
            self.focus_tag(if arg("--glass-max") { 12 } else { 13 })
        }
        eprintln!("PASS Liquid Glass, activation réversible, thème et ordre préservés");
    }
    pub fn liquid_dock(&mut self, edge: usize, order: &[isize]) {
        let (reduced, opaque) = access();
        let hd = is_hd();
        let (span, _) =
            glass_positions(order.len(), None, self.library.settings.loupe, reduced, hd);
        let area = match edge {
            1 => rect(960. - span * 0.5, 35., span, GLASS_BAR),
            2 => rect(42., 540. - span * 0.5, GLASS_BAR, span),
            3 => rect(1808., 540. - span * 0.5, GLASS_BAR, span),
            _ => rect(960. - span * 0.5, 975., span, GLASS_BAR),
        };
        pane(self.canvas, area, hd, opaque);
        let mut dots = Vec::with_capacity(order.len());
        for &tag in order {
            let (default, sys, _) = presentation::destination(tag);
            let item = if tag >= 500 {
                self.desk
                    .quick
                    .get((tag - 500) as usize)
                    .map(|&id| self.catalog.items[id].clone())
            } else {
                None
            };
            let title = item.as_ref().map_or(default, |it| &it.title);
            let button = self.hit(rect(0., 0., 62., 62.), tag, title);
            let frame = rect(0., 0., GLASS_TILE, GLASS_TILE);
            let tile = panel(button, frame, 0x080a0f, 1., 14.);
            v!(o!(tile,"layer"),"setCornerCurve:",Obj=>string("continuous"));
            v!(tile,"setClipsToBounds:",bool=>true);
            gradient(
                tile,
                frame,
                &[(0x2a2b31, 0.97), (0x12131a, 0.72), (0x010309, 1.)],
                false,
            );
            let glyph = match tag {
                11 => "tv",
                12 => "film.fill",
                13 => "square.3.layers.3d",
                69 => "folder.fill",
                _ => sys,
            };
            let mark = image(
                tile,
                rect(8., 8., 36., 36.),
                symbol(glyph, accent(tag)),
                true,
            );
            if let Some(item) = &item {
                self.art.show(mark, &item.logo)
            }
            let label = bubble(button, title, edge, hd);
            dots.push(panel(self.canvas, rect(0., 0., 6., 6.), 0x020304, 1., 3.));
            self.layout.dock.push((tag, button, tile, label));
        }
        self.layout.liquid = Some(Dock {
            edge,
            hd,
            reduced,
            opaque,
            dots,
            last: None,
            ready: false,
        });
    }
}
impl Dock {
    pub fn needs_refresh(&self) -> bool {
        access() != (self.reduced, self.opaque)
    }
    pub fn focus(
        &mut self,
        tiles: &[(isize, Obj, Obj, Obj)],
        selected: Option<usize>,
        current: isize,
        home: bool,
        loupe: usize,
    ) {
        if self.ready && self.last == selected {
            return;
        }
        let animate = self.ready && !self.hd && !self.reduced && !loupe.is_multiple_of(5);
        let (_, positions) = glass_positions(tiles.len(), selected, loupe, self.reduced, self.hd);
        if arg("--test-glass") {
            if let Some((_, zoom)) = selected.and_then(|i| positions.get(i)) {
                eprintln!(
                    "LOUPE {zoom:.2} animation {animate} mouvement réduit {}",
                    self.reduced
                )
            }
        }
        let vertical = self.edge >= 2;
        let (origin, inward) = match self.edge {
            1 => (70., 1.),
            2 => (77., 1.),
            3 => (1843., -1.),
            _ => (1010., -1.),
        };
        let point = |at: f64, offset: f64| {
            if vertical {
                Point {
                    x: origin + inward * offset,
                    y: 540. + at,
                }
            } else {
                Point {
                    x: 960. + at,
                    y: origin + inward * offset,
                }
            }
        };
        let ui = class("UIView");
        if animate {
            v!(ui,"beginAnimations:context:",Obj=>NIL,Obj=>NIL);
            v!(ui,"setAnimationBeginsFromCurrentState:",bool=>true);
            v!(ui,"setAnimationDuration:",f64=>0.17);
            v!(ui,"setAnimationCurve:",isize=>2);
        }
        for (i, &(tag, button, tile, label)) in tiles.iter().enumerate() {
            let (at, z) = positions[i];
            let focus = selected == Some(i);
            let active = if home { focus } else { current == tag };
            let dot = self.dots[i];
            v!(dot,"setCenter:",Point=>point(at,-29.));
            v!(dot,"setHidden:",bool=>!active);
            let lift = 2. + (z - 1.) * 39.;
            let bounds = send!(label,"bounds";Rect);
            let dist = GLASS_TILE * z * 0.5 + if vertical { bounds.w / 2. } else { 22. } + 19.;
            v!(button,"setCenter:",Point=>point(at,lift));
            v!(o!(button,"layer"),"setZPosition:",f64=>if focus{42.}else{1.});
            v!(tile,"setCenter:",Point=>Point{x:31.,y:31.});
            scale(tile, z);
            stroke(
                tile,
                if focus { accent(tag) } else { 0xffffff },
                if focus { 0.86 } else { 0.28 },
                if focus && z == 1. { 2.5 } else { 1. },
            );
            v!(label,"setCenter:",Point=>if vertical{Point{x:31.+inward*dist,y:31.}}else{Point{x:31.,y:31.+inward*dist}});
            v!(label,"setHidden:",bool=>!focus);
        }
        if animate {
            v!(ui, "commitAnimations");
        }
        self.ready = true;
        self.last = selected;
    }
}
