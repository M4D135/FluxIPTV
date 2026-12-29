//! The TV appearance dialog from appearance.mjs. Navigation only previews a
//! theme. Only Select writes a preference, scoped to this profile and room.
use super::{escape, icon, ROOMS, THEMES, WALLS};
use crate::house::Settings;
use serde::{Deserialize, Serialize};
use std::fmt::Write;
use std::time::{Duration, Instant};

const NONE: u8 = 27;
const SLIDES: u8 = 28;
const TIMES: [u64; 5] = [15, 30, 60, 300, 900];
const PICTURES: [&str; 26] = [
    "Salon néon 90",
    "Loft panoramique",
    "Régie de diffusion",
    "Grande salle",
    "Drive-in au crépuscule",
    "Coin binge-watching",
    "Bibliothèque des séries",
    "Observatoire",
    "Archives infinies",
    "Phare dans la nuit",
    "Cabine de projection",
    "Salle des machines",
    "Studio aux boutons",
    "Soir de match à Marseille",
    "Car de régie",
    "En studio",
    "Tokyo sous la pluie",
    "Le bureau de l’enquêteur",
    "Escale orbitale",
    "Bandes originales",
    "Palmarès",
    "Bibliothèque du cinéphile",
    "Console analogique",
    "Boutique néon",
    "Galerie de verre",
    "Comptoir Art déco",
];
const PACKS: [&str; 5] = [
    "neon-90",
    "verre-nocturne",
    "art-deco",
    "ambre",
    "ceramique",
];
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

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Look {
    art: Option<u8>,
    theme: Option<u8>,
    pictures: Vec<u8>,
    speed: Option<u8>,
    shuffle: bool,
    cut: bool,
}
impl Look {
    pub(crate) fn valid_transfer(&self) -> bool {
        self.art.is_none_or(|v| v <= SLIDES)
            && self.theme.is_none_or(|v| usize::from(v) < THEMES.len())
            && self.speed.is_none_or(|v| usize::from(v) < TIMES.len())
            && self.album() == self.pictures
    }
    fn interval(&self) -> usize {
        self.speed.filter(|v| *v < 5).unwrap_or(2) as usize
    }
    fn album(&self) -> Vec<u8> {
        let mut valid = Vec::new();
        for n in self.pictures.iter().copied() {
            if (1..=26).contains(&n) && !valid.contains(&n) {
                valid.push(n);
            }
            if valid.len() == 26 {
                break;
            }
        }
        valid
    }
}
pub fn scope(room: &str) -> usize {
    ROOMS.iter().position(|v| v.0 == room).map_or(1, |i| i + 2)
}
fn default_picture(scope: usize) -> u8 {
    let name = match scope {
        0 => "direct",
        1 => "favoris-festival",
        _ => ROOMS[scope - 2].4,
    };
    WALLS.iter().position(|v| *v == name).unwrap_or(1) as u8
}
pub fn pack(theme: u8) -> Option<&'static str> {
    PACKS.get(theme.checked_sub(15)? as usize).copied()
}
pub fn image_path(id: u8) -> String {
    let dir = if (14..=23).contains(&id) {
        "walls"
    } else {
        "walls-tv"
    };
    format!("assets/{dir}/{}.jpg", WALLS[id as usize])
}
impl Settings {
    fn choice(&self, scope: usize, themes: bool) -> Option<u8> {
        let local = &self.looks[scope];
        if themes {
            if scope == 0 {
                Some(self.theme.min(19))
            } else {
                local.theme.filter(|n| *n < 20)
            }
        } else if scope == 0 {
            Some(if self.art <= SLIDES { self.art } else { 0 })
        } else {
            local.art.filter(|n| *n <= SLIDES)
        }
    }
    pub fn room_theme(&self, scope: usize) -> u8 {
        self.choice(scope, true).unwrap_or(self.theme.min(19))
    }
    fn wall(&self, scope: usize) -> (u8, &Look) {
        let key = if self.choice(scope, false).is_some() {
            scope
        } else {
            0
        };
        (self.choice(key, false).unwrap_or(0), &self.looks[key])
    }
    pub(super) fn default_wall(&self, scope: usize) -> bool {
        self.wall(scope).0 == 0
    }
    pub(super) fn first_picture(&self, scope: usize) -> Option<u8> {
        match self.wall(scope) {
            (NONE, _) => None,
            (SLIDES, look) => Some(
                look.album()
                    .first()
                    .copied()
                    .unwrap_or_else(|| default_picture(scope)),
            ),
            (0, _) => Some(default_picture(scope)),
            (id, _) => Some(id),
        }
    }
}

/// One timer for the selected room. Re-rendering while navigating the grid
/// leaves the start time untouched. No playlist refresh and no video opening.
#[derive(Default)]
pub struct Slides {
    state: Option<(usize, Vec<u8>, usize, bool)>,
    pub next: Option<Instant>,
    current: usize,
}
impl Slides {
    pub fn picture(
        &mut self,
        settings: &Settings,
        scope: usize,
        now: Instant,
    ) -> (Option<u8>, bool) {
        let (source, look) = settings.wall(scope);
        if source != SLIDES || settings.level() == 2 || settings.contrast {
            *self = Self::default();
            return (settings.first_picture(scope), false);
        }
        let album = look.album();
        if album.len() < 2 {
            *self = Self::default();
            return (settings.first_picture(scope), false);
        }
        let interval = Duration::from_secs(TIMES[look.interval()]);
        let n = album.len();
        let state = (scope, album, look.interval(), look.shuffle);
        let mut fade = false;
        if self.state.as_ref() != Some(&state) {
            self.current = 0;
            self.next = Some(now + interval);
        } else if self.next.is_some_and(|t| t <= now) {
            let advance = if look.shuffle {
                use std::hash::{BuildHasher, RandomState};
                1 + (RandomState::new().hash_one(now) as usize) % (n - 1)
            } else {
                1
            };
            self.current = (self.current + advance) % n;
            self.next = Some(now + interval);
            fade = !look.cut && !settings.no_motion;
        }
        let picture = state.1[self.current];
        self.state = Some(state);
        (Some(picture), fade)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Focus {
    Tab(usize),
    Scope(usize),
    Grid,
    Controls(usize),
    Done,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Studio {
    themes: bool,
    scope: usize,
    focus: Focus,
    index: usize,
    column: usize,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    Moved,
    Save,
    Close,
}
impl Studio {
    pub fn new(s: &Settings, themes: bool) -> Self {
        let mut result = Self {
            themes,
            scope: 0,
            focus: Focus::Grid,
            index: 0,
            column: 0,
        };
        result.synchronize(s);
        result
    }
    fn controls(self, s: &Settings) -> bool {
        !self.themes && s.choice(self.scope, false) == Some(SLIDES)
    }
    fn cols(self) -> usize {
        if self.themes {
            5
        } else {
            8
        }
    }
    fn count(self) -> usize {
        (if self.themes {
            THEMES.len()
        } else {
            PICTURES.len() + 3
        }) + usize::from(self.scope != 0)
    }
    fn at(self, i: usize) -> Option<u8> {
        let n = i.checked_sub(usize::from(self.scope != 0))? as u8;
        Some(if self.themes {
            n
        } else {
            match n {
                0 => 0,
                1 => NONE,
                2 => SLIDES,
                _ => n - 2,
            }
        })
    }
    fn synchronize(&mut self, s: &Settings) {
        self.index = (0..self.count())
            .find(|i| self.at(*i) == s.choice(self.scope, self.themes))
            .unwrap_or_default();
        self.column = self.index % self.cols();
        self.focus = Focus::Grid;
    }
    pub fn theme(self, s: &Settings) -> u8 {
        if self.themes && self.focus == Focus::Grid {
            self.at(self.index).unwrap_or(s.theme.min(19))
        } else {
            s.room_theme(self.scope)
        }
    }
    fn choice(self, index: usize) -> (&'static str, &'static str) {
        match self.at(index) {
            None => ("follow", "Comme tous les écrans"),
            Some(n) if self.themes => THEMES[n as usize],
            Some(0) => ("default", "Automatique"),
            Some(NONE) => ("none", "Aucun"),
            Some(SLIDES) => ("slides", "Diaporama"),
            Some(n) => (WALLS[n as usize], PICTURES[n as usize - 1]),
        }
    }
    pub fn focus_label(self) -> &'static str {
        match self.focus {
            Focus::Tab(n) => ["Fonds", "Thème"][n],
            Focus::Scope(n) => SCOPES[n],
            Focus::Grid => self.choice(self.index).1,
            Focus::Controls(n) => ["Intervalle", "Ordre", "Transition"][n],
            Focus::Done => "Terminé",
        }
    }
    fn select(self, s: &mut Settings) {
        let value = self.at(self.index);
        let scope = self.scope;
        if self.themes {
            if scope == 0 {
                s.theme = value.unwrap_or_default()
            } else {
                s.looks[scope].theme = value;
            }
            return;
        }
        let initial = s
            .first_picture(scope)
            .unwrap_or_else(|| default_picture(scope));
        let active = self.controls(s);
        let local = &mut s.looks[scope];
        if active || value == Some(SLIDES) {
            local.pictures = local.album();
            if active {
                if let Some(pic @ 1..=26) = value {
                    if local.pictures.contains(&pic) {
                        local.pictures.retain(|n| *n != pic);
                    } else {
                        local.pictures.push(pic);
                    }
                    return;
                }
            }
            if value == Some(SLIDES) && local.pictures.is_empty() {
                local.pictures.push(initial);
            }
        }
        if scope == 0 {
            s.art = value.unwrap_or_default()
        } else {
            local.art = value;
        }
    }
    pub fn key(&mut self, key: i32, s: &mut Settings) -> Event {
        use Focus::*;
        let n = self.count();
        let cols = self.cols();
        let direction = if key == 21 { -1 } else { 1 };
        match key {
            4 | 111 => return Event::Close,
            19 | 20 => {
                let up = key == 19;
                self.focus = match self.focus {
                    Tab(_) if up => self.focus,
                    Tab(_) => Scope(self.scope),
                    Scope(_) if up => Tab(usize::from(self.themes)),
                    Scope(_) => Grid,
                    Grid if up && self.index < cols => Scope(self.scope),
                    Grid if !up && (self.index / cols + 1) * cols >= n => {
                        if self.controls(s) {
                            Controls(0)
                        } else {
                            Done
                        }
                    }
                    Grid => {
                        let row =
                            (self.index / cols).saturating_add_signed(if up { -1 } else { 1 });
                        self.index = (row * cols + self.column).min(n - 1);
                        Grid
                    }
                    Controls(_) => {
                        if up {
                            Grid
                        } else {
                            Done
                        }
                    }
                    // The original Studio returns to the last cell reached
                    // vertically, even when slide controls are visible.
                    Done if up => Grid,
                    Done => Done,
                }
            }
            21 | 22 => {
                self.focus = match self.focus {
                    Tab(i) => Tab(i.saturating_add_signed(direction).min(1)),
                    Scope(i) => Scope(i.saturating_add_signed(direction).min(SCOPES.len() - 1)),
                    Controls(i) => Controls(i.saturating_add_signed(direction).min(2)),
                    Grid => {
                        let next = self.index.saturating_add_signed(direction).min(n - 1);
                        if next / cols == self.index / cols {
                            self.index = next;
                        }
                        self.column = self.index % cols;
                        Grid
                    }
                    Done => Done,
                };
            }
            23 | 66 | 85 | 126 => match self.focus {
                Tab(i) => {
                    self.themes = i == 1;
                    self.synchronize(s);
                }
                Scope(i) => {
                    self.scope = i;
                    self.synchronize(s);
                }
                Done => return Event::Close,
                Grid => {
                    self.select(s);
                    return Event::Save;
                }
                Controls(i) => {
                    let l = &mut s.looks[self.scope];
                    match i {
                        0 => l.speed = Some(((l.interval() + 1) % TIMES.len()) as u8),
                        1 => l.shuffle = !l.shuffle,
                        _ => l.cut = !l.cut,
                    }
                    return Event::Save;
                }
            },
            _ => (),
        }
        Event::Moved
    }
}

// Keep the description paired with the same theme index as THEMES.
const FINISH: [(&str, &str); THEMES.len()] = [
    (
        "Verre transparent et lumière diffuse.",
        "Clear glass and soft light.",
    ),
    (
        "Icônes en couleur sous le verre.",
        "Colour icons under glass.",
    ),
    (
        "Verre sombre et reflets discrets.",
        "Dark glass with subtle reflections.",
    ),
    (
        "Contours lumineux sur fond noir.",
        "Bright outlines on black.",
    ),
    (
        "Les icônes flottent sur le fond.",
        "Icons float over the background.",
    ),
    (
        "Boutons en relief et ombres douces.",
        "Raised buttons with soft shadows.",
    ),
    (
        "Formes arrondies et couleurs minérales.",
        "Rounded shapes and mineral colours.",
    ),
    (
        "Verre dépoli et lumière froide.",
        "Frosted glass and cool light.",
    ),
    (
        "Relief brillant et couleurs saturées.",
        "Glossy highlights and saturated colours.",
    ),
    (
        "Horizon bleu et collines vertes.",
        "Blue skyline and green hills.",
    ),
    (
        "Gris en relief, bouton actif, pixels de 1995.",
        "Raised grey buttons and 1995 pixels.",
    ),
    (
        "Huit couleurs franches, sans dégradé.",
        "Eight solid colours without gradients.",
    ),
    ("Bleu, blanc, rouge et noir.", "Blue, white, red and black."),
    (
        "Barre en relief sur fond vert.",
        "Raised controls over a green background.",
    ),
    (
        "Vert sur noir, gros pixels, vidéo inverse.",
        "Green on black, chunky pixels, reverse video.",
    ),
    (
        "Tubes lumineux et dégradés violets.",
        "Bright tubes and purple gradients.",
    ),
    (
        "Verre fumé, couleurs profondes.",
        "Smoked glass and deep colours.",
    ),
    (
        "Lignes dorées et noir laqué.",
        "Golden lines and glossy black.",
    ),
    (
        "Verre ambré et lumière chaude.",
        "Amber glass and warm light.",
    ),
    (
        "Bleu profond et reflets de porcelaine.",
        "Deep blue and porcelain reflections.",
    ),
];

fn preview(out: &mut String, n: u8) {
    let theme = THEMES[n as usize].0;
    let style = pack(n).map_or_else(String::new, |id| {
        format!("style='background-image:url(assets/dock/plate-{id}.png)'")
    });
    let _ = write!(
        out,
        "<span class='theme-preview' data-theme='{theme}' aria-hidden='true' {style}>"
    );
    for room in ROOMS {
        if let Some(id) = pack(n) {
            let asset = match room.3 {
                "gear" => "settings",
                "star" => "favorites",
                name => name,
            };
            let _ = write!(out, "<img alt='' src='assets/dock/{id}-{asset}.png'>");
        } else {
            let _ = write!(
                out,
                "<span class='dock-tile' data-room='{}'>{}</span>",
                room.0,
                icon(room.3)
            );
        }
    }
    out.push_str("</span>");
}

impl Studio {
    pub fn render(self, s: &Settings) -> String {
        use Focus::*;
        let translate = |label| escape(crate::locale::label(s.language, label));
        let english = crate::locale::english(s.language);
        let description = |n: u8| {
            let pair = FINISH[n as usize];
            if english {
                pair.1
            } else {
                pair.0
            }
        };
        // Preview the focused picture without touching persisted selection.
        let picture = match (self.themes, self.at(self.index)) {
            (false, Some(id @ 1..=26)) if self.focus == Grid => Some(id),
            (_, _) if s.default_wall(self.scope) && self.themes => Some(3),
            (false, Some(0)) if self.focus == Grid => Some(25),
            _ => s.first_picture(self.scope),
        };
        let bg = picture
            .map(|id| {
                format!(
                    "linear-gradient(0deg,#000 2%,#0007 70%,#0006),url(assets/walls/{}.jpg)",
                    WALLS[id as usize]
                )
            })
            .unwrap_or_else(|| "none".into());
        let mut out=format!("<dialog open class='studio' aria-label='{}' style='background-image:{bg}'><nav class='studio-tabs'><strong>{} Studio</strong>",translate("Studio d’apparence"),icon("eye"));
        let focus = |f: Focus| if f == self.focus { "tv-focus" } else { "" };
        for (i, (label, glyph)) in [("Fonds", "eye"), ("Thème", "grid")]
            .into_iter()
            .enumerate()
        {
            let _ = write!(
                out,
                "<button class='{}' aria-pressed='{}'>{}{}</button>",
                focus(Tab(i)),
                i == usize::from(self.themes),
                icon(glyph),
                translate(label)
            );
        }
        out.push_str("</nav><nav class='studio-scopes'>");
        for (i, label) in SCOPES.iter().enumerate() {
            let glyph = match i {
                0 => "grid",
                1 => "home",
                _ => ROOMS[i - 2].3,
            };
            let _ = write!(
                out,
                "<button class='{}' aria-pressed='{}'>{}{}</button>",
                focus(Scope(i)),
                i == self.scope,
                icon(glyph),
                translate(label)
            );
        }
        let shelf = if self.themes { "theme" } else { "art" };
        out.push_str("</nav>");
        let title = translate(self.choice(self.index).1);
        let _ = write!(
            out,
            "<section class='style-preview' data-mode='{shelf}'><div><h2>{title}</h2>"
        );
        if self.themes {
            let theme = self.theme(s);
            let _ = write!(
                out,
                "<p>{}</p><small>{}</small></div>",
                description(theme),
                translate(SCOPES[self.scope])
            );
            preview(&mut out, theme);
        } else {
            let _ = write!(
                out,
                "<small>{}</small></div>",
                translate(SCOPES[self.scope])
            );
        }
        out.push_str("</section>");
        let _=write!(out,"<div class='studio-choices' data-shelf='{shelf}' style='grid-template-columns:repeat({},minmax(0,1fr))'>",self.cols());
        let selected = s.choice(self.scope, self.themes);
        let slides = self.controls(s);
        let look = &s.looks[self.scope];
        // No JS in this WebView. Slide the grid viewport with the D-pad and
        // keep its navigation geometry in sync with the native controller.
        let cols = self.cols();
        // A two-row viewport follows the native grid. Keep the final partial
        // row at the bottom, including the per-room inheritance tile.
        let first = ((self.index / (2 * cols)) * 2)
            .min(self.count().div_ceil(cols).saturating_sub(2))
            * cols;
        for i in 0..self.count() {
            let (id, label) = self.choice(i);
            let value = self.at(i);
            let chosen = selected == value
                || slides
                    && value
                        .is_some_and(|id| (1..=26).contains(&id) && look.pictures.contains(&id));
            let active = if i == self.index { focus(Grid) } else { "" };
            let offscreen = if !(first..first + cols * 2).contains(&i) {
                " hidden"
            } else {
                ""
            };
            let _ = write!(
                out,
                "<button data-choice='{id}' class='{active}' aria-pressed='{chosen}'{offscreen}>"
            );
            if self.themes {
                preview(&mut out, value.unwrap_or(s.theme.min(19)));
            } else if value.is_some_and(|n| (1..=26).contains(&n)) {
                let _ = write!(out, "<img alt='' src='assets/{id}.jpg'>");
            } else {
                out.push_str(&icon(match id {
                    "default" => "grid",
                    "none" => "close",
                    "slides" => "movie",
                    _ => "layout",
                }));
            }
            let _ = write!(out, "<strong>{}</strong>", translate(label));
            if self.themes {
                if let Some(theme) = value {
                    let _ = write!(out, "<small>{}</small>", description(theme));
                }
            }
            out.push_str("</button>");
        }
        out.push_str("</div>");
        if slides {
            let _ = write!(
                out,
                "<section class='studio-slides'><h3>{}</h3>",
                translate("Diaporama")
            );
            for (i, (label, options, at)) in [
                (
                    "Intervalle",
                    ["15 s", "30 s", "1 min", "5 min", "15 min"].as_slice(),
                    look.interval(),
                ),
                (
                    "Ordre",
                    ["Dans l’ordre", "Au hasard"].as_slice(),
                    usize::from(look.shuffle),
                ),
                (
                    "Transition",
                    ["Fondu", "Direct"].as_slice(),
                    usize::from(look.cut),
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let _ = write!(
                    out,
                    "<label class='setting-row {0}'>{1}<select aria-label='{1}'>",
                    focus(Controls(i)),
                    translate(label)
                );
                for (j, text) in options.iter().enumerate() {
                    let _ = write!(
                        out,
                        "<option {}>{}</option>",
                        if j == at { "selected" } else { "" },
                        translate(text)
                    );
                }
                out.push_str("</select></label>");
            }
            out.push_str("</section>");
        }
        let _=write!(out,"<div class='studio-actions'><button class='sign-key action-confirm {}' data-sign='check' aria-label='{}'>{}</button></div></dialog>",focus(Done),translate("Terminé"),icon("check"));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn previews_only_commit_on_select_and_room_settings_follow_until_overridden() {
        let mut s: Settings = serde_json::from_str(r#"{"theme":0,"art":4}"#).unwrap();
        assert!(s.trailers && s.film_facts);
        let mut state = Studio::new(&s, true);
        assert_eq!(state.key(22, &mut s), Event::Moved);
        assert_eq!(state.theme(&s), 1);
        assert_eq!(s.theme, 0);
        assert_eq!(state.key(23, &mut s), Event::Save);
        for k in [19, 22, 22, 23] {
            state.key(k, &mut s);
        }
        assert_eq!(state.scope, scope("direct"));
        assert_eq!(state.focus_label(), "Comme tous les écrans");
        state.key(22, &mut s);
        state.key(23, &mut s);
        let mut s: Settings = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(s.room_theme(scope("direct")), 0);
        assert_eq!(s.room_theme(scope("films")), 1);
        assert_eq!(s.first_picture(scope("films")), Some(4));
        for k in [21, 23, 19, 19, 21, 23] {
            state.key(k, &mut s);
        }
        assert_eq!(s.room_theme(scope("direct")), 1);
        assert!(!state.themes);
        for k in [22, 22, 23] {
            state.key(k, &mut s);
        }
        assert_eq!(s.first_picture(scope("direct")), None);
        assert_eq!(s.first_picture(scope("films")), Some(4));
        assert_eq!(state.key(4, &mut s), Event::Close);
    }
    #[test]
    fn slide_album_advances_once_per_interval_and_stays_still_in_fluid_mode() {
        let mut s = Settings::default();
        s.preset(0);
        let mut state = Studio::new(&s, false);
        for key in [22, 22, 23, 22, 22, 23] {
            state.key(key, &mut s);
        }
        assert_eq!(s.art, SLIDES);
        assert_eq!(s.looks[0].pictures, [1, 2]);
        let mut slides = Slides::default();
        let now = Instant::now();
        let room = scope("films");
        let later = now + Duration::from_secs(60);
        assert_eq!(slides.picture(&s, room, now), (Some(1), false));
        assert_eq!(
            slides.picture(&s, room, later - Duration::from_millis(1)),
            (Some(1), false)
        );
        assert_eq!(slides.next, Some(later));
        assert_eq!(slides.picture(&s, room, later), (Some(2), true));
        assert_eq!(slides.picture(&s, room, later), (Some(2), false));
        s.no_motion = true;
        assert_eq!(
            slides.picture(&s, room, slides.next.unwrap()),
            (Some(1), false)
        );
        for key in [20, 20, 20, 20, 23, 22, 23, 22, 23] {
            state.key(key, &mut s);
        }
        assert_eq!(s.looks[0].interval(), 3);
        assert!(s.looks[0].shuffle && s.looks[0].cut);
        s.no_motion = false;
        assert_eq!(slides.picture(&s, room, now), (Some(1), false));
        assert_eq!(slides.next, Some(now + Duration::from_secs(300)));
        assert_eq!(
            slides.picture(&s, room, slides.next.unwrap()),
            (Some(2), false)
        );
        s.preset(2);
        assert_eq!(slides.picture(&s, room, now), (Some(1), false));
        assert_eq!(slides.next, None);
        state.key(20, &mut s);
        assert_eq!(state.key(23, &mut s), Event::Close);
    }
    #[test]
    fn finishing_a_slideshow_returns_to_the_last_picture_on_up() {
        let mut s = Settings::default();
        let mut state = Studio::new(&s, false);
        for key in [22, 22, 23, 20, 20, 20] {
            state.key(key, &mut s);
        }
        let picture = state.index;
        assert_eq!(state.focus, Focus::Grid);
        state.key(20, &mut s);
        assert!(state
            .render(&s)
            .contains("<select aria-label='Intervalle'>"));
        for key in [22, 22, 20] {
            state.key(key, &mut s);
        }
        assert_eq!(state.focus, Focus::Done);
        state.key(19, &mut s);
        assert_eq!(state.focus, Focus::Grid);
        assert_eq!(state.index, picture);
        assert_eq!(s.looks[0].pictures, [1]);
    }
    #[test]
    fn last_short_row_returns_to_the_same_column_and_bad_legacy_indices_are_safe() {
        let mut s = Settings::default();
        let mut state = Studio::new(&s, false);
        for key in [22, 22, 22, 22, 22, 22, 22, 20, 20, 20] {
            state.key(key, &mut s);
        }
        assert_eq!(state.index, 28);
        state.key(19, &mut s);
        assert_eq!(state.index, 23);
        s.art = 255;
        s.theme = 255;
        s.looks[1].pictures = vec![0, 255, 1, 1, 5, 27];
        assert_eq!(s.looks[1].album(), [1, 5]);
        for i in 0..8 {
            assert!(s.first_picture(i).is_some_and(|p| (1..=26).contains(&p)));
            assert!(s.room_theme(i) < 20);
        }
    }
}
