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
fn sample(host: Obj, area: Rect, theme: (&str, u32, u32, &str)) -> Obj {
    let (_, base, accent, skin) = theme;
    let side = area.w / 7.5;
    let plate = chrome(
        host,
        area,
        base,
        if skin.is_empty() { 0.36 } else { 0.82 },
        side * 0.36,
        side > 50. && !is_hd(),
    );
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
                studio.page = if tag == 2150 {
                    studio.page.saturating_sub(1)
                } else {
                    (studio.page + 1).min((count - 1) / 7)
                };
                focus = if studio.themes { 2100 } else { 2060 } + studio.page as isize * 7;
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
        paint(
            b,
            if chosen { 0x177885 } else { 0x18202d },
            if chosen { 0.76 } else { 0.49 },
            area.h / 2.,
        );
        stroke(b, INK, 0.14, 1.);
        center(lines(
            b,
            rect(6., 0., area.w - 12., area.h),
            text,
            21.,
            0.35,
            INK,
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
                let preview = sample(self.canvas, rect(786., 265., 925., 190.), theme);
                v!(preview,"setTag:",isize=>-601);
                v!(preview,"setUserInteractionEnabled:",bool=>false);
            }
            if let Some(&(name, title, _)) = ART.get((tag - 2060) as usize) {
                v!(self.wall,"setImage:",Obj=>asset(&format!("Backdrops/{name}.jpg")));
                v!(heading,"setText:",Obj=>ui(title));
            } else if let Some(&(title, _, _, _)) = THEMES.get((tag - 2100) as usize) {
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
        self.layout.summary = Some(lines(
            c,
            rect(69., 264., if themes { 678. } else { 1200. }, 82.),
            "",
            50.,
            0.51,
            INK,
            1,
        ));
        self.studio_focus(self.focused_tag);
        let scope = SPACE_NAMES.get(space).copied().unwrap_or("Tous les écrans");
        lines(c, rect(71., 350., 1365., 46.), scope, 26., 0.35, TEAL, 1);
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
        let section = if themes {
            "Dock et fenêtres"
        } else {
            "Fonds dessinés"
        };
        lines(c, rect(68., 515., 1180., 50.), section, 28., 0.4, INK, 1);
        self.glyph(
            rect(1638., 508., 52., 52.),
            2150,
            "Page précédente",
            "chevron.left",
        );
        center(lines(
            c,
            rect(1694., 508., 104., 52.),
            &format!("{} / {}", page + 1, count.div_ceil(7)),
            21.,
            0.2,
            INK,
            1,
        ));
        self.glyph(
            rect(1802., 508., 52., 52.),
            2151,
            "Page suivante",
            "chevron.right",
        );
        for i in (page * 7..count).take(7) {
            let x = 67. + (i % 7) as f64 * 258.;
            let (tag, title, chosen) = if themes {
                (2100, THEMES[i].0, theme == i)
            } else {
                (
                    2060,
                    ART[i].1,
                    plan.mode == Mode::Pictures && plan.pictures.iter().any(|id| id == ART[i].0),
                )
            };
            let b = self.hit(rect(x, 580., 239., 179.), tag + i as isize, title);
            paint(b, if chosen { 0x146578 } else { 0x1d2531 }, 0.89, 14.);
            if themes {
                sample(b, rect(8., 8., 223., 122.), THEMES[i]);
            } else {
                let file = resource(&format!("Backdrops/{}", ART[i].0), "jpg");
                let picture = o!(class("UIImage"),"imageWithContentsOfFile:",Obj=>o!(file,"path"));
                let preview =
                    o!(picture,"imageByPreparingThumbnailOfSize:",Point=>Point{x:448.,y:252.});
                image(b, rect(8., 8., 223., 122.), preview, false);
            }
            if chosen {
                let check = panel(b, rect(186., 14., 38., 38.), 0x084d54, 0.97, 19.);
                image(
                    check,
                    rect(7., 7., 24., 24.),
                    symbol("checkmark", INK),
                    true,
                );
            }
            center(lines(
                b,
                rect(7., 131., 225., 46.),
                title,
                18.,
                0.23,
                INK,
                2,
            ));
        }
        if themes {
            let name = THEMES[theme].0;
            lines(c, rect(70., 810., 1260., 58.), name, 31., 0.44, TEAL, 1);
            self.studio_chip(
                237,
                rect(68., 890., 398., 65.),
                ["Dock et fenêtres", "Dock seulement", "Fenêtres"]
                    [self.library.settings.skin_scope % 3],
                true,
            );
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
