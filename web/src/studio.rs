//! The Web Studio shares the original theme catalogue and per-room inheritance.
use super::*;
use serde::{Deserialize, Serialize};
const SCOPES: [(&str, &str, &str, &str); 8] = [
    ("all", "Tous les écrans", "grid", "direct"),
    ("accueil", "Accueil", "home", "favoris-festival"),
    ("direct", "TV", "live", "direct"),
    ("films", "Films", "movie", "cinema"),
    ("series", "Séries", "series", "series"),
    ("recherche", "Recherche", "search", "recherche-1"),
    ("favoris", "Favoris", "star", "favoris-vinyles"),
    ("reglages", "Réglages", "gear", "reglages-3"),
];
const COLORS: [(&str, &str, &str); 8] = [
    ("red", "Rouge", "#ff3338"),
    ("orange", "Orange", "#ff8f1f"),
    ("yellow", "Jaune", "#ffd633"),
    ("green", "Vert", "#40e06b"),
    ("blue", "Bleu", "#5ca8ff"),
    ("violet", "Violet", "#b885ff"),
    ("pink", "Rose", "#ff75b8"),
    ("white", "Blanc", "#ffffff"),
];
const WALLS: [(&str, &str); 26] = [
    ("direct", "Salon néon 90"),
    ("tv-2", "Loft panoramique"),
    ("tv-3", "Régie de diffusion"),
    ("cinema", "Grande salle"),
    ("films-2", "Drive-in au crépuscule"),
    ("series", "Coin binge-watching"),
    ("series-3", "Bibliothèque des séries"),
    ("recherche-1", "Observatoire"),
    ("recherche-2", "Archives infinies"),
    ("recherche-3", "Phare dans la nuit"),
    ("reglages-1", "Cabine de projection"),
    ("reglages-2", "Salle des machines"),
    ("reglages-3", "Studio aux boutons"),
    ("direct-stade", "Soir de match à Marseille"),
    ("direct-regie", "Car de régie"),
    ("direct-studio", "En studio"),
    ("films-nocturne", "Tokyo sous la pluie"),
    ("series-enquete", "Le bureau de l’enquêteur"),
    ("series-cosmos", "Escale orbitale"),
    ("favoris-vinyles", "Bandes originales"),
    ("favoris-festival", "Palmarès"),
    ("favoris-bibliotheque", "Bibliothèque du cinéphile"),
    ("reglages-patch", "Console analogique"),
    ("store-1", "Boutique néon"),
    ("store-2", "Galerie de verre"),
    ("store-3", "Comptoir Art déco"),
];
pub fn selection(color: &str) -> &'static str {
    COLORS
        .iter()
        .find(|c| c.2.eq_ignore_ascii_case(color))
        .map_or("red", |c| c.0)
}
fn named(rows: &[(&str, &str)], key: &str) -> bool {
    rows.iter().any(|r| r.0 == key)
}
fn original(scope: &str) -> &'static str {
    SCOPES
        .iter()
        .find(|r| r.0 == scope)
        .map_or("direct", |r| r.3)
}
fn drawn(theme: &str) -> bool {
    matches!(
        theme,
        "neon90" | "nightGlass" | "artDeco" | "amber" | "ceramic"
    )
}
#[derive(Default, Serialize, Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Scope {
    pub theme: String,
    art: String,
    album: Vec<String>,
    seconds: u32,
    shuffle: bool,
    cut: bool,
}
impl Scope {
    fn period(&self) -> u32 {
        match self.seconds {
            15 | 30 | 60 | 300 | 900 => self.seconds,
            _ => 60,
        }
    }
    fn next(&self, index: usize, sample: f64) -> usize {
        let n = self.album.len();
        if n < 2 {
            return 0;
        }
        let shift = if self.shuffle {
            (sample * (n - 1) as f64) as usize
        } else {
            0
        };
        (index + 1 + shift.min(n - 2)) % n
    }
}
impl Appearance {
    fn picked<'a>(&'a self, room: &str, theme: bool) -> &'a str {
        if room == "all" {
            if theme {
                &self.theme
            } else {
                &self.backdrop
            }
        } else {
            self.screens
                .get(room)
                .map(|p| {
                    if theme {
                        p.theme.as_str()
                    } else {
                        p.art.as_str()
                    }
                })
                .filter(|s| !s.is_empty())
                .unwrap_or("follow")
        }
    }
    fn effective<'a>(&'a self, room: &str, theme: bool) -> &'a str {
        match self.picked(room, theme) {
            "follow" => self.picked("all", theme),
            s => s,
        }
    }
    fn slideshow(&self, room: &str) -> Option<&Scope> {
        match self.picked(room, false) {
            "slides" => self.screens.get(room),
            "follow" if self.backdrop == "slides" => self.screens.get("all"),
            _ => None,
        }
    }
    fn picture<'a>(&'a self, room: &str, index: usize) -> &'a str {
        let art = self.effective(room, false);
        if named(&WALLS, art) || art == "none" {
            return art;
        }
        self.slideshow(room)
            .and_then(|p| p.album.get(index))
            .filter(|n| named(&WALLS, n))
            .map_or(original(room), String::as_str)
    }
    fn choose(&mut self, room: &str, theme: bool, key: &str) {
        if theme {
            if room == "all" {
                self.theme = key.into();
            } else {
                self.screens.entry(room.into()).or_default().theme = if key == "follow" {
                    String::new()
                } else {
                    key.into()
                }
            }
            return;
        }
        let was_slides = self.picked(room, false) == "slides";
        let initial = self.picture(room, 0).to_owned();
        let data = self.screens.entry(room.into()).or_default();
        if was_slides && named(&WALLS, key) {
            if data.album.iter().any(|s| s == key) {
                data.album.retain(|s| s != key)
            } else {
                data.album.push(key.into())
            }
            return;
        }
        if key == "slides" && data.album.is_empty() {
            data.album.push(if initial == "none" {
                original(room).into()
            } else {
                initial
            });
        }
        if room == "all" {
            self.backdrop = key.into()
        } else {
            data.art = if key == "follow" {
                String::new()
            } else {
                key.into()
            }
        }
    }
}
fn apply_theme(theme: &str) {
    let body = doc().body().unwrap();
    attr(&body, "data-theme", theme);
    attr(&body, "data-skin", theme);
    toggle_class(&body, "drawn-pack", drawn(theme))
}
fn image_data(id: &str, tv: bool) -> Option<String> {
    if !named(&WALLS, id) {
        return None;
    }
    let get = |kind: &str| {
        doc()
            .get_element_by_id(&format!("{kind}-{id}"))
            .and_then(|el| el.get_attribute("content"))
    };
    if tv {
        get("walls-tv").or_else(|| get("walls"))
    } else {
        get("walls")
    }
}
fn image_css(el: &HtmlElement, key: &str) -> String {
    window()
        .get_computed_style(el)
        .ok()
        .flatten()
        .and_then(|s| s.get_property_value(key).ok())
        .unwrap_or_default()
}
fn icon_button(parent: &Element, id: &str, label: &str, glyph: &str) -> HtmlElement {
    let b = button(parent, id, "");
    icon(&b, glyph);
    let _ = b.append_child(&doc().create_text_node(&tr(label)));
    b
}
fn preview(parent: &HtmlElement, theme: &str) {
    let strip = styled(parent, "span", "theme-preview", "");
    attr(&strip, "data-theme", theme);
    attr(&strip, "aria-hidden", "true");
    if drawn(theme) {
        let _ = strip
            .style()
            .set_property("background-image", "var(--pack-plate)");
    }
    for (room, _, glyph, _) in &SCOPES[2..6] {
        if drawn(theme) {
            let picture = append(&strip, "img", "");
            attr(&picture, "alt", "");
            let css = image_css(&strip, &format!("--pack-{room}"));
            let url = css
                .trim()
                .trim_start_matches("url(")
                .trim_end_matches(')')
                .trim_matches('"');
            if url.starts_with("data:image/") {
                attr(&picture, "src", url)
            }
        } else {
            let tile = styled(&strip, "span", "dock-tile", "");
            attr(&tile, "data-room", room);
            icon(&tile, glyph);
        }
    }
}
fn active(name: &str) -> String {
    element("studio").get_attribute(name).unwrap_or_default()
}
fn studio_scope() -> String {
    active("data-scope")
}
fn is_theme() -> bool {
    active("data-shelf") == "theme"
}
fn focus(id: &str) {
    if let Some(el) = doc().get_element_by_id(id) {
        let _ = el.unchecked_into::<HtmlElement>().focus();
    }
}
impl App {
    pub fn apply_room(&self, body: &HtmlElement, pref: &Appearance, room: &str) {
        let key = pref.effective(room, false);
        apply_theme(pref.effective(room, true));
        toggle_class(
            &element("wall"),
            "title-wall",
            matches!(self.mode.as_str(), "films" | "series") && key == "default",
        );
        attr(
            body,
            "data-space",
            if key == "none" { "plain" } else { room },
        );
        if matches!(key, "default" | "none") {
            let _ = body.style().remove_property("--wall-image");
            ink::reload();
        } else {
            let index = self
                .slide
                .as_ref()
                .filter(|v| v.0 == room)
                .map_or(0, |v| v.1);
            let name = pref.picture(room, index);
            set_picture(body, pref, name)
        }
    }
    pub fn slide_tick(&mut self) {
        if doc().hidden() || self.decoder.is_some() || shown("studio") {
            return;
        }
        let Some(p) = self.family.options.get(&self.me().id) else {
            return;
        };
        if p.screens.is_empty() {
            return;
        }
        let body = doc().body().unwrap();
        let room = body.get_attribute("data-space").unwrap_or_default();
        let Some(album) = p
            .slideshow(&room)
            .filter(|s| s.album.len() > 1 && device::name(p) != "fluid")
        else {
            self.slide = None;
            return;
        };
        let stamp = now();
        let period = i64::from(album.period()) * 1000;
        let Some((_, index, next)) = self.slide.as_mut().filter(|v| v.0 == room) else {
            self.slide = Some((room, 0, stamp + period));
            return;
        };
        if *next > stamp {
            return;
        }
        *next = stamp + period;
        *index = album.next(*index, js_sys::Math::random());
        set_picture(&body, p, p.picture(&room, *index));
        if !album.cut
            && !self.me().preferences.reduce_motion
            && body.get_attribute("data-motion").as_deref() == Some("on")
        {
            let wall = element("wall");
            let _ = wall.style().set_property("animation", "none");
            let _ = wall.offset_width();
            let _ = wall
                .style()
                .set_property("animation", "wall-fade 550ms ease-in-out");
        }
    }
    pub fn appearance_controls(&self, root: &HtmlElement, p: &Appearance) {
        let language = styled(root, "label", "setting-row", &tr("Langue de l’interface"));
        with_id(&language, "select", "opt-lang", "");
        choices(
            "opt-lang",
            &[
                ("system", "Langue de l’appareil"),
                ("en", "English"),
                ("fr", "Français"),
            ],
            &p.lang,
        );
        append(root, "h2", &tr("Studio d’apparence"));
        for (k, name, sign) in [("art", "Fonds", "eye"), ("theme", "Thème", "grid")] {
            icon_button(root, &format!("studio-{k}"), name, sign).set_class_name("source-row")
        }
        let row = styled(root, "section", "prefs-card", "");
        let desc = tr("Couleur de la sélection");
        append(&row, "h2", &desc);
        append(&row,"p",&tr("Le cadre de la chaîne, de la jaquette ou du bouton sélectionnés, sur tous les écrans."));
        append(&row, "hr", "");
        let colours = styled(&row, "fieldset", "prefs-choice selection-colors", "");
        attr(&colours, "aria-label", &desc);
        for (key, value, hex) in COLORS {
            let node = button(&colours, &format!("select-{key}"), "");
            let swatch = styled(&node, "span", "selection-swatch", "");
            let _ = swatch.style().set_property("--selection", hex);
            let label = append(&node, "span", &tr(value));
            let _ = label.append_child(&doc().create_text_node(" "));
            toggle_class(&icon(&label, "check"), "check", true);
            attr(&node, "aria-label", &format!("{} · {}", desc, tr(value)));
            attr(
                &node,
                "aria-pressed",
                if selection(&p.selection) == key {
                    "true"
                } else {
                    "false"
                },
            );
        }
    }
    fn open_studio(&self, which: &str) {
        let page = element("studio");
        page.set_text_content(None);
        attr(&page, "aria-label", &tr("Studio d’apparence"));
        attr(&page, "data-scope", "all");
        attr(&page, "data-shelf", which);
        let tabs = styled(&page, "nav", "studio-tabs", "");
        append(&tabs, "strong", &tr("Studio"));
        icon_button(&tabs, "shelf-art", "Fonds", "eye");
        icon_button(&tabs, "shelf-theme", "Thème", "grid");
        let spaces = styled(&page, "nav", "studio-scopes", "");
        for (k, name, sign, _) in SCOPES {
            icon_button(&spaces, &format!("scope-{k}"), name, sign);
        }
        with_id(&page, "h2", "studio-title", "");
        with_id(&page, "div", "studio-choices", "").set_class_name("studio-choices");
        with_id(&page, "section", "studio-slides", "").set_class_name("studio-slides");
        let foot = styled(&page, "div", "studio-actions", "");
        toggle_class(
            &sign(&foot, "studio-done", "check", "Terminé"),
            "action-confirm",
            true,
        );
        self.draw_studio();
        popup("studio");
        if let Ok(Some(active)) = page.query_selector(".studio-choices [aria-pressed=true]") {
            focus(&active.id())
        }
    }
    fn draw_studio(&self) {
        let room = studio_scope();
        let theme = is_theme();
        let page = element("studio");
        let p = self.pref();
        let selection = p.picked(&room, theme);
        let picture = p.picture(&room, 0);
        let shade = image_data(picture, p.remote || device::tv()).map_or_else(
            || "none".into(),
            |data| format!("linear-gradient(0deg,#090a0deb,#090a0d66),url({data})"),
        );
        let _ = page.style().set_property("background-image", &shade);
        apply_theme(p.effective(&room, true));
        pressed("shelf-theme", theme);
        pressed("shelf-art", !theme);
        for (k, title, _, _) in SCOPES {
            pressed(&format!("scope-{k}"), k == room);
            if k == room {
                text("studio-title", title)
            }
        }
        let content = element("studio-choices");
        content.set_text_content(None);
        attr(&content, "data-shelf", if theme { "theme" } else { "art" });
        let mut rows = vec![];
        if room != "all" {
            rows.push(("follow", "Comme tous les écrans"))
        }
        if theme {
            rows.extend(SKINS)
        } else {
            rows.extend([
                ("default", "Automatique"),
                ("none", "Aucun"),
                ("slides", "Diaporama"),
            ]);
            rows.extend(WALLS)
        }
        let slides = !theme && selection == "slides";
        let album = p.screens.get(&room).cloned().unwrap_or_default();
        for (key, name) in rows {
            let row = button(&content, &format!("pick-{key}"), "");
            attr(&row, "data-choice", key);
            let current = if slides && named(&WALLS, key) {
                album.album.iter().any(|e| e == key)
            } else {
                key == selection
            };
            attr(&row, "aria-pressed", if current { "true" } else { "false" });
            if theme {
                preview(&row, if key == "follow" { &p.theme } else { key })
            } else if named(&WALLS, key) {
                let img = append(&row, "img", "");
                attr(&img, "alt", "");
                let data = image_css(&page, &format!("--wall-{key}"));
                let url = data
                    .trim()
                    .trim_start_matches("url(")
                    .trim_end_matches(')')
                    .trim_matches('"');
                if url.starts_with("data:image/") {
                    attr(&img, "src", url)
                }
            } else {
                icon(
                    &row,
                    match key {
                        "follow" => "layout",
                        "none" => "close",
                        "slides" => "movie",
                        _ => "grid",
                    },
                );
            }
            let _ = row.append_child(&doc().create_text_node(&tr(name)));
        }
        let controls = element("studio-slides");
        controls.set_text_content(None);
        controls.set_hidden(!slides);
        if slides {
            append(&controls, "h3", &tr("Diaporama"));
            let select = |id: &str, name: &str, items: &[(&str, &str)], value: &str| {
                let label = styled(&controls, "label", "setting-row", &tr(name));
                let input = with_id(&label, "select", id, "");
                attr(&input, "aria-label", &tr(name));
                choices(id, items, value);
            };
            select(
                "slide-time",
                "Intervalle",
                &[
                    ("15", "15 s"),
                    ("30", "30 s"),
                    ("60", "1 min"),
                    ("300", "5 min"),
                    ("900", "15 min"),
                ],
                &album.period().to_string(),
            );
            select(
                "slide-order",
                "Ordre",
                &[("listed", "Dans l’ordre"), ("shuffle", "Au hasard")],
                if album.shuffle { "shuffle" } else { "listed" },
            );
            select(
                "slide-transition",
                "Transition",
                &[("fade", "Fondu"), ("cut", "Direct")],
                if album.cut { "cut" } else { "fade" },
            );
        }
    }
    pub fn close_studio(&self) {
        shut("studio");
        element("studio").set_text_content(None);
        let _ = element("studio")
            .style()
            .remove_property("background-image");
        self.wall();
    }
    pub fn studio_action(&mut self, id: &str) -> bool {
        if let Some(name) = id.strip_prefix("select-") {
            if let Some(c) = COLORS.iter().find(|c| c.0 == name) {
                self.family.options().selection = c.2.into();
                self.save();
                self.apply_style();
                for (choice, _, _) in COLORS {
                    pressed(&format!("select-{choice}"), choice == name)
                }
                return true;
            }
        }
        if matches!(id, "studio-art" | "studio-theme") {
            self.open_studio(&id[7..]);
            return true;
        }
        if !shown("studio") {
            return false;
        }
        let page = element("studio");
        if id == "studio-done" {
            self.close_studio();
            return true;
        }
        if let Some(scope) = id
            .strip_prefix("scope-")
            .filter(|s| SCOPES.iter().any(|c| c.0 == *s))
        {
            attr(&page, "data-scope", scope)
        } else if matches!(id, "shelf-art" | "shelf-theme") {
            attr(&page, "data-shelf", &id[6..]);
        } else if let Some(key) = id.strip_prefix("pick-") {
            if !named(&SKINS, key)
                && !named(&WALLS, key)
                && !matches!(key, "default" | "none" | "slides" | "follow")
            {
                return false;
            }
            self.family
                .options()
                .choose(&studio_scope(), is_theme(), key);
            self.slide = None;
            self.save();
        } else {
            return false;
        }
        self.draw_studio();
        focus(id);
        true
    }
    pub fn slide_change(&mut self, id: &str) -> bool {
        if !id.starts_with("slide-") || !shown("studio") {
            return false;
        }
        let s = val(id);
        let p = self
            .family
            .options()
            .screens
            .entry(studio_scope())
            .or_default();
        match id {
            "slide-time" => p.seconds = s.parse().unwrap_or(60),
            "slide-order" => p.shuffle = s == "shuffle",
            "slide-transition" => p.cut = s == "cut",
            _ => return false,
        }
        self.slide = None;
        self.save();
        true
    }
    pub fn studio_focus(&self, target: Option<Element>) {
        if !is_theme() {
            return;
        }
        let p = self.pref();
        let key = target.and_then(|el| el.get_attribute("data-choice"));
        apply_theme(match key.as_deref() {
            Some("follow") => &p.theme,
            Some(k) if named(&SKINS, k) => k,
            _ => p.effective(&studio_scope(), true),
        });
    }
    pub fn studio_key(&self, key: &str) -> bool {
        if key == "Escape" || key == "BrowserBack" {
            self.close_studio();
            return true;
        }
        if !key.starts_with("Arrow") {
            return false;
        }
        let Some(active) = doc().active_element() else {
            return false;
        };
        let grid = element("studio-choices");
        let cells = grid.children();
        let n = cells.length() as usize;
        let go = |i: usize| {
            if let Some(row) = cells.item(i as u32) {
                focus(&row.id())
            }
        };
        if active.id() == "studio-done" && key == "ArrowUp" {
            if let Some(target) = grid
                .query_selector("[data-return]")
                .ok()
                .flatten()
                .or_else(|| grid.query_selector("[aria-pressed=true]").ok().flatten())
            {
                focus(&target.id())
            }
            return true;
        }
        if !active.has_attribute("data-choice") {
            return false;
        }
        let Some(at) = (0..n).find(|i| {
            cells
                .item(*i as u32)
                .is_some_and(|el| el.id() == active.id())
        }) else {
            return false;
        };
        let cols = image_css(&grid, "grid-template-columns")
            .split_whitespace()
            .count()
            .max(1);
        let last = grid.get_attribute("data-last").and_then(|v| v.parse().ok());
        let wanted = if last == Some(at) {
            grid.get_attribute("data-column")
                .and_then(|s| s.parse().ok())
                .unwrap_or(at % cols)
        } else {
            at % cols
        };
        let _ = grid.remove_attribute("data-last");
        let to = match key {
            "ArrowLeft" if !at.is_multiple_of(cols) => at - 1,
            "ArrowRight" if at % cols + 1 < cols && at + 1 < n => at + 1,
            "ArrowUp" if at < cols => {
                focus(&format!("scope-{}", studio_scope()));
                return true;
            }
            "ArrowDown" if (at / cols + 1) * cols >= n => {
                if let Ok(Some(prev)) = grid.query_selector("[data-return]") {
                    let _ = prev.remove_attribute("data-return");
                }
                attr(&active, "data-return", "true");
                focus(if element("studio-slides").hidden() {
                    "studio-done"
                } else {
                    "slide-time"
                });
                return true;
            }
            "ArrowUp" | "ArrowDown" => {
                let row = if key == "ArrowUp" {
                    at / cols - 1
                } else {
                    at / cols + 1
                };
                let k = (row * cols + wanted).min(n - 1);
                attr(&grid, "data-column", &wanted.to_string());
                attr(&grid, "data-last", &k.to_string());
                k
            }
            _ => at,
        };
        go(to);
        true
    }
}
fn set_picture(body: &HtmlElement, p: &Appearance, name: &str) {
    if !named(&WALLS, name) {
        return;
    }
    let url = if device::name(p) == "fluid" {
        None
    } else {
        image_data(name, p.remote || device::tv())
    };
    let value = url.map_or_else(|| format!("var(--wall-{name})"), |s| format!("url({s})"));
    let _ = body.style().set_property("--wall-image", &value);
    ink::reload();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stored_unsupported_themes_fall_back_without_forgetting_profile() {
        let mut f = Family::default();
        let p = f.options();
        p.theme = ["liquid", "Glass"].concat();
        p.zoom = "strong".into();
        p.choose("series", true, "nightGlass");
        p.choose("direct", true, "staleVariant");
        p.choose("films", false, "films-nocturne");
        assert!(p.restore_web_theme());
        assert!(!p.restore_web_theme());
        assert_eq!(p.theme, "glass");
        assert_eq!(p.effective("series", true), "nightGlass");
        assert_eq!(p.effective("direct", true), "glass");
        assert_eq!(p.picture("films", 0), "films-nocturne");
        assert_eq!(p.zoom, "strong");
        assert_eq!(SKINS.len(), 20);
        assert!(f.valid())
    }
    #[test]
    fn studio_rooms_inherit_independently_and_roundtrip() {
        let mut p = Appearance::default();
        p.choose("films", true, "amber");
        p.choose("all", true, "neon90");
        p.choose("films", false, "cinema");
        p.choose("all", false, "none");
        assert_eq!(p.effective("films", true), "amber");
        assert_eq!(p.effective("direct", true), "neon90");
        assert_eq!(p.picture("films", 0), "cinema");
        assert_eq!(p.picture("series", 0), "none");
        p.choose("films", true, "follow");
        p.choose("series", false, "default");
        let p: Appearance = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(p.effective("films", true), "neon90");
        assert_eq!(p.picture("series", 0), "series");
    }
    #[test]
    fn slides_cycle_without_repeating_the_current_picture() {
        let mut p = Appearance::default();
        p.choose("all", false, "slides");
        p.choose("all", false, "tv-2");
        p.choose("all", false, "tv-3");
        assert_eq!(p.picture("films", 1), "tv-2");
        let data = p.screens.get_mut("all").unwrap();
        assert_eq!(data.period(), 60);
        assert_eq!(data.next(2, 0.99), 0);
        data.shuffle = true;
        for i in 0..3 {
            for sample in [0., 0.4, 0.5, 0.999] {
                assert_ne!(data.next(i, sample), i)
            }
        }
        p.choose("films", false, "none");
        assert_eq!(p.picture("films", 0), "none");
        p.choose("all", false, "tv-2");
        assert_eq!(p.picture("direct", 1), "tv-3");
    }
    #[test]
    fn clear_and_rebind_are_local_to_the_active_remote() {
        let mut p = Appearance::default();
        remote::clear_key(&mut p, "films");
        assert_eq!(remote::effective(&p, "films"), "");
        assert!(remote::assign(&mut p, "films", "Letter:y"));
        assert_eq!(remote::effective(&p, "films"), "Letter:y");
        p.device = "multimedia".into();
        assert_eq!(remote::effective(&p, "films"), "");
    }
}
