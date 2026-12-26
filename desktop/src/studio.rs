//! Full-screen studio. The hovered sample never changes saved preferences.
use super::*;
use desk::{NAMES, THEMES};
use egui::{pos2, vec2, Align2, FontId, Rect, Sense, Stroke, StrokeKind};
use personal::Home;
use serde::{Deserialize, Serialize};
const SUBTITLES: [&str; 20] = [
    "Plaque translucide, icônes teintées.",
    "Pastilles pleines, couleurs franches.",
    "Plaque sombre et sobre.",
    "Contour lumineux aux couleurs de l’écran.",
    "Icônes séparées, sans plaque.",
    "Carrés arrondis en dégradé sur verre clair, comme un téléphone.",
    "Ronds aux tons doux, plaque en pilule, sélection en gélule.",
    "Verre dépoli, coins doux, trait sous l’écran ouvert.",
    "Gel brillant sur fines rayures, triangle sous l’écran ouvert. 2001.",
    "Bleu franc, boutons ronds et brillants. 2001.",
    "Gris en relief, bouton enfoncé, pixels de 1995.",
    "Gris biseauté et bleu, pixels fins de 1992.",
    "Bleu, blanc, noir et orange, pixels de 1987.",
    "Noir et blanc sur fond vert, sélection inversée. 1985.",
    "Vert sur noir, gros pixels, vidéo inverse. 1977.",
    "Tuiles violettes, pictogrammes néon aux couleurs vives.",
    "Verre bleu nuit, pictogrammes pastel et reflets.",
    "Cadres de cuivre aux angles ciselés, pictogrammes de métal.",
    "Verre ambré et pictogrammes ivoire.",
    "Émail bleu profond et liserés dorés.",
];
// Parallel to assets::SCENES. 7 denotes the studio itself.
const ART: [(&str, usize); 26] = [
    ("Car de régie", 1),
    ("Soir de match à Marseille", 1),
    ("En studio", 1),
    ("Bibliothèque du cinéphile", 5),
    ("Palmarès", 0),
    ("Bandes originales", 5),
    ("Grande salle", 2),
    ("Drive-in au crépuscule", 2),
    ("Tokyo sous la pluie", 2),
    ("Observatoire", 4),
    ("Archives infinies", 4),
    ("Phare dans la nuit", 4),
    ("Cabine de projection", 6),
    ("Salle des machines", 6),
    ("Studio aux boutons", 6),
    ("Console analogique", 6),
    ("Coin binge-watching", 3),
    ("Bibliothèque des séries", 3),
    ("Escale orbitale", 3),
    ("Le bureau de l’enquêteur", 3),
    ("Boutique néon", 7),
    ("Galerie de verre", 7),
    ("Comptoir Art déco", 7),
    ("Salon néon 90", 1),
    ("Loft panoramique", 1),
    ("Régie de diffusion", 1),
];
const ALL: usize = 10;
const DURATIONS: [u64; 5] = [15, 30, 60, 300, 900];
#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Slides {
    images: Vec<usize>,
    speed: usize,
    shuffle: bool,
    instant: bool,
}
impl Slides {
    fn choose(&self, tick: u64) -> usize {
        if self.images.is_empty() {
            return 0;
        }
        let n = self.images.len() as u64;
        let index = if !self.shuffle || n < 3 {
            tick % n
        } else {
            // Each cycle visits every image once and avoids a repeat at the boundary.
            let round = tick / n;
            let mut permutation: Vec<_> = (0..n as usize).collect();
            let mut seed = round.wrapping_add(1).wrapping_mul(0x9E3779B97F4A7C15);
            for j in (2..permutation.len()).rev() {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                permutation.swap(j, 1 + (seed as usize % j));
            }
            permutation[(tick % n) as usize] as u64
        };
        self.images[index as usize]
    }
    fn sanitize(&mut self) {
        let mut seen = BTreeSet::new();
        self.images
            .retain(|n| (2..ART.len() + 2).contains(n) && seen.insert(*n));
        self.speed = self.speed.min(4);
    }
}
impl Home {
    fn scene_id(&self, space: usize) -> usize {
        self.scenes
            .get(&space)
            .copied()
            .unwrap_or(self.scene)
            .min(ART.len() + 1)
    }
    fn source_scope(&self, space: usize) -> usize {
        if self.scenes.contains_key(&space) {
            space
        } else {
            ALL
        }
    }
    fn keep(&mut self, scope: usize, themes: bool, n: usize) {
        if themes {
            if scope == ALL {
                self.theme = n
            } else {
                self.themes.insert(scope, n);
            }
        } else {
            if scope == ALL {
                self.scene = n
            } else {
                self.scenes.insert(scope, n);
            }
            self.shows.remove(&scope);
        }
    }
    fn inherit(&mut self, scope: usize, themes: bool) {
        if scope == ALL {
            if themes {
                self.themes.clear()
            } else {
                self.scenes.clear();
                self.shows.retain(|k, _| *k == ALL);
            }
        } else if themes {
            self.themes.remove(&scope);
        } else {
            self.scenes.remove(&scope);
            self.shows.remove(&scope);
        }
    }
}
// The clock is monotonic. A background change never restarts video playback.
#[derive(Default)]
pub(super) struct Cycle {
    start: Option<Instant>,
    state: Option<(usize, usize, usize)>,
    last: String,
    blend: Option<Instant>,
}
impl Cycle {
    pub fn picture(
        &mut self,
        ctx: &Context,
        home: &Home,
        space: usize,
        section: usize,
        still: bool,
    ) -> usize {
        let base = home.scene_id(space);
        let scope = home.source_scope(space);
        let custom = home
            .shows
            .get(&scope)
            .filter(|s| s.images.first() == Some(&base));
        let state = (space, section, base);
        if self.state != Some(state) {
            self.state = Some(state);
            self.start = None;
            self.last.clear();
            self.blend = None;
        }
        let auto = || {
            let first = desk::SCENE[section.min(9)];
            let mut images = ART
                .iter()
                .enumerate()
                .filter(|(_, (_, s))| *s == section && section < 7)
                .map(|(n, _)| n + 2)
                .collect::<Vec<_>>();
            if let Some(pos) = images.iter().position(|&n| art::SCENES[n - 2].0 == first) {
                images.rotate_left(pos)
            }
            Slides {
                images,
                speed: 2,
                ..Default::default()
            }
        };
        let generated;
        let slides = if let Some(s) = custom {
            s
        } else if base == 0 {
            generated = auto();
            &generated
        } else {
            return base;
        };
        if slides.images.len() < 2 || still {
            return base;
        }
        let period = DURATIONS[slides.speed.min(4)];
        let time = self.start.get_or_insert_with(Instant::now).elapsed();
        let tick = time.as_secs() / period;
        let next = slides.choose(tick);
        ctx.request_repaint_after(Duration::from_secs((tick + 1) * period).saturating_sub(time));
        if tick == 0 && base == 0 {
            return 0;
        }
        if !(2..ART.len() + 2).contains(&next) {
            return base;
        }
        if !slides.instant && time.as_secs().is_multiple_of(period) && tick > 0 {
            let prev = slides.choose(tick - 1);
            if (2..ART.len() + 2).contains(&prev) {
                self.last = art::SCENES[prev - 2].0.into();
                self.blend =
                    Instant::now().checked_sub(Duration::from_millis(time.subsec_millis() as u64));
            }
        }
        next
    }
    pub fn fade(&mut self, ctx: &Context, art: &mut art::Art, p: &egui::Painter, r: Rect) {
        if let Some(t) = self.blend {
            let alpha = 1. - t.elapsed().as_secs_f32();
            if alpha <= 0. {
                self.blend = None;
                return;
            }
            if let Some((id, size)) = art.get(ctx, &self.last) {
                let scale = r.size() / size;
                p.with_clip_rect(r).image(
                    id,
                    Rect::from_center_size(r.center(), size * scale.x.max(scale.y)),
                    Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                    Color::from_white_alpha((255. * alpha) as u8),
                );
                ctx.request_repaint();
            }
        }
    }
}
#[derive(Default)]
pub(super) struct Studio {
    pub open: bool,
    themes: bool,
    scope: usize,
    cursor: [usize; 2],
    full: bool,
    row: usize,
    top: usize,
    edit: Option<Slides>,
    start: Option<Instant>,
}
impl Studio {
    pub fn begin(&mut self, home: &Home, themes: bool) {
        *self = Self {
            open: true,
            themes,
            scope: ALL,
            cursor: [home.scene.min(ART.len() + 1), home.theme.min(19)],
            row: 2,
            ..Default::default()
        };
    }
    pub fn demo(&mut self, home: &Home, themes: bool) {
        self.begin(home, themes);
        self.cursor = [
            art::SCENES
                .iter()
                .position(|(key, _)| *key == "tv-2")
                .unwrap()
                + 2,
            10,
        ];
    }
    fn switch_scope(&mut self, home: &Home, n: usize) {
        self.scope = n;
        self.cursor = [
            home.scene_id(n),
            home.themes.get(&n).copied().unwrap_or(home.theme).min(19),
        ];
    }
    fn navigate(&mut self, home: &Home, dx: isize, dy: isize) {
        let tab = self.themes as usize;
        let max = if self.themes { 19 } else { ART.len() + 1 };
        if self.row == 0 {
            self.top = self.top.saturating_add_signed(dx).min(3);
            if self.top < 2 && dx != 0 {
                self.themes = self.top == 1;
            }
        } else if self.row == 1 {
            if dx != 0 {
                let idx = if self.scope == ALL { 0 } else { self.scope + 1 };
                let n = idx.saturating_add_signed(dx).min(7);
                self.switch_scope(home, if n == 0 { ALL } else { n - 1 });
            }
        } else {
            let current = self.cursor[tab];
            if dy < 0 && current < 5 {
                self.row = 1;
                return;
            }
            if dy > 0 && current / 5 == max / 5 {
                return;
            }
            self.cursor[tab] = current.saturating_add_signed(dx + 5 * dy).min(max);
            return;
        }
        self.row = self.row.saturating_add_signed(dy).min(2);
    }
}
fn name(themes: bool, n: usize) -> &'static str {
    if themes {
        THEMES[n]
    } else {
        match n {
            0 => "Automatique",
            1 => "Aucun",
            _ => ART[n - 2].0,
        }
    }
}
fn description(themes: bool, n: usize) -> &'static str {
    if themes {
        SUBTITLES[n]
    } else {
        match n {
            0 => "Les illustrations de chaque écran défilent automatiquement.",
            1 => "Le fond uni garde la couleur de l’écran.",
            _ => match ART[n - 2].1 {
                7 => "Boutique",
                s => NAMES[s],
            },
        }
    }
}
fn family(themes: bool, n: usize) -> &'static str {
    if themes {
        ["Classiques", "Matières", "Rétro", "Illustrés"][n / 5]
    } else {
        "Fonds dessinés"
    }
}
fn dock_sample(art: &mut art::Art, p: &egui::Painter, r: Rect, n: usize, count: usize) {
    let h = r.height();
    let pixel = (10..=14).contains(&n);
    chrome::glass(p, r, if pixel { 0. } else { h * 0.28 }, n);
    let dark = matches!(n, 10 | 11 | 19);
    for j in 0..count {
        let center = pos2(
            r.left() + r.width() * (j as f32 + 0.5) / count as f32,
            r.top() + h * 0.40,
        );
        let tile = Rect::from_center_size(center, Vec2::splat(h * 0.55));
        let dest = j + 1;
        if pixel {
            retro::paint(p, tile, n, dest, j == 0)
        } else if n >= 15 {
            let key = format!("{}-{}", desk::PACKS[n - 15], desk::ICON[dest]);
            if let Some(t) = art.get(p.ctx(), &key) {
                art::paint(p, tile, t, false)
            }
        } else {
            chrome::tile(
                p,
                tile,
                if pixel { 1 } else { (h * 0.15) as u8 },
                chrome::color(dest),
                j == 0,
                n,
            );
            if let Some(t) = art.symbol(p.ctx(), dest) {
                art::paint(p, tile.shrink(h * 0.10), t, false)
            } else {
                p.text(
                    center,
                    Align2::CENTER_CENTER,
                    &NAMES[dest][..1],
                    chrome::bold(h * 0.27),
                    Color::WHITE,
                );
            }
        }
        let label = if j == 0 { "TV" } else { NAMES[dest] };
        p.text(
            pos2(center.x, r.bottom() - h * 0.17),
            Align2::CENTER_CENTER,
            label,
            chrome::bold(h * 0.135),
            if dark {
                Color::BLACK
            } else if n == 14 {
                MINT
            } else {
                Color::WHITE
            },
        );
    }
}
fn edit(ctx: &Context, edit: &mut Option<Slides>) -> Option<Slides> {
    let s = edit.as_mut()?;
    let result = egui::Modal::new(egui::Id::new("compose")).show(ctx, |ui| {
        ui.set_width(ctx.screen_rect().width().min(610.) - 54.);
        ui.heading("Diaporama");
        ui.horizontal_wrapped(|ui| {
            for (n, title) in ["15 s", "30 s", "1 min", "5 min", "15 min"]
                .into_iter()
                .enumerate()
            {
                ui.selectable_value(&mut s.speed, n, title);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut s.shuffle, "Ordre aléatoire");
            ui.checkbox(&mut s.instant, "Sans fondu");
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .max_height(ctx.screen_rect().height() * 0.54)
            .show(ui, |ui| {
                let mut action = None;
                for (i, &n) in s.images.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.add_enabled(i > 0, egui::Button::new("↑")).clicked() {
                            action = Some((i, -1))
                        }
                        if ui
                            .add_enabled(i + 1 < s.images.len(), egui::Button::new("↓"))
                            .clicked()
                        {
                            action = Some((i, 1))
                        }
                        if ui.button("Retirer").clicked() {
                            action = Some((i, 0))
                        }
                        ui.strong(name(false, n));
                    });
                }
                if let Some((i, d)) = action {
                    if d == 0 {
                        s.images.remove(i);
                    } else {
                        s.images.swap(i, i.saturating_add_signed(d));
                    }
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    for n in 2..ART.len() + 2 {
                        if !s.images.contains(&n)
                            && ui.button(format!("+ {}", name(false, n))).clicked()
                        {
                            s.images.push(n)
                        }
                    }
                });
            });
        ui.horizontal(|ui| {
            if ui.button("Annuler").clicked() {
                return -1;
            }
            if ui
                .add_enabled(
                    !s.images.is_empty(),
                    egui::Button::new("Garder le diaporama"),
                )
                .clicked()
            {
                return 1;
            }
            0
        })
        .inner
    });
    if result.inner == 1 {
        return edit.take();
    }
    if result.inner < 0 || result.should_close() {
        *edit = None
    }
    None
}
impl Dock {
    pub fn studio_page(&mut self, ctx: &Context) {
        self.desk.art.poll(ctx);
        let studio = &mut self.studio;
        let home = &mut self.desk.home;
        let art = &mut self.desk.art;
        let region = ctx.screen_rect();
        let k = (region.width() / 1440.).min(region.height() / 900.);
        let offset = region.center() - vec2(720., 450.) * k;
        let point = |x: f32, y: f32| offset + vec2(x, y) * k;
        let rect = |x, y, w, h| Rect::from_min_size(point(x, y), vec2(w, h) * k);
        let key = |key| ctx.input(|i| i.key_pressed(key));
        let mut keep = false;
        if studio.full {
            if ctx.input(|i| {
                i.pointer.any_click()
                    || i.events.iter().any(|e| {
                        matches!(
                            e,
                            egui::Event::Key {
                                pressed: true,
                                repeat: false,
                                ..
                            }
                        )
                    })
            }) {
                studio.full = false;
                ctx.request_repaint();
                return;
            }
        } else if studio.edit.is_none() {
            if key(Key::Escape) {
                studio.open = false;
                ctx.request_repaint();
                return;
            }
            if key(Key::Space) {
                studio.full = true;
            }
            let dx = key(Key::ArrowRight) as isize - key(Key::ArrowLeft) as isize;
            let scroll = ctx.input(|i| i.raw_scroll_delta.y);
            let dy = (key(Key::ArrowDown) || scroll < -4.) as isize
                - (key(Key::ArrowUp) || scroll > 4.) as isize;
            if dx != 0 || dy != 0 {
                studio.navigate(home, dx, dy)
            }
            if key(Key::Enter) {
                match studio.row {
                    0 => match studio.top {
                        0 | 1 => studio.themes = studio.top == 1,
                        2 => studio.full = true,
                        _ => studio.open = false,
                    },
                    1 => studio.row = 2,
                    _ => keep = true,
                }
            }
        }
        let themes = studio.themes;
        let scope = studio.scope;
        let tab = themes as usize;
        let n = studio.cursor[tab];
        let time = studio
            .start
            .get_or_insert_with(Instant::now)
            .elapsed()
            .as_secs();
        let shop = if self.desk.person.still {
            0
        } else {
            ctx.request_repaint_after(Duration::from_secs(15 - time % 15));
            (time / 15) % 3
        };
        let scene = if themes {
            if scope == ALL {
                0
            } else {
                home.scene_id(scope)
            }
        } else {
            n
        };
        let key = match scene {
            0 if themes && scope == ALL => "tv-1",
            0 if scope == ALL => ["store-1", "store-2", "store-3"][shop as usize],
            0 => desk::SCENE[scope],
            1 => "",
            _ => art::SCENES[scene - 2].0,
        };
        let bg = art.get(ctx, key);
        let accent = Color::from_rgb(99, 223, 248);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let p = ui.painter().clone();
                p.rect_filled(region, 0, INK);
                if let Some(t) = bg {
                    art::paint(&p, region, t, true)
                }
                let theme = if themes { n } else { studio.cursor[1] };
                let target = home.theme_target;
                let sample = |art: &mut art::Art, p: &egui::Painter, y: f32, scale: f32| {
                    let dock = rect(720. - 266. * scale, y, 316. * scale, 61. * scale);
                    let panel = rect(720. + 70. * scale, y, 196. * scale, 61. * scale);
                    let window = if target == 1 { 0 } else { theme };
                    dock_sample(art, p, dock, if target == 2 { 0 } else { theme }, 6);
                    chrome::glass(p, panel, 10. * k * scale, window);
                    let ink = if matches!(window, 10 | 11 | 19) {
                        Color::BLACK
                    } else {
                        Color::WHITE
                    };
                    p.text(
                        panel.min + vec2(11., 16.) * k * scale,
                        Align2::LEFT_CENTER,
                        "Fenêtres",
                        chrome::bold(12. * k * scale),
                        ink,
                    );
                    p.text(
                        panel.min + vec2(11., 34.) * k * scale,
                        Align2::LEFT_CENTER,
                        "Colonne, panneaux, fiches, réglages",
                        FontId::proportional(10. * k * scale),
                        ink,
                    );
                    p.rect_filled(
                        Rect::from_min_size(
                            panel.min + vec2(11., 48.) * k * scale,
                            vec2(42., 4.) * k * scale,
                        ),
                        2.,
                        ink,
                    );
                };
                if studio.full {
                    if themes {
                        sample(art, &p, 385., 2.05)
                    }
                    return;
                }
                chrome::shade(&p, region, false, &[(0., 158), (0.42, 0)]);
                chrome::shade(
                    &p,
                    region,
                    false,
                    &[(0.34, 0), (0.5248, 158), (0.736, 219), (1., 235)],
                );
                let label = |x, y, t: &str, size, c| {
                    p.text(
                        point(x, y),
                        Align2::LEFT_CENTER,
                        t,
                        chrome::bold(size * k),
                        c,
                    );
                };
                let icons: [_; 11] =
                    [22, 17, 22, 20, 0, 1, 2, 3, 4, 5, 6].map(|n| art.symbol(ctx, n));
                if let Some(t) = icons[0] {
                    art::paint(&p, rect(71., 60., 27., 24.), t, false)
                }
                let chip =
                    |ui: &mut Ui, r: Rect, t: &str, active: bool, focused: bool, done: bool| {
                        let a = ui
                            .interact(r, ui.id().with(t), Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        let bg = if done {
                            Color::from_rgb(164, 229, 193)
                        } else {
                            Color::from_white_alpha(if active || a.hovered() { 15 } else { 3 })
                        };
                        let border = if focused {
                            Color::LIGHT_RED
                        } else if active {
                            accent
                        } else {
                            Color::from_white_alpha(7)
                        };
                        p.rect(
                            r,
                            24. * k,
                            bg,
                            Stroke::new(if focused { 2. } else { 1. }, border),
                            StrokeKind::Inside,
                        );
                        let icon = [
                            "Fonds",
                            "Thème",
                            "Tous les écrans",
                            "Accueil",
                            "TV",
                            "Films",
                            "Séries",
                            "Recherche",
                            "Favoris",
                            "Réglages",
                        ]
                        .iter()
                        .position(|v| *v == t)
                        .and_then(|i| icons[i + 1]);
                        if let Some(tex) = icon {
                            art::paint(
                                &p,
                                Rect::from_center_size(
                                    r.left_center() + vec2(23. * k, 0.),
                                    Vec2::splat(18. * k),
                                ),
                                tex,
                                false,
                            );
                        }
                        p.text(
                            r.center() + vec2(if icon.is_some() { 12. * k } else { 0. }, 0.),
                            Align2::CENTER_CENTER,
                            t,
                            chrome::bold(17. * k),
                            if done { Color::BLACK } else { Color::WHITE },
                        );
                        a.clicked()
                    };
                label(109., 72., "Studio", 23., Color::WHITE);
                for (j, (x, w, t)) in [
                    (204., 117., "Fonds"),
                    (334., 119., "Thème"),
                    (1080., 150., "↗  Plein écran"),
                    (1244., 126., "✓  Terminé"),
                ]
                .into_iter()
                .enumerate()
                {
                    if chip(
                        ui,
                        rect(x, 49., w, 47.),
                        t,
                        j == tab,
                        studio.row == 0 && studio.top == j,
                        j == 3,
                    ) {
                        studio.top = j;
                        match j {
                            0 | 1 => studio.themes = j == 1,
                            2 => studio.full = true,
                            _ => studio.open = false,
                        }
                    }
                }
                let mut x = 76.;
                for (j, label) in [
                    "Tous les écrans",
                    "Accueil",
                    "TV",
                    "Films",
                    "Séries",
                    "Recherche",
                    "Favoris",
                    "Réglages",
                ]
                .into_iter()
                .enumerate()
                {
                    let size = [184., 125., 92., 108., 114., 147., 124., 136.][j];
                    let idx = if j == 0 { ALL } else { j - 1 };
                    if chip(
                        ui,
                        rect(x, 123., size, 46.),
                        label,
                        scope == idx,
                        studio.row == 1 && scope == idx,
                        false,
                    ) {
                        studio.switch_scope(home, idx)
                    }
                    x += size + 10.;
                }
                if chip(
                    ui,
                    rect(1100., 177., 270., 40.),
                    if scope == ALL {
                        "Le même partout"
                    } else {
                        "Comme tous les écrans"
                    },
                    false,
                    false,
                    false,
                ) {
                    home.inherit(scope, themes);
                    studio.switch_scope(home, scope);
                    self.desk.changed = true;
                }
                label(70., 210., name(themes, n), 31., Color::WHITE);
                p.text(
                    point(70., 246.),
                    Align2::LEFT_CENTER,
                    description(themes, n),
                    FontId::proportional(19. * k),
                    Color::LIGHT_GRAY,
                );
                let family_label = if themes {
                    format!("Docks · {}", family(true, n))
                } else {
                    "Fonds dessinés".to_owned()
                };
                label(
                    70.,
                    279.,
                    &format!("{family_label}    ·    Inclus"),
                    16.,
                    Color::WHITE,
                );
                let kept = if themes {
                    home.themes.get(&scope).copied().unwrap_or(home.theme)
                } else {
                    home.scene_id(scope)
                };
                label(
                    310.,
                    279.,
                    if n == kept {
                        "✓  Choix actuel"
                    } else if scope == ALL {
                        "OK le garde pour tous les écrans"
                    } else {
                        "OK le garde pour cet écran"
                    },
                    17.,
                    accent,
                );
                if !themes
                    && chip(
                        ui,
                        rect(1100., 219., 270., 46.),
                        "Composer un diaporama",
                        false,
                        false,
                        false,
                    )
                {
                    let mut s = home
                        .shows
                        .get(&home.source_scope(scope))
                        .cloned()
                        .unwrap_or_default();
                    s.sanitize();
                    if s.images.is_empty() && n >= 2 {
                        s.images.push(n)
                    }
                    studio.edit = Some(s);
                }
                sample(art, &p, 306., 1.);
                let max = if themes { 20 } else { ART.len() + 2 };
                let start = (n / 5 / 2) * 10;
                let moved = ctx.input(|i| i.pointer.delta() != Vec2::ZERO);
                for j in start..(start + 10).min(max) {
                    let x = 82. + 258. * ((j - start) % 5) as f32;
                    let y = 445. + 214. * ((j - start) / 5) as f32;
                    if j % 5 == 0 {
                        label(70., y - 22., family(themes, j), 18., Color::LIGHT_GRAY);
                    }
                    let r = rect(x, y, 244., 97.);
                    let a = ui
                        .interact(
                            rect(x, y, 244., 164.),
                            ui.id().with(("sample", j)),
                            Sense::click(),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if (a.hovered() && moved) || a.clicked() {
                        studio.cursor[tab] = j;
                        studio.row = 2;
                        ctx.request_repaint();
                    }
                    if a.clicked() {
                        keep = true;
                    }
                    let pic = if themes {
                        bg
                    } else if j == 0 {
                        art.get(ctx, "store-1")
                    } else if j == 1 {
                        None
                    } else {
                        art.get(ctx, art::SCENES[j - 2].0)
                    };
                    p.rect_filled(r, 15. * k, INK);
                    if let Some(t) = pic {
                        let crop = r.size() / t.1;
                        let crop = crop / crop.max_elem();
                        egui::Image::from_texture(t)
                            .uv(Rect::from_center_size(pos2(0.5, 0.5), crop))
                            .corner_radius(15. * k)
                            .paint_at(ui, r);
                    }
                    if themes {
                        p.rect_filled(r, 15. * k, Color::from_black_alpha(103));
                        dock_sample(art, &p, rect(x + 43., y + 24., 158., 49.), j, 4);
                    }
                    let active = n == j && studio.row == 2;
                    p.rect_stroke(
                        r.expand(if active { 3. * k } else { 0. }),
                        15. * k,
                        Stroke::new(
                            if active { 3. * k } else { 1. },
                            if active {
                                Color::from_rgb(255, 43, 59)
                            } else if j == kept {
                                accent
                            } else {
                                Color::from_white_alpha(42)
                            },
                        ),
                        StrokeKind::Outside,
                    );
                    label(x, y + 114., name(themes, j), 17., Color::WHITE);
                    let g = p.layout(
                        description(themes, j).into(),
                        FontId::proportional(14. * k),
                        Color::LIGHT_GRAY,
                        243. * k,
                    );
                    p.with_clip_rect(rect(x, y + 129., 244., 47.)).galley(
                        point(x, y + 129.),
                        g,
                        Color::LIGHT_GRAY,
                    );
                }
                label(
                    74.,
                    855.,
                    &format!(
                        "↑ ↓   Parcourir les collections      {} / {}",
                        start / 10 + 1,
                        max.div_ceil(10)
                    ),
                    15.,
                    Color::LIGHT_GRAY,
                );
                p.text(
                    point(1369., 855.),
                    Align2::RIGHT_CENTER,
                    "Entrée   choisir        Espace   plein écran        Échap   terminé",
                    chrome::bold(16. * k),
                    Color::WHITE,
                );
            });
        if keep {
            home.keep(scope, themes, studio.cursor[tab]);
            self.desk.changed = true;
            self.cycle = Default::default();
        }
        if let Some(slides) = edit(ctx, &mut studio.edit) {
            let first = slides.images[0];
            home.keep(scope, false, first);
            home.shows.insert(scope, slides);
            studio.cursor[0] = first;
            self.desk.changed = true;
            self.cycle = Default::default();
        }
        if self.desk.changed {
            self.save_library()
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trial_does_not_save_and_reset_preserves_other_tab() {
        let mut h = Home::default();
        let mut s = Studio::default();
        s.begin(&h, true);
        s.navigate(&h, 0, 1);
        s.navigate(&h, 1, 1);
        assert_eq!(s.cursor, [0, 11]);
        assert_eq!(h.theme, 0);
        h.keep(0, true, 11);
        h.keep(1, false, 13);
        h.keep(ALL, true, 18);
        assert_eq!(h.themes.get(&0), Some(&11));
        h.inherit(ALL, true);
        assert!(h.themes.is_empty());
        assert_eq!(h.scene_id(1), 13);
    }
    #[test]
    fn slideshow_deduplicates_and_visits_each_picture() {
        let mut s = Slides {
            images: vec![0, 1, 2, 3, 3, 4, 5, 45, usize::MAX],
            speed: 8,
            instant: false,
            shuffle: true,
        };
        s.sanitize();
        assert_eq!(s.images, vec![2, 3, 4, 5]);
        assert_eq!(s.speed, 4);
        for n in 0..20 {
            let mut order: Vec<_> = (0..4).map(|j| s.choose(n * 4 + j)).collect();
            order.sort_unstable();
            assert_eq!(order, s.images);
            assert_ne!(s.choose(n * 4 + 3), s.choose(n * 4 + 4));
        }
    }
    #[test]
    fn all_studio_assets_and_descriptions_are_reachable() {
        assert_eq!(ART.len(), art::SCENES.len());
        for (i, (key, data)) in art::SCENES.iter().enumerate() {
            assert!(!data.is_empty() && !key.is_empty() && !name(false, i + 2).is_empty());
        }
        for (i, _) in THEMES.iter().enumerate() {
            assert!(!description(true, i).is_empty());
        }
        for n in 0..=7 {
            assert!(ART.iter().any(|a| a.1 == n));
        }
    }
    #[test]
    fn local_override_and_reduced_motion() {
        let mut h = Home::default();
        h.keep(ALL, false, 3);
        h.shows.insert(
            ALL,
            Slides {
                images: vec![3, 4, 5],
                ..Default::default()
            },
        );
        h.keep(2, false, 12);
        let mut c = Cycle::default();
        let ctx = Context::default();
        assert_eq!(c.picture(&ctx, &h, 2, 2, false), 12);
        assert_eq!(c.picture(&ctx, &h, 3, 3, false), 3);
        c.start = Instant::now().checked_sub(Duration::from_secs(16));
        assert_eq!(c.picture(&ctx, &h, 3, 3, false), 4);
        assert_eq!(c.picture(&ctx, &h, 3, 3, true), 3);
        h.inherit(2, false);
        assert_eq!(h.scene_id(2), 3);
    }
}
