//! Window materials shared by the dock, catalogue, preferences and loader.
//! The retro palettes follow ThemeWindows.swift. Reduce Transparency keeps
//! their borders and switches the backing colour to an opaque fill.
use super::*;

pub type Skin = (&'static str, u32, u32, &'static str);
#[derive(Clone, Copy, PartialEq)]
pub enum Surface {
    Dock,
    Window,
    Small,
}

impl Tv {
    pub fn window_skin(&self) -> Skin {
        if self.library.settings.skin_scope % 3 == 1 {
            THEMES[0]
        } else {
            self.theme()
        }
    }
    pub fn dock_skin(&self) -> Skin {
        if self.library.settings.skin_scope % 3 == 2 {
            THEMES[0]
        } else {
            self.theme()
        }
    }
}

pub fn dock_ink(skin: Skin) -> u32 {
    match skin.0 {
        "Biseaux" | "Huit couleurs" => 0x090909,
        "Phosphore" => 0x62ff7d,
        "Bureau vert" => 0xe2ffe7,
        _ => INK,
    }
}

pub fn plate(host: Obj, area: Rect, radius: f64, skin: Skin, role: Surface) -> Obj {
    let dock = role == Surface::Dock;
    let opaque = unsafe { UIAccessibilityIsReduceTransparencyEnabled() };
    let light = !is_hd() && !opaque;
    if skin.0 == "Sans fond" && !dock {
        return chrome(
            host,
            area,
            0x21181b,
            if light { 0.23 } else { 0.69 },
            radius,
            light,
        );
    }
    let (base, alpha, scale, edge, width) = match skin.0 {
        "Verre" | "Sans fond" | "Couleurs" | "Verre nocturne" | "Tactile" | "Givre" => {
            let r = radius
                * match skin.0 {
                    "Tactile" => 1.25,
                    "Givre" => 0.45,
                    _ => 1.,
                };
            if dock {
                return dock_glass(
                    host,
                    area,
                    r,
                    light || matches!(skin.0, "Verre" | "Couleurs"),
                );
            }
            if role == Surface::Small || skin.0 == "Givre" {
                return chrome(
                    host,
                    area,
                    0x15161e,
                    if light { 0.25 } else { 0.65 },
                    r,
                    light,
                );
            }
            let tint = if skin.0 == "Verre nocturne" {
                0x102039
            } else {
                0x080a10
            };
            let pane = panel(
                host,
                area,
                tint,
                if opaque {
                    1.
                } else if light {
                    0.27
                } else {
                    0.62
                },
                r,
            );
            stroke(pane, INK, 0.10, 1.);
            return pane;
        }
        "Fumé" => (0x090a0e, 0.86, 1., 0x48484c, 1.),
        "Néon" => (0x05060f, 0.9, 1., 0xff68c2, 2.),
        "Galets" => (0x1c1f26, 0.94, 1.6, 0x393e43, 1.),
        "Gélule" => (0x23252a, 0.96, 0.5, 0xc0c0c5, 1.),
        "Collines" => (0x122e80, 1., 0.4, 0xa3ccff, 1.5),
        "Biseaux" => (
            if dock { 0xd6d6d6 } else { 0x191b1f },
            0.98,
            0.,
            0xdedede,
            4.,
        ),
        "Huit couleurs" => (
            if dock { 0xabacac } else { 0x002b66 },
            0.98,
            0.,
            0xacadad,
            4.,
        ),
        "Quatre couleurs" => (0x0053a9, 0.97, 0., INK, 3.),
        "Bureau vert" => (0x000000, 0.93, 0., 0x48cb55, 5.),
        "Phosphore" => (0x000903, 0.96, 0., 0x53ff70, 2.),
        "Néon 90" => (0x170829, 0.94, 1., 0xfe3ac9, 2.),
        "Ambre" => (0x2e1a0a, 0.94, 1., 0xbe9b5b, 1.5),
        "Céramique" => (0x061f3d, 0.94, 1., 0xcaaf71, 1.5),
        "Art déco" => (0x09120f, 0.95, 0.49, 0xcc8c54, 1.5),
        _ => (skin.1, 0.95, 1., skin.2, 1.),
    };
    let r = (radius * scale).min(area.h / 2.).min(area.w / 2.);
    let pane = panel(host, area, base, if opaque { 1. } else { alpha }, r);
    v!(pane,"setClipsToBounds:",bool=>true);
    let bounds = rect(0., 0., area.w, area.h);
    match skin.0 {
        "Gélule" => gradient(pane, bounds, &[(INK, 0.20), (INK, 0.03), (0, 0.2)], false),
        "Collines" => gradient(
            pane,
            bounds,
            &[(0x214db8, 1.), (0x122e80, 1.), (0x0d2166, 1.)],
            false,
        ),
        "Néon" | "Néon 90" => {
            panel(pane, rect(r, 0., area.w - 2. * r, 2.), 0x1adaf9, 1., 1.);
        }
        "Art déco" | "Biseaux" | "Huit couleurs" | "Quatre couleurs" | "Bureau vert" => {
            let d = if skin.0 == "Art déco" { 4. } else { width };
            let inside = panel(
                pane,
                rect(d, d, area.w - 2. * d, area.h - 2. * d),
                0,
                0.,
                (r - d).max(0.),
            );
            stroke(
                inside,
                match skin.0 {
                    "Art déco" => edge,
                    "Bureau vert" => INK,
                    _ => 0,
                },
                0.74,
                1.,
            );
        }
        _ => {}
    }
    stroke(pane, edge, 0.92, width);
    pane
}
