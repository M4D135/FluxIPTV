use dock_core::{parse_m3u, Catalog, Kind, Source};
use std::cell::RefCell;
use std::collections::BTreeSet;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{
    Document, Element, Event, HtmlElement, HtmlInputElement, HtmlVideoElement, KeyboardEvent,
    RequestCredentials, RequestInit, Response, Window,
};

const PAGE: usize = 35;
const LIMIT: usize = 48 * 1024 * 1024;
const FAVOURITES: &str = "dock.web.favorites.v1";
const MODES: [&str; 5] = ["all", "live", "films", "series", "stars"];

fn window() -> Window {
    web_sys::window().unwrap()
}
fn doc() -> Document {
    window().document().unwrap()
}
fn element(id: &str) -> HtmlElement {
    doc().get_element_by_id(id).unwrap().unchecked_into()
}
fn input(id: &str) -> HtmlInputElement {
    element(id).unchecked_into()
}
fn video() -> HtmlVideoElement {
    element("video").unchecked_into()
}
fn text(id: &str, value: &str) {
    element(id).set_text_content(Some(value))
}
fn play(player: HtmlVideoElement) {
    let source = player.src();
    let Ok(started) = player.play() else {
        text("status", "Lecture refusée par le navigateur.");
        return;
    };
    spawn_local(async move {
        if JsFuture::from(started).await.is_err() && player.src() == source && !player.hidden() {
            text("status","Lecture interrompue. Vérifiez le format du flux et les autorisations du navigateur.");
        }
    });
}

fn listen(target: &web_sys::EventTarget, name: &str, callback: impl Fn(Event) + 'static) {
    let callback = Closure::<dyn Fn(Event)>::new(callback);
    target
        .add_event_listener_with_callback(name, callback.as_ref().unchecked_ref())
        .unwrap();
    callback.forget();
}
fn storage() -> Option<web_sys::Storage> {
    window().local_storage().ok().flatten()
}

#[derive(Default)]
struct App {
    list: Catalog,
    matches: Vec<usize>,
    mode: usize,
    page: usize,
    playing: Option<usize>,
    favourites: BTreeSet<String>,
    generation: u32,
}

thread_local! { static APP:RefCell<App>=RefCell::new(App::default()); }
fn update(f: impl FnOnce(&mut App)) {
    APP.with_borrow_mut(f)
}

fn append(parent: &Element, tag: &str, value: &str) -> Element {
    let child = doc().create_element(tag).unwrap();
    child.set_text_content(Some(value));
    parent.append_child(&child).unwrap();
    child
}

impl App {
    fn filter(&mut self) {
        let kind = match self.mode {
            1 => Some(Kind::Live),
            2 => Some(Kind::Movie),
            3 => Some(Kind::Series),
            _ => None,
        };
        self.matches = self.list.search(&input("search").value(), kind, None);
        if self.mode == 4 {
            self.matches
                .retain(|i| self.favourites.contains(&self.list.items[*i].id));
        }
        self.page = 0;
        self.render();
    }

    fn render(&self) {
        for (i, key) in MODES.iter().enumerate() {
            element(key).set_class_name(if i == self.mode { "active" } else { "" });
            let _ = element(key).set_attribute(
                "aria-pressed",
                if i == self.mode { "true" } else { "false" },
            );
        }
        let list = element("list");
        list.set_text_content(None);
        let count = self.matches.len();
        if count == 0 {
            let message = if self.list.items.is_empty() {
                "Ouvrez une liste M3U pour voir son contenu."
            } else if self.mode == 4 {
                "Aucun favori dans cette sélection."
            } else {
                "Aucun résultat."
            };
            append(&list, "p", message);
        }
        for (n, &i) in self
            .matches
            .iter()
            .enumerate()
            .skip(self.page * PAGE)
            .take(PAGE)
        {
            let item = &self.list.items[i];
            let row = append(&list, "button", "");
            row.set_id(&format!("row-{i}"));
            if self.playing == Some(i) {
                row.set_class_name("chosen");
            }
            append(
                &row,
                "b",
                &if self.favourites.contains(&item.id) {
                    "★".to_owned()
                } else {
                    (n + 1).to_string()
                },
            );
            let body = append(&row, "span", "");
            append(&body, "strong", &item.title);
            append(&body, "small", &item.group);
        }
        let pages = count.div_ceil(PAGE);
        text(
            "count",
            &if pages == 0 {
                "0 titre".into()
            } else {
                format!("{count} titres · Page {} / {pages}", self.page + 1)
            },
        );
        element("previous").set_hidden(self.page == 0);
        element("next").set_hidden(self.page + 1 >= pages);
        let selected = self.playing.is_some();
        for id in ["video", "star", "pause", "fullscreen", "stop"] {
            element(id).set_hidden(!selected);
        }
        element("bars").set_hidden(selected);
        if let Some(i) = self.playing {
            let item = &self.list.items[i];
            text(
                "star",
                if self.favourites.contains(&item.id) {
                    "★ Retirer"
                } else {
                    "☆ Favori"
                },
            );
            text("title", &item.title);
            text(
                "detail",
                if item.description.is_empty() {
                    &item.group
                } else {
                    &item.description
                },
            );
        } else {
            text("title", "Mire de contrôle");
            text("detail", "Sélectionnez un titre pour démarrer la lecture.");
        }
    }

    fn stop(&mut self) {
        let player = video();
        let _ = player.pause();
        let _ = player.remove_attribute("src");
        player.load();
        self.playing = None;
    }
    fn focus_row(&self) {
        if let Some(i) = self.matches.get(self.page * PAGE) {
            let _ = element(&format!("row-{i}")).focus();
        }
    }
    fn turn(&mut self, next: bool) {
        if next && self.page + 1 < self.matches.len().div_ceil(PAGE) {
            self.page += 1;
        } else if !next && self.page > 0 {
            self.page -= 1;
        }
        self.render();
        self.focus_row();
    }
    fn click(&mut self, id: &str) {
        if let Some(mode) = MODES.iter().position(|k| *k == id) {
            self.mode = mode;
            self.filter();
            return;
        }
        match id {
            "previous" => self.turn(false),
            "next" => self.turn(true),
            "clear" => {
                input("search").set_value("");
                self.filter();
                let _ = element("search").focus();
            }
            "stop" => {
                self.stop();
                self.render();
                self.focus_row();
                text("status", "Lecture arrêtée.");
            }
            "fullscreen" => {
                let _ = video().request_fullscreen();
            }
            "pause" => {
                let player = video();
                if player.paused() {
                    play(player);
                } else {
                    let _ = player.pause();
                }
            }
            "star" => {
                if let Some(i) = self.playing {
                    let key = &self.list.items[i].id;
                    if !self.favourites.remove(key) {
                        self.favourites.insert(key.clone());
                    }
                    let saved = self
                        .favourites
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(",");
                    if !storage().is_some_and(|s| s.set_item(FAVOURITES, &saved).is_ok()) {
                        text(
                            "status",
                            "Favoris disponibles pour cette session seulement.",
                        );
                    }
                    if self.mode == 4 {
                        self.filter();
                    } else {
                        self.render();
                    }
                }
            }
            _ => {
                if let Some(i) = id
                    .strip_prefix("row-")
                    .and_then(|v| v.parse::<usize>().ok())
                    .filter(|i| *i < self.list.items.len())
                {
                    self.playing = Some(i);
                    self.render();
                    let _ = element(id).focus();
                    text("status", "Ouverture du flux…");
                    let player = video();
                    player.set_src(&self.list.items[i].url);
                    play(player);
                }
            }
        }
    }
}

async fn read(file: Option<web_sys::File>) -> Result<Catalog, String> {
    let failure = "Liste inaccessible. Vérifiez l’adresse, la connexion et les autorisations CORS.";
    let (body, base) = if let Some(file) = file {
        if file.size() > LIMIT as f64 {
            return Err("Fichier supérieur à 48 Mio.".into());
        }
        (file.text(), String::new())
    } else {
        let raw = input("address").value();
        // Keep get.php links intact, as browser clients can consume the original playlist.
        let address = if raw.trim().to_ascii_lowercase().starts_with("http://")
            || raw.trim().to_ascii_lowercase().starts_with("https://")
        {
            Source::parse(&raw)?;
            raw.trim().to_owned()
        } else if let Source::Playlist(url) = Source::parse(&raw)? {
            url
        } else {
            return Err("Entrez une URL M3U complète.".into());
        };
        if !address.to_ascii_lowercase().starts_with("https://")
            && !address.to_ascii_lowercase().starts_with("http://")
        {
            return Err("Pour un fichier local, utilisez le bouton Ouvrir un fichier.".into());
        }
        let options = RequestInit::new();
        options.set_credentials(RequestCredentials::Omit);
        let response = JsFuture::from(window().fetch_with_str_and_init(&address, &options))
            .await
            .map_err(|_| failure)?
            .unchecked_into::<Response>();
        if !response.ok() || response.status() == 206 {
            return Err(format!(
                "Chargement impossible (HTTP {}).",
                response.status()
            ));
        }
        if response
            .headers()
            .get("content-length")
            .ok()
            .flatten()
            .and_then(|n| n.parse::<usize>().ok())
            .is_some_and(|n| n > LIMIT)
        {
            return Err("Liste supérieure à 48 Mio.".into());
        }
        (response.text().map_err(|_| failure)?, response.url())
    };
    let value = JsFuture::from(body).await.map_err(|_| failure)?;
    let raw = value.as_string().ok_or("Format illisible.")?;
    if raw.len() > LIMIT {
        return Err("Liste supérieure à 48 Mio.".into());
    }
    parse_m3u(&raw, &base)
}

fn load(file: Option<web_sys::File>) {
    let generation = APP.with_borrow_mut(|s| {
        s.generation = s.generation.wrapping_add(1);
        s.generation
    });
    text("status", "Chargement de la liste…");
    spawn_local(async move {
        let result = read(file).await;
        update(|app| {
            if app.generation != generation {
                return;
            }
            match result {
                Err(message) => text("status", &message),
                Ok(catalog) => {
                    app.stop();
                    app.list = catalog;
                    app.mode = 0;
                    input("address").set_value("");
                    input("search").set_value("");
                    app.filter();
                    app.focus_row();
                    text(
                        "status",
                        &format!("{} titres disponibles.", app.list.items.len()),
                    );
                }
            }
        })
    });
}

fn keyboard(event: Event) {
    let key = event.unchecked_into::<KeyboardEvent>();
    if key.ctrl_key() || key.alt_key() || key.meta_key() {
        return;
    }
    let current = doc().active_element().map(|e| e.id()).unwrap_or_default();
    let editing = matches!(current.as_str(), "address" | "search");
    match key.key().as_str() {
        "Escape" => {
            if editing {
                update(|s| s.focus_row())
            } else {
                update(|s| s.click("stop"))
            }
        }
        "Enter" if current == "address" => load(None),
        "Enter" if current == "search" => update(|s| s.focus_row()),
        "ArrowLeft" | "ArrowRight" if editing => return,
        _ if editing && !matches!(key.key().as_str(), "ArrowDown" | "ArrowUp") => return,
        "/" => {
            let _ = element("search").focus();
        }
        "f" | "F" => update(|s| s.click("star")),
        "PageDown" | "PageUp" => update(|s| s.turn(key.key() == "PageDown")),
        "ArrowUp" | "ArrowLeft" | "ArrowDown" | "ArrowRight" if current != "video" => {
            let nodes = doc()
                .query_selector_all("button:not([hidden]),input:not([hidden])")
                .unwrap();
            let ids: Vec<String> = (0..nodes.length())
                .filter_map(|i| nodes.item(i))
                .map(|n| n.unchecked_into::<Element>().id())
                .collect();
            let index = ids.iter().position(|s| *s == current).unwrap_or(0);
            let backward = matches!(key.key().as_str(), "ArrowUp" | "ArrowLeft");
            let next = if current.starts_with("row-")
                && key.key() == "ArrowRight"
                && !element("star").hidden()
            {
                "star"
            } else if current == "star" && key.key() == "ArrowLeft" {
                update(|s| s.focus_row());
                key.prevent_default();
                return;
            } else {
                &ids[if backward {
                    index.saturating_sub(1)
                } else {
                    (index + 1).min(ids.len() - 1)
                }]
            };
            let _ = element(next).focus();
        }
        _ => return,
    }
    key.prevent_default();
}

#[wasm_bindgen(start)]
pub fn start() {
    listen(&doc(), "click", |event| {
        let Some(target) = event
            .target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .and_then(|e| e.closest("button").ok().flatten())
        else {
            return;
        };
        match target.id().as_str() {
            "local" => element("file").click(),
            "open" => load(None),
            id => update(|s| s.click(id)),
        }
    });
    listen(&doc(), "keydown", keyboard);
    listen(&element("file"), "change", |_| {
        if let Some(file) = input("file").files().and_then(|files| files.get(0)) {
            load(Some(file));
            input("file").set_value("");
        }
    });
    listen(&element("search"), "input", |_| update(App::filter));
    listen(&video(), "error", |_| {
        text(
            "status",
            "Flux inaccessible ou format incompatible avec ce navigateur.",
        )
    });
    listen(&video(), "playing", |_| text("status", "Lecture en cours."));
    listen(&video(), "waiting", |_| {
        text("status", "Mise en mémoire tampon…")
    });
    update(|s| {
        if let Some(ids) = storage().and_then(|store| store.get_item(FAVOURITES).ok().flatten()) {
            s.favourites = ids
                .split(',')
                .filter(|id| id.len() == 32 && id.bytes().all(|c| c.is_ascii_hexdigit()))
                .map(str::to_owned)
                .collect();
        }
        s.render();
    });
    text("status", "Lecteur prêt. Ouvrez votre liste pour commencer.");
    let _ = element("local").focus();
    #[cfg(feature = "smoke")]
    spawn_local(smoke_test());
}

#[cfg(feature = "smoke")]
async fn smoke_test() {
    // In-memory file. Test the actual browser File API without requesting any stream.
    let content = js_sys::Array::new();
    content.push(&JsValue::from_str("#EXTM3U\n#EXTINF:-1 group-title='Films',Été\nhttps://media.invalid/movie/u/p/1.mp4\n#EXTINF:-1,<tag>\nhttps://media.invalid/live/u/p/2.ts"));
    let file = web_sys::File::new_with_str_sequence(&content, "catalog.m3u").unwrap();
    let catalog = read(Some(file)).await.unwrap();
    assert_eq!(catalog.items.len(), 2);
    update(|app| {
        app.list = catalog;
        app.favourites.clear();
        app.filter();
    });
    assert!(doc().query_selector("#list tag").unwrap().is_none());
    element("films").click();
    assert_eq!(element("list").child_element_count(), 1);
    element("all").click();
    assert_eq!(element("list").child_element_count(), 2);
    input("search").set_value("ete");
    element("search")
        .dispatch_event(&Event::new("input").unwrap())
        .unwrap();
    update(|app| {
        assert_eq!(app.matches, [0]);
        app.playing = Some(0);
        app.render();
    });
    element("star").click();
    element("clear").click();
    element("stars").click();
    assert_eq!(element("list").child_element_count(), 1);
    element("stop").click();
    assert!(!element("bars").hidden());
    text("status", "Autotest Web réussi.");
}
