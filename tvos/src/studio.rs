//! Native tvOS focus, with separate saved choices for the seven spaces.
//! Focus previews a picture. Only pressing OK edits the active profile.
use super::*;
use desktop::TEAL;
use presentation::SPACE_NAMES;
use slides::{Mode, ALL, ART, INTERVALS};

#[derive(Default)]
pub struct Studio {
    pub advanced: bool,
    pub full: bool,
    pub local: bool,
    pub themes: bool,
    pub page: usize,
    moving: Option<usize>,
}

// Render the selected pack without changing saved settings when the focus moves.
fn sample(host: Obj, area: Rect, theme: surface::Skin) -> Obj {
    let (_, _, accent, skin) = theme;
    let side = area.w / 7.5;
    let plate = if theme.0 == "Sans fond" {
        panel(host, area, 0, 0., 0.)
    } else if area.w >= 385.
        || !matches!(
            theme.0,
            "Verre" | "Couleurs" | "Verre nocturne" | "Tactile" | "Givre"
        )
    {
        surface::plate(host, area, side * 0.36, theme, surface::Surface::Dock)
    } else {
        let p = panel(host, area, theme.1, 0.72, side * 0.36);
        stroke(p, INK, 0.25, 1.);
        p
    };
    if !skin.is_empty() {
        image(
            plate,
            rect(0., 0., area.w, area.h),
            asset(&format!("DockPacks/plate-{skin}.heic")),
            false,
        );
    }
    for (j, tag) in [11, 12, 13, 10, 14, 16].into_iter().enumerate() {
        let (_, sys, native) = presentation::destination(tag);
        let x = area.w * (j as f64 + 0.5) / 6. - side / 2.;
        let y = (area.h - side) / 2.;
        let asset_icon = if skin.is_empty() {
            NIL
        } else {
            asset(&format!("DockPacks/{skin}-{native}.heic"))
        };
        if asset_icon.is_null() {
            let color = if skin.is_empty() {
                desktop::palette(tag)
            } else {
                accent
            };
            let tile = panel(plate, rect(x, y, side, side), color, 0.44, side * 0.27);
            image(
                tile,
                rect(side * 0.19, side * 0.19, side * 0.62, side * 0.62),
                symbol(sys, INK),
                true,
            );
        } else {
            image(plate, rect(x, y, side, side), asset_icon, true);
        }
    }
    plate
}

impl Tv {
    fn studio_scope(&self) -> usize {
        if self.desk.studio.local {
            self.desk.theme_space % 7
        } else {
            ALL
        }
    }
    pub fn studio_action(&mut self, tag: isize) {
        let scope = self.studio_scope();
        let studio = &mut self.desk.studio;
        let s = &mut self.library.current.settings;
        let mut focus = tag;
        match tag {
            2000 | 2001 => {
                studio.themes = tag == 2001;
                studio.page = 0;
                studio.moving = None;
            }
            2002 => {
                studio.full = !studio.full;
            }
            2003 => {
                studio.advanced = true;
                focus = 230;
            }
            2010..=2017 => {
                let space = (tag - 2010) as usize;
                studio.local = space != ALL;
                self.desk.theme_space = space.min(6);
                studio.moving = None;
            }
            2020 | 2021 => {
                if studio.themes {
                    if tag == 2020 {
                        s.custom_themes.remove(&scope);
                    } else {
                        s.custom_themes.clear();
                    }
                } else if tag == 2020 {
                    s.slides.remove(&scope);
                    s.custom_backdrops.remove(&scope);
                } else {
                    s.slides.retain(|&key, _| key == ALL);
                    s.custom_backdrops.clear();
                }
                studio.moving = None;
                focus = 2010 + scope as isize;
            }
            2030..=2032 => {
                let plan = s.edit_plan(scope);
                if tag != 2032 || !plan.pictures.is_empty() {
                    plan.mode =
                        [Mode::Automatic, Mode::Plain, Mode::Pictures][(tag - 2030) as usize];
                }
                studio.moving = None;
            }
            2060..=2085 => {
                s.edit_plan(scope).toggle(ART[(tag - 2060) as usize].0);
                studio.moving = None;
            }
            2100..=2119 => {
                let index = (tag - 2100) as usize;
                if scope == ALL {
                    s.theme = index;
                } else {
                    s.custom_themes.insert(scope, index);
                }
            }
            2150 | 2151 => {
                let count = if studio.themes {
                    THEMES.len()
                } else {
                    ART.len()
                };
                let size = if studio.themes { 10 } else { 5 };
                studio.page = if tag == 2150 {
                    studio.page.saturating_sub(1)
                } else {
                    (studio.page + 1).min((count - 1) / size)
                };
                focus = if studio.themes { 2100 } else { 2060 } + (studio.page * size) as isize;
            }
            2170..=2174 => s.edit_plan(scope).interval = INTERVALS[(tag - 2170) as usize].0,
            2175 | 2176 => s.edit_plan(scope).shuffle = tag == 2176,
            2177 | 2178 => s.edit_plan(scope).cut = tag == 2178,
            2200..=2225 => {
                let index = (tag - 2200) as usize;
                if let Some(from) = studio.moving.take() {
                    s.edit_plan(scope).move_picture(from, index);
                } else {
                    studio.moving = Some(index);
                }
            }
            _ => return,
        }
        self.persist();
        self.draw(focus);
    }
    pub fn studio_back(&mut self) -> bool {
        let mode = &mut self.desk.studio;
        if mode.full {
            mode.full = false;
            self.draw(2002);
        } else if mode.advanced {
            mode.advanced = false;
            self.draw(2003);
        } else if let Some(index) = mode.moving.take() {
            self.draw(2200 + index as isize);
        } else {
            return false;
        }
        true
    }
    fn studio_chip(&mut self, tag: isize, area: Rect, text: &str, chosen: bool) {
        let b = self.hit(area, tag, text);
        let done = tag == 8;
        let opaque = unsafe { UIAccessibilityIsReduceTransparencyEnabled() };
        let base = if done {
            0xc4f0dc
        } else if chosen {
            0x235c71
        } else {
            0x28272d
        };
        let chip = panel(
            b,
            rect(0., 0., area.w, area.h),
            base,
            if opaque || done {
                1.
            } else if chosen {
                0.76
            } else {
                0.55
            },
            area.h / 2.,
        );
        stroke(
            chip,
            if chosen { 0xb9efff } else { INK },
            if chosen { 0.66 } else { 0.16 },
            1.6,
        );
        let icon = match tag {
            8 => "checkmark",
            2000 => "photo",
            2001 => "paintbrush",
            2002 => "arrow.up.left.and.arrow.down.right",
            2003 => "gearshape",
            2010 => "magnifyingglass",
            2011 => "tv",
            2012 => "film",
            2013 => "rectangle.stack",
            2014 => "star",
            2015 => "gearshape",
            2016 => "house",
            2017 => "square.grid.2x2",
            2175 => "repeat",
            2176 => "shuffle",
            2177 => "circle.lefthalf.filled",
            2178 => "bolt.fill",
            _ => "",
        };
        let ink = if done { 0x092922 } else { INK };
        let inset = if icon.is_empty() { 6. } else { 42. };
        if !icon.is_empty() {
            image(
                chip,
                rect(14., area.h / 2. - 11., 22., 22.),
                symbol(icon, ink),
                true,
            );
        }
        center(lines(
            b,
            rect(inset, 0., area.w - inset - 8., area.h),
            text,
            20.,
            0.35,
            ink,
            1,
        ));
    }
    pub fn studio_focus(&self, tag: isize) {
        if let Some(heading) = self.layout.summary {
            if self.desk.studio.themes {
                let old = o!(self.canvas,"viewWithTag:",isize=>-601);
                v!(old, "removeFromSuperview");
                let theme = THEMES
                    .get((tag - 2100) as usize)
                    .copied()
                    .unwrap_or_else(|| self.theme());
                let preview = panel(self.canvas, rect(609., 365., 718., 105.), 0, 0., 0.);
                v!(preview,"setTag:",isize=>-601);
                sample(preview, rect(0., 5., 396., 94.), theme);
                let window = surface::plate(
                    preview,
                    rect(411., 5., 293., 94.),
                    18.,
                    theme,
                    surface::Surface::Window,
                );
                label(window, rect(16., 7., 251., 32.), "Fenêtres", 18., 0.44, INK);
                lines(
                    window,
                    rect(16., 41., 251., 41.),
                    "Gérer les abonnements",
                    17.,
                    0.14,
                    INK,
                    1,
                );
                v!(heading,"setText:",Obj=>ui(theme.0));
            } else if let Some(&(name, title, _)) = ART.get((tag - 2060) as usize) {
                v!(self.wall,"setImage:",Obj=>asset(&format!("Backdrops/{name}.jpg")));
                v!(heading,"setText:",Obj=>ui(title));
            } else if let Some(name) = self.background_name(self.scene(), now()) {
                v!(self.wall,"setImage:",Obj=>self.background(self.scene()));
                let title = ART
                    .iter()
                    .find(|row| row.0 == name)
                    .map_or("Fonds dessinés", |row| row.1);
                v!(heading,"setText:",Obj=>ui(title));
            } else {
                v!(self.wall,"setImage:",Obj=>self.background(self.scene()));
                v!(heading,"setText:",Obj=>ui(if self.desk.studio.themes{"Dock et fenêtres"}else{"Fonds dessinés"}));
            }
        }
    }

    pub fn studio(&mut self) {
        self.layout.custom = true;
        let c = self.canvas;
        if self.desk.studio.full {
            self.studio_chip(2002, rect(728., 956., 464., 60.), "Retour au studio", true);
            return;
        }
        let space = self.studio_scope();
        let themes = self.desk.studio.themes;
        let page = self.desk.studio.page;
        let moving = self.desk.studio.moving;
        let plan = self
            .library
            .settings
            .plan(space)
            .cloned()
            .unwrap_or_default();
        let theme = self
            .library
            .settings
            .custom_themes
            .get(&space)
            .copied()
            .unwrap_or(self.library.settings.theme)
            % THEMES.len();
        gradient(
            c,
            rect(0., 0., 1920., 1080.),
            &[(0, 0.65), (0, 0.13), (0, 0.87), (0, 0.9)],
            false,
        );
        image(
            c,
            rect(70., 70., 36., 36.),
            symbol("paintpalette.fill", INK),
            true,
        );
        label(c, rect(122., 58., 142., 61.), "Studio", 30., 0.46, INK);
        for (x, w, t, name) in [
            (280., 160., 2000, "Fonds"),
            (451., 173., 2001, "Thèmes"),
            (1233., 206., 2002, "Plein écran"),
            (1452., 213., 2003, "Réglages"),
            (1677., 177., 8, "Terminé"),
        ] {
            self.studio_chip(
                t,
                rect(x, 59., w, 61.),
                name,
                t == 2000 + isize::from(themes),
            );
        }
        let mut x = 67.;
        for i in [ALL, 6, 1, 2, 3, 0, 4, 5] {
            let width = if i == ALL { 232. } else { 161. };
            self.studio_chip(
                2010 + i as isize,
                rect(x, 142., width, 53.),
                SPACE_NAMES.get(i).copied().unwrap_or("Tous les écrans"),
                space == i,
            );
            x += width + 11.;
        }
        let (tag, name) = if space == ALL {
            (2021, "Le même partout")
        } else {
            (2020, "Comme tous les écrans")
        };
        self.studio_chip(tag, rect(x, 142., 1854. - x, 53.), name, false);
        self.layout.summary = Some(lines(c, rect(82., 237., 1450., 75.), "", 50., 0.51, INK, 1));
        self.studio_focus(self.focused_tag);
        let scope = SPACE_NAMES.get(space).copied().unwrap_or("Tous les écrans");
        lines(c, rect(84., 313., 1365., 44.), scope, 23., 0.33, TEAL, 1);
        let count = if themes { THEMES.len() } else { ART.len() };
        if !themes {
            for (i, (mode, name)) in [
                (Mode::Automatic, "Automatique"),
                (Mode::Plain, "Aucun"),
                (Mode::Pictures, "Images choisies"),
            ]
            .into_iter()
            .enumerate()
            {
                self.studio_chip(
                    2030 + i as isize,
                    rect(67. + i as f64 * 271., 442., 257., 55.),
                    name,
                    mode == plan.mode,
                );
            }
        }
        let size = if themes { 10 } else { 5 };
        if themes {
            self.studio_chip(
                237,
                rect(82., 368., 384., 56.),
                ["Dock et fenêtres", "Dock seulement", "Fenêtres"]
                    [self.library.settings.skin_scope % 3],
                true,
            );
        }
        let title_y = if themes { 475. } else { 536. };
        let section = if !themes {
            "Fonds dessinés"
        } else if page == 0 {
            "Thèmes"
        } else {
            "Rétro"
        };
        lines(c, rect(82., title_y, 1080., 50.), section, 26., 0.4, INK, 1);
        self.glyph(
            rect(1638., title_y, 52., 52.),
            2150,
            "Page précédente",
            "chevron.left",
        );
        center(lines(
            c,
            rect(1694., title_y, 104., 52.),
            &format!("{} / {}", page + 1, count.div_ceil(size)),
            21.,
            0.2,
            INK,
            1,
        ));
        self.glyph(
            rect(1802., title_y, 52., 52.),
            2151,
            "Page suivante",
            "chevron.right",
        );
        for i in (page * size..count).take(size) {
            let x = 82. + (i % 5) as f64 * 355.;
            let row = (i % size) / 5;
            let (tag, title, chosen) = if themes {
                (2100, THEMES[i].0, theme == i)
            } else {
                (
                    2060,
                    ART[i].1,
                    plan.mode == Mode::Pictures && plan.pictures.iter().any(|id| id == ART[i].0),
                )
            };
            let y = title_y + 58. + row as f64 * 247.;
            let b = self.hit(
                rect(x, y, 337., if themes { 176. } else { 179. }),
                tag + i as isize,
                title,
            );
            let tile = panel(
                b,
                rect(0., 0., 337., if themes { 116. } else { 141. }),
                0x0b111c,
                0.55,
                17.,
            );
            v!(tile,"setClipsToBounds:",bool=>true);
            if themes {
                sample(tile, rect(7., 18., 323., 79.), THEMES[i]);
                if row == 1 && i % 5 == 0 {
                    label(
                        c,
                        rect(82., y - 46., 1320., 41.),
                        if page == 0 {
                            "Dock et fenêtres"
                        } else {
                            "Thèmes illustrés"
                        },
                        23.,
                        0.36,
                        INK,
                    );
                }
            } else {
                let file = resource(&format!("Backdrops/{}", ART[i].0), "jpg");
                let picture = o!(class("UIImage"),"imageWithContentsOfFile:",Obj=>o!(file,"path"));
                let preview =
                    o!(picture,"imageByPreparingThumbnailOfSize:",Point=>Point{x:448.,y:252.});
                image(tile, rect(0., 0., 337., 141.), preview, false);
            }
            stroke(
                tile,
                if chosen { TEAL } else { INK },
                if chosen { 0.9 } else { 0.2 },
                if chosen { 3. } else { 1. },
            );
            if chosen {
                let check = panel(tile, rect(299., 8., 30., 30.), 0x084d54, 0.97, 15.);
                image(
                    check,
                    rect(5., 5., 20., 20.),
                    symbol("checkmark", INK),
                    true,
                );
            }
            lines(
                b,
                rect(7., if themes { 121. } else { 143. }, 323., 34.),
                title,
                21.,
                0.34,
                INK,
                1,
            );
        }
        if themes {
            return;
        }
        if plan.mode == Mode::Pictures && plan.pictures.len() > 1 {
            let title = if moving.is_some() {
                "Où placer cette image ?"
            } else {
                "Ordre du diaporama"
            };
            lines(c, rect(68., 777., 310., 58.), title, 23., 0.31, INK, 1);
            for (i, name) in plan.pictures.iter().take(26).enumerate() {
                let caption = ART
                    .iter()
                    .find(|p| p.0 == name)
                    .map_or(name.as_str(), |p| p.1);
                let width = (1440. / plan.pictures.len() as f64).min(266.);
                let text = if width < 169. {
                    (i + 1).to_string()
                } else {
                    format!("{}  ·  {}", i + 1, caption)
                };
                self.studio_chip(
                    2200 + i as isize,
                    rect(391. + i as f64 * width, 778., width - 7., 56.),
                    &text,
                    moving == Some(i),
                );
            }
        }
        if plan.mode != Mode::Plain {
            lines(
                c,
                rect(68., 858., 1240., 52.),
                "Diaporama",
                26.,
                0.41,
                INK,
                1,
            );
            let mut x = 67.;
            for (i, (key, name)) in INTERVALS.iter().enumerate() {
                self.studio_chip(
                    2170 + i as isize,
                    rect(x, 920., 151., 61.),
                    name,
                    *key == plan.interval,
                );
                x += 162.;
            }
            for (tag, text, on) in [
                (2175, "Dans l’ordre", !plan.shuffle),
                (2176, "Au hasard", plan.shuffle),
                (2177, "Fondu", !plan.cut),
                (
                    2178,
                    if language::english() { "Cut" } else { "Direct" },
                    plan.cut,
                ),
            ] {
                self.studio_chip(tag, rect(x, 920., 229., 61.), text, on);
                x += 243.;
            }
        }
    }
}
