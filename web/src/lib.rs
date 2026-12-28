mod broadcast;
mod cards;
mod clips;
mod device;
mod dock;
use dock_core::discovery;
mod facts;
mod online;
// Dock Player browser client. Business logic, DOM, WebCrypto and playback policy run in Rust.
mod events;
mod home;
mod ink;
mod logos;
mod model;
mod navigation;
mod provider;
mod regions;
mod release;
mod remote;
mod render;
mod screen;
mod shelves;
mod sidebar;
mod studio;
mod tv;
mod vault;
use screen::{icon, popup, shown, shut, sign, styled};
mod epg;
mod episodes;
mod library;
mod player;
mod preview;
#[cfg(feature = "smoke")]
mod smoke;
#[cfg(test)]
mod tests;
mod transport;

use dock_core::{Catalog, Guide, Item, Kind, MovieInfo, Programme, Source};
use js_sys::Date;
use model::*;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use vault::{Header, Pin};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;
use web_sys::{
    AbortController, Document, Element, Event, HtmlElement, HtmlInputElement, HtmlSelectElement,
    HtmlVideoElement, KeyboardEvent, Window,
};

const KEY: &str = "dock.rust.web.v2";
const LOCK: &str = "dock.rust.web.lock.v2";
const LAST: &str = "dock.rust.web.source.v2";
const DEMO: &str = "00000000-0000-4000-8000-000000000001";
const EFFECTS: [(&str, &str); 6] = [
    ("normal", "Image originale"),
    ("cinema", "Cinéma"),
    ("vivid", "Couleurs vives"),
    ("sharp", "Netteté"),
    ("soft", "Lumières douces"),
    ("mono", "Noir et blanc"),
];
const FIT: [(&str, &str); 3] = [
    ("fit", "Ajuster"),
    ("fill", "Remplir"),
    ("stretch", "Étirer"),
];

fn window() -> Window {
    web_sys::window().unwrap()
}
fn doc() -> Document {
    window().document().unwrap()
}
fn element(id: &str) -> HtmlElement {
    doc()
        .get_element_by_id(id)
        .unwrap_or_else(|| panic!("missing element {id}"))
        .unchecked_into()
}
fn input(id: &str) -> HtmlInputElement {
    element(id).unchecked_into()
}
fn select(id: &str) -> HtmlSelectElement {
    element(id).unchecked_into()
}
fn val(id: &str) -> String {
    input(id).value()
}
fn set(id: &str, v: &str) {
    input(id).set_value(v)
}
fn checked(id: &str) -> bool {
    input(id).checked()
}
fn attr(node: &Element, key: &str, value: &str) {
    let _ = node.set_attribute(key, value);
}
fn pressed(id: &str, on: bool) {
    attr(
        &element(id),
        "aria-pressed",
        if on { "true" } else { "false" },
    )
}
fn show(id: &str, on: bool) {
    element(id).set_hidden(!on)
}
fn toggle_class(id: &Element, name: &str, on: bool) {
    let _ = id.class_list().toggle_with_force(name, on);
}
fn video() -> HtmlVideoElement {
    element("player").unchecked_into()
}
fn now() -> i64 {
    Date::now() as i64
}
fn local_time(s: i64, day: bool) -> String {
    let d = Date::new(&JsValue::from_f64(s as f64 * 1000.));
    if day {
        format!("{:02}/{:02}", d.get_date(), d.get_month() + 1)
    } else {
        format!("{:02}:{:02}", d.get_hours(), d.get_minutes())
    }
}
fn elapsed(t: f64) -> String {
    let s = t.max(0.) as u32;
    if s < 3600 {
        format!("{}:{:02}", s / 60, s % 60)
    } else {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    }
}
fn listen(target: &web_sys::EventTarget, name: &str, callback: impl Fn(Event) + 'static) {
    let f = Closure::<dyn Fn(Event)>::new(callback);
    target
        .add_event_listener_with_callback(name, f.as_ref().unchecked_ref())
        .unwrap();
    f.forget();
}
fn storage() -> Option<web_sys::Storage> {
    window().local_storage().ok().flatten()
}
fn read(key: &str) -> Option<String> {
    storage()?.get_item(key).ok().flatten()
}
fn write(key: &str, v: &str) -> bool {
    storage().is_some_and(|s| s.set_item(key, v).is_ok())
}
fn forget(key: &str) {
    if let Some(s) = storage() {
        let _ = s.remove_item(key);
    }
}
fn confirm(s: &str) -> bool {
    window().confirm_with_message(&tr(s)).unwrap_or(false)
}
fn ask(s: &str, v: &str) -> Option<String> {
    window()
        .prompt_with_message_and_default(&tr(s), v)
        .ok()
        .flatten()
        .map(|s| s.trim().into())
}
fn modal() -> web_sys::HtmlDialogElement {
    element("modal").unchecked_into()
}
fn dialog(title: &str) -> HtmlElement {
    let root = element("modal-content");
    root.set_text_content(None);
    append(&root, "h2", &tr(title));
    if !modal().open() {
        let _ = modal().show_modal();
    }
    root
}
fn close() {
    let picker = doc().get_element_by_id("pick-regions").is_some();
    modal().close();
    element("modal-content").set_text_content(None);
    if picker {
        regions::focus("regions");
    }
}
fn append(parent: &Element, tag: &str, value: &str) -> HtmlElement {
    let child: HtmlElement = doc().create_element(tag).unwrap().unchecked_into();
    if !value.is_empty() {
        child.set_text_content(Some(value))
    }
    parent.append_child(&child).unwrap();
    child
}
fn with_id(parent: &Element, tag: &str, id: &str, label: &str) -> HtmlElement {
    let el = append(parent, tag, label);
    el.set_id(id);
    el
}
fn button(parent: &Element, id: &str, label: &str) -> HtmlElement {
    with_id(parent, "button", id, &tr(label))
}
fn row(parent: &Element) -> HtmlElement {
    let el = append(parent, "div", "");
    el.set_class_name("row");
    el
}
fn add_option(id: &str, value: &str, label: &str) {
    let el = append(&element(id), "option", label);
    attr(&el, "value", value)
}
fn choices(id: &str, options: &[(&str, &str)], value: &str) {
    element(id).set_text_content(None);
    for (k, v) in options {
        add_option(id, k, &tr(v))
    }
    set(id, value)
}
fn dropdown(
    parent: &Element,
    id: &str,
    label: &str,
    opts: &[(&str, &str)],
    v: &str,
) -> HtmlElement {
    let root = append(parent, "label", &tr(label));
    let el = with_id(&root, "select", id, "");
    choices(id, opts, v);
    el
}
fn field(parent: &Element, id: &str, label: &str, ty: &str, v: &str) -> HtmlElement {
    let root = append(parent, "label", &tr(label));
    let el = with_id(
        &root,
        if ty == "textarea" {
            "textarea"
        } else {
            "input"
        },
        id,
        "",
    );
    if ty != "textarea" {
        attr(&el, "type", ty)
    }
    attr(&el, "autocomplete", "off");
    set(id, v);
    el
}
fn checkbox(parent: &Element, id: &str, label: &str, on: bool) {
    let root = append(parent, "label", "");
    root.set_class_name("check");
    let el = with_id(&root, "input", id, "");
    attr(&el, "type", "checkbox");
    input(id).set_checked(on);
    append(&root, "span", &tr(label));
}
fn text(id: &str, s: &str) {
    element(id).set_text_content(Some(&tr(s)))
}
fn status(s: &str) {
    if shown("source-dialog") {
        text("source-result", s);
        return;
    }
    text("status", s);
    if !s.is_empty() && !s.ends_with('…') {
        let message = tr(s);
        events::defer(
            move || {
                if element("status").text_content().as_ref() == Some(&message) {
                    text("status", "")
                }
            },
            6000,
        )
    }
}
fn ctrl() -> AbortController {
    AbortController::new().unwrap()
}
fn cancel(task: &mut Option<AbortController>) {
    if let Some(c) = task.take() {
        c.abort()
    }
}
fn selected_file(id: &str) -> Option<web_sys::File> {
    input(id).files()?.get(0)
}
fn label(mode: &str) -> &str {
    match mode {
        "home" => "Accueil",
        "all" => "Recherche",
        "live" => "Direct",
        "films" => "Films",
        "series" => "Séries",
        "stars" => "Favoris",
        "settings" => "Réglages",
        _ => "Sources",
    }
}
thread_local! {
 static APP:RefCell<App>=RefCell::new(App::default());
 static ENGLISH:Cell<bool>=const{Cell::new(false)};
 static TRANSLATIONS:HashMap<String,String>={
    let mut existing=serde_json::from_str::<HashMap<String,String>>(include_str!("../assets/en.json")).expect("English catalog");
    existing.extend(serde_json::from_str::<HashMap<String,String>>(include_str!("en-port.json")).expect("Web terms"));existing
 };
}
fn tr(s: &str) -> String {
    if !ENGLISH.get() {
        return s.into();
    }
    TRANSLATIONS
        .with(|m| {
            m.get(s)
                .or_else(|| m.get(&s.split_whitespace().collect::<Vec<_>>().join(" ")))
                .cloned()
        })
        .unwrap_or_else(|| s.to_owned())
}
fn update(f: impl FnOnce(&mut App)) {
    APP.with_borrow_mut(f)
}

#[derive(Default)]
struct App {
    family: Family,
    persisted: Option<String>,
    protected: bool,
    pin: Option<Pin>,
    auth_busy: bool,
    pending: Option<Family>,
    pending_sources: Vec<String>,
    collection_draft: Option<(usize, Vec<String>)>,
    mode: String,
    source_tab: String,
    settings_tab: usize,
    restore_problem: Option<&'static str>,
    back_stack: Vec<String>,
    destination: String,
    home_room: String,
    slide: Option<(String, usize, i64)>,
    category: String,
    dragging: String,
    capturing: String,
    controls_at: i64,
    transport: transport::Transport,
    active_episode: usize,
    sleep_count: usize,
    sleep_parent: Option<String>,
    cancel_next: bool,
    report: Option<player::Report>,
    scrubbing: bool,
    scrub_range: Option<broadcast::Span>,
    last_preview: i64,
    head: Option<Header>,
    slot: Option<String>,
    list: Rc<Catalog>,
    ids: Vec<String>,
    locales: Vec<&'static str>,
    terms: Vec<String>,
    versions: HashMap<usize, Vec<usize>>,
    groups: Vec<(String, usize)>,
    organizing: bool,
    region_counts: BTreeMap<&'static str, usize>,
    matches: Vec<usize>,
    page: usize,
    selected: Option<usize>,
    focused: Option<usize>,
    saved_mode: String,
    generation: u32,
    loading: Option<AbortController>,
    detail_task: Option<AbortController>,
    guide_task: Option<AbortController>,
    reading_channel: Option<usize>,
    follow_task: Option<AbortController>,
    guide: Guide,
    channel_guide: HashMap<usize, epg::Listing>,
    guide_limit: epg::Limit,
    guide_file: Option<web_sys::File>,
    guide_error: bool,
    guide_english: bool,
    grid: epg::Grid,
    guide_expires: Option<i64>,
    epg_loaded: bool,
    details: HashMap<usize, MovieInfo>,
    extras: HashMap<usize, facts::Extra>,
    lookup_task: Option<AbortController>,
    tmdb_session: String,
    trailer: Option<clips::Trailer>,
    episodes: Vec<Item>,
    season: String,
    guide_day: String,
    detail_note: String,
    preview: RefCell<Option<player::MiniPlayer>>,
    preview_ticket: Cell<u32>,
    decoder: Option<player::Playback>,
    local_video: Option<String>,
    sleep_at: i64,
    clock: i64,
    last_refresh: i64,
    save_generation: u32,
    filter_ticket: u32,
    original_text: Vec<(web_sys::Node, String)>,
    original_labels: Vec<(Element, &'static str, String)>,
}
impl App {
    fn me(&self) -> &Profile {
        self.family.me()
    }
    fn language(&self) -> &'static str {
        let saved = self
            .family
            .options
            .get(&self.me().id)
            .map_or("system", |o| o.lang.as_str());
        resolve_language(saved, || {
            window()
                .navigator()
                .languages()
                .iter()
                .filter_map(|s| s.as_string())
                .collect()
        })
    }
    fn pref(&self) -> Appearance {
        self.family
            .options
            .get(&self.me().id)
            .cloned()
            .unwrap_or_default()
    }
    fn alias(&self) -> &str {
        self.head.as_ref().map_or("", |h| &h.alias)
    }
    fn demo(&self) -> bool {
        self.alias() == DEMO
    }
    fn admin(&self) -> bool {
        !self.me().is_child && !self.protected
    }
    fn item(&self) -> Option<&Item> {
        self.list.items.get(self.selected?)
    }
    fn visible(&self, i: usize) -> bool {
        self.list
            .items
            .get(i)
            .is_some_and(|it| self.me().allows(&self.ids[i], self.alias(), &it.group))
    }
    // Keep source labels stable for filtering, hidden categories and backup.
    fn group_label(&self, name: &str) -> String {
        if self.demo() {
            tr(name)
        } else {
            name.to_owned()
        }
    }
    fn title(&self, i: usize) -> &str {
        self.correction(i)
            .and_then(|c| c.title.as_deref())
            .unwrap_or(&self.list.items[i].title)
    }
    fn correction(&self, i: usize) -> Option<&Correction> {
        self.me().overrides.iter().find(|c| c.id == self.ids[i])
    }
    fn save(&mut self) -> bool {
        if self.protected || self.persisted != read(KEY) {
            status("La bibliothèque a changé ailleurs. Rechargez la page pour éviter de remplacer ces données.");
            return false;
        }
        if !self.family.valid() {
            status("Bibliothèque invalide. Modifications non enregistrées.");
            return false;
        }
        if let Ok(raw) = serde_json::to_string(&self.family) {
            if write(KEY, &raw) {
                self.persisted = Some(raw);
                return true;
            }
        }
        status("Stockage indisponible ou saturé. Les changements restent dans cette session.");
        false
    }
    fn initialize(&mut self) {
        let mut migrated = false;
        self.persisted = read(KEY);
        if let Some(raw) = &self.persisted {
            if let Ok(mut f) = serde_json::from_str::<Family>(raw) {
                if f.valid() {
                    for p in f.options.values_mut() {
                        migrated |= p.restore_web_theme();
                    }
                    self.family = f
                } else {
                    self.protected = true
                }
            } else {
                self.protected = true
            }
        }
        if let Some(raw) = read(LOCK) {
            self.pin = serde_json::from_str(&raw).ok();
            self.protected |= self.pin.is_none()
        }
        if migrated && !self.protected {
            self.save();
        }
        self.install_icons();
        logos::install();
        ink::install();
        self.tray();
        self.capture_labels();
        self.apply_style();
        self.tab("xtream");
        self.navigate("source");
        if self.protected {
            status("Données locales illisibles. Aucune modification ne sera enregistrée.");
            return;
        }
        status("");
        if let Some(slot) = read(LAST).filter(|s| ["1", "2", "3", "4"].contains(&s.as_str())) {
            set("slot", &slot);
            if self.pref().auto_open || self.me().is_child {
                self.restore_source(true)
            }
        }
    }
    fn tab(&mut self, tab: &str) {
        self.source_tab = tab.to_owned();
        for id in ["m3u", "xtream", "local"] {
            pressed(id, id == tab)
        }
        let panels = doc().query_selector_all("[data-panel]").unwrap();
        for i in 0..panels.length() {
            let el: HtmlElement = panels.item(i).unwrap().unchecked_into();
            let hidden = el.get_attribute("data-panel").as_deref()
                != Some(match tab {
                    "m3u" => "url",
                    "local" => "file",
                    _ => "xtream",
                });
            el.set_hidden(hidden);
            let _ = el.toggle_attribute_with_force("disabled", hidden);
        }
    }
    fn busy(&mut self, on: bool) {
        let _ = element("connect").toggle_attribute_with_force("disabled", on);
        attr(
            &element("source-form"),
            "aria-busy",
            if on { "true" } else { "false" },
        )
    }
    fn abort_load(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        cancel(&mut self.loading);
        cancel(&mut self.follow_task);
        self.busy(false);
    }
    fn begin(&mut self) -> (u32, AbortController) {
        self.abort_load();
        let c = ctrl();
        self.loading = Some(c.clone());
        self.busy(true);
        (self.generation, c)
    }
    fn request(&mut self) {
        if !self.admin() || self.loading.is_some() {
            return;
        }
        if self.source_tab == "local" {
            if let Some(file) = selected_file("playlist").filter(|f| {
                f.type_().starts_with("video/") || dock_core::media::video_name(&f.name())
            }) {
                // A File URL is scoped to this page. Never store it with a
                // source or decode a large local movie as a UTF-8 playlist.
                let Ok(url) = web_sys::Url::create_object_url_with_blob(&file) else {
                    status("Impossible d’ouvrir cette vidéo.");
                    return;
                };
                let title = file.name();
                let mut h = Header::new(
                    Source::Playlist(format!(
                        "{}-{}-{}",
                        title,
                        file.size(),
                        file.last_modified()
                    )),
                    None,
                );
                h.source = Source::Playlist(String::new());
                h.label = "Vidéo locale".into();
                let item = dock_core::media::video_item(url.clone(), &title);
                let catalog = Catalog {
                    items: vec![item],
                    guide_url: None,
                };
                self.abort_load();
                shut("source-dialog");
                set("playlist", "");
                self.install(h, catalog, None, false);
                self.local_video = Some(url);
                if self.visible(0) {
                    self.selected = Some(0);
                    self.play_selected(false);
                }
                return;
            }
        }
        let remembered = checked("remember-source").then(|| val("slot"));
        if remembered.is_some()&&!confirm("Enregistrer ce catalogue sur cet appareil en remplaçant le contenu de cet emplacement ?"){return}
        let custom = val("xml-url");
        let guide = (!custom.trim().is_empty()).then(|| custom.trim().to_owned());
        if guide.as_ref().is_some_and(|s| !provider::remote(s)) {
            status("Adresse XMLTV invalide.");
            return;
        }
        if self.source_tab == "local" {
            let selected = selected_file("playlist");
            let raw = val("source-text");
            if selected.is_none() && raw.trim().is_empty() {
                status("Choisissez un fichier ou collez son contenu.");
                return;
            }
            let (ticket, _) = self.begin();
            status("Lecture du fichier…");
            spawn_local(async move {
                let data = match selected {
                    Some(file) => provider::file(file, provider::MAX_LIST).await,
                    None => Ok(raw.into_bytes()),
                };
                let result = data.and_then(|data| local_data(data, guide));
                update(|a| a.received(ticket, result, remembered, false));
            });
        } else {
            let source = match provider::source(
                &val(if self.source_tab == "xtream" {
                    "server"
                } else {
                    "address"
                }),
                &val("username"),
                &val("password"),
                self.source_tab == "xtream",
            ) {
                Ok(s) => s,
                Err(e) => {
                    status(&e);
                    return;
                }
            };
            self.fetch(source, guide, remembered, false)
        }
    }
    fn fetch(
        &mut self,
        source: Source,
        guide: Option<String>,
        slot: Option<String>,
        refresh: bool,
    ) {
        let (ticket, c) = self.begin();
        status("Chargement de la source…");
        self.last_refresh = now();
        spawn_local(async move {
            let result = provider::catalogue(&source, &c).await;
            update(|a| {
                if ticket != a.generation {
                    return;
                }
                let mut observe = false;
                let answer = result.map(|(mut catalog, sections)| {
                    let mut h = Header::new(source, guide.or_else(|| catalog.guide_url.clone()));
                    h.partial = sections.partial();
                    if refresh && h.alias == a.alias() {
                        sections.retain_missing(&mut catalog, &a.list);
                    }
                    observe = !h.partial && matches!(h.source, Source::Xtream { .. });
                    (h, catalog)
                });
                let generation = a.save_generation;
                a.received(ticket, answer, slot, refresh);
                if observe && generation != a.save_generation {
                    a.observe_series()
                }
            });
        });
    }
    fn received(
        &mut self,
        ticket: u32,
        result: Result<(Header, Catalog), String>,
        slot: Option<String>,
        refresh: bool,
    ) {
        if ticket != self.generation {
            return;
        }
        self.loading = None;
        self.busy(false);
        match result {
            Err(e) => status(&e),
            Ok((h, list)) => {
                if refresh && self.decoder.is_some() {
                    status("Actualisation reportée après la lecture.");
                    return;
                }
                if list.items.is_empty() {
                    status("Aucun contenu lisible dans cette liste.");
                    return;
                }
                let mut delta = String::new();
                let mut h = h;
                if refresh {
                    if let Some(old) = &self.head {
                        h.label = old.label.clone();
                        h.ts = old.ts;
                    }
                } else {
                    let name = val("source-name");
                    if readable(&name, 85) {
                        h.label = name
                    }
                    h.ts = val("format-tv") == "ts";
                }

                if refresh {
                    let prev: HashSet<_> = self.ids.iter().map(String::as_str).collect();
                    let fresh: HashSet<_> = list
                        .items
                        .iter()
                        .map(|it| reference(&h.alias, it))
                        .collect();
                    let added = fresh.iter().filter(|s| !prev.contains(s.as_str())).count();
                    let removed = prev.iter().filter(|s| !fresh.contains(**s)).count();
                    if removed>prev.len()/2&&!confirm("Plus de la moitié de la liste a disparu. Remplacer le catalogue précédent ?"){status("Catalogue précédent conservé.");return}
                    delta = format!(" · +{added} / −{removed}");
                }
                if h.partial {
                    delta.push_str(" · ");
                    delta.push_str(&tr(
                        "Catalogue partiel. Certaines rubriques n’ont pas pu être actualisées.",
                    ));
                }
                shut("source-dialog");
                for field in [
                    "address",
                    "server",
                    "source-name",
                    "password",
                    "username",
                    "xml-url",
                    "source-text",
                    "playlist",
                ] {
                    set(field, "")
                }
                self.install(h, list, slot, refresh);
                status(&format!(
                    "{} {}{delta}",
                    self.ids.len(),
                    tr("titres chargés")
                ));
                self.persist_source();
            }
        }
    }
    fn persist_source(&mut self) {
        let (Some(slot), Some(head)) = (self.slot.clone(), self.head.clone()) else {
            return;
        };
        if self.demo() {
            return;
        }
        self.save_generation = self.save_generation.wrapping_add(1);
        let ticket = self.save_generation;
        let catalog = self.list.clone();
        spawn_local(async move {
            let current = || APP.with_borrow(|a| a.save_generation == ticket);
            let result = vault::save(&slot, &head, &catalog, current).await;
            if current() {
                if result.is_err() {
                    status("Catalogue ouvert, mais sauvegarde locale impossible.")
                } else {
                    write(LAST, &slot);
                }
            }
        });
    }
    fn restore_source(&mut self, startup: bool) {
        if !startup && !self.admin() {
            return;
        }
        let slot = val("slot");
        let (ticket, _) = self.begin();
        status("Réouverture du catalogue…");
        spawn_local(async move {
            let result = vault::restore(&slot).await;
            update(|a| {
                if ticket != a.generation {
                    return;
                }
                a.loading = None;
                a.busy(false);
                a.restore_problem = match &result {
                    Ok(Some(_)) => None,
                    Ok(None) => Some("Aucune source enregistrée dans cet emplacement."),
                    Err(_) => Some(vault::UNAVAILABLE),
                };
                match result {
                    Ok(Some((head, list))) => {
                        let pref = a.pref();
                        let due = (head.partial && pref.frequency != "manual")
                            || due(Date::now() - head.saved_at, &pref.frequency, startup);
                        shut("source-dialog");
                        a.install(head, list, Some(slot.clone()), false);
                        write(LAST, &slot);
                        status("Catalogue local ouvert.");
                        if due && a.remote_source() {
                            a.refresh()
                        }
                    }
                    Ok(None) => status("Aucune source enregistrée dans cet emplacement."),
                    Err(_) => status(vault::UNAVAILABLE),
                }
            });
        })
    }
    fn forget_source(&mut self) {
        if !self.admin() || !confirm("Effacer la source mémorisée dans cet emplacement ?") {
            return;
        }
        let slot = val("slot");
        self.abort_load();
        self.save_generation = self.save_generation.wrapping_add(1);
        if self.slot.as_ref() == Some(&slot) {
            self.slot = None
        }
        spawn_local(async move {
            if vault::forget(&slot).await.is_ok() {
                if read(LAST).as_ref() == Some(&slot) {
                    forget(LAST)
                }
                status("Source oubliée.")
            } else {
                status(vault::UNAVAILABLE)
            }
        });
    }
    fn remote_source(&self) -> bool {
        self.head.as_ref().is_some_and(|h| match &h.source {
            Source::Playlist(s) => provider::remote(s),
            _ => true,
        })
    }
    fn refresh(&mut self) {
        if self.decoder.is_some() {
            status("Arrêtez la lecture avant d’actualiser.");
            return;
        }
        if self.loading.is_some() || !self.remote_source() {
            return;
        }
        if let Some(head) = self.head.clone() {
            self.fetch(head.source, head.guide, self.slot.clone(), true)
        }
    }
    fn release_video_url(&mut self) {
        if let Some(url) = self.local_video.take() {
            let _ = web_sys::Url::revoke_object_url(&url);
        }
    }

    fn install(&mut self, h: Header, catalog: Catalog, slot: Option<String>, refresh: bool) {
        self.stop();
        self.release_video_url();
        self.clear_selection();
        cancel(&mut self.guide_task);
        self.close_grid();
        cancel(&mut self.follow_task);
        self.guide_expires = None;
        self.epg_loaded = false;
        self.guide = Guide::default();
        self.reset_guide_cache();
        self.details.clear();
        self.extras.clear();
        self.save_generation = self.save_generation.wrapping_add(1);
        self.slot = slot;
        self.head = Some(h);
        self.list = Rc::new(catalog);
        self.ids = self
            .list
            .items
            .iter()
            .map(|it| reference(self.alias(), it))
            .collect();
        self.terms = self
            .list
            .items
            .iter()
            .map(|it| {
                let mut terms = fold(&format!("{} {} {}", it.title, it.group, it.description));
                if let Some(genre) = it.genre.as_deref() {
                    terms.push(' ');
                    terms.push_str(&fold(genre));
                }
                if let Some(y) = it.year {
                    terms.insert_str(0, &format!("{y} "));
                }
                terms
            })
            .collect();
        self.locales = dock_core::locale_index(&self.list);
        // The Web selector also exposes single-entry languages on small playlists.
        for (locale, row) in self.locales.iter_mut().zip(&self.list.items) {
            if *locale == "unclassified" && row.kind != Kind::Live {
                *locale = dock_core::language(row)
            }
        }
        let mut buckets: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, it) in self.list.items.iter().enumerate() {
            if let Some(k) = work_key(it) {
                buckets.entry(k).or_default().push(i)
            }
        }
        self.versions.clear();
        for rows in buckets.into_values().filter(|v| v.len() > 1) {
            if rows.len() <= 64 {
                for &i in &rows {
                    self.versions.insert(i, rows.clone());
                }
            }
        }
        if self.demo() {
            for i in 24..self.terms.len() {
                let facts = fold(&self.facts(i));
                self.terms[i].push_str(&format!(" {facts}"));
            }
        }
        self.migrate_favorites();
        let mode = if !refresh && dock_core::media::video_library(&self.list) {
            "films".to_owned()
        } else if refresh && !matches!(self.mode.as_str(), "settings" | "source") {
            self.mode.clone()
        } else {
            self.pref().last_room
        };
        let mode = if matches!(
            mode.as_str(),
            "live" | "films" | "series" | "all" | "stars" | "home"
        ) {
            &mode
        } else {
            "home"
        };
        let destination = std::mem::take(&mut self.destination);
        self.navigate(if destination.is_empty() {
            mode
        } else {
            &destination
        });
        if !refresh && self.pref().autoplay {
            let recent = self.me().portable_state.history.iter().rev().find_map(|h| {
                self.ids
                    .iter()
                    .position(|v| v == &h.id)
                    .filter(|&i| self.visible(i) && self.list.items[i].kind == Kind::Live)
            });
            if let Some(i) = recent {
                self.open(i)
            }
        }
    }
    fn migrate_favorites(&mut self) {
        if self.me().id != "principal" || self.demo() {
            return;
        }
        let Some(raw) = read("dock.web.favorites.v1") else {
            return;
        };
        let marker = format!("dock.rust.migrated.{}", self.alias());
        if read(&marker).is_some() {
            return;
        }
        let keys: HashSet<_> = raw.split(',').collect();
        let mut changed = false;
        for (i, it) in self.list.items.iter().enumerate() {
            if keys.contains(it.id.as_str()) && !self.me().fav(&self.ids[i]) {
                self.family.me_mut().favorite(kind(it.kind), &self.ids[i]);
                changed = true
            }
        }
        if !changed || self.save() {
            write(&marker, "1");
        }
    }
    fn demo_list(&mut self) {
        if !self.admin() {
            return;
        }
        self.abort_load();
        let (head, catalog) = demo_catalog();
        self.install(head, catalog, None, false);
        self.demo_guide();
        self.navigate("home");
        status("");
    }
    fn demo_guide(&mut self) {
        let anchor = (now() / 1000 / 1800) * 1800;
        for (i, it) in self
            .list
            .items
            .iter()
            .enumerate()
            .filter(|(_, it)| it.kind == Kind::Live)
        {
            let rows = (-6..12)
                .map(|k| Programme {
                    start: anchor + 1800 * k,
                    end: anchor + 1800 * (k + 1),
                    title: tr([
                        "En studio",
                        "La météo",
                        "Le grand voyage",
                        "Les coulisses",
                        "Magazine",
                        "À la une",
                    ][((k + 6) as usize + i) % 6]),
                    description: tr(
                        "Émission fictive pour tester le guide et la lecture en différé.",
                    ),
                    category: it.group.clone(),
                })
                .collect();
            self.guide.schedules.insert(it.guide_id.clone(), rows);
        }
        self.epg_loaded = true
    }
}
fn local_data(data: Vec<u8>, guide: Option<String>) -> Result<(Header, Catalog), String> {
    if data.len() > provider::MAX_LIST {
        return Err("Liste trop volumineuse.".into());
    }
    let body = String::from_utf8_lossy(&data);
    let raw = body.trim_start_matches('\u{feff}');
    let list = dock_core::parse_m3u(raw, "")?;
    let mut head = Header::new(
        Source::Playlist(raw.into()),
        guide.or_else(|| list.guide_url.clone()),
    );
    head.source = Source::Playlist(String::new());
    Ok((head, list))
}
const SYNOPSIS:&str="Une équipe rejoint un observatoire isolé pour une dernière nuit sous les étoiles. Les souvenirs des voyageurs se croisent et font naître une nouvelle aventure.";
fn demo_catalog() -> (Header, Catalog) {
    let head = Header {
        alias: DEMO.into(),
        source: Source::Playlist(String::new()),
        saved_at: Date::now(),
        guide: None,
        label: tr("Catalogue local de démonstration"),
        ts: false,
        partial: false,
    };
    let mut list = Catalog::default();
    let groups = [
        "Actualités",
        "Cinéma",
        "Culture et découverte",
        "Jeunesse",
        "Musique",
        "Sports",
    ];
    let names = [
        "Horizon",
        "Panorama",
        "Grand écran",
        "Découverte",
        "Évasion",
        "Scène",
    ];
    for i in 0..24 {
        list.items.push(Item {
            id: format!("demo-tv-{i}"),
            title: format!("{} {}", names[i % 6], i + 1),
            group: groups[i % 6].into(),
            url: "demo:video".into(),
            kind: Kind::Live,
            guide_id: format!("demo-tv-{i}"),
            ..Default::default()
        });
    }
    for (i, title) in [
        "La dernière séance",
        "Au-delà des dunes",
        "Les lumières du port",
        "L’été suspendu",
        "Les passagers du ciel",
        "La ville endormie",
        "Sur la route du nord",
        "Le jardin des possibles",
        "Un monde à part",
        "Les jours bleus",
        "La mémoire des vagues",
        "Le grand départ",
    ]
    .into_iter()
    .enumerate()
    {
        list.items.push(Item {
            id: format!("demo-film-{i}"),
            title: title.into(),
            group: if i % 2 == 1 {
                "Cinéma · Classiques"
            } else {
                "Cinéma · Aventure"
            }
            .into(),
            url: "demo:video".into(),
            kind: Kind::Movie,
            description: tr(SYNOPSIS),
            ..Default::default()
        })
    }
    list.items.push(Item {
        id: "demo-serie".into(),
        title: "Les saisons".into(),
        group: "Séries · Drame".into(),
        url: "demo:video".into(),
        kind: Kind::Series,
        ..Default::default()
    });
    (head, list)
}
#[cfg(test)]
mod discovery_tests;
