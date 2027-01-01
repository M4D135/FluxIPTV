//! Static HTML data rendered by Android WebView with scripting and network
//! access disabled. Rust handles focus, navigation and every action.
//! Markup and presentation constants follow desktop.mjs and appearance.mjs.
mod column;
pub use column::Column;
mod episodes;
mod film;
pub mod library;
mod loading;
mod preferences;
pub mod studio;
mod timeline;
use super::{
    browse::{Browser, Entry, PAGE},
    dock::{self, Bar, FanDirection, Key},
    house::Member,
};
use dock_core::{Item, Kind};
use std::fmt::Write;
use std::sync::OnceLock;
type Map = std::collections::BTreeMap<String, String>;
pub const ROOMS: [(&str, &str, &str, &str, &str); 6] = [
    ("direct", "TV", "Télévision", "live", "direct"),
    ("films", "Films", "Cinéma", "movie", "cinema"),
    ("series", "Séries", "Vidéoclub", "series", "series"),
    (
        "recherche",
        "Recherche",
        "Recherche",
        "search",
        "recherche-1",
    ),
    ("favoris", "Favoris", "Favoris", "star", "recherche-2"),
    ("reglages", "Réglages", "Réglages", "gear", "reglages-3"),
];
pub const THEMES: [(&str, &str); 20] = [
    ("glass", "Verre"),
    ("vivid", "Couleurs"),
    ("smoked", "Fumé"),
    ("neon", "Néon"),
    ("floating", "Sans fond"),
    ("tactile", "Tactile"),
    ("pebbles", "Galets"),
    ("frost", "Givre"),
    ("gel", "Gélule"),
    ("hills", "Collines"),
    ("bevel", "Biseaux"),
    ("eightColor", "Huit couleurs"),
    ("fourColor", "Quatre couleurs"),
    ("greenDesk", "Bureau vert"),
    ("phosphor", "Phosphore"),
    ("neon90", "Néon 90"),
    ("nightGlass", "Verre nocturne"),
    ("artDeco", "Art déco"),
    ("amber", "Verre ambré"),
    ("ceramic", "Bleu céramique"),
];
pub const COLORS: [&str; 8] = [
    "red", "orange", "yellow", "green", "blue", "violet", "pink", "white",
];
pub const WALLS: [&str; 27] = [
    "",
    "direct",
    "tv-2",
    "tv-3",
    "cinema",
    "films-2",
    "series",
    "series-3",
    "recherche-1",
    "recherche-2",
    "recherche-3",
    "reglages-1",
    "reglages-2",
    "reglages-3",
    "direct-stade",
    "direct-regie",
    "direct-studio",
    "films-nocturne",
    "series-enquete",
    "series-cosmos",
    "favoris-vinyles",
    "favoris-festival",
    "favoris-bibliotheque",
    "reglages-patch",
    "store-1",
    "store-2",
    "store-3",
];
pub(crate) fn escape(s: &str) -> String {
    s.chars()
        .take(4000)
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
fn icon(name: &str) -> String {
    static ICONS: OnceLock<Map> = OnceLock::new();
    let icons = ICONS.get_or_init(|| {
        serde_json::from_str(include_str!("../../web/assets/icons.json")).unwrap_or_default()
    });
    format!(
        "<i class='symbol' aria-hidden='true'>{}</i>",
        icons
            .get(name)
            .or_else(|| icons.get("file"))
            .map_or("", String::as_str)
    )
}
fn image(logo: &str) -> Option<&str> {
    if logo.starts_with("assets/demo/")
        && logo.ends_with(".png")
        && logo[12..]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
        && !logo.contains("..")
    {
        Some(logo)
    } else {
        None
    }
}
pub fn room(b: &Browser) -> usize {
    if !b.query.is_empty() {
        3
    } else {
        match b.filter {
            1 => 0,
            2 => 1,
            3 => 2,
            4 | 5 => 4,
            _ => match b.current().map(|x| x.kind) {
                Some(Kind::Live) => 0,
                Some(Kind::Series | Kind::Episode) => 2,
                _ => 1,
            },
        }
    }
}
pub fn lanes(b: &Browser) -> usize {
    if !b.broadcasts.is_empty()
        || b.episodes && b.current().is_some_and(|it| it.kind == Kind::Episode)
    {
        1
    } else if matches!(b.filter, 0 | 1 | 4 | 5) {
        5
    } else {
        7
    }
}
const VIBE: &str = include_str!("scene/mark.svg");
const WAVE: &str = include_str!("scene/wave.svg");

fn intro(yes: bool) -> String {
    format!("<section class='welcome'>{VIBE}{WAVE}<h1>Bienvenue dans Vibe Player</h1><p>Ouvrez vos vidéos, vos playlists et vos chaînes.</p><div class='welcome-types'>{}<span>Xtream Codes</span>{}<span>Lien vidéo ou M3U</span>{}<span>Vidéo ou M3U</span></div><span class='captioned-key'><button class='sign-key accent welcome-load {}' aria-label='Ouvrir une source'>{}</button><span class='key-caption'>Ouvrir une source</span></span></section>",icon("server"),icon("link"),icon("file"),if yes{"tv-focus"}else{""},icon("plusbox"))
}
#[derive(Clone, Copy)]
pub struct Fan<'a> {
    folder: Option<usize>,
    rows: &'a [&'a str],
    selected: usize,
}
impl<'a> Fan<'a> {
    pub fn new(folder: Option<usize>, rows: &'a [&'a str], selected: usize) -> Self {
        Self {
            folder,
            rows,
            selected,
        }
    }
}
pub enum Screen<'a> {
    Library(library::Sheet<'a>),
    Welcome(Option<usize>),
    Home(usize, &'a str, &'a str, Option<usize>),
    Fan(usize, &'a str, &'a str, Fan<'a>),
    Order(&'a [&'a str], usize),
    Catalog,
    Column(Column<'a>),
    Episodes(&'a Item),
    Timeline(&'a crate::epg::grid::Grid, fn(i64) -> (String, String)),
    Guide(&'a Item, i64, fn(i64) -> (String, String)),
    Quick(usize, Option<Fan<'a>>),
    Preferences(&'a str, &'a [&'a str], usize),
    Studio(studio::Studio),
    Focused(&'a str, usize),
    Versions(&'a [&'a str], usize, bool),
    Settings(&'a str, &'a str, &'a [&'a str], usize, &'a str),
    Details(
        &'a str,
        &'a str,
        &'a [&'a str],
        usize,
        &'a str,
        Option<&'a dock_core::MovieInfo>,
    ),
    Source(usize, usize),
    Options(usize, usize, &'a crate::cache::SourceOptions),
    Typing(&'a str, &'a str, &'a Entry),
    Loading(&'a str),
}
/// Native focus outlives a WebView document. With reduced motion, keep
/// the label for the same 2.5 seconds even when artwork finishes loading.
#[derive(Default)]
pub struct KeyHint {
    last_side_fan: Option<(usize, Option<usize>)>,
    focused: Option<usize>,
    pub next: Option<std::time::Instant>,
}
impl KeyHint {
    fn show(&mut self, focused: Option<usize>, now: std::time::Instant) -> &'static str {
        if self.focused != focused {
            self.focused = focused;
            self.next = focused.map(|_| now + std::time::Duration::from_millis(2500));
        }
        if self.next.is_some_and(|due| now >= due) {
            self.next = None;
        }
        match (focused, self.next) {
            (Some(_), Some(_)) => "key-visible",
            (Some(_), None) => "key-expired",
            _ => "",
        }
    }
}

/// Invalidate on a profile write or list refresh. Moving the focus by one
/// cell must not revisit hundreds of thousands of programme records.
pub struct Sidebar {
    key: (
        String,
        String,
        String,
        Option<usize>,
        usize,
        usize,
        usize,
        bool,
    ),
    html: String,
}
pub struct UI<'a> {
    pub guide: Option<(&'a crate::epg::Cache, i64)>,
    pub member: &'a Member,
    pub bar: &'a Bar,
    pub browser: &'a Browser,
    pub scope: &'a str,
    pub note: &'a str,
    pub art: &'a Map,
    pub group: &'a str,
    pub folder: Option<usize>,
}
impl UI<'_> {
    fn t<'a>(&self, label: &'a str) -> &'a str {
        crate::locale::label(self.member.settings.language, label)
    }
    fn programme(&self, it: &Item) -> String {
        escape(
            self.guide
                .and_then(|(g, now)| g.current(it, now))
                .map_or(&it.group, |p| &p.title),
        )
    }
    fn title(&self, it: &Item) -> String {
        if self.member.settings.spoilers
            && !self.member.completed(&it.id)
            && it.kind == Kind::Episode
        {
            return "Épisode".into();
        }
        escape(self.member.title(it))
    }
    fn tile_art(&self, it: &Item) -> String {
        if !self.member.settings.visuals {
            return String::new();
        }
        if self.scope == "demo" && it.kind == Kind::Movie {
            if let Some(slot) = it
                .id
                .strip_prefix("demo-film-")
                .and_then(|i| i.parse().ok())
                .and_then(dock_core::media::demo_poster)
            {
                let x = (slot % 4) as f64 * 100. / 3.;
                let y = (slot / 4) * 100;
                return format!("<span class='dp-demo' style='background-image:url(assets/bibliotheque.png);background-position:{x:.5}% {y}%' aria-hidden='true'></span>");
            }
        }
        let url = self
            .art
            .get(&it.id)
            .filter(|s| !s.is_empty())
            .map(String::as_str)
            .or_else(|| image(&it.logo));
        url.map(|value| format!("<img src='{}' alt=''>", escape_url(value)))
            .unwrap_or_default()
    }
    fn cover(&self, it: &Item, channel: bool, extra: &str) -> String {
        let title = self.title(it);
        let pic = self.tile_art(it);
        let star = if self.member.library.favorites.contains(&it.id) {
            "<span class='saved-star' style='display:block'>★</span>"
        } else {
            ""
        };
        let glyph = if channel { icon("live") } else { String::new() };
        let seen = if self.member.completed(&it.id) {
            "<span class='tv-seen'>✓</span>"
        } else {
            ""
        };
        format!("<span class='sleeve {} {}'>{glyph}<strong>{title}</strong>{pic}{star}{seen}{extra}</span>",if !pic.is_empty(){"pictured"}else{""},if channel{"screen-face"}else{""})
    }
    fn dock(&self, focus: Option<usize>, home: bool, side_fan: Option<&str>) -> String {
        let m = self.member;
        let strength = dock::strength(m);
        let rooms = m.dock.rooms();
        let expanded = home || focus.is_some();
        let count = if expanded {
            self.bar.tiles.len()
        } else {
            ROOMS.len()
        };
        let size = dock::size(m, count);
        let full = if m.settings.dock_recent > 3 {
            "is-full"
        } else {
            ""
        };
        let mut value=format!("<footer id='desk-bar'><nav id='dock' class='{full}' style='--dock-fit:{size};--tv-count:{count}' aria-label='Dock'>");
        for i in 0..count {
            let tile = if expanded {
                self.bar.tiles.get(i)
            } else {
                None
            };
            let mut art = String::new();
            let (room, label, glyph) =
                if let Some(tile) = tile.filter(|d| !matches!(d.key, Key::Room(_))) {
                    if let Some(it) = tile.art().and_then(|n| self.browser.catalog.items.get(n)) {
                        art = self.tile_art(it);
                        if tile.resumable {
                            if let Some(h) = m.library.history.get(&it.id) {
                                let progress = h.at.saturating_mul(100) / h.length.max(1);
                                let _ = write!(
                                    art,
                                    "<span class='dock-progress' style='width:{}%'></span>",
                                    progress.min(100)
                                );
                            }
                        }
                    }
                    (String::new(), escape(&tile.label), tile.glyph)
                } else {
                    let (room, label, _, glyph, _) = ROOMS[rooms[i]];
                    (
                        format!("data-room='{room}'"),
                        self.t(label).to_owned(),
                        glyph,
                    )
                };
            let distance = focus.map_or(1., |pos| (pos.abs_diff(i) as f64 / 2.2).min(1.));
            let scale = 1. + strength * (1. + (std::f64::consts::PI * distance).cos()) / 2.;
            let sel = if focus == Some(i) { "magnified" } else { "" };
            let shortcut = if room.is_empty() { "dock-shortcut" } else { "" };
            let fan = side_fan.filter(|_| focus == Some(i));
            if fan.is_some() {
                value.push_str("<div class='fan-anchor'>");
            }
            let _=write!(value,"<a class='dock-item {sel} {shortcut}' {room} style='--dock-scale:{scale:.4}' aria-label='{label}'><span class='dock-tile'>{}{art}</span><span class='dock-label'>{label}</span></a>",icon(glyph));
            if let Some(html) = fan {
                value.push_str(html);
                value.push_str("</div>");
            }
        }
        value.push_str("</nav></footer>");
        value
    }
    fn fan_items(&self, index: usize, fan: Fan<'_>, axis: FanDirection) -> String {
        let Fan {
            folder,
            rows,
            selected,
        } = fan;
        let mut out = String::new();
        let count = self.bar.tiles.len();
        if axis.horizontal() {
            // The Dock is centred. Five positions below the middle (5.3vh
            // each) puts the tile in the bottom quarter, even on a short Dock.
            let captions = if index >= count / 2 + 5 {
                "above"
            } else {
                "below"
            };
            let _ = write!(out, "<div class='dock-fan' data-captions='{captions}'>");
        } else {
            let center = (index as f32 + 0.5) / count.max(1) as f32;
            let margin = 100. * (0.5 - (0.5 - center).abs() * 0.8);
            let (side, align) = if center >= 0.5 {
                ("right", "end")
            } else {
                ("left", "start")
            };
            let _ = write!(
                out,
                "<div class='dock-fan' data-align='{align}' style='{side}:{margin:.2}vw'>"
            );
        }
        let start = selected / PAGE * PAGE;
        let end = start.saturating_add(PAGE).min(rows.len());
        for pos in start..end {
            let i = if axis == FanDirection::Up {
                end - 1 - (pos - start)
            } else {
                pos
            };
            let row = rows[i];
            let class = if i == selected { "tv-focus" } else { "" };
            let (glyph, item) = if row == "Voir dans Favoris" && folder.is_some() {
                ("star", None)
            } else {
                self.bar.fan_item(folder, i)
            };
            let art = item
                .and_then(|n| self.browser.catalog.items.get(n))
                .filter(|it| self.member.title(it) == row && self.member.visible(it, self.scope))
                .map(|it| self.tile_art(it))
                .unwrap_or_default();
            let symbol = if art.is_empty() { icon(glyph) } else { art };
            let _ = write!(
                out,
                "<button class='dock-fan-item {class}'>{symbol}<span dir='auto'>{}</span></button>",
                escape(row)
            );
        }
        out.push_str("</div>");
        out
    }
    fn order(&self, rows: &[&str], selected: usize) -> String {
        let sections = [
            "Sources",
            "Apparence",
            "Graphismes",
            "Dock",
            "Télécommande",
            "Vidéo",
            "Réseau",
            "Audio et sous-titres",
            "Bibliothèque",
            "Profils",
            "Diagnostic",
        ];
        let mut out = self.preferences("", &sections, 3);
        if let Some(n) = out.find("</header>") {
            out.truncate(n + 9);
        }
        out.push_str("<section class='tv-order'><h2>Icônes et raccourcis</h2><p>↑ ↓ &nbsp; Choisir &nbsp; ← → &nbsp; Déplacer &nbsp; OK &nbsp; Terminer</p>");
        let start = selected / PAGE * PAGE;
        for (i, row) in rows.iter().enumerate().skip(start).take(PAGE) {
            let class = if i == selected { "tv-focus" } else { "" };
            let (room, glyph) = match self.bar.editable.get(i) {
                Some(Key::Room(n)) => (ROOMS[*n].0, ROOMS[*n].3),
                _ => ("", "star"),
            };
            let prev = if i == 0 || i == ROOMS.len() {
                "disabled"
            } else {
                ""
            };
            let next = if i + 1 == ROOMS.len() || i + 1 == rows.len() {
                "disabled"
            } else {
                ""
            };
            let _=write!(out,"<div class='setting-row {class}'><span class='order-label' data-room='{room}'>{}{}</span><div class='inline'><button {prev} aria-label='Avancer'>←</button><button {next} aria-label='Reculer'>→</button></div></div>",icon(glyph),escape(row));
        }
        out.push_str("</section></section></section>");
        out
    }
    fn home_header(source: &str, clock: &str) -> String {
        format!("<header id='home-bar'><span class='pill'>{VIBE}<strong>VIBE PLAYER</strong><span id='home-source'>{}</span></span>{WAVE}<time class='pill' id='clock'>{}</time></header>",escape(source),escape(clock))
    }
    fn home(&self, index: usize, source: &str, clock: &str, shelf: Option<usize>) -> String {
        let Some(tile) = self.bar.tiles.get(index) else {
            return String::new();
        };
        let b = self.browser;
        let total = tile.total;
        let picks = if !tile.items.is_empty()
            && tile.items.iter().all(|&n| {
                b.catalog
                    .items
                    .get(n)
                    .is_some_and(|it| it.added_on.is_some())
            }) {
            "Nouveautés"
        } else {
            "À découvrir"
        };
        let (heading, title, line) = match tile.key {
            Key::Room(0) => (
                "En direct",
                "Télévision".into(),
                format!(
                    "{total} chaîne{} en direct",
                    if total == 1 { "" } else { "s" }
                ),
            ),
            Key::Room(1) => (
                picks,
                "Films".into(),
                format!("{total} film{}", if total == 1 { "" } else { "s" }),
            ),
            Key::Room(2) => (
                picks,
                "Séries".into(),
                format!("{total} série{}", if total == 1 { "" } else { "s" }),
            ),
            Key::Room(3) => (
                "",
                "Recherche".into(),
                "Rechercher un titre ou une catégorie".into(),
            ),
            Key::Room(4) => (
                "Favoris",
                "Favoris".into(),
                format!("{total} titres favoris"),
            ),
            Key::Room(_) => (
                "",
                "Réglages".into(),
                "Profils, lecture et apparence".into(),
            ),
            Key::Folder(_) => (
                "Dossier",
                escape(&tile.label),
                "OK pour ouvrir le dossier".into(),
            ),
            Key::More => ("Autres", escape(&tile.label), format!("{total} raccourcis")),
            Key::Title(ref id) => {
                let action = if tile.resumable {
                    "Reprendre"
                } else if self.member.dock.pins.contains(id) {
                    "Raccourcis"
                } else {
                    "Derniers titres regardés"
                };
                (
                    action,
                    escape(&tile.label),
                    tile.art()
                        .and_then(|n| b.catalog.items.get(n))
                        .map(|it| escape(&it.group))
                        .unwrap_or_default(),
                )
            }
        };
        let mut header = Self::home_header(source, clock);
        let (start, visible) = tile.shelf(shelf);
        let chosen: Vec<_> = visible
            .iter()
            .filter_map(|&i| b.catalog.items.get(i))
            .collect();
        let active = shelf
            .and_then(|i| tile.items.get(i))
            .and_then(|&i| b.catalog.items.get(i));
        let heading = self.t(heading);
        let (title, line) = if matches!(tile.key, Key::Room(_))
            && crate::locale::english(self.member.settings.language)
        {
            let count = total.to_string();
            let line = if let Some(rest) = line.strip_prefix(&count) {
                crate::locale::translate(&format!("%@{rest}")).replace("%@", &count)
            } else {
                self.t(&line).to_string()
            };
            (self.t(&title).to_string(), line)
        } else {
            (title, line)
        };
        let title = active.map_or(title, |it| self.title(it));
        let line = active.map_or(line, |it| self.programme(it));

        if chosen.is_empty() {
            let _=write!(header,"<section class='home-name'><h1 id='room-title'>{title}</h1><p id='room-line'>{line}</p></section>");
            return header;
        }
        let heading = self.t(heading);
        let screen = tile.live;
        let shape = if screen { "screen" } else { "cover" };
        let _=write!(header,"<section class='home-name over-shelf' style='top:10%;height:14.905%'><h1 id='room-title'>{title}</h1><p id='room-line'>{line}</p><p id='room-story'></p></section><section class='home-shelf' style='top:26.29%;--cover-w:14.1vw;--cover-h:37.6vh;--screen-w:14vw;--screen-h:18.3vh;--plate-w:14.375vw;--plate-h:19vh;--u:.09434vh;--screen-text:1'><div class='home-strip'><section class='home-group {shape}'><h2>{heading}</h2><div class='home-columns'>");
        for (i, it) in chosen.iter().take(if screen { 10 } else { 5 }).enumerate() {
            if !screen || i % 2 == 0 {
                header.push_str("<div class='home-column'>");
            }
            let selected = if shelf == Some(i + start) {
                "selected"
            } else {
                ""
            };
            let _ = write!(
                header,
                "<button class='home-tile {shape} {selected}'>{}",
                self.cover(it, screen, "")
            );
            if screen {
                let _ = write!(
                    header,
                    "<strong>{}</strong><small>{}</small>",
                    self.title(it),
                    self.programme(it)
                );
            }
            header.push_str("</button>");
            if !screen || i % 2 == 1 || i + 1 == chosen.len() {
                header.push_str("</div>");
            }
        }
        header.push_str("</div></section></div></section>");
        header
    }
    fn catalog(&self) -> String {
        self.catalog_page(None)
    }
    fn catalog_page(&self, live: Option<&crate::epg::grid::Grid>) -> String {
        self.catalog_panel(live, None)
    }
    fn catalog_panel(
        &self,
        live: Option<&crate::epg::grid::Grid>,
        column: Option<Column<'_>>,
    ) -> String {
        let b = self.browser;
        let p = self.member;
        let idx = if live.is_some() {
            0
        } else if self.folder.is_some() {
            4
        } else {
            room(b)
        };
        let matches = live.map_or(b.matches.len(), |g| g.channels.len());
        let grid = crate::browse_grid::Grid::for_settings(b, &p.settings);
        let library_grid = grid.columns() == 6;
        let (_, side, title, _, _) = ROOMS[idx];
        let title = self
            .folder
            .and_then(|id| p.folders.get(id))
            .map(|f| escape(&f.name))
            .unwrap_or_else(|| self.t(if library_grid { side } else { title }).into());
        let channels = lanes(b) == 5;
        let grid_focused = column.is_none();
        let mut out = if let Some(column) = column {
            column.render()
        } else {
            self.sidebar(idx, side, matches, live.is_some())
        };
        if library_grid {
            out = out.replacen(
                "class='workbench catalog",
                "class='workbench catalog dp-films",
                1,
            );
        }
        let query = if b.query.is_empty() {
            match idx {
                0 => "Rechercher une chaîne",
                1 => "Rechercher un film",
                2 => "Rechercher une série",
                _ => "Rechercher",
            }
        } else {
            &b.query
        };
        let count = match idx {
            0 => "chaînes",
            1 => "films",
            2 => "séries",
            _ => "titres",
        };
        let count = self.t(if matches == 1 {
            count.strip_suffix('s').unwrap_or(count)
        } else {
            count
        });
        let query = if b.query.is_empty() {
            self.t(query)
        } else {
            query
        };
        let source = if self.scope == "demo" {
            format!(" · {}", self.t("Catalogue local de démonstration"))
        } else {
            String::new()
        };
        use crate::multiple::Tool;
        let summary = if b.batch.active {
            format!("{} {}", b.batch.selected.len(), self.t("sélectionnés"))
        } else {
            format!("{matches} {count}{source}")
        };
        let _=write!(out,"</aside><section class='catalog-content'><div class='catalog-top'><div class='title-block'><h1>{title}</h1><small>{summary}</small></div>");
        for tool in Tool::all(p.child, idx == 0) {
            let focused = if grid_focused && b.toolbar == Some(tool) {
                "tv-focus"
            } else {
                ""
            };
            let label = escape(self.t(tool.label()));
            match tool {
                Tool::Query => {
                    let _=write!(out,"<label class='catalog-search {focused}'>{}<input type='search' placeholder='{}'></label>",icon("search"),escape(query));
                }
                Tool::Axis => {
                    let _ = write!(
                        out,
                        "<button class='catalog-axis {focused}'>{}<span>{}</span></button>",
                        icon("grid"),
                        self.t(if p.settings.horizontal {
                            "Horizontal"
                        } else {
                            "Vertical"
                        })
                    );
                }
                _ => {
                    let glyph = match tool {
                        Tool::Filters => "search",
                        Tool::Refresh => "refresh",
                        _ => "list",
                    };
                    let _ = write!(
                        out,
                        "<button class='sign-key {focused}' aria-label='{label}'>{}</button>",
                        icon(glyph)
                    );
                }
            }
        }
        let _ = write!(
            out,
            "<button class='pill catalog-zones'>{}{}</button></div><div class='catalog-banner' {}>",
            icon("layout"),
            icon("remote"),
            if idx == 0 && !b.matches.is_empty() {
                "hidden"
            } else {
                ""
            }
        );
        let visible = |it: &Item| {
            (live.is_none() || it.kind == Kind::Live)
                && (live.is_none() && (!p.child || b.episodes) || p.visible(it, self.scope))
        };
        if let Some(it) = b.current().filter(|it| visible(it)) {
            let syn = if p.settings.spoilers && !p.completed(&it.id) {
                String::new()
            } else {
                escape(&it.description)
            };
            let year = it
                .id
                .strip_prefix("demo-film-")
                .and_then(|n| n.parse::<u8>().ok())
                .map(|i| {
                    format!(
                        "{} · 1 h 48 · Aventure · Drame",
                        if i % 4 == 1 { "1994" } else { "2011" }
                    )
                })
                .unwrap_or_else(|| {
                    let mut tags = vec![];
                    if let Some(y) = it.year {
                        tags.push(y.to_string())
                    }
                    if let Some(genre) = it.genre.as_deref() {
                        tags.extend(
                            genre
                                .split([',', '·'])
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .take(3)
                                .map(escape),
                        );
                    }
                    if let Some(score) = it.rating_milli {
                        tags.push(format!("★ {:.1}/10", score as f32 / 1000.))
                    }
                    tags.join(" · ")
                });
            let _ = write!(
                out,
                "<p class='eyebrow'>{}</p><h2>{}</h2><p>{year}</p><p class='synopsis'>{syn}</p>",
                escape(&it.group),
                self.title(it)
            );
        } else {
            out.push_str(
                "<h2>Aucun résultat</h2><p>Essayez un autre mot ou changez de catégorie.</p>",
            );
        }
        let cols = grid.columns();
        let _=write!(out,"</div><div class='grid-stage glass'><div class='media-grid {} continuous-grid' data-catalog-lanes='{cols}'>",if channels{"channels"}else{"posters"});
        let page = grid.count();
        let first = live.map_or_else(|| b.selected / page * page, |g| g.first());
        let end = live.map_or_else(|| (first + page).min(matches), |g| g.last());
        for pos in first..end {
            let n = live.map_or(pos, |g| g.channels[pos]);
            let Some(&i) = b.matches.get(n) else { continue };
            let Some(it) = b.catalog.items.get(i) else {
                continue;
            };
            if !visible(it) {
                continue;
            }
            let star = if p.library.favorites.contains(&it.id) {
                "is-favorite"
            } else {
                ""
            };
            let num = if channels {
                format!(
                    "<span class='channel-no'>{}</span>",
                    it.channel_number.map_or(n + 1, |v| v as usize)
                )
            } else {
                String::new()
            };
            let sel = if grid_focused && b.selected == n && b.toolbar.is_none() {
                "true"
            } else {
                "false"
            };
            let pressed = if b.batch.active {
                format!(" aria-pressed='{}'", b.batch.selected.contains(&i))
            } else {
                String::new()
            };
            let cell = grid.cell(pos - first);
            let col = cell % cols;
            let row = cell / cols;
            // The original continuous-grid layout measures clientWidth/Height
            // in whole CSS pixels, then positions each cell without rounding
            // the stride. Older WebViews use the percentage fallback.
            let (width, step, top, height) = if !channels && cols == 5 {
                (19.62345, 20.09414, 1.2 + 49.25 * row as f64, 47.7)
            } else if library_grid {
                (15.21739, 16.95652, 50.0 * row as f64, 46.91517)
            } else if !channels {
                (
                    13.94084,
                    14.34321,
                    3.21549 + 48.39229 * row as f64,
                    45.17679,
                )
            } else if idx == 0 {
                (19.62345, 20.09414, 1.2891 + 24.6777 * row as f64, 23.3886)
            } else {
                (19.623, 20.094, 1.5 + 33. * row as f64, 31.)
            };
            let placement = format!(
                " style='left:{left:.5}%;width:{width}%;top:{top}%;height:{height}%;--cell-x:{x:.7};--cell-y:{y:.7};--cell-w:{w:.7};--cell-h:{h:.7}'",
                left = col as f64 * step,
                x = col as f64 * step / 100.,
                y = top / 100.,
                w = width / 100.,
                h = height / 100.,
            );
            let _ = write!(
                out,
                "<button class='media-item {star}' aria-selected='{sel}'{pressed}{placement}>{}",
                self.cover(it, channels, &num)
            );
            if channels {
                let _ = write!(
                    out,
                    "<strong>{}</strong><small>{}</small>",
                    self.title(it),
                    self.programme(it)
                );
            }
            if library_grid {
                let progress = p
                    .library
                    .history
                    .get(&it.id)
                    .filter(|_| p.resume(&it.id) > 0)
                    .and_then(|v| v.at.saturating_mul(100).checked_div(v.length));
                let year = it.year.map_or_else(String::new, |v| v.to_string());
                if let Some(percent) = progress {
                    let _ = write!(
                        out,
                        "<span class='dp-watch' style='width:{}%'></span>",
                        percent.min(100)
                    );
                }
                let _ = write!(
                    out,
                    "<span class='dp-name'>{}</span><span class='dp-year'>{year}</span>",
                    self.title(it)
                );
            }
            out.push_str("</button>");
        }
        out.push_str("</div></div></section></section>");
        out
    }
    fn preferences(&self, source: &str, rows: &[&str], selected: usize) -> String {
        self.preferences_panel(source, rows, selected, None, true)
    }
    fn preferences_panel(
        &self,
        source: &str,
        rows: &[&str],
        selected: usize,
        focused: Option<usize>,
        sidebar_focus: bool,
    ) -> String {
        let mut panel = self.preferences_shell(rows, selected, sidebar_focus);
        let section = rows.get(selected).copied().unwrap_or_default();
        let mut cards = String::new();
        if preferences::cards(&mut cards, section, &self.member.settings, focused) {
            if crate::locale::english(self.member.settings.language) {
                cards = crate::locale::static_labels(&cards);
            }
            panel.push_str(&cards);
            panel.push_str("</section></section>");
            return panel;
        }
        if section == "Sources" {
            let items = &self.browser.catalog.items;
            if !items.is_empty() {
                let count = |kind| items.iter().filter(|i| i.kind == kind).count();
                let _=write!(panel,"<div class='source-row active-source'>{}<div><strong>{}</strong> <span class='badge cyan'>ACTIVE</span><small>{}{} chaînes · {} films · {} série{}</small></div><span class='captioned-key'><button class='sign-key'>{}</button><span class='key-caption'>Actualiser</span></span><button class='sign-key'>{}</button></div>",icon("file"),escape(source),if self.scope=="demo"{"Vidéo ou M3U · "}else{""},count(Kind::Live),count(Kind::Movie),count(Kind::Series),if count(Kind::Series)>1{"s"}else{""},icon("refresh"),icon("trash"));
            }
            let _=write!(panel,"<button class='source-row add-source'>{}<span><strong>Ajouter une source</strong><small>Xtream Codes, lien M3U ou fichier M3U</small></span>{}</button><small class='note'>Les identifiants restent sur cet appareil, dans le stockage choisi pour chaque source.</small>",icon("plus"),icon("next"));
        } else {
            let _ = write!(
                panel,
                "<button class='source-row add-source'>{}<strong>Ouvrir {}</strong>{}</button>",
                icon("gear"),
                escape(self.t(section)),
                icon("next")
            );
        }
        panel.push_str("</section></section>");
        panel
    }
    fn preferences_shell(&self, rows: &[&str], selected: usize, sidebar_focus: bool) -> String {
        let mut panel = format!(
            "<section class='workbench settings tv-preferences' data-section='{selected}'><aside class='sidebar glass'><div class='side-title'><div class='screen-navigation'><button class='sign-key' aria-label='{}'>{}</button><button class='sign-key' aria-label='{}'>{}</button></div><h2 class='eyebrow'>{}</h2></div>",
            self.t("Retour"), icon("back"), self.t("Accueil"), icon("home"), self.t("Réglages")
        );
        for (i, key) in rows.iter().enumerate() {
            let (tint, glyph) = preferences::symbol(key);
            let active = i == selected;
            let separator = i > 0 && matches!(*key, "Apparence" | "Vidéo" | "Bibliothèque");
            let state = match (active, sidebar_focus) {
                (true, true) => "selected tv-focus",
                (true, false) => "selected",
                _ => "",
            };
            let arrow = if active { icon("next") } else { String::new() };
            let _ = write!(panel,
                "<button class='{state}' data-tint='{tint}' data-divider='{separator}' aria-pressed='{active}'>{glyph}<span>{}</span>{arrow}</button>",
                escape(self.t(key))
            );
        }
        let section = rows.get(selected).copied().unwrap_or_default();
        let line = match section {
            "Sources" => "Vos abonnements et vos playlists.",
            "Apparence" => "Langue, sélection, thème, fonds, couleurs et fiches.",
            "Graphismes" => {
                "Qualité selon l’appareil, comme dans un jeu, et chacun de ses réglages."
            }
            "Dock" => "Emplacement, loupe, icônes, raccourcis et dossiers.",
            "Télécommande" => "Profils, détection et affectation des touches.",
            "Vidéo" => "Moteur de lecture et déplacements dans la vidéo.",
            "Réseau" => "Compromis entre zapping et stabilité.",
            "Audio et sous-titres" => "Pistes du média en cours et volume.",
            "Bibliothèque" => "Historique de lecture et confidentialité.",
            "Profils" => "Bibliothèque personnelle.",
            _ => "État du lecteur, sans adresse ni mot de passe.",
        };
        let line = self.t(line);
        let (tint, glyph) = preferences::symbol(section);
        let _ = write!(panel,
            "<small class='version'>{}</small></aside><section class='settings-panel glass'><header class='settings-heading' data-tint='{tint}'>{glyph}<h1>{}</h1><p>{}</p></header>",
            crate::PRODUCT_VERSION, escape(self.t(section)), escape(line)
        );
        panel
    }
    #[cfg(test)]
    pub fn render(&self, screen: Screen) -> String {
        self.document(
            screen,
            &mut studio::Slides::default(),
            &mut KeyHint::default(),
        )
    }
    pub fn document(
        &self,
        screen: Screen,
        slides: &mut studio::Slides,
        key_hint: &mut KeyHint,
    ) -> String {
        let quick_fan = matches!(&screen, Screen::Quick(_, Some(_)));
        let axis = FanDirection::from_dock(&self.member.settings, quick_fan);
        let side_fan = match &screen {
            Screen::Quick(i, Some(fan)) if axis.horizontal() => Some((*i, fan.folder)),
            _ => None,
        };
        // WebView replaces its document for every remote action and artwork
        // update. Only animate entering a new fan, never a focus change.
        let opening = side_fan.is_some() && key_hint.last_side_fan != side_fan;
        key_hint.last_side_fan = side_fan;
        let mut anchored_fan = None;
        let studio = match &screen {
            Screen::Studio(value) => Some(*value),
            _ => None,
        };
        let s = &self.member.settings;
        let key = match &screen {
            Screen::Welcome(None) if s.no_motion => Some(0),
            Screen::Details(_, _, rows, selected, _, _)
                if s.no_motion && *selected < rows.len() =>
            {
                Some(*selected + 1)
            }
            _ => None,
        };
        let hint = key_hint.show(key, std::time::Instant::now());
        let english = crate::locale::english(s.language);
        let locale = if english { "en" } else { "fr" };
        let translatable = matches!(
            &screen,
            Screen::Source(..) | Screen::Welcome(..) | Screen::Focused(..) | Screen::Loading(..)
        );
        let full_screen = matches!(
            &screen,
            Screen::Loading(_)
                | Screen::Library(_)
                | Screen::Episodes(_)
                | Screen::Details(..)
                | Screen::Typing(..)
                | Screen::Studio(..)
        );
        let catalog_view = matches!(
            &screen,
            Screen::Catalog | Screen::Column(_) | Screen::Quick(..)
        );
        let settings_rows = [
            "Sources",
            "Apparence",
            "Graphismes",
            "Dock",
            "Télécommande",
            "Vidéo",
            "Réseau",
            "Audio et sous-titres",
            "Bibliothèque",
            "Profils",
            "Diagnostic",
        ];
        let (room, home, focus, mut content) = match screen {
            Screen::Library(sheet) => ("accueil", "", None, self.library(sheet)),
            Screen::Welcome(f) => ("accueil", "room-home is-welcome", f, intro(f.is_none())),
            Screen::Home(i, source, clock, shelf) => (
                "accueil",
                "room-home",
                Some(i),
                self.home(i, source, clock, shelf),
            ),
            Screen::Fan(i, source, clock, fan) => {
                let mut content = Self::home_header(source, clock);
                content.push_str(&self.fan_items(i, fan, axis));
                ("accueil", "room-home", Some(i), content)
            }
            Screen::Order(rows, sel) => ("reglages", "", None, self.order(rows, sel)),
            Screen::Quick(i, fan) => {
                let mut content = self.catalog();
                if let Some(fan) = fan {
                    let html = self.fan_items(i, fan, axis);
                    if axis.horizontal() {
                        anchored_fan = Some(html);
                    } else {
                        content.push_str(&html);
                    }
                }
                (
                    if self.folder.is_some() {
                        "favoris"
                    } else {
                        ROOMS[room(self.browser)].0
                    },
                    "",
                    Some(i),
                    content,
                )
            }
            Screen::Timeline(grid, label) => ("direct", "", None, self.timeline(grid, label)),
            Screen::Guide(channel, now, label) => (
                "direct",
                "",
                None,
                self.programme_guide(channel, now, label),
            ),
            Screen::Episodes(series) => ("series", "", None, self.episodes(series)),
            Screen::Column(column) => (
                if self.folder.is_some() {
                    "favoris"
                } else {
                    ROOMS[room(self.browser)].0
                },
                "",
                None,
                self.catalog_panel(None, Some(column)),
            ),
            Screen::Catalog => (
                if self.folder.is_some() {
                    "favoris"
                } else {
                    ROOMS[room(self.browser)].0
                },
                "",
                None,
                self.catalog(),
            ),
            Screen::Preferences(source, rows, selected) => (
                "reglages",
                "",
                None,
                self.preferences(source, rows, selected),
            ),
            Screen::Studio(_) => (
                "reglages",
                "",
                None,
                self.preferences_panel("", &settings_rows, 1, None, false),
            ),
            Screen::Focused(title, index) => {
                let current = settings_rows
                    .iter()
                    .position(|k| *k == title)
                    .unwrap_or_default();
                (
                    "reglages",
                    "",
                    None,
                    self.preferences_panel("", &settings_rows, current, Some(index), false),
                )
            }
            Screen::Versions(rows, selected, recovery) => {
                ("films", "", None, self.versions(rows, selected, recovery))
            }
            Screen::Settings(title, subtitle, rows, selected, hint) => {
                // Secondary settings pages keep their section in the fixed sidebar.
                // Only the actual native commands belong in the detail pane.
                let contents = if let Some(index) = settings_rows
                    .iter()
                    .position(|name| *name == title || self.t(name) == title)
                {
                    let mut page = self.preferences_shell(&settings_rows, index, false);
                    let _=write!(page,"<section class='prefs-card command-page'><p>{}</p>{}<small>{}</small></section></section></section>",escape(subtitle),buttons(rows,selected),escape(hint));
                    page
                } else {
                    settings(title, subtitle, rows, selected, hint)
                };
                ("reglages", "", None, contents)
            }
            Screen::Details(title, subtitle, rows, selected, hint, metadata) => (
                ROOMS[room(self.browser)].0,
                "",
                None,
                self.film(title, subtitle, rows, selected, hint, metadata),
            ),
            Screen::Source(format, sel) => ("reglages", "", None, source_form(format, sel, None)),
            Screen::Options(format, sel, options) => (
                "reglages",
                "",
                None,
                source_form(format, sel, Some(options)),
            ),
            Screen::Loading(status) => ("accueil", "", None, self.loading(status)),
            Screen::Typing(title, input, e) => {
                let mut keyboard = format!(
                    "<section class='welcome'><div class='glass tv-typing'><h2>{}</h2><p>{}</p>",
                    escape(title),
                    escape(input)
                );
                for row in 0..6 {
                    keyboard.push_str("<div>");
                    for col in 0..if row == 5 { 5 } else { 13 } {
                        let _ = write!(
                            keyboard,
                            "<button class='{}'>{}</button>",
                            if (e.row, e.col) == (row, col) {
                                "tv-focus"
                            } else {
                                ""
                            },
                            escape(&e.label(row, col))
                        );
                    }
                    keyboard.push_str("</div>");
                }
                keyboard.push_str("<small>Lecture   Valider     Menu   Coller     Retour   Annuler</small></div></section>");
                ("reglages", "", None, keyboard)
            }
        };
        if english && translatable {
            content = crate::locale::static_labels(&content);
        }
        let scope = studio::scope(room);
        // Follow the destination under the cursor. A custom Home backdrop
        // or album keeps priority. A folder opens over Home's own wallpaper.
        let picture_scope = if home == "room-home" && s.default_wall(scope) {
            match focus
                .and_then(|index| self.bar.tiles.get(index))
                .map(|t| &t.key)
            {
                Some(Key::Room(id)) => studio::scope(ROOMS[*id].0),
                Some(Key::Title(_)) => studio::scope(ROOMS[self::room(self.browser)].0),
                _ => scope,
            }
        } else {
            scope
        };
        let (picture, fade) = if studio.is_some() {
            *slides = Default::default();
            (s.first_picture(scope), false)
        } else {
            slides.picture(s, picture_scope, std::time::Instant::now())
        };
        let backdrop =
            if catalog_view && self.folder.is_none() && s.default_wall(scope) && !s.contrast {
                self.browser
                    .effective(self.member, self.scope)
                    .and_then(|it| self.movie_backdrop(it))
            } else {
                None
            };
        let wall = if let Some(path) = &backdrop {
            format!("<img src='{path}' alt=''>")
        } else {
            picture
                .map(|id| {
                    // Fluid chooses the small asset before decoding. Older views
                    // without srcset support can still display the TV original.
                    let path = studio::image_path(id);
                    let lightweight = if s.level() == 2 {
                        format!(" srcset='assets/{}.jpg 1x'", WALLS[id as usize])
                    } else {
                        String::new()
                    };
                    format!(
                        "<img class='{}' src='{path}'{lightweight} alt=''>",
                        if fade { "tv-wall-fade" } else { "" }
                    )
                })
                .unwrap_or_default()
        };
        let choice = studio.map_or_else(|| s.room_theme(scope), |v| v.theme(s));
        let dialog = studio.map(|v| v.render(s)).unwrap_or_default();
        let theme = THEMES[choice as usize].0;
        let mut style = format!("--profile-text:{}", s.size as f32 / 100.);
        // Clip the same local asset as #wall to exposed text. Keep a plain
        // backed label when the photograph is moving or contrast is forced.
        let mut sample = "";
        let mut ink = "";
        if let Some(id) = picture.filter(|_| {
            !s.contrast
                && !fade
                && studio.is_none()
                && (content.contains("id='room-title'")
                    || content.contains("class='catalog-banner'"))
        }) {
            let url = if let Some(path) = backdrop {
                path
            } else if s.level() == 2 {
                format!("assets/{}.jpg", WALLS[id as usize])
            } else {
                studio::image_path(id)
            };
            let _ = write!(style, ";--tv-photo:url({url})");
            sample = "tv-photo-ink";
            ink = crate::ink::filter();
        }
        let pack = if let Some(pack) = studio::pack(choice) {
            let _ = write!(style, ";--pack-plate:url(assets/dock/plate-{pack}.png)");
            for (i, ic) in ["live", "movie", "series", "search", "favorites", "settings"]
                .iter()
                .enumerate()
            {
                let _ = write!(
                    style,
                    ";--pack-{}:url(assets/dock/{pack}-{ic}.png)",
                    ROOMS[i].0
                );
            }
            "drawn-pack"
        } else {
            ""
        };
        let note = if self.note.is_empty() {
            String::new()
        } else {
            format!(
                "<div class='pill tv-note'>{}</div>",
                escape(self.t(self.note))
            )
        };
        let quick = home.is_empty() && focus.is_some();
        let overlay = if opening {
            "remote-dock-open fan-open fan-enter"
        } else if quick_fan {
            "remote-dock-open fan-open"
        } else if quick {
            "remote-dock-open"
        } else {
            ""
        };
        let dock = if full_screen || home.is_empty() && !s.dock_visible && !quick {
            String::new()
        } else {
            self.dock(focus, !home.is_empty(), anchored_fan.as_deref())
        };
        let quality = ["quality", "balanced", "fluid"][s.level() as usize];
        let glass = if s.glass { "on" } else { "off" };
        let visible = if !full_screen && (s.dock_visible || quick) {
            "on"
        } else {
            "off"
        };
        let position = match s.dock_side {
            1 => "leading",
            2 => "trailing",
            _ if s.dock_top => "top",
            _ => "bottom",
        };
        let look = ["halo", "ring", "lift"][s.dock_look.min(2) as usize];
        let magnify = ["off", "light", "normal", "strong", "maximum"][s.magnify.min(4) as usize];
        let selection = COLORS[s.selection.min(7) as usize];
        let motion = if s.no_motion { "off" } else { "on" };
        let high = if s.contrast { "tv-high" } else { "" };
        let studio_class = if studio.is_some() {
            " class='tv-studio'"
        } else {
            ""
        };
        format!("<!doctype html><html lang='{locale}'{studio_class}><head><meta charset='utf-8'><meta name='viewport' content='width=device-width, initial-scale=1'><meta http-equiv='Content-Security-Policy' content=\"default-src 'none'; style-src file: 'unsafe-inline'; img-src file: data:; form-action 'none'\"><link rel='stylesheet' href='style.css'><style>{}</style></head><body data-quality='{quality}' data-motion='{motion}' data-glass='{glass}' data-theme='{theme}' data-selection='{selection}' data-dock='{visible}' data-dock-position='{position}' data-magnify='{magnify}' data-focus-look='{look}' data-space='{room}' class='android-tv tv-remote {home} {pack} {high} {overlay} {hint} {sample}' style='{style}'>{ink}<div id='wall' aria-hidden='true'>{wall}</div><div id='shade' aria-hidden='true'></div><main id='main'>{content}</main>{dock}{dialog}{note}</body></html>",include_str!("tv.css"))
    }
}
fn escape_url(s: &str) -> &str {
    if image(s).is_some()
        || s.starts_with("data:image/")
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b";:/,+=-".contains(&c))
    {
        s
    } else {
        ""
    }
}
fn buttons(rows: &[&str], selected: usize) -> String {
    let mut out = "<div class='tv-actions'>".to_string();
    for (i, row) in rows.iter().enumerate() {
        let _ = write!(
            out,
            "<button class='{}'>{}</button>",
            if i == selected { "tv-focus" } else { "" },
            escape(row)
        );
    }
    out.push_str("</div>");
    out
}
fn source_form(mode: usize, sel: usize, options: Option<&crate::cache::SourceOptions>) -> String {
    let mut value=format!("<dialog open id='source-dialog' class='sheet full'><section class='source-layout'><section class='source-intro'>{}<h1 id='source-heading'>Ouvrir une source</h1><p>Ouvrez une vidéo de votre réseau, une liste M3U ou votre abonnement.</p><div class='eyebrow'>Type de source</div><div class='switch' aria-label='Type de source'>",icon("server"));
    for (i, key) in ["Xtream Codes", "URL vidéo ou M3U", "Vidéo ou M3U"]
        .iter()
        .enumerate()
    {
        let _ = write!(
            value,
            "<button type='button' aria-pressed='{}' class='{}'>{key}</button>",
            mode == i,
            if i == mode && sel == 0 && options.is_none() {
                "tv-focus"
            } else {
                ""
            }
        );
    }
    value.push_str("</div><small>Les identifiants restent sur cet appareil, dans le stockage choisi pour chaque source.</small></section><form id='source-form' class='glass'>");
    value.push_str(match mode{
    0=>"<fieldset data-panel='xtream'><label>Serveur</label><input placeholder='https://serveur.exemple:port'><small>Adresse complète, avec le port si nécessaire. Sans protocole : HTTPS.</small><label>Identifiant</label><input placeholder='Votre identifiant'><label>Mot de passe</label><div class='inline'><input type='password' placeholder='Votre mot de passe'><button aria-label='Afficher le mot de passe'>{eye}</button></div></fieldset>",
    1=>"<fieldset data-panel='url'><label>URL vidéo ou M3U</label><input placeholder='https://serveur.exemple/liste.m3u'></fieldset>",
    _=>"<fieldset data-panel='file'><label>Vidéo ou M3U</label><input type='file' aria-label='Choisir un fichier'></fieldset>",
 });
    value.push_str("<div class='source-actions'>");
    value = value.replace("{eye}", &icon("eye"));
    for (n, title, key, sign) in [
        (1, "Vérifier et ajouter", "confirm", "check"),
        (2, "Annuler", "cancel", "close"),
    ] {
        let focus = if options.is_none() && sel == n {
            "tv-focus"
        } else {
            ""
        };
        let _=write!(value,"<span class='captioned-key'><button class='action-{key} sign-key {focus}' type='button' aria-label='{title}'>{}</button><label class='key-caption'>{title}</label></span>",icon(sign));
    }
    let focus = if options.is_none() && sel == 3 {
        "tv-focus"
    } else {
        ""
    };
    let _ = write!(
        value,
        "</div><details id='source-options' {}><summary class='{focus}'>Options</summary>",
        if options.is_some() { "open" } else { "" }
    );
    if let Some(o) = options {
        let focus = |i| if sel == i { "tv-focus" } else { "" };
        let _=write!(value,"<label>Nom de la source (facultatif)</label><input class='{}' placeholder='Ex. Mon abonnement' value='{}'>",focus(0),escape(&o.name));
        if mode == 0 {
            let _=write!(value,"<label>Format TV</label><select class='{}'><option>HLS (.m3u8) — recommandé</option><option {}>MPEG-TS (.ts)</option></select>",focus(1),if o.mpeg{"selected"}else{""});
        }
        let _=write!(value,"<label class='{}'><input id='remember-source' type='checkbox' {}> Mémoriser la source sur cet appareil</label>",focus(if mode==0{2}else{1}),if o.volatile{""}else{"checked"});
    }
    value.push_str("</details></form></section></dialog>");
    value
}
fn settings(title: &str, subtitle: &str, rows: &[&str], selected: usize, hint: &str) -> String {
    let mut panel=format!("<section class='workbench settings'><aside class='sidebar glass'><div class='side-title'><div class='screen-navigation'><button class='sign-key'>{}</button><button class='sign-key'>{}</button></div>{}<h2 class='eyebrow'>Réglages</h2></div>",icon("back"),icon("home"),icon("gear").replace("class='symbol'","class='symbol settings-symbol'"));
    for (n, row) in rows.iter().enumerate() {
        let _ = write!(
            panel,
            "<button class='{}'>{}{}</button>",
            if selected == n { "selected" } else { "" },
            icon(["server", "image", "audio", "person", "star", "gear"][n % PAGE]),
            escape(row)
        );
    }
    let _=write!(panel,"<small class='version'>{}</small></aside><section class='tv-choices glass'><h1>{}</h1><p class='eyebrow'>{}</p>{}<small>{}</small></section></section>",crate::PRODUCT_VERSION,escape(title),escape(subtitle),buttons(rows,selected),escape(hint));
    panel
}
#[cfg(test)]
#[path = "../tests/unit/scene.rs"]
mod tests;

impl UI<'_> {
    fn programme_guide(
        &self,
        channel: &Item,
        now: i64,
        label: fn(i64) -> (String, String),
    ) -> String {
        let b = self.browser;
        let Some(item) = b.current() else {
            return self.catalog();
        };
        let Some(&(start, end)) = b.broadcasts.get(b.selected) else {
            return self.catalog();
        };
        let (day, hour) = label(start);
        let title = |it: &Item| {
            escape(
                it.title
                    .split_once("  ·  ")
                    .map_or(it.title.as_str(), |(_, value)| value),
            )
        };
        let guide_label = self.t("Guide TV");
        let mut html=format!("<section class='tv-guide glass'><header><span class='tv-guide-title'>{} {guide_label}</span><strong>{}</strong><span>←　{}　→</span></header><aside><div class='tv-guide-cover'>{}</div><span class='eyebrow'>{hour} – {}　·　{} min</span><h2>{}</h2><p>{}</p>",icon("guide"),self.title(channel),escape(&day),self.cover(channel,true,""),label(end).1,end.saturating_sub(start).max(0)/60,title(item),escape(&item.description));
        let action = if item.url.is_empty() && end <= now {
            "Replay indisponible"
        } else if item.url.is_empty() {
            "Programme à venir"
        } else if item.kind == Kind::Live {
            "OK　Regarder le direct"
        } else {
            "OK　Voir le replay"
        };
        let action = self.t(action);
        let _ = write!(
            html,
            "<strong>{action}</strong></aside><div class='tv-guide-list'>"
        );
        let from = b
            .selected
            .saturating_sub(4)
            .min(b.matches.len().saturating_sub(9));
        for (index, &(a, z)) in b.broadcasts.iter().enumerate().skip(from).take(9) {
            let ep = &b.catalog.items[index];
            let (d, time) = label(a);
            let mode = if a <= now && z > now {
                "Direct"
            } else if ep.url.is_empty() && z <= now {
                "Terminé"
            } else if ep.url.is_empty() {
                "À venir"
            } else {
                "Replay"
            };
            let mode = self.t(mode);
            let focus = if index == b.selected { "tv-focus" } else { "" };
            let _=write!(html,"<button class='{focus}' aria-current='{}'><small>{}<br>{time} – {}</small><strong>{}</strong><span class='badge'>{mode}</span>",index==b.selected,escape(&d),label(z).1,title(ep));
            if a <= now && z > now {
                let _ = write!(
                    html,
                    "<progress value='{}' max='{}'></progress>",
                    now.saturating_sub(a),
                    z.saturating_sub(a)
                );
            }
            html.push_str("</button>");
        }
        html.push_str(if crate::locale::english(self.member.settings.language){
            "</div><footer>↑ ↓ Programmes　　 ← → Days　　 <span>●</span> Now　　 Back　Channels</footer></section>"
        }else{"</div><footer>↑ ↓ Émissions　　 ← → Journées　　 <span>●</span> Maintenant　　 Retour　Chaînes</footer></section>"});
        html
    }
}
