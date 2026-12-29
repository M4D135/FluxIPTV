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
pub(super) const ALL: usize = 10;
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
    fn chosen(&self, col: usize) -> bool {
        match col {
            0..=4 => col == self.speed,
            5 | 6 => self.shuffle == (col == 6),
            7 | 8 => self.instant == (col == 8),
            _ => false,
        }
    }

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
    pub(super) fn inherit(&mut self, scope: usize, themes: bool) {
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
            let mut plan = home.plan(scope);
            plan.images = images;
            plan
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
pub(super) const FAMILIES: [(&str, usize, usize); 5] = [
    ("Flux", 0, 5),
    ("Téléphones et bureaux d’aujourd’hui", 5, 3),
    ("Années 2000", 8, 2),
    ("Rétro", 10, 5),
    ("Illustrés", 15, 5),
];
const MODES: [&str; 3] = ["Automatique", "Aucun", "Images choisies"];
const PLAYBACK: [&str; 9] = [
    "15 s",
    "30 s",
    "1 min",
    "5 min",
    "15 min",
    "Dans l’ordre",
    "Au hasard",
    "Fondu",
    "Direct",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    Header,
    Scope,
    Themes(usize),
    Mode,
    Art,
    Order,
    Playback,
}

#[derive(Default)]
pub(super) struct Studio {
    pub open: bool,
    themes: bool,
    scope: usize,
    row: usize,
    columns: [usize; 7],
    start: Option<Instant>,
    full: bool,
    full_since: Option<Instant>,
    moving: bool,
    waiting: Option<(usize, Instant)>,
    resting: Option<usize>,
    cycle: Cycle,
    scroll: f32,
    first_row: usize,
    first_col: [usize; 7],
    scope_tail: bool,
}
impl Home {
    fn plan(&self, scope: usize) -> Slides {
        let base = self.scene_id(scope);
        let mut plan = self
            .shows
            .get(&self.source_scope(scope))
            .cloned()
            .unwrap_or(Slides {
                speed: 2,
                ..Default::default()
            });
        plan.sanitize();
        if base >= 2 && plan.images.first() != Some(&base) {
            plan.images = vec![base];
        }
        plan
    }
    fn save_plan(&mut self, scope: usize, base: usize, plan: Slides) {
        self.keep(scope, false, base);
        self.shows.insert(scope, plan);
    }
    fn selected_theme(&self, scope: usize) -> usize {
        self.themes
            .get(&scope)
            .copied()
            .unwrap_or(self.theme)
            .min(THEMES.len() - 1)
    }
}
impl Studio {
    // Opening from Settings starts on the requested tab. The capture
    // harness can instead place the cursor on a particular card.
    pub fn open_shelf(&mut self, home: &Home, themes: bool) {
        self.begin(home, themes);
        self.row = 0;
        self.first_row = 2;
    }
    fn begin(&mut self, home: &Home, themes: bool) {
        *self = Self {
            open: true,
            themes,
            scope: ALL,
            row: 2,
            ..Default::default()
        };
        self.switch_scope(home, ALL);
        if themes {
            self.row = 2 + group(home.theme.min(19));
            self.first_row = self.row;
        }
    }
    pub fn fullscreen(&mut self) {
        self.full = true;
        self.full_since = Some(Instant::now());
    }

    pub fn preview_theme(&mut self, home: &Home, theme: usize) {
        self.begin(home, true);
        let family = group(theme);
        self.row = 2 + family;
        self.first_row = self.row;
        self.columns[self.row] = theme - FAMILIES[family].1;
    }
    pub fn demo(&mut self, home: &Home, themes: bool) {
        self.begin(home, themes);
        if themes {
            self.row = 2 + group(10);
            self.first_row = self.row;
            self.columns[self.row] = 0;
        } else {
            self.row = 3;
            self.columns[self.row] = art::SCENES
                .iter()
                .position(|(key, _)| *key == "tv-2")
                .unwrap_or_default();
        }
    }
    // Match the native resting cursor: passing quickly over a row should
    // not trigger a full-resolution decode for every image on the way.
    fn rest(&mut self, scene: usize, delayed: bool, now: Instant) -> Option<Duration> {
        const DELAY: Duration = Duration::from_millis(220);
        if delayed && self.resting.is_some_and(|last| last != scene) {
            let since = match self.waiting {
                Some((pending, since)) if pending == scene => since,
                _ => {
                    self.waiting = Some((scene, now));
                    now
                }
            };
            let remaining = DELAY.saturating_sub(now.saturating_duration_since(since));
            if !remaining.is_zero() {
                return Some(remaining);
            }
        }
        self.waiting = None;
        self.resting = Some(scene);
        None
    }
    fn switch_scope(&mut self, home: &Home, scope: usize) {
        self.scope = scope;
        self.columns[0] = usize::from(self.themes);
        self.columns[1] = if scope == ALL { 0 } else { scope + 1 };
        self.columns[2..].fill(0);
        self.moving = false;
        self.first_col.fill(0);
        if self.themes {
            let n = home.selected_theme(scope);
            let f = group(n);
            self.columns[2 + f] = n - FAMILIES[f].1;
        } else {
            let base = home.scene_id(scope);
            let plan = home.plan(scope);
            self.columns[2] = base.min(2);
            self.columns[3] = plan.images.first().copied().unwrap_or(2) - 2;
            let controls = if base >= 2 && plan.images.len() > 1 {
                5
            } else {
                4
            };
            self.columns[controls] = plan.speed;
        }
    }
    fn own(&self, home: &Home) -> (bool, bool) {
        let map = if self.themes {
            &home.themes
        } else {
            &home.scenes
        };
        (
            self.scope != ALL && map.contains_key(&self.scope),
            !map.is_empty(),
        )
    }
    fn rows(&self, home: &Home) -> Vec<(Line, usize)> {
        let (follow, same) = self.own(home);
        let mut lines = vec![
            (Line::Header, 4),
            (Line::Scope, 8 + follow as usize + same as usize),
        ];
        if self.themes {
            lines.extend(
                FAMILIES
                    .iter()
                    .enumerate()
                    .map(|(i, f)| (Line::Themes(i), f.2)),
            );
        } else {
            lines.extend([(Line::Mode, 3), (Line::Art, ART.len())]);
            let base = home.scene_id(self.scope);
            if base >= 2 {
                let count = home.plan(self.scope).images.len();
                if count > 1 {
                    lines.push((Line::Order, count));
                }
            }
            if base != 1 {
                lines.push((Line::Playback, PLAYBACK.len()));
            }
        }
        lines
    }
    // A chevron scrolls the picker. Only Enter, a destination click or
    // directional navigation should change which screen is being edited.
    fn page_scopes(&mut self, right: bool) {
        self.scope_tail = right;
        self.focus(1, if right { 8 } else { 0 });
    }
    fn detail(&self, home: &Home, plan: &Slides, line: Line, col: usize, scene: usize) -> String {
        let en = home.english;
        let scope = self.scope;
        let tx = |key: &str| text(en, key).to_owned();
        let about = |key: &str, index: usize| tx(key).replace("%@", text(en, SCOPES[index]));
        match line {
            Line::Header=>tx(["Les images derrière chaque écran, seules ou l’une après l’autre.","Le thème de la barre et de ses icônes, pour chaque écran.","Le fond seul, sans le studio. Une touche pour revenir.","Ce qui est gardé reste en place."][col]),
            Line::Scope if col==0=>tx("Le choix des écrans qui ne gardent pas le leur."),
            Line::Scope if col>=8=>{
                if col==8 && self.own(home).0 {about("%@ reprend le choix de tous les écrans.",scope+1)}
                else{tx("Chaque écran reprend le choix de tous les écrans.")}
            }
            Line::Scope=>{
                let map=if self.themes{&home.themes}else{&home.scenes};
                if !map.contains_key(&(col-1)){about("%@ suit le choix de tous les écrans.",col)}
                else if col==1&&!self.themes {tx("Accueil garde son propre choix ; une destination sélectionnée montre le fond de son écran.")}
                else{about("%@ garde son propre choix.",col)}
            }
            Line::Mode if col==0=>match scope{
                ALL=>tx("Chaque écran montre les images dessinées pour lui, l’une après l’autre."),
                0=>tx("L’accueil montre les images de l’écran qu’ouvre son icône sélectionnée."),
                _=>about("Les images dessinées pour %@, l’une après l’autre.",scope+1)
            },
            Line::Mode if col==1=>tx("La couleur de l’écran, sans image. Le plus léger à afficher."),
            Line::Mode=> match plan.images.len() {
                0=>tx("Choisissez une ou plusieurs images plus bas : elles passent l’une après l’autre."),
                n=>tx(if n==1{"%lld image choisie, l’une après l’autre."}else{"%lld images choisies, l’une après l’autre."}).replace("%lld",&n.to_string())
            },
            Line::Art=>match ART[scene-2].1{7=>tx("Dessiné pour la boutique ; tout écran peut le montrer."),n=>about("Dessiné pour l’écran %@.",n+1)},
            Line::Order=>tx("Image %lld sur %lld du diaporama.").replacen("%lld",&(col+1).to_string(),1).replace("%lld",&plan.images.len().to_string()),
            Line::Themes(_)=>tx(description(true,scene)),
            Line::Playback if col<=4=>tx("Chaque image reste %@ avant la suivante.").replace("%@",text(en,PLAYBACK[col])),
            Line::Playback=>tx(["Les images passent dans l’ordre choisi.","Un ordre nouveau à chaque tour, sans reprendre l’image qui a fini le tour d’avant.","Les images se fondent l’une dans l’autre.","Les images se remplacent d’un coup."][col-5]),
        }
    }
    fn focus(&mut self, row: usize, col: usize) {
        if row != self.row {
            self.moving = false;
        }
        self.row = row;
        self.columns[row] = col;
    }
    fn select(&mut self, home: &Home, row: usize, col: usize) {
        self.focus(row, col);
        if row == 0 && col < 2 && self.themes != (col == 1) {
            self.themes = col == 1;
            self.switch_scope(home, self.scope);
        }
        if row == 1 && col < 8 {
            let scope = if col == 0 { ALL } else { col - 1 };
            if scope != self.scope {
                self.switch_scope(home, scope);
            }
        }
    }
    fn navigate(&mut self, home: &mut Home, dx: isize, dy: isize) -> bool {
        let lines = self.rows(home);
        if dy != 0 {
            self.moving = false;
            if self.row == lines.len() - 1 && dy > 0 {
                self.row = 0;
                self.columns[0] = 3;
                return false;
            }
            if self.row == 0 && dy < 0 && self.columns[0] == 3 {
                self.row = lines.len() - 1;
                return false;
            }
            let next = self.row.saturating_add_signed(dy).min(lines.len() - 1);
            if self.themes && self.row >= 2 && next >= 2 {
                self.columns[next] = self.columns[self.row];
            }
            self.row = next;
            return false;
        }
        let (line, len) = lines[self.row];
        let from = self.columns[self.row].min(len - 1);
        let col = from.saturating_add_signed(dx).min(len - 1);
        if col == from {
            return false;
        }
        self.select(home, self.row, col);
        if self.moving && line == Line::Order {
            let mut s = home.plan(self.scope);
            let picked = s.images.remove(from);
            s.images.insert(col, picked);
            home.save_plan(self.scope, s.images[0], s);
            return true;
        }
        false
    }
    fn activate(&mut self, home: &mut Home) -> bool {
        let lines = self.rows(home);
        let (line, len) = lines[self.row];
        let col = self.columns[self.row].min(len - 1);
        let scope = self.scope;
        match line {
            Line::Header if col == 3 => self.open = false,
            Line::Header if col == 2 => self.fullscreen(),
            Line::Scope if col >= 8 => {
                home.inherit(
                    if col == 8 && self.own(home).0 {
                        scope
                    } else {
                        ALL
                    },
                    self.themes,
                );
                self.switch_scope(home, scope);
                return true;
            }
            Line::Header | Line::Scope => {
                self.select(home, self.row, col);
                self.row = 2;
            }
            Line::Themes(f) => {
                home.keep(scope, true, FAMILIES[f].1 + col);
                return true;
            }
            Line::Order => self.moving = !self.moving,
            Line::Art | Line::Mode | Line::Playback => {
                let mut s = home.plan(scope);
                let mut base = home.scene_id(scope);
                match line {
                    Line::Art => {
                        let picture = col + 2;
                        if base < 2 {
                            s.images.clear();
                        }
                        if let Some(pos) = s.images.iter().position(|i| *i == picture) {
                            s.images.remove(pos);
                        } else {
                            s.images.push(picture);
                        }
                        base = s.images.first().copied().unwrap_or(0);
                    }
                    Line::Mode => {
                        if col == 2 && s.images.is_empty() {
                            return false;
                        }
                        base = if col < 2 { col } else { s.images[0] };
                    }
                    _ => match col {
                        0..=4 => s.speed = col,
                        5 | 6 => s.shuffle = col == 6,
                        _ => s.instant = col == 8,
                    },
                }
                home.save_plan(scope, base, s);
                let after = self.rows(home);
                if after != lines {
                    let speed = home.plan(scope).speed;
                    if let Some(i) = after.iter().position(|l| l.0 == Line::Playback) {
                        self.columns[i] = speed;
                    }
                    if let Some(i) = after.iter().position(|l| l.0 == Line::Order) {
                        self.columns[i] = 0;
                    }
                }
                return true;
            }
        }
        false
    }
}
pub(super) fn group(n: usize) -> usize {
    FAMILIES.iter().rposition(|f| n >= f.1).unwrap_or_default()
}
pub(super) fn family(n: usize) -> &'static str {
    FAMILIES[group(n)].0
}
pub(super) fn name(themes: bool, n: usize) -> &'static str {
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
pub(super) fn description(themes: bool, n: usize) -> &'static str {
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
// A few catalogue translations have a different meaning in the Studio.
fn text(en: bool, value: &str) -> &str {
    if !en {
        return value;
    }
    match value {
        "Rétro" => "Retro",
        "Bureau vert" => "Green desktop",
        "Biseaux" => "Bevels",
        "Les images que vous choisissez." => "Pictures you choose.",
        "Les illustrations de chaque écran défilent automatiquement." => {
            "Each screen cycles through its artwork automatically."
        }
        "Le fond uni garde la couleur de l’écran." => {
            "A solid backdrop keeps the screen colour."
        }
        _ => desk::translated(true, value),
    }
}
// Desk.pt = 1.35 times the TV unit. The original shows the same assembly
// at 65% in Studio and at regular size against the bottom of the full preview.
fn sample_rects(region: Rect, k: f32, y: f32, scale: f32) -> (Rect, Rect) {
    let pt = 1.35 * 0.75 * k;
    let unit = pt * 0.65 * scale;
    let h = 98. * unit;
    let bottom = if y == 0. {
        region.bottom() - 28. * pt
    } else {
        region.center().y + (y - 450.) * k + h
    };
    let left = region.center().x - 405. * unit;
    let dock = Rect::from_min_size(
        pos2(left, bottom - (90. + 8. / 1.35) * unit),
        vec2(482., 90. + 8. / 1.35) * unit,
    );
    let panel = Rect::from_min_size(pos2(left + 510. * unit, bottom - h), vec2(300. * unit, h));
    (dock, panel)
}

fn hint_opacity(seconds: f32, still: bool) -> f32 {
    if seconds < 2.6 {
        1.
    } else if still {
        0.
    } else {
        ((3. - seconds) / 0.4).clamp(0., 1.)
    }
}

pub(super) fn dock_sample(
    art: &mut art::Art,
    p: &egui::Painter,
    r: Rect,
    n: usize,
    count: usize,
    selected: usize,
    home: &Home,
) {
    let h = r.height() * 90. / (90. + 8. / 1.35);
    let skinned = (5..=14).contains(&n);
    art.dock_plate(p, r, h * 28. / 90., n);

    // FluxDockMetrics.regular has a nine point inset and four point gaps.
    let advance = r.width() / (78. * count as f32 + 14.);
    for j in 0..count {
        let center = pos2(
            r.left() + (46. + 78. * j as f32) * advance,
            r.top() + h * 34. / 90.,
        );
        let tile = Rect::from_center_size(center, Vec2::splat(h * 50. / 90.));
        let dest = j + 1;
        let tile = if dest == selected {
            let radius = if (10..=14).contains(&n) {
                0.
            } else {
                tile.width() * 0.28
            };
            chrome::dock_focus(p, tile, home.focus, 0, chrome::color(dest), radius)
        } else {
            tile
        };
        if skinned {
            skins::icon(art, p, tile, n, dest, dest == selected, None)
        } else if n >= 15 {
            let key = format!("{}-{}", desk::PACKS[n - 15], desk::ICON[dest]);
            if let Some(t) = art.get(p.ctx(), &key) {
                art::paint(p, tile, t, false)
            }
        } else {
            chrome::tile(
                p,
                tile,
                (h * 0.15) as u8,
                chrome::color(dest),
                dest == selected,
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
        skins::label(
            p,
            pos2(center.x, r.bottom() - h * 0.17),
            text(home.english, label),
            n,
            dest == selected,
            h * (18. / 1.35) / 90.,
        );
    }
}
const TABS: [&str; 4] = ["Fonds", "Thème", "Plein écran", "Terminé"];
const SCOPES: [&str; 8] = [
    "Tous les écrans",
    "Accueil",
    "TV",
    "Films",
    "Séries",
    "Recherche",
    "Favoris",
    "Réglages",
];
fn draw_hint(p: &egui::Painter, right: egui::Pos2, k: f32, key: &str, text: &str) -> f32 {
    let t = p.text(
        right,
        Align2::RIGHT_CENTER,
        text,
        FontId::proportional(15. * k),
        Color::LIGHT_GRAY,
    );
    let g = p.layout_no_wrap(key.into(), chrome::bold(15. * k), Color::WHITE);
    let sz = g.size() + vec2(16., 6.) * k;
    let r = Rect::from_center_size(t.left_center() - vec2(8. * k + sz.x * 0.5, 0.), sz);
    p.rect_filled(r, 6. * k, Color::WHITE.gamma_multiply(0.16));
    p.galley(r.center() - g.size() * 0.5, g, Color::WHITE);
    r.left() - 22. * k
}
fn thumb(ui: &Ui, r: Rect, image: Option<(egui::TextureId, Vec2)>, radius: f32) {
    let p = ui.painter();
    p.rect_filled(r, radius, INK);
    if let Some(t) = image {
        let crop = r.size() / t.1;
        egui::Image::from_texture(t)
            .uv(Rect::from_center_size(
                pos2(0.5, 0.5),
                crop / crop.max_elem(),
            ))
            .corner_radius(radius)
            .paint_at(ui, r);
    }
}
impl Dock {
    pub fn studio_page(&mut self, ctx: &Context) {
        self.desk.art.poll(ctx);
        let studio = &mut self.studio;
        let home = &mut self.desk.home;
        let en = home.english;
        let art = &mut self.desk.art;
        let region = ctx.screen_rect();
        let k = (region.width() / 1440.).min(region.height() / 900.);
        let offset = region.center() - vec2(720., 449.5) * k;
        let point = |x, y| offset + vec2(x, y) * k;
        let rect = |x, y, w, h| Rect::from_min_size(point(x, y), vec2(w, h) * k);
        let key = |key| ctx.input(|i| i.key_pressed(key));
        let mut changed = false;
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
                studio.full_since = None;
                ctx.request_repaint();
                return;
            }
        } else {
            if key(Key::Escape) {
                if studio.moving {
                    studio.moving = false;
                } else {
                    studio.open = false;
                }
                ctx.request_repaint();
                return;
            }
            if key(Key::Space) {
                studio.fullscreen();
            }
            let dx = key(Key::ArrowRight) as isize - key(Key::ArrowLeft) as isize;
            studio.scroll += ctx.input(|i| i.raw_scroll_delta.y);
            let wheel = if studio.scroll.abs() > 28. {
                let v = studio.scroll.signum() as isize;
                studio.scroll = 0.;
                v
            } else {
                0
            };
            let dy = key(Key::ArrowDown) as isize - key(Key::ArrowUp) as isize - wheel;
            if dx != 0 || dy != 0 {
                changed = studio.navigate(home, dx, dy.signum());
            }
            if ctx.input(|i| {
                i.events.iter().any(|e| {
                    matches!(
                        e,
                        egui::Event::Key {
                            key: Key::Enter,
                            pressed: true,
                            repeat: false,
                            ..
                        }
                    )
                })
            }) {
                changed |= studio.activate(home);
            }
        }
        let lines = studio.rows(home);
        let (line, len) = lines[studio.row];
        let col = studio.columns[studio.row].min(len - 1);
        // Keep the pointer over the same card between move, press and release.
        let first = studio.first_row.clamp(2, lines.len() - 2);
        studio.first_row = if studio.row < 2 {
            first
        } else {
            first
                .clamp(studio.row.saturating_sub(1), studio.row)
                .clamp(2, lines.len() - 2)
        };
        if line == Line::Scope {
            if col >= 8 {
                studio.scope_tail = true;
            }
            if col == 0 {
                studio.scope_tail = false;
            }
        }
        let themes = studio.themes;
        let scope = studio.scope;
        let scope_label = if scope == ALL {
            "tous les écrans"
        } else {
            SCOPES[scope + 1]
        };
        let base = home.scene_id(scope);
        let plan = home.plan(scope);
        let kept = home.selected_theme(scope);
        let theme = match line {
            Line::Themes(f) => FAMILIES[f].1 + col,
            _ => kept,
        };
        let rotating = !(matches!(line, Line::Art | Line::Order | Line::Mode)
            || line == Line::Header && col < 2);
        let scene = match line {
            Line::Art => col + 2,
            Line::Order => plan.images[col],
            Line::Mode if col < 2 => col,
            Line::Mode => plan.images.first().copied().unwrap_or(base),
            _ if rotating => studio.cycle.picture(
                ctx,
                home,
                scope,
                if scope == ALL { 1 } else { scope },
                self.desk.person.still,
            ),
            _ => base,
        };
        if let Some(wait) = studio.rest(
            scene,
            matches!(line, Line::Art | Line::Order) && !studio.full,
            Instant::now(),
        ) {
            ctx.request_repaint_after(wait);
        }
        let scene = studio.resting.unwrap_or(scene);
        let time = studio
            .start
            .get_or_insert_with(Instant::now)
            .elapsed()
            .as_secs();
        let key = match scene {
            _ if matches!(line, Line::Header) && col < 2 => {
                let slot = if self.desk.person.still {
                    0
                } else {
                    ctx.request_repaint_after(Duration::from_secs(15 - time % 15));
                    (time / 15) % 3
                };
                ["store-1", "store-2", "store-3"][slot as usize]
            }
            0 => desk::SCENE[if scope == ALL { 1 } else { scope }],
            1 => "",
            _ => art::SCENES[scene - 2].0,
        };
        let bg = art.get(ctx, key);
        let accent = Color::from_rgb(99, 223, 248);
        let ring = chrome::selection(home.selection);
        let mut hovered = None;
        let mut clicked = false;
        let moved = ctx.input(|i| i.pointer.delta() != Vec2::ZERO);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let p = ui.painter().clone();
                p.rect_filled(region, 0, INK);
                if let Some(t) = bg {
                    art::paint(&p, region, t, true)
                }
                if rotating {
                    studio.cycle.fade(ctx, art, &p, region);
                }
                let target = home.theme_target;
                let selected = if (1..=6).contains(&scope) { scope } else { 1 };
                let sample = |art: &mut art::Art, y: f32, scale: f32| {
                    let (dock, panel) = sample_rects(region, k, y, scale);
                    let window = if target == 1 { 0 } else { theme };
                    dock_sample(
                        art,
                        &p,
                        dock,
                        if target == 2 { 0 } else { theme },
                        6,
                        selected,
                        home,
                    );
                    if (10..=14).contains(&window) {
                        p.rect_filled(panel, 0, Color::from_gray(32));
                        p.rect_stroke(
                            panel,
                            0,
                            Stroke::new(3. * k * scale, Color::from_gray(181)),
                            StrokeKind::Inside,
                        );
                    } else {
                        chrome::glass(&p, panel, 10. * k * scale, window);
                    }
                    let s = k * scale;
                    p.text(
                        panel.min + vec2(12., 18.) * s,
                        Align2::LEFT_CENTER,
                        text(en, "Fenêtres"),
                        chrome::bold(12. * s),
                        Color::WHITE,
                    );
                    p.text(
                        panel.min + vec2(12., 36.) * s,
                        Align2::LEFT_CENTER,
                        text(en, "Colonne, panneaux, fiches, réglages"),
                        FontId::proportional(10. * s),
                        Color::LIGHT_GRAY,
                    );
                    for (x, w, a) in [(12., 42., 0.85), (59., 63., 0.35)] {
                        p.rect_filled(
                            Rect::from_min_size(panel.min + vec2(x, 49.) * s, vec2(w, 5.) * s),
                            3. * s,
                            Color::WHITE.gamma_multiply(a),
                        );
                    }
                };
                if studio.full {
                    if themes {
                        sample(art, 0., 1. / 0.65);
                    }
                    if let Some(since) = studio.full_since {
                        let elapsed = since.elapsed().as_secs_f32();
                        let opacity = hint_opacity(elapsed, self.desk.person.still);
                        if opacity > 0. {
                            let title = if en {
                                "Press a key or click to return to the studio"
                            } else {
                                "Une touche ou un clic pour revenir au studio"
                            };
                            let g = p.layout_no_wrap(
                                title.into(),
                                chrome::bold(17. * k),
                                Color::from_white_alpha((255. * opacity) as u8),
                            );
                            let hint = Rect::from_center_size(
                                region.center_top() + vec2(0., 53. * k),
                                g.size() + vec2(36., 20.) * k,
                            );
                            p.rect_filled(
                                hint,
                                hint.height() * 0.5,
                                Color::from_black_alpha((140. * opacity) as u8),
                            );
                            p.galley(hint.center() - g.size() * 0.5, g, Color::WHITE);
                            ctx.request_repaint_after(Duration::from_secs_f32(
                                (2.6 - elapsed).max(0.016),
                            ));
                        }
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
                        text(en, t),
                        chrome::bold(size * k),
                        c,
                    )
                };
                let mut interact = |ui: &Ui, r: Rect, row: usize, c: usize| {
                    let a = ui
                        .interact(r, ui.id().with(("studio", row, c)), Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if (a.hovered() && moved) || a.clicked() {
                        hovered = Some((row, c));
                        clicked = a.clicked();
                    }
                    a.hovered()
                };
                let chip = |art: &mut art::Art,
                            r: Rect,
                            t: &str,
                            icon: usize,
                            active: bool,
                            focused: bool,
                            done: bool,
                            over: bool| {
                    let bg = if done {
                        Color::from_rgb(164, 229, 193)
                    } else {
                        Color::WHITE.gamma_multiply(if active || over { 0.25 } else { 0.10 })
                    };
                    let border = if focused {
                        ring
                    } else if active {
                        accent
                    } else {
                        Color::WHITE.gamma_multiply(0.17)
                    };
                    p.rect(
                        r,
                        24. * k,
                        bg,
                        Stroke::new(
                            if focused {
                                3. * k
                            } else if active {
                                1.8 * k
                            } else {
                                1.
                            },
                            border,
                        ),
                        StrokeKind::Inside,
                    );
                    let ink = if done { Color::BLACK } else { Color::WHITE };
                    let g = p.layout_no_wrap(text(en, t).into(), chrome::bold(16.5 * k), ink);
                    let symbol = if icon != usize::MAX {
                        art.symbol(ctx, icon)
                    } else {
                        None
                    };
                    let shift = if symbol.is_some() { 13. * k } else { 0. };
                    let room = (r.width() - 2. * shift - 14. * k).max(1.);
                    let g = if g.size().x > room {
                        p.layout_no_wrap(
                            text(en, t).into(),
                            chrome::bold(16.5 * k * room / g.size().x),
                            ink,
                        )
                    } else {
                        g
                    };
                    let anchor = r.center() + vec2(shift, 0.) - g.size() * 0.5;
                    if let Some((id, size)) = symbol {
                        let tile = Rect::from_center_size(
                            pos2(anchor.x - 17. * k, r.center().y),
                            size * (18. * k / size.max_elem()),
                        );
                        p.image(
                            id,
                            tile,
                            Rect::from_min_size(pos2(0., 0.), Vec2::splat(1.)),
                            ink,
                        );
                    }
                    p.galley(anchor, g, ink);
                };
                if let Some(t) = art.symbol(ctx, 75) {
                    art::paint(&p, rect(71., 60., 29., 24.), t, false)
                }
                label(110., 72., "Studio", 23., Color::WHITE);
                for (j, (x, w, icon)) in [
                    (204., 117., 76),
                    (334., 119., 77),
                    (1080., 150., 34),
                    (1244., 126., 81),
                ]
                .into_iter()
                .enumerate()
                {
                    let r = rect(x, 49., w, 46.);
                    chip(
                        art,
                        r,
                        TABS[j],
                        icon,
                        j == themes as usize,
                        line == Line::Header && col == j,
                        j == 3,
                        interact(ui, r, 0, j),
                    );
                }
                let (follow, same) = studio.own(home);
                let mut x = 76.;
                let mut scopes: Vec<_> = SCOPES
                    .iter()
                    .copied()
                    .zip([184., 125., 92., 108., 114., 147., 124., 136.])
                    .zip([20, 0, 78, 79, 80, 4, 5, 92])
                    .collect();
                if follow {
                    scopes.push((("Comme tous les écrans", 233.), 82));
                }
                if same {
                    scopes.push((("Le même partout", 194.), 83));
                }
                let width = scopes.iter().map(|s| s.0 .1 + 10.).sum::<f32>();
                if width > 1300. && studio.scope_tail {
                    x -= width - 1300.;
                }
                if width > 1300. {
                    let right = !studio.scope_tail;
                    let r = rect(if right { 1378. } else { 18. }, 122., 44., 46.);
                    if ui
                        .interact(r, ui.id().with("scope-page"), Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        studio.page_scopes(right);
                        ctx.request_repaint();
                    }
                    p.text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        if right { "›" } else { "‹" },
                        chrome::bold(28. * k),
                        Color::WHITE,
                    );
                }
                for (j, ((t, w), icon)) in scopes.into_iter().enumerate() {
                    let r = rect(x, 122., w, 46.);
                    if x >= 65. && x + w < 1378. {
                        chip(
                            art,
                            r,
                            t,
                            icon,
                            if scope == ALL { j == 0 } else { j == scope + 1 },
                            line == Line::Scope && col == j,
                            false,
                            interact(ui, r, 1, j),
                        );
                        if j > 0
                            && j < 8
                            && (if themes { &home.themes } else { &home.scenes })
                                .contains_key(&(j - 1))
                        {
                            p.circle_filled(r.center_bottom() - vec2(0., 4. * k), 2. * k, accent);
                        }
                    }
                    x += w + 10.;
                }
                let header = match line {
                    Line::Header => TABS[col],
                    Line::Scope => {
                        if col < 8 {
                            SCOPES[col]
                        } else if col == 8 && follow {
                            "Comme tous les écrans"
                        } else {
                            "Le même partout"
                        }
                    }
                    Line::Mode => MODES[col],
                    Line::Playback => PLAYBACK[col],
                    Line::Themes(_) => THEMES[theme],
                    _ => name(false, scene),
                };
                let detail =
                    studio.detail(home, &plan, line, col, if themes { theme } else { scene });
                label(70., 210., header, 31., Color::WHITE);
                p.text(
                    point(70., 246.),
                    Align2::LEFT_CENTER,
                    &detail,
                    FontId::proportional(20. * k),
                    Color::WHITE.gamma_multiply(0.84),
                );
                let family_label = match line {
                    Line::Themes(_) => format!("Docks · {}", text(en, family(theme))),
                    Line::Art => text(en, "Fonds dessinés · %@")
                        .replace("%@", text(en, description(false, scene))),
                    _ => String::new(),
                };
                let mut left = 70.;
                if !family_label.is_empty() {
                    let bound = label(left, 279., &family_label, 16., Color::LIGHT_GRAY);
                    left += (bound.width() / k) + 12.;
                    let tag = rect(left, 266., 62., 26.);
                    p.rect(
                        tag,
                        13. * k,
                        accent.gamma_multiply(0.22),
                        Stroke::new(1., accent.gamma_multiply(0.7)),
                        StrokeKind::Inside,
                    );
                    p.text(
                        tag.center(),
                        Align2::CENTER_CENTER,
                        text(en, "Inclus"),
                        chrome::bold(15. * k),
                        Color::WHITE,
                    );
                    left += 74.;
                }
                let scoped = |s: &str| text(en, s).replace("%@", text(en, scope_label));
                let action = match line {
                    Line::Themes(_) if theme == kept => scoped("Gardé pour %@"),
                    Line::Themes(_) => scoped("OK le garde pour %@"),
                    Line::Mode if col == 2 && plan.images.is_empty() => {
                        "Choisissez d’abord des images".into()
                    }
                    Line::Art if base >= 2 && plan.images.contains(&scene) => {
                        "OK la retire du diaporama".into()
                    }
                    Line::Art if base >= 2 => scoped("OK l’ajoute au diaporama de %@"),
                    Line::Art => scoped("OK la garde pour %@"),
                    Line::Order if studio.moving => "← → la déplacent, OK la pose".into(),
                    Line::Order => "OK puis ← → pour la déplacer".into(),
                    Line::Mode if col == base.min(2) => scoped("Choisi pour %@"),
                    Line::Playback if plan.chosen(col) => scoped("Choisi pour %@"),
                    Line::Scope if col >= 8 => "OK".into(),
                    Line::Mode | Line::Playback => scoped("OK le choisit pour %@"),
                    _ => String::new(),
                };
                label(left, 279., &action, 16., accent);
                if themes {
                    sample(art, 305., 1.);
                }
                let start = studio.first_row;
                for (row, &(kind, count)) in lines.iter().enumerate().skip(start).take(2) {
                    let y = 446. + 214.5 * (row - start) as f32;
                    let title = match kind {
                        Line::Themes(f) => FAMILIES[f].0.into(),
                        Line::Mode => scoped("Fond de %@"),
                        Line::Art => "Fonds dessinés".into(),
                        Line::Order => "Ordre du diaporama".into(),
                        Line::Playback => "Diaporama".into(),
                        _ => unreachable!(),
                    };
                    label(70., y - 22., &title, 18., Color::LIGHT_GRAY);
                    if kind == Line::Playback {
                        let mut x = 82.;
                        for (j, w) in [96., 80., 90., 90., 96., 158., 148., 114., 108.]
                            .into_iter()
                            .enumerate()
                        {
                            let r = rect(x, y, w, 46.);
                            let active = plan.chosen(j);
                            chip(
                                art,
                                r,
                                PLAYBACK[j],
                                [
                                    84,
                                    usize::MAX,
                                    usize::MAX,
                                    usize::MAX,
                                    usize::MAX,
                                    85,
                                    86,
                                    87,
                                    88,
                                ][j],
                                active,
                                studio.row == row && j == col,
                                false,
                                interact(ui, r, row, j),
                            );
                            x += w + 12.;
                        }
                        continue;
                    }
                    let c = studio.columns[row].min(count - 1);
                    let first = studio.first_col[row]
                        .clamp(c.saturating_sub(4), c)
                        .min(count.saturating_sub(5));
                    studio.first_col[row] = first;
                    for (left, visible) in [(true, first > 0), (false, first + 5 < count)] {
                        if !visible {
                            continue;
                        }
                        let r = rect(if left { 26. } else { 1365. }, y, 50., 97.);
                        if ui
                            .interact(r, ui.id().with(("shelf-page", row, left)), Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            let next = if left {
                                first.saturating_sub(5)
                            } else {
                                (first + 5).min(count - 5)
                            };
                            studio.first_col[row] = next;
                            studio.columns[row] = next;
                            studio.row = row;
                            studio.moving = false;
                            ctx.request_repaint();
                        }
                        p.text(
                            r.center(),
                            Align2::CENTER_CENTER,
                            if left { "‹" } else { "›" },
                            chrome::bold(30. * k),
                            Color::WHITE,
                        );
                    }
                    for j in first..(first + 5).min(count) {
                        let x = 82. + 258. * (j - first) as f32;
                        let r = rect(x, y, 244., if themes { 96. } else { 97. });
                        let active = studio.row == row && col == j;
                        let idx = match kind {
                            Line::Themes(f) => FAMILIES[f].1 + j,
                            Line::Art => j + 2,
                            Line::Order => plan.images[j],
                            Line::Mode if j == 2 => plan.images.first().copied().unwrap_or(1),
                            _ => j,
                        };
                        let chosen = match kind {
                            Line::Themes(_) => idx == kept,
                            Line::Mode => base.min(2) == j,
                            Line::Art => base >= 2 && plan.images.contains(&idx),
                            _ => false,
                        };
                        interact(ui, rect(x, y, 244., 164.), row, j);
                        let pic = if themes || idx == 0 {
                            art.thumbnail(ctx, desk::SCENE[if scope == ALL { 1 } else { scope }])
                        } else if idx == 1 {
                            None
                        } else {
                            art.thumbnail(ctx, art::SCENES[idx - 2].0)
                        };
                        let r = if active && !self.desk.person.still {
                            r.expand2(r.size() * 0.035)
                        } else {
                            r
                        };
                        let lifted = kind == Line::Order && active && studio.moving;
                        let r = if lifted {
                            r.translate(vec2(0., -8. * k))
                        } else {
                            r
                        };
                        let radius = match kind {
                            Line::Order => 12.,
                            Line::Themes(_) => 16.,
                            _ => 14.,
                        } * k;
                        if active {
                            p.add(
                                egui::epaint::Shadow {
                                    offset: [0, (8. * k) as i8],
                                    blur: (16. * k) as u8,
                                    spread: 0,
                                    color: Color::from_black_alpha(127),
                                }
                                .as_shape(r, radius as u8),
                            );
                        }
                        thumb(ui, r, pic, radius);
                        if themes {
                            p.rect_filled(r, radius, Color::from_black_alpha(64));
                            dock_sample(
                                art,
                                &p,
                                Rect::from_center_size(
                                    r.center(),
                                    vec2(326., 90. + 8. / 1.35)
                                        * (0.48 * 1.35 * 0.75)
                                        * k
                                        * if active && !self.desk.person.still {
                                            1.07
                                        } else {
                                            1.
                                        },
                                ),
                                idx,
                                4,
                                selected,
                                home,
                            );
                        }
                        // SwiftUI StudioGloss ends its highlight at 55% of the card.
                        let gloss =
                            Rect::from_min_max(r.min, pos2(r.right(), r.top() + r.height() * 0.55));
                        chrome::tile_gradient(
                            &p,
                            gloss,
                            radius as u8,
                            Some((
                                // The original StudioGloss uses white at 24% or 11%.
                                // Interpolate premultiplied sRGB in the egui mesh.
                                Color::WHITE.gamma_multiply(if active { 0.24 } else { 0.11 }),
                                Color::TRANSPARENT,
                            )),
                            (Color::TRANSPARENT, Color::TRANSPARENT),
                        );
                        let border = if active {
                            ring
                        } else {
                            Color::WHITE.gamma_multiply(0.16)
                        };
                        p.rect_stroke(
                            r,
                            radius,
                            Stroke::new(if active { 3. * k } else { 1. }, border),
                            StrokeKind::Inside,
                        );
                        if kind == Line::Order {
                            if lifted {
                                p.rect_filled(r, radius, Color::from_black_alpha(89));
                                p.text(
                                    r.center(),
                                    Align2::CENTER_CENTER,
                                    "↔",
                                    chrome::bold(30. * k),
                                    Color::WHITE,
                                );
                            }
                            let badge = r.left_top() + vec2(23., 23.) * k;
                            p.circle_filled(badge, 15. * k, Color::from_black_alpha(205));
                            p.text(
                                badge,
                                Align2::CENTER_CENTER,
                                (j + 1).to_string(),
                                chrome::bold(16. * k),
                                Color::WHITE,
                            );
                        }
                        if chosen {
                            let check = Rect::from_center_size(
                                r.right_top() + vec2(-18., 18.) * k,
                                Vec2::splat(21. * k),
                            );
                            if let Some((id, size)) = art.symbol(ctx, 74) {
                                p.image(
                                    id,
                                    Rect::from_center_size(
                                        check.center(),
                                        size * (check.width() / size.max_elem()),
                                    ),
                                    Rect::from_min_size(pos2(0., 0.), Vec2::splat(1.)),
                                    accent,
                                );
                            } else {
                                p.text(
                                    check.center(),
                                    Align2::CENTER_CENTER,
                                    "✓",
                                    chrome::bold(16. * k),
                                    accent,
                                );
                            }
                        }
                        let title = if kind == Line::Mode {
                            MODES.get(j).copied().unwrap_or_default()
                        } else {
                            name(themes, idx)
                        };
                        label(x, y + 112.5, title, 17., Color::WHITE);
                        let sub = match kind {
                            Line::Mode => match j {
                                0 => "Les images de l’écran".into(),
                                1 => "La couleur seule".into(),
                                _ if plan.images.is_empty() => "Aucune pour l’instant".into(),
                                _ => format!(
                                    "{} {}{}",
                                    plan.images.len(),
                                    if en { "picture" } else { "image" },
                                    if plan.images.len() > 1 { "s" } else { "" }
                                ),
                            },
                            Line::Order => format!("{} / {}", j + 1, count),
                            _ => description(themes, idx).into(),
                        };
                        let g = p.layout(
                            text(en, &sub).into(),
                            FontId::proportional(15. * k),
                            Color::WHITE.gamma_multiply(0.66),
                            243. * k,
                        );
                        p.with_clip_rect(rect(x, y + 127.5, 244., 47.)).galley(
                            point(x, y + 127.5),
                            g,
                            Color::LIGHT_GRAY,
                        );
                    }
                }
                let mut x = point(1369., 853.).x;
                for (key, t) in [
                    ("Échap", if studio.moving { "poser" } else { "terminé" }),
                    ("Espace", "plein écran"),
                    ("← →", "déplacer"),
                    (
                        "Entrée",
                        if studio.moving {
                            "poser l’image"
                        } else {
                            "choisir"
                        },
                    ),
                ] {
                    if key == "← →" && !studio.moving {
                        continue;
                    }
                    x = draw_hint(
                        &p,
                        pos2(x, point(0., 853.).y),
                        k,
                        text(en, key),
                        text(en, t),
                    );
                }
            });
        if let Some((row, c)) = hovered {
            // The Mac pointer previews cards. Tabs wait for a click or Return.
            studio.focus(row, c);
            if clicked {
                changed |= studio.activate(home);
            }
            ctx.request_repaint();
        }
        if changed {
            self.cycle = Default::default();
            self.desk.changed = true;
            self.save_library();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_preview_is_anchored_to_the_lower_edge_and_returns_without_saving() {
        for size in [vec2(1440., 900.), vec2(1920., 1080.), vec2(1024., 768.)] {
            let frame = Rect::from_min_size(pos2(0., 0.), size);
            let k = (size.x / 1440.).min(size.y / 900.);
            let (dock, panel) = sample_rects(frame, k, 0., 1. / 0.65);
            assert!(dock.bottom() > size.y * 0.90 && dock.bottom() < size.y);
            assert!((dock.bottom() - panel.bottom()).abs() < 0.01);
            assert!((panel.left() - dock.right() - 28. * 1.35 * 0.75 * k).abs() < 0.01);
            assert!((panel.right() + dock.left() - size.x).abs() < 0.01);
        }
        assert_eq!(hint_opacity(2.59, false), 1.);
        assert_eq!(hint_opacity(2.6, true), 0.);
        assert!((hint_opacity(2.8, false) - 0.5).abs() < 0.01);
        assert_eq!(hint_opacity(3., false), 0.);
    }
    #[test]
    fn english_studio_uses_localised_scope_action_and_skin_text() {
        assert_eq!(text(true, "Rétro"), "Retro");
        assert_eq!(text(true, "Tous les écrans"), "All screens");
        assert_eq!(
            text(true, "OK le garde pour %@").replace("%@", text(true, "tous les écrans")),
            "OK keeps it for all screens"
        );
        for (i, &subtitle) in SUBTITLES.iter().enumerate() {
            assert_ne!(text(true, subtitle), subtitle, "theme {i}");
            assert_eq!(text(false, subtitle), subtitle);
        }
    }

    #[test]
    fn hovering_tabs_waits_for_confirmation_but_arrows_switch_immediately() {
        let mut h = Home::default();
        let mut s = Studio::default();
        s.begin(&h, true);
        s.focus(0, 0);
        assert!(s.themes);
        assert!(!s.activate(&mut h));
        assert!(!s.themes);
        s.focus(1, 3);
        assert_eq!(s.scope, ALL);
        s.activate(&mut h);
        assert_eq!(s.scope, 2);
        s.navigate(&mut h, 0, -1);
        s.navigate(&mut h, -1, 0);
        assert_eq!(s.scope, 1);
    }
    #[test]
    fn second_row_stays_under_pointer_until_release() {
        let ctx = Context::default();
        let mut d = Dock::default();
        d.desk.transient = true;
        d.studio.begin(&d.desk.home, true);
        let frame = |d: &mut Dock, events| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1440., 900.))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| d.studio_page(ctx));
        };
        let pos = pos2(400., 710.);
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(&mut d, vec![egui::Event::PointerMoved(pos2(200., 500.))]);
        frame(&mut d, vec![egui::Event::PointerMoved(pos)]);
        assert_eq!(d.studio.row, 3);
        frame(&mut d, vec![button(true)]);
        assert_eq!(d.studio.first_row, 2);
        assert_eq!(d.desk.home.theme, 0);
        frame(&mut d, vec![button(false)]);
        assert_eq!(d.desk.home.theme, 6);
    }
    #[test]
    fn trial_does_not_save_and_reset_preserves_other_tab() {
        let mut h = Home::default();
        let mut s = Studio::default();
        s.begin(&h, true);
        for _ in 0..3 {
            s.navigate(&mut h, 0, 1);
        }
        s.navigate(&mut h, 1, 0);
        assert_eq!(s.rows(&h)[s.row], (Line::Themes(3), 5));
        assert_eq!(FAMILIES[3].1 + s.columns[s.row], 11);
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
    fn scope_paging_and_hover_keep_edits_on_the_selected_screen() {
        let mut h = Home::default();
        h.themes.insert(2, 10);
        let mut s = Studio::default();
        s.begin(&h, true);
        s.select(&h, 1, 3);
        s.page_scopes(true);
        s.page_scopes(false);
        assert_eq!(s.scope, 2);
        s.focus(1, 4);
        assert!(s
            .detail(&h, &h.plan(2), Line::Scope, 4, 0)
            .contains("suit le choix"));
        assert_eq!(s.scope, 2);
        s.activate(&mut h);
        assert_eq!(s.scope, 3);
        assert_eq!(h.themes.get(&2), Some(&10));
    }
    #[test]
    fn slideshow_help_matches_live_settings_in_both_languages() {
        let mut h = Home::default();
        let s = Studio::default();
        let plan = Slides {
            images: vec![4, 5],
            shuffle: true,
            instant: false,
            speed: 2,
        };
        assert!(plan.chosen(2) && plan.chosen(6) && plan.chosen(7));
        assert!(!plan.chosen(0) && !plan.chosen(5) && !plan.chosen(8));
        assert_eq!(
            s.detail(&h, &plan, Line::Order, 1, 5),
            "Image 2 sur 2 du diaporama."
        );
        h.english = true;
        assert_eq!(
            s.detail(&h, &plan, Line::Order, 0, 4),
            "Image 1 of 2 in the slideshow."
        );
    }
    #[test]
    fn family_boundaries_keep_the_column_and_done_returns_to_last_line() {
        let mut h = Home::default();
        let mut s = Studio::default();
        s.begin(&h, true);
        s.select(&h, 2, 4);
        for expected in [3, 2, 5, 5] {
            s.navigate(&mut h, 0, 1);
            assert_eq!(s.rows(&h)[s.row].1, expected);
            assert_eq!(s.columns[s.row], 4);
        }
        s.navigate(&mut h, 0, 1);
        assert_eq!((s.row, s.columns[0]), (0, 3));
        s.navigate(&mut h, 0, -1);
        assert_eq!(s.row, 6);
        assert!(s.activate(&mut h));
        assert_eq!(h.theme, 19);
        assert_eq!(s.rows(&h)[1].1, 8);
        s.switch_scope(&h, 1);
        s.select(&h, 2, 1);
        assert!(s.activate(&mut h));
        assert_eq!(s.rows(&h)[1].1, 10);
        s.select(&h, 1, 8);
        assert!(s.activate(&mut h));
        assert_eq!(h.selected_theme(1), 19);
        assert_eq!(s.rows(&h)[1].1, 8);
    }
    #[test]
    fn opens_on_requested_tab_then_waits_for_a_stationary_picture() {
        let home = Home::default();
        for themes in [false, true] {
            let mut s = Studio::default();
            s.open_shelf(&home, themes);
            assert_eq!((s.row, s.columns[0]), (0, usize::from(themes)));
            let t = Instant::now();
            let ms = Duration::from_millis;
            assert_eq!(s.rest(0, false, t), None);
            assert_eq!(s.rest(4, true, t), Some(ms(220)));
            assert_eq!(s.rest(6, true, t + ms(219)), Some(ms(220)));
            assert_eq!(s.rest(6, true, t + ms(438)), Some(ms(1)));
            assert_eq!(s.resting, Some(0));
            assert_eq!(s.rest(6, true, t + ms(439)), None);
            assert_eq!(s.resting, Some(6));
            s.rest(7, true, t + ms(440));
            assert_eq!(s.rest(1, false, t + ms(441)), None);
            assert_eq!(s.resting, Some(1));
            assert!(s.waiting.is_none());
        }
    }
    #[test]
    fn moving_a_slide_across_two_positions_preserves_the_order_of_the_others() {
        let mut h = Home::default();
        h.save_plan(
            ALL,
            6,
            Slides {
                images: vec![6, 4, 9],
                ..Default::default()
            },
        );
        let mut s = Studio::default();
        s.begin(&h, false);
        s.select(&h, 4, 0);
        s.activate(&mut h);
        assert!(s.navigate(&mut h, 2, 0));
        assert_eq!(h.plan(ALL).images, [4, 9, 6]);
        assert!(s.navigate(&mut h, -2, 0));
        assert_eq!(h.plan(ALL).images, [6, 4, 9]);
    }
    #[test]
    fn choosing_reordering_and_restoring_a_slideshow() {
        let mut h = Home::default();
        let mut s = Studio::default();
        s.begin(&h, false);
        for col in [4, 2, 7] {
            s.select(&h, 3, col);
            assert!(s.activate(&mut h));
        }
        assert_eq!(s.rows(&h)[4], (Line::Order, 3));
        s.select(&h, 4, 0);
        s.activate(&mut h);
        assert!(s.navigate(&mut h, 1, 0));
        assert_eq!(h.plan(ALL).images, [4, 6, 9]);
        assert_eq!(h.scene, 4);
        for j in [3, 6, 8] {
            s.select(&h, 5, j);
            assert!(s.activate(&mut h));
        }
        let plan = h.plan(ALL);
        assert!(plan.shuffle && plan.instant);
        assert_eq!(plan.speed, 3);
        s.select(&h, 2, 1);
        s.activate(&mut h);
        assert_eq!(s.rows(&h).len(), 4);
        s.select(&h, 2, 2);
        s.activate(&mut h);
        assert_eq!(h.plan(ALL), plan);
        s.switch_scope(&h, 4);
        s.select(&h, 3, 7);
        s.activate(&mut h);
        assert_eq!(h.plan(4).images, [4, 6]);
        assert_eq!(h.plan(ALL), plan);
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
