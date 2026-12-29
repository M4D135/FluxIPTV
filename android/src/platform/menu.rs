use super::provider::remote;
use super::*;
mod column;
mod library;
mod settings;
use crate::house::regions::{self, COUNTRY, LANGUAGE};
use crate::multiple::{Action as Bulk, Tool};
pub(super) use settings::Preference;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Field {
    Address,
    Server,
    User,
    Password,
    Search,
    Guide,
    Tmdb,
    SourceName(u8),
    NewSourceName,
    Member(bool),
    Pin,
    Unlock(usize),
    Title,
    NewFolder(Section, Option<usize>),
    Rename(usize),
    Rule,
}
impl Field {
    pub(super) fn masked(self) -> bool {
        matches!(
            self,
            Self::Address
                | Self::Server
                | Self::User
                | Self::Password
                | Self::Guide
                | Self::Tmdb
                | Self::Pin
                | Self::Unlock(_)
        )
    }
    pub(super) fn title(self) -> &'static str {
        match self {
            Self::Address => "Lien vidéo, M3U ou Xtream",
            Self::Server => "Xtream    1 / 3    •    Serveur",
            Self::User => "Xtream    2 / 3    •    Identifiant",
            Self::Password => "Xtream    3 / 3    •    Mot de passe",
            Self::Search => "Recherche par titre ou catégorie",
            Self::Tmdb => "Clé de l’API TMDB (32 caractères)",
            Self::Guide => "Guide XMLTV    •    Lien HTTP(S) ou vide pour rétablir",
            Self::NewSourceName => "Nom de la source (facultatif)",
            Self::SourceName(_) => "Renommer la source",
            Self::Member(true) => "Nouveau profil enfant",
            Self::Member(false) => "Nouveau profil adulte",
            Self::Pin => "Code parental    •    4 à 8 chiffres",
            Self::Unlock(_) => "Saisir le code parental",
            Self::Title => "Corriger le titre    •    Vider pour rétablir",
            Self::NewFolder(_, _) => "Nom du dossier",
            Self::Rename(_) => "Renommer le dossier",
            Self::Rule => "Enregistrer une recherche dynamique",
        }
    }
}
#[derive(Clone, Copy)]
pub(super) enum Confirm {
    Remove(u8),
    Purge,
    ClearTmdb,
    Profile(usize),
    Folder(usize),
    Rule(usize),
    Export,
}
#[derive(Clone, Copy)]
pub(super) enum Page {
    Library,
    MediaSources,
    Files(Origin),
    Locations,
    RemoveLocation,
    Classify,
    Directory,
    Clipboard,
    Dock,
    Quick,
    Home,
    Add,
    Options,
    Sources,
    Source(u8),
    Profiles,
    Profile(usize),
    Settings,
    Appearance,
    Studio(crate::scene::studio::Studio),
    Graphics,
    DockPreferences,
    Order,
    Fan(Option<usize>),
    Remote,
    Network,
    Diagnostic,
    Sound,
    Image,
    Privacy,
    Filter,
    Several,
    Facet(u8),
    Genre,
    Year,
    Categories,
    Item,
    Versions,
    RecoverVersion,
    Tools,
    Text,
    Organize,
    Folders(Option<usize>),
    Folder(usize),
    Rule(usize),
    Grant,
    Backup,
    Pair,
    Confirm(Confirm),
    Player,
    Tracks(bool),
    Channels,
    Seasons,
    About,
}
#[derive(Clone)]
pub(super) enum Command {
    NewSource(usize),
    PickTree(Origin),
    ScanFolder(Option<usize>),
    ClassifyAs(Class),
    IncludeChildren,
    AttachFolder,
    DetachFolder(usize),
    LocalVideo(usize),
    Drive(bool),
    AllRecent,
    ReturnHome,
    Open(Page),
    Back,
    Browse,
    Batch(Bulk),
    Edit(Field),
    Select(usize, Deck),
    Demo,
    Paste,
    PickFile,
    PickVideo,
    ToggleKeep,
    ToggleFormat,
    Source(u8, bool),
    LastLive,
    Play(bool),
    StartIndex(usize),
    Guide,
    Trailer,
    Version(crate::versions::Request),
    TryVersion(String),
    SearchFilm,
    Favorite,
    Pin,
    Jump(usize),
    Follow,
    Hide,
    HideGroup,
    See,
    Grant(usize),
    Switch(usize),
    Save(usize),
    Rule(usize),
    Facet(u8, String),
    ApplyFacet(u8),
    PinCategory(String),
    ResetCategories,
    MoveList(usize, isize),
    PinList(usize),
    Genre(String),
    Year(Option<u16>),
    Sort,
    Watch,
    Clear,
    Run(Confirm),
    Import,
    Pair(String),
    Pref(Preference),
    Track(bool, i32, Option<crate::tracks::Choice>),
    Resync,
    Restart,
    Season(String),
}
pub(super) struct Menu {
    pub(super) page: Page,
    pub(super) title: String,
    pub(super) subtitle: String,
    pub(super) rows: Vec<(String, Command)>,
    pub(super) selected: usize,
    pub(super) preview_page: usize,
    pub(super) hint: String,
    regions: regions::Draft,
}
impl Menu {
    fn new(page: Page) -> Self {
        Self {
            page,
            title: String::new(),
            subtitle: "Dock Player".into(),
            rows: vec![],
            selected: 0,
            preview_page: 0,
            hint: String::new(),
            regions: Default::default(),
        }
    }
    fn row(&mut self, label: impl Into<String>, action: Command) {
        self.rows.push((label.into(), action))
    }
    fn mark_regions(&mut self, language: u8) {
        for (text, action) in &mut self.rows {
            if let Command::Facet(k, code) = action {
                *text = self.regions.checkbox(*k, code, language);
            }
        }
    }
    fn open(&mut self, label: impl Into<String>, page: Page) {
        self.row(label, Command::Open(page));
    }
    fn edit(&mut self, label: impl Into<String>, field: Field) {
        self.row(label, Command::Edit(field));
    }
    fn head(&mut self, title: &str, hint: &str) {
        self.title = title.into();
        self.hint = hint.into();
    }
    fn empty(&mut self) {
        if self.rows.is_empty() {
            self.row("Retour", Command::Back);
        }
    }
}
fn kind_filter(k: Kind) -> usize {
    match k {
        Kind::Live => 1,
        Kind::Movie => 2,
        _ => 3,
    }
}
fn tile_action(tile: &Tile, catalog: bool) -> Command {
    use Command::*;
    match tile.key {
        Key::Room(i) if !catalog && i != 5 => Open(Page::Add),
        Key::Room(i @ 0..=2) => Select(i + 1, Deck::All),
        Key::Room(3) => Edit(Field::Search),
        Key::Room(4) => Select(4, Deck::All),
        Key::Room(_) => Open(Page::Settings),
        Key::Folder(i) => Open(Page::Fan(Some(i))),
        Key::More => Open(Page::Fan(None)),
        Key::Title(_) => tile.art().map_or(Back, Jump),
    }
}
impl App {
    pub(super) fn home(&mut self) {
        self.menu.clear();
        self.pending_backup = None;
        self.options = Default::default();
        self.leave_details();
        self.browser.batch = Default::default();
        self.browser.toolbar = None;
        self.shelf = None;
        self.scan = None;
        self.previous_scan = None;
        self.picking = None;
        self.push(
            if self.browser.catalog.items.is_empty()
                && !self.house.current.child
                && self.house.current.locations.is_empty()
            {
                Page::MediaSources
            } else {
                Page::Library
            },
        );
    }
    pub(super) fn source_name(&self, slot: u8) -> String {
        self.house
            .names
            .get(&slot)
            .cloned()
            .unwrap_or_else(|| format!("Source {}", slot + 1))
    }
    pub(super) fn push(&mut self, page: Page) {
        let mut m = Menu::new(page);
        let p = &self.house.current;
        let active = self.browser.current();
        let adult = !p.child;
        let catalog = !self.root().catalog.items.is_empty();
        use Command::*;
        match page {
            Page::Library => {
                self.bar = self
                    .staged_bar
                    .take()
                    .unwrap_or_else(|| Bar::build(self.root(), p, &self.scope));
                self.library_menu(&mut m);
            }
            Page::MediaSources
            | Page::Files(_)
            | Page::Locations
            | Page::RemoveLocation
            | Page::Classify
            | Page::Directory
            | Page::Backup
            | Page::Pair => self.library_menu(&mut m),
            Page::Dock | Page::Quick => {
                m.head("Dock Player", "Menu   Accueil et profils");
                m.row(
                    if catalog {
                        "Accueil"
                    } else {
                        "Ouvrir une source"
                    },
                    Open(if catalog { Page::Home } else { Page::Add }),
                );
                self.bar = self
                    .staged_bar
                    .take()
                    .unwrap_or_else(|| Bar::build(self.root(), p, &self.scope));
                for tile in &self.bar.tiles {
                    m.row(&tile.label, tile_action(tile, catalog));
                }
                if catalog {
                    m.selected = if matches!(page, Page::Quick) {
                        m.head("Dock", "Retour   Reprendre le catalogue");
                        let room = if matches!(self.selection.deck, Deck::Folder(_)) {
                            4
                        } else {
                            crate::scene::room(&self.browser)
                        };
                        self.bar.index(Some(&Key::Room(room))) + 1
                    } else {
                        self.bar.index(p.dock.focus.as_ref()) + 1
                    };
                }
            }
            Page::Studio(state) => {
                m.head(
                    "Studio d’apparence",
                    "Flèches   Choisir    OK   Valider     Retour   Fermer",
                );
                m.row(state.focus_label(), Back);
            }
            Page::Order => {
                self.bar = Bar::build(self.root(), p, &self.scope);
                m.head(
                    "Icônes et raccourcis",
                    "↑ ↓   Choisir    ← →   Déplacer    OK   Terminer",
                );
                let ordered = self
                    .bar
                    .tiles
                    .iter()
                    .filter(|t| t.key != Key::More)
                    .chain(&self.bar.extra);
                for tile in ordered.take(self.bar.editable.len()) {
                    m.row(&tile.label, Back);
                }
                m.selected = self
                    .bar
                    .editable
                    .iter()
                    .position(|k| Some(k) == p.dock.focus.as_ref())
                    .unwrap_or_default();
            }
            Page::Fan(None) => {
                m.head("Autres", "↑ ↓   Choisir    OK   Ouvrir");
                for tile in &self.bar.extra {
                    m.row(&tile.label, tile_action(tile, catalog));
                }
            }
            Page::Fan(Some(n)) => {
                if let Some(folder) = p.folders.get(n) {
                    m.head(&folder.name, "↑ ↓   Choisir    OK   Ouvrir");
                    for &i in self.bar.folders.get(n).into_iter().flatten() {
                        if let Some(it) = self
                            .root()
                            .catalog
                            .items
                            .get(i)
                            .filter(|it| p.visible(it, &self.scope))
                        {
                            m.row(p.title(it), Jump(i));
                        }
                    }
                    for (i, child) in p.ordered_folders().filter(|(_, f)| f.parent == Some(n)) {
                        m.open(&child.name, Page::Fan(Some(i)));
                    }
                    m.row("Voir dans Favoris", Select(0, Deck::Folder(n)));
                }
            }
            Page::Home => {
                m.row("Bibliothèque", ReturnHome);
                if catalog {
                    m.open("Dock et raccourcis", Page::Dock);
                }
                m.open("Dossiers", Page::Locations);
                m.head(
                    "Accueil",
                    "Menu dans le catalogue pour organiser, filtrer ou changer de profil.",
                );
                if catalog {
                    m.row(
                        format!(
                            "Retrouver mon catalogue     •     {} titres",
                            self.browser.matches.len()
                        ),
                        Browse,
                    );
                    m.edit("Rechercher", Field::Search);
                    m.row("Continuer à regarder", Select(5, Deck::All));
                    m.row("Mes favoris", Select(4, Deck::All));
                    m.open("Mes dossiers et recherches", Page::Folders(None));
                    m.open("Catégories, langues, pays et tri", Page::Filter);
                    if !p.last_live.is_empty() {
                        m.row("Dernière chaîne", LastLive);
                    }
                    for i in [1, 2, 3] {
                        m.row(FILTERS[i], Select(i, Deck::All));
                    }
                    m.row("Séries suivies", Select(3, Deck::Following));
                    m.row("Nouveaux épisodes", Select(3, Deck::Fresh));
                    m.row("Historique", Select(0, Deck::Recent));
                }
                if adult {
                    if !catalog {
                        m.edit("Lien vidéo, M3U ou Xtream", Field::Address);
                        m.edit("Serveur, identifiant et mot de passe Xtream", Field::Server);
                        m.row("Ouvrir depuis le presse-papiers", Paste);
                    }
                    m.row("Ouvrir une vidéo locale ou USB", PickVideo);
                    m.open("Sources et guide TV", Page::Sources);
                    if !catalog {
                        m.row("Essayer la démo hors ligne", Demo);
                    }
                }
                m.open("Profils", Page::Profiles);
                m.open("Réglages", Page::Settings);
                if adult {
                    m.open("Ajouter une source", Page::MediaSources);
                    m.open("Profils et sauvegarde", Page::Backup);
                }
                m.open("Aide et crédits", Page::About);
            }
            Page::Add => {
                m.head(
                    "Ouvrir une source",
                    "← →   Type de source    ↑ ↓   Action    OK   Valider",
                );
                match self.format {
                    0 => m.edit("Xtream Codes", Field::Server),
                    1 => m.edit("URL vidéo ou M3U", Field::Address),
                    _ => m.row("Fichier M3U", PickFile),
                }
                m.row("Vérifier et ajouter", m.rows[0].1.clone());
                m.row("Annuler", Back);
                m.open("Options", Page::Options);
            }
            Page::Options => {
                m.head("Options", "Retour");
                m.edit("Nom de la source (facultatif)", Field::NewSourceName);
                if self.format == 0 {
                    m.row("Format TV", ToggleFormat);
                }
                m.row("Mémoriser la source sur cet appareil", ToggleKeep);
            }
            Page::Sources => {
                m.head(
                    "Sources",
                    "Copie locale chiffrée, actualisation sur demande.",
                );
                for slot in 0..8 {
                    if cache::slot_file(&self.dir, slot).exists() {
                        m.open(
                            format!(
                                "{}    {}",
                                self.source_name(slot),
                                if self.house.slot == Some(slot) {
                                    "✓"
                                } else {
                                    ""
                                }
                            ),
                            Page::Source(slot),
                        );
                    }
                }
                m.open("Ajouter une source", Page::MediaSources);
                m.row("Ouvrir une vidéo locale ou USB", PickVideo);
                m.row("Parcourir les fichiers M3U", PickFile);
                m.row("Coller une adresse ou une liste M3U", Paste);
                m.row("Ouvrir la démo", Demo);
            }
            Page::Source(i) => {
                m.head(
                    &self.source_name(i),
                    "La suppression conserve les favoris et l’historique des profils.",
                );
                m.row("Ouvrir le catalogue local", Source(i, false));
                m.row("Actualiser depuis le fournisseur", Source(i, true));
                m.edit("Renommer", Field::SourceName(i));
                if self.house.slot == Some(i) && self.source.is_some() {
                    m.edit("Personnaliser le guide XMLTV", Field::Guide);
                }
                m.open("Retirer cette source", Page::Confirm(Confirm::Remove(i)));
            }
            Page::Profiles => {
                m.head(
                    "Profils",
                    if adult {
                        "Un profil enfant n’affiche que les titres autorisés."
                    } else {
                        "Le code parental est nécessaire pour quitter ce profil."
                    },
                );
                for (i, user) in self.house.others.iter().enumerate() {
                    m.open(
                        format!(
                            "{}  ·  {}",
                            user.name,
                            if user.child { "Enfant" } else { "Adulte" }
                        ),
                        Page::Profile(i),
                    );
                }
                if adult {
                    m.edit("Ajouter un profil adulte", Field::Member(false));
                    if self.house.protected() {
                        m.edit("Ajouter un profil enfant", Field::Member(true));
                    }
                    m.edit(
                        if self.house.protected() {
                            "Modifier le code parental"
                        } else {
                            "Définir un code parental"
                        },
                        Field::Pin,
                    );
                }
            }
            Page::Profile(i) => {
                if let Some(user) = self.house.others.get(i) {
                    m.head(
                        &user.name,
                        "Chaque profil a ses propres favoris, réglages et reprises.",
                    );
                    m.row("Utiliser ce profil", Switch(i));
                    if adult {
                        m.open("Retirer ce profil", Page::Confirm(Confirm::Profile(i)));
                    }
                }
            }
            Page::Several => {
                let b = &self.browser.batch;
                m.head(&format!("{} sélectionnés", b.selected.len()), "");
                m.row("Quitter la sélection", Batch(Bulk::Exit));
                if !b.selected.is_empty() && adult {
                    m.row("Masquer", Batch(Bulk::Hide));
                    m.row("Ajouter aux favoris", Batch(Bulk::Star));
                    for (n, f) in p
                        .ordered_folders()
                        .filter(|(_, f)| f.section == Section::Collection)
                    {
                        m.row(
                            format!("Ajouter à la collection · {}", f.name),
                            Batch(Bulk::Collect(n)),
                        );
                    }
                    m.row("Marquer comme vu", Batch(Bulk::Seen(true)));
                    m.row("Marquer comme non vu", Batch(Bulk::Seen(false)));
                }
                if b.can_undo() && adult {
                    m.row("Annuler la dernière modification", Batch(Bulk::Undo));
                }
            }
            Page::Filter => {
                m.head(
                    "Filtres",
                    "Les filtres se cumulent. Effacer rétablit le catalogue complet.",
                );
                let group = &self.selection.group;
                m.open(
                    format!(
                        "Catégorie    •    {}",
                        if group.is_empty() { "Tous" } else { group }
                    ),
                    Page::Facet(0),
                );
                let order = if self.root().filter == 1 {
                    [COUNTRY, LANGUAGE]
                } else {
                    [LANGUAGE, COUNTRY]
                };
                for id in order {
                    let label = if id == COUNTRY { "Pays" } else { "Langues" };
                    m.open(
                        format!(
                            "{label}    •    {}",
                            self.selection.summary(id, p.settings.language)
                        ),
                        Page::Facet(id),
                    );
                }
                m.row(
                    format!(
                        "Trier    •    {}",
                        [
                            "Fournisseur",
                            "Titre",
                            "Récemment vus",
                            "Ordre inverse",
                            "Derniers ajouts",
                            "Année",
                            "Les mieux notés"
                        ][self.selection.sort.min(6) as usize]
                    ),
                    Sort,
                );
                m.row(
                    format!(
                        "État    •    {}",
                        ["Tous", "Vus", "Non vus", "En cours"][self.selection.watched as usize]
                    ),
                    Watch,
                );
                m.row("Voir les résultats", Browse);
                m.edit("Chercher un titre ou groupe", Field::Search);
                if matches!(self.root().filter, 1..=3) {
                    m.edit("Sauvegarder cette recherche", Field::Rule);
                }
                m.row("Effacer tous les filtres", Clear);
            }
            Page::Genre | Page::Year => {
                let by_year = matches!(page, Page::Year);
                let mut genres = BTreeSet::new();
                let mut years = BTreeSet::new();
                for it in self.root().catalog.items.iter().filter(|it| {
                    kind_filter(it.kind) == self.root().filter && p.visible(it, &self.scope)
                }) {
                    if by_year {
                        if let Some(y) = it.year.or_else(|| {
                            dock_core::discovery::title(&it.title).and_then(|(_, stamp)| stamp)
                        }) {
                            years.insert(y);
                        }
                    } else if let Some(tags) = &it.genre {
                        genres.extend(tags.split([',', '·', '|', '/']).filter_map(label));
                    }
                }
                if by_year {
                    m.head("Années", "OK   Filtrer");
                    m.row("Toutes les années", Year(None));
                    for y in years.into_iter().rev() {
                        m.row(y.to_string(), Year(Some(y)));
                    }
                } else {
                    m.head("Genres", "OK   Filtrer");
                    m.row("Tous les genres", Genre(String::new()));
                    for g in genres {
                        m.row(&g, Genre(g.clone()));
                    }
                }
            }
            Page::Facet(0) | Page::Categories => self.column(&mut m),
            Page::Facet(k) => {
                let t = |s| crate::locale::label(p.settings.language, s);
                m.head(t(if k == COUNTRY {"Pays"} else {"Langues"}),
                    t("OK pour cocher ou décocher. Appliquer les filtres pour enregistrer. Retour pour annuler."));
                m.regions = regions::Draft(self.selection.codes(k).to_vec());
                m.row(t("Appliquer les filtres"), ApplyFacet(k));
                m.row("", Facet(k, String::new()));
                let mut choices = BTreeSet::new();
                for item in self.root().catalog.items.iter().filter(|it| {
                    p.visible(it, &self.scope)
                        && (!matches!(self.root().filter, 1..=3)
                            || kind_filter(it.kind) == self.root().filter)
                }) {
                    let code = if k == COUNTRY {
                        regions::country(item)
                    } else {
                        dock_core::language(item)
                    };
                    if !code.is_empty() {
                        choices.insert(code);
                    }
                }
                let mut codes = choices.into_iter().collect::<Vec<_>>();
                codes.sort_by_cached_key(|code| regions::name(k, code, p.settings.language));
                for code in codes {
                    m.row("", Facet(k, code.to_string()));
                }
                m.mark_regions(p.settings.language);
                if m.rows.len() > PAGE {
                    m.row(t("Appliquer les filtres"), ApplyFacet(k));
                }
                m.selected = 1;
            }
            Page::RecoverVersion => {
                let t = |s| crate::locale::label(p.settings.language, s);
                m.head(
                    t("Autre version"),
                    t("Ce choix s’applique à cette lecture."),
                );
                for choice in self.recovery.choices(&self.browser, p, &self.scope) {
                    m.row(
                        choice.label(p.settings.language),
                        TryVersion(choice.item.id.clone()),
                    );
                }
            }
            Page::Versions => {
                let t = |s| crate::locale::label(p.settings.language, s);
                m.head(t("Version"), t("Employer cette version"));
                let selected = self
                    .browser
                    .preferred(p, &self.scope)
                    .map(|it| it.id.as_str());
                m.row(
                    if selected.is_none() {
                        format!("✓  {}", t("Automatique"))
                    } else {
                        t("Automatique").to_owned()
                    },
                    Version(crate::versions::Request::new(
                        &self.browser,
                        &self.scope,
                        None,
                    )),
                );
                for j in self.browser.variants(p, &self.scope) {
                    let it = &self.browser.catalog.items[j];
                    let label = if selected == Some(it.id.as_str()) {
                        m.selected = m.rows.len();
                        "✓  "
                    } else {
                        ""
                    };
                    m.row(
                        format!("{label}{}", crate::versions::label(it)),
                        Version(crate::versions::Request::new(
                            &self.browser,
                            &self.scope,
                            Some(it),
                        )),
                    );
                }
            }
            Page::Item | Page::Text | Page::Tools => {
                if let Some(it) = active {
                    let hidden = self.selection.deck == Deck::Hidden;
                    let chosen = self.browser.preferred(p, &self.scope).unwrap_or(it);
                    let info = self
                        .movie
                        .as_ref()
                        .filter(|(id, _)| id == &chosen.id)
                        .map(|(_, m)| m);
                    let description = info
                        .map(|v| v.description.as_str())
                        .filter(|s| !s.is_empty())
                        .unwrap_or(&chosen.description);
                    let spoiler = p.settings.spoilers && !p.completed(&chosen.id);
                    m.head(
                        if spoiler && it.kind == Kind::Episode {
                            "Épisode"
                        } else {
                            p.title(chosen)
                        },
                        if spoiler {
                            "Résumé masqué"
                        } else {
                            description
                        },
                    );
                    m.subtitle = crate::film::detail_tags(chosen, info);
                    if matches!(page, Page::Text) {
                        let mut content = if spoiler {
                            "Résumé masqué".to_string()
                        } else {
                            description.to_owned()
                        };
                        if let Some(x) = info {
                            content.push_str(&format!(
                                "    {}    {}    {}",
                                x.original_title, x.director, x.cast
                            ));
                        }
                        let mut line = String::new();
                        for word in content.split_whitespace() {
                            if line.chars().count() + word.chars().count() > 68 && !line.is_empty()
                            {
                                m.row(std::mem::take(&mut line), Back);
                            }
                            line.push_str(word);
                            line.push(' ');
                        }
                        if !line.is_empty() {
                            m.row(line, Back);
                        }
                    } else if hidden {
                        if p.hidden.contains(&it.id) {
                            m.row("Rétablir ce titre", Hide);
                        }
                        if p.groups.contains(&(self.scope.clone(), it.group.clone())) {
                            m.row("Rétablir cette catégorie", HideGroup);
                        }
                    } else {
                        if it.kind == Kind::Series {
                            m.row("Saisons et épisodes", Play(true));
                            m.row(
                                if p.follows.contains_key(&it.id) {
                                    "Ne plus suivre cette série"
                                } else {
                                    "Suivre cette série"
                                },
                                Follow,
                            );
                        } else {
                            let pos = self.browser.resume(p, &self.scope, chosen);
                            if pos > 0 {
                                m.row(
                                    format!(
                                        "Reprendre à {}",
                                        clock(pos.min(i32::MAX as u64) as i32)
                                    ),
                                    Play(true),
                                );
                            }
                            m.row(
                                if it.kind == Kind::Live {
                                    "Regarder le direct"
                                } else if pos > 0 {
                                    "Lire depuis le début"
                                } else {
                                    "Lire"
                                },
                                Play(false),
                            );
                        }
                        if !self.browser.variants(p, &self.scope).is_empty() {
                            m.open("Version", Page::Versions);
                        }
                        if it.kind == Kind::Live && !self.browser.episodes {
                            m.row("Guide TV et replay", Guide);
                        }
                        if it.kind == Kind::Episode {
                            m.open("Choisir une saison", Page::Seasons);
                        }
                        if info.is_some_and(|x| x.trailer.is_some()) && adult {
                            m.row("Bande-annonce", Trailer);
                        }
                        if adult
                            && matches!(it.kind, Kind::Movie | Kind::Series)
                            && !p.settings.private
                            && self.source.is_some()
                        {
                            let missing_trailer =
                                p.settings.trailers && info.is_none_or(|x| x.trailer.is_none());
                            let missing_info = p.settings.film_facts
                                && self.browser.extra_for(chosen, p).is_none();
                            match (missing_trailer, missing_info) {
                                (true, true) => {
                                    m.row("Rechercher la bande-annonce et la fiche", SearchFilm)
                                }
                                (true, false) => m.row("Rechercher la bande-annonce", SearchFilm),
                                (false, true) => m.row("Rechercher la fiche", SearchFilm),
                                _ => {}
                            }
                        }
                        if !description.is_empty() || info.is_some() {
                            m.open("Synopsis et distribution", Page::Text);
                        }
                        m.row(
                            if p.library.favorites.contains(&it.id) {
                                "★   Retirer des favoris"
                            } else {
                                "☆   Ajouter aux favoris"
                            },
                            Favorite,
                        );
                        if matches!(it.kind, Kind::Movie | Kind::Episode) {
                            m.row(
                                if p.completed(&it.id) {
                                    "Marquer comme non vu"
                                } else {
                                    "Marquer comme vu"
                                },
                                See,
                            );
                        }
                        if !self.browser.episodes {
                            m.row(
                                if p.dock.pins.contains(&it.id) {
                                    "Retirer du dock"
                                } else {
                                    "Ajouter au dock"
                                },
                                Pin,
                            );
                        }
                        m.open("Ranger dans un dossier", Page::Organize);
                        if adult && !self.browser.episodes {
                            if self.house.others.iter().any(|u| u.child) {
                                m.open("Autorisations des enfants", Page::Grant);
                            }
                            m.edit("Corriger le titre", Field::Title);
                            m.row("Masquer ce titre", Hide);
                            if !it.group.is_empty() {
                                m.row("Masquer cette catégorie", HideGroup);
                            }
                        }
                        if !self.browser.episodes {
                            m.open("Filtrer le catalogue", Page::Filter);
                        }
                        m.open("Réglages", Page::Settings);
                        if it.kind == Kind::Movie && !self.browser.episodes {
                            let priority = |cmd: &Command| match cmd {
                                Play(_) => 0,
                                Favorite => 1,
                                Open(Page::Text) => 2,
                                Trailer | SearchFilm => 3,
                                _ => 4,
                            };
                            if matches!(page, Page::Item) {
                                m.rows.retain(|(_, c)| priority(c) < 4);
                                m.rows.sort_by_key(|(_, c)| priority(c));
                                m.open("Options du titre", Page::Tools);
                            } else if matches!(page, Page::Tools) {
                                m.rows.retain(|(_, c)| priority(c) == 4);
                            }
                        }
                    }
                } else {
                    m.head("Catalogue", "");
                    m.open("Modifier les filtres", Page::Filter);
                    m.row("Tout afficher", Clear);
                }
            }
            Page::Grant => {
                m.head(
                    "Autorisations",
                    "OK accorde ou retire l’accès au titre ou à la série entière.",
                );
                if let Some(item) = active {
                    for (i, who) in self
                        .house
                        .others
                        .iter()
                        .enumerate()
                        .filter(|(_, u)| u.child)
                    {
                        m.row(
                            format!(
                                "{}   {}",
                                if who.allowed.contains(&item.id) {
                                    "✓"
                                } else {
                                    "○"
                                },
                                who.name
                            ),
                            Grant(i),
                        );
                    }
                }
            }
            Page::Organize => {
                let t = |s| crate::locale::label(p.settings.language, s);
                m.head(
                    t("Organiser"),
                    t("OK ajoute ou retire le titre du dossier."),
                );
                if let Some(it) = active {
                    for (i, f) in p.ordered_folders() {
                        if matches!(f.section,Section::Favorites(k) if kind_filter(k)!=kind_filter(it.kind))
                        {
                            continue;
                        }
                        m.row(
                            format!(
                                "{}    {}",
                                if f.ids.contains(&it.id) { "✓" } else { "○" },
                                f.name
                            ),
                            Save(i),
                        );
                    }
                    m.edit(
                        t("Nouvelle collection"),
                        Field::NewFolder(Section::Collection, None),
                    );
                    m.edit(
                        t("Nouveau dossier du Dock"),
                        Field::NewFolder(Section::Dock, None),
                    );
                    m.edit(
                        t("Nouvelle liste de favoris"),
                        Field::NewFolder(Section::Favorites(it.kind), None),
                    );
                }
            }
            Page::Folders(parent) => {
                let t = |s| crate::locale::label(p.settings.language, s);
                m.head(
                    t("Mes dossiers"),
                    t("Ajoutez des titres depuis leur fiche."),
                );
                for (i, f) in p.ordered_folders().filter(|(_, f)| f.parent == parent) {
                    let mut name = format!("{}    •    {}", f.name, t(f.list_label()));
                    if !p.child {
                        let amount = f.ids.len();
                        let noun = t(if amount == 1 { "titre" } else { "titres" });
                        name.push_str(&format!("    •    {amount} {noun}"));
                    }
                    m.open(name, Page::Folder(i));
                }
                if parent.is_none() {
                    for (i, r) in p.smart.iter().enumerate() {
                        if r.disabled || (!r.bound.is_empty() && r.bound != self.scope) {
                            continue;
                        }
                        m.open(
                            format!("{}    •    {}", r.name, t("Recherche")),
                            Page::Rule(i),
                        );
                    }
                    m.edit(
                        t("Nouvelle collection"),
                        Field::NewFolder(Section::Collection, None),
                    );
                }
                m.edit(
                    t("Nouveau dossier du Dock"),
                    Field::NewFolder(Section::Dock, parent),
                );
            }
            Page::Folder(i) => {
                if let Some(f) = p.folders.get(i) {
                    let t = |s| crate::locale::label(p.settings.language, s);
                    m.head(&f.name, t(f.list_label()));
                    m.row(t("Afficher les titres"), Select(0, Deck::Folder(i)));
                    if f.personal() {
                        for (delta, text) in [(-1, "Monter"), (1, "Descendre")] {
                            if p.neighbour_list(i, delta).is_some() {
                                m.row(t(text), MoveList(i, delta));
                            }
                        }
                        m.row(
                            t(if p.dock.has_folder(i, f.section) {
                                "Retirer du Dock"
                            } else {
                                "Épingler au Dock"
                            }),
                            PinList(i),
                        );
                    }
                    if f.section == Section::Dock {
                        m.open(t("Sous-dossiers"), Page::Folders(Some(i)));
                    }
                    m.edit(t("Renommer"), Field::Rename(i));
                    m.open(t("Supprimer"), Page::Confirm(Confirm::Folder(i)));
                }
            }
            Page::Rule(i) => {
                if let Some(r) = p.smart.get(i) {
                    m.head(&r.name, &r.text);
                    m.row("Exécuter", Rule(i));
                    m.open("Supprimer", Page::Confirm(Confirm::Rule(i)));
                }
            }
            Page::Seasons => {
                m.head("Saisons", "");
                m.row("Toutes les saisons", Season(String::new()));
                for label in self
                    .browser
                    .catalog
                    .items
                    .iter()
                    .map(season)
                    .collect::<BTreeSet<_>>()
                {
                    if !label.is_empty() {
                        m.row(label.clone(), Season(label));
                    }
                }
            }
            Page::Clipboard => {
                m.head(
                    "Sauvegarde personnelle",
                    "Profils et références de la source active. Aucun accès ni code parental.",
                );
                m.open(
                    "Copier la bibliothèque dans le presse-papiers",
                    Page::Confirm(Confirm::Export),
                );
                m.row("Prévisualiser depuis le presse-papiers", Import);
            }
            Page::Confirm(action) => {
                let question = match action {
                    Confirm::ClearTmdb => "Retirer la clé TMDB de cet appareil ?",
                    Confirm::Remove(_) => "Retirer la source et son cache ?",
                    Confirm::Profile(_) => "Supprimer ce profil et son historique ?",
                    Confirm::Folder(_) => "Supprimer ce dossier ?",
                    Confirm::Rule(_) => "Supprimer cette recherche ?",
                    Confirm::Purge => "Effacer l’historique de ce profil ?",
                    Confirm::Export => "Copier les profils et leurs historiques ?",
                };
                m.head(
                    question,
                    if matches!(action, Confirm::Export) {
                        "Le presse-papiers peut être lu par d’autres applications."
                    } else {
                        "Cette opération est définitive."
                    },
                );
                m.row("Annuler", Back);
                m.row("Confirmer", Run(action));
            }
            Page::Channels => {
                m.head("Chaînes", "OK pour changer de chaîne.");
                for (index, &j) in self.browser.matches.iter().enumerate() {
                    let it = &self.browser.catalog.items[j];
                    if it.kind == Kind::Live {
                        if index == self.browser.selected {
                            m.selected = m.rows.len();
                        }
                        m.row(p.title(it), StartIndex(index));
                    }
                }
            }
            Page::About => {
                m.head(
                    crate::PRODUCT_VERSION,
                    "Décodeur VLC pour ARM sous LGPL. Notices dans assets/licences.",
                );
                for s in [
                    "Maintenir OK pour ouvrir les actions du titre",
                    "Rouge   Favori ou recalage en lecture",
                    "Vert   Filtres ou pistes audio",
                    "Jaune   Recherche ou sous-titres",
                    "Lecture   Lire sans ouvrir la fiche",
                    "Page ±   Parcourir la liste plus vite",
                    "Menu   Options pendant la lecture",
                    "Les liens de votre fournisseur restent sur cet appareil",
                ] {
                    m.row(s, Back);
                }
            }
            Page::Tracks(_) => return,
            _ => self.settings_menu(&mut m),
        }
        m.empty();
        self.menu.push(m);
    }
    pub(super) fn tracks(&mut self, env: &mut JNIEnv, sub: bool) -> Result<()> {
        if let Some(player) = self.player.as_ref() {
            let mut m = Menu::new(Page::Tracks(sub));
            m.head(
                if sub { "Sous-titres" } else { "Pistes audio" },
                "Aucune piste supplémentaire si la liste est vide.",
            );
            for (id, name) in player.tracks(env, sub)? {
                let choice = crate::tracks::Choice::from_track(id, &name);
                m.row(name, Command::Track(sub, id, choice));
            }
            m.empty();
            self.menu.push(m);
        } else {
            self.note = "Sélection des pistes disponible avec VLC sur ARM.".into();
        }
        Ok(())
    }
    fn rebuild(&mut self) {
        if let Some(old) = self.menu.pop() {
            self.push(old.page);
            if let Some(new) = self.menu.last_mut() {
                if !matches!(old.page, Page::Dock) || self.browser.catalog.items.is_empty() {
                    let target = match old.rows.get(old.selected) {
                        Some((_, Command::Open(Page::Folder(id)))) => new.rows.iter().position(|(_, action)| matches!(action, Command::Open(Page::Folder(next)) if id == next)),
                        _ => None,
                    };
                    new.selected = target
                        .unwrap_or(old.selected)
                        .min(new.rows.len().saturating_sub(1));
                }
            }
        }
    }
    fn back(&mut self, env: &mut JNIEnv) -> Result<()> {
        if let Some(m) = self.menu.pop() {
            if matches!(m.page, Page::Quick) {
                return Ok(());
            }
            if matches!(m.page, Page::Classify | Page::Directory) {
                self.scan = self.previous_scan.take()
            }
            if self.menu.is_empty()
                && matches!(m.page, Page::Library | Page::MediaSources | Page::Dock)
            {
                self.save();
                env.call_method(&self.view.activity, "finish", "()V", &[])?;
            }
            if matches!(m.page, Page::RecoverVersion) {
                self.recovery = Default::default();
            }
            if matches!(m.page, Page::Pair) {
                self.pending_backup = None;
            }
            if matches!(m.page, Page::Add) {
                self.options = Default::default();
                self.login = Default::default();
            }
            if self.menu.is_empty() && self.play.is_none() {
                self.refresh();
            }
            if !matches!(
                self.menu.last().map(|m| m.page),
                Some(Page::Tracks(_)) | None
            ) {
                self.rebuild();
                if let (Some((_, Command::PinCategory(name))), Some(parent)) =
                    (m.rows.get(m.selected), self.menu.last_mut())
                {
                    parent.focus_category(name);
                }
            }
        } else if let Some(parent) = self.parent.take() {
            self.browser = parent;
            self.refresh();
            self.timer_mode();
        } else if !self.browser.query.is_empty() || self.selection.deck != Deck::All {
            self.reset(0, Deck::All);
        } else {
            self.home();
        }
        Ok(())
    }
    fn reset(&mut self, filter: usize, deck: Deck) {
        let selection = Selection::for_room(&self.house.current, &self.scope, filter, deck);
        self.browse_with(filter, selection, String::new());
    }
    fn browse_with(&mut self, filter: usize, selection: Selection, query: String) {
        self.leave_details();
        self.menu.clear();
        self.browser.batch = Default::default();
        self.browser.toolbar = None;
        self.browser.query = query;
        self.browser.selected = 0;
        self.selection = selection;
        self.browser.filter = filter;
        self.browser.matches.clear();
        self.refresh();
    }
    fn edit(&mut self, field: Field) {
        self.field = field;
        let value = match field {
            Field::Search => self.root().query.clone(),
            Field::Rename(i) => self
                .house
                .current
                .folders
                .get(i)
                .map(|f| f.name.clone())
                .unwrap_or_default(),
            Field::SourceName(i) => self.source_name(i),
            Field::NewSourceName => self.options.name.clone(),
            Field::Title => self
                .browser
                .current()
                .map(|i| self.house.current.title(i).to_owned())
                .unwrap_or_default(),
            _ => String::new(),
        };
        self.entry = Some(Entry {
            value,
            search: field == Field::Search,
            row: if matches!(field, Field::Pin | Field::Unlock(_)) {
                2
            } else {
                0
            },
            ..Default::default()
        });
    }
    fn switch(&mut self, n: usize, pin: &str) {
        match self.house.switch(n, pin, epoch()) {
            Ok(()) => {
                self.reset(0, Deck::All);
                self.movie = None;
                self.browser.extra = None;
                self.images.cancel();
                self.art.clear();
                self.art_order.clear();
                self.clear_guide();
                self.home();
            }
            Err(reason) => self.note = reason,
        }
        self.save();
    }
    fn submit_field(&mut self, env: &mut JNIEnv, raw: &str) -> Result<()> {
        let name = || label(raw).ok_or("Choisissez un nom de 1 à 60 caractères, sans adresse.");
        match self.field {
            Field::Address => return self.submit(env, raw),
            Field::NewSourceName => {
                if raw.trim().is_empty() {
                    self.options.name.clear()
                } else if let Some(name) = label(raw) {
                    self.options.name = name
                } else {
                    self.note = "Nom invalide.".into()
                }
                return Ok(());
            }
            Field::Search => {
                self.leave_details();
                self.browser.query = raw.trim().chars().take(256).collect();
                self.browser.matches.clear();
                self.browser.selected = 0;
                self.refresh();
                self.menu.clear();
                return Ok(());
            }
            Field::Server => {
                match Source::parse(raw.trim()) {
                    Ok(Source::Playlist(s)) if remote(&s) && !s.contains(['?', '#']) => {
                        self.login.0 = Zeroizing::new(s);
                        self.edit(Field::User);
                    }
                    _ => self.note = "Adresse de serveur invalide.".into(),
                }
                return Ok(());
            }
            Field::User => {
                if !raw.trim().is_empty() {
                    self.login.1 = Zeroizing::new(raw.trim().into());
                    self.edit(Field::Password);
                } else {
                    self.login = Default::default();
                    self.note = "Identifiant requis.".into();
                }
                return Ok(());
            }
            Field::Password => {
                let (base, user) = std::mem::take(&mut self.login);
                if !raw.is_empty() && raw.len() <= 1024 && user.len() <= 1024 {
                    return self.add_source(
                        env,
                        Source::Xtream {
                            server: base.trim_end_matches('/').into(),
                            username: user.to_string(),
                            password: raw.into(),
                        },
                    );
                }
                self.note = "Identifiants invalides.".into();
                return Ok(());
            }
            Field::Tmdb => {
                if !self.house.current.child {
                    let key = raw.trim();
                    self.note = if !dock_core::online::valid_tmdb(key) {
                        "Une clé TMDB fait 32 caractères, chiffres et lettres de a à f."
                    } else if crate::keystore::save_tmdb(&env.get_java_vm()?, &self.dir, key)
                        .is_ok()
                    {
                        "Clé enregistrée sur cet appareil."
                    } else {
                        "Enregistrement impossible."
                    }
                    .into();
                    self.rebuild();
                }
                return Ok(());
            }
            Field::Guide => {
                if self.source.is_some() {
                    let url = if raw.trim().is_empty() {
                        None
                    } else if remote(raw.trim()) && raw.len() < 32000 {
                        Some(raw.trim().into())
                    } else {
                        self.note = "Lien XMLTV invalide.".into();
                        return Ok(());
                    };
                    if self.house.current.child || url == self.guide_url {
                        return Ok(());
                    }
                    // Changing an EPG address never starts a catalogue import.
                    let mirrored =
                        self.guide_url.is_some() && self.guide_url == self.root().catalog.guide_url;
                    if let Some(slot) = self.house.slot {
                        let dir = self.dir.clone();
                        let mut vm = env.get_java_vm()?;
                        self.loading = "Enregistrement du guide XMLTV…";
                        self.waiting = worker(move || {
                            let (draft, stale) =
                                cache::set_guide(&dir, slot, url.clone(), mirrored, &mut vm)
                                    .map_err(|_| "Le guide précédent est conservé.")?;
                            Ok(Loaded::GuideSetting(slot, url, draft, stale))
                        });
                        self.timer_mode();
                    }
                }
            }
            Field::Unlock(i) => {
                self.switch(i, raw);
                return Ok(());
            }
            Field::Pin => {
                self.note = if self.house.set_pin(raw) {
                    "Code parental enregistré.".into()
                } else {
                    "Le code doit contenir 4 à 8 chiffres.".into()
                };
            }
            Field::Member(child) => {
                if let Err(e) = self.house.add(raw, child) {
                    self.note = e;
                }
            }
            Field::Title if raw.trim().is_empty() => {
                if let Some(it) = self.browser.current() {
                    self.house.current.titles.remove(&it.id);
                }
            }
            field => {
                let Ok(name) = name() else {
                    self.note = "Nom invalide.".into();
                    return Ok(());
                };
                let p = &mut self.house.current;
                match field {
                    Field::Title => {
                        if let Some(it) = self.browser.current() {
                            p.titles.insert(it.id.clone(), name);
                        }
                    }
                    Field::SourceName(slot) => {
                        self.house.names.insert(slot, name);
                    }
                    Field::NewFolder(section, parent) => {
                        if p.folders.len() < 490 {
                            let ids =
                                if matches!(self.menu.last().map(|m| m.page), Some(Page::Organize))
                                {
                                    self.browser
                                        .current()
                                        .map(|i| vec![i.id.clone()])
                                        .unwrap_or_default()
                                } else {
                                    vec![]
                                };
                            p.folders.push(Folder {
                                section,
                                parent,
                                name,
                                ids,
                            });
                        } else {
                            self.note = "Limite de dossiers atteinte.".into();
                        }
                    }
                    Field::Rename(i) => {
                        if let Some(f) = p.folders.get_mut(i) {
                            f.name = name;
                        }
                    }
                    Field::Rule => {
                        let kind = match self.browser.filter {
                            1 => Kind::Live,
                            2 => Kind::Movie,
                            _ => Kind::Series,
                        };
                        if p.smart.len() < 100 {
                            p.smart.push(Rule {
                                name,
                                text: checked_text(&self.browser.query, 256).unwrap_or_default(),
                                criteria: self.selection.criteria.clone(),
                                languages: self.selection.languages.clone(),
                                countries: self.selection.countries.clone(),
                                disabled: false,
                                bound: String::new(),
                                kind,
                                language: String::new(),
                                watched: self.selection.watched,
                                sort: self.selection.sort,
                            });
                            self.note = "Recherche ajoutée à vos dossiers.".into();
                        }
                    }
                    _ => {}
                }
            }
        }
        self.save();
        self.rebuild();
        Ok(())
    }
    fn confirm(&mut self, env: &mut JNIEnv, action: Confirm) -> Result<()> {
        if self.house.current.child
            && !matches!(
                action,
                Confirm::Purge | Confirm::Folder(_) | Confirm::Rule(_)
            )
        {
            return Ok(());
        }
        match action {
            Confirm::Remove(i) => {
                self.remove(i);
                return Ok(());
            }
            Confirm::ClearTmdb => {
                self.note =
                    if std::fs::remove_file(self.dir.join(crate::keystore::TMDB_FILE)).is_ok() {
                        "Clé retirée."
                    } else {
                        "Suppression impossible."
                    }
                    .into();
                self.menu.pop();
                self.rebuild();
            }
            Confirm::Purge => {
                self.house.current.purge();
                self.refresh();
                self.menu.pop();
                self.rebuild();
                self.note = "Historique effacé.".into();
            }
            Confirm::Profile(i) => {
                if i < self.house.others.len() {
                    let removed = self.house.others.remove(i);
                    if self.house.save(&self.dir).is_err() {
                        self.house.others.insert(i, removed);
                        self.note = "Retrait du profil impossible.".into();
                        return Ok(());
                    }
                    for root in &removed.locations {
                        self.release_unshared(env, &root.tree);
                    }
                }
                self.home();
                self.push(Page::Profiles);
                return Ok(());
            }
            Confirm::Folder(i) => {
                let folders = &mut self.house.current.folders;
                if i < folders.len() {
                    folders.remove(i);
                    self.house.current.dock.forget_folder(i);
                    for f in folders.iter_mut() {
                        if let Some(p) = f.parent {
                            f.parent = if p == i {
                                None
                            } else {
                                Some(if p > i { p - 1 } else { p })
                            };
                        }
                    }
                }
                self.reset(0, Deck::All);
                self.home();
                self.push(Page::Folders(None));
            }
            Confirm::Rule(i) => {
                let rules = &mut self.house.current.smart;
                if i < rules.len() {
                    rules.remove(i);
                }
                self.home();
                self.push(Page::Folders(None));
            }
            Confirm::Export => {
                {
                    let blank = Source::Playlist(String::new());
                    let source = self.source.as_deref().unwrap_or(&blank);
                    let bytes = backup::export(&self.house, source, &self.root().catalog, epoch());
                    self.note = match bytes {
                        Ok(s) if s.len() <= 400000 => {
                            self.view.copy(env, &s)?;
                            "Bibliothèque copiée.".into()
                        }
                        Ok(_) => "Export trop grand pour le presse-papiers Android.".into(),
                        Err(e) => e,
                    };
                }
                self.menu.pop();
            }
        }
        self.save();
        Ok(())
    }
    fn play_item(&mut self, env: &mut JNIEnv, resume: bool) -> Result<()> {
        if self.selection.deck == Deck::Hidden {
            return Ok(());
        }
        if let Some(item) = self
            .browser
            .effective(&self.house.current, &self.scope)
            .cloned()
        {
            if item.kind == Kind::Series {
                self.episodes(item);
            } else {
                self.start(env, item, resume)?;
            }
        }
        Ok(())
    }
    fn changed_lists(&mut self, env: &mut JNIEnv) -> Result<()> {
        self.staged_bar = None;
        self.bar = Bar::build(self.root(), &self.house.current, &self.scope);
        self.save();
        self.back(env)
    }
    fn handle(&mut self, env: &mut JNIEnv, command: Command) -> Result<()> {
        use Command::*;
        match command {
            NewSource(format) => {
                self.format = format;
                self.push(Page::Add)
            }
            ReturnHome => self.home(),
            AllRecent => self.browse_with(
                0,
                Selection {
                    sort: 4,
                    ..Default::default()
                },
                String::new(),
            ),
            PickTree(_) | ScanFolder(_) | ClassifyAs(_) | IncludeChildren | AttachFolder
            | DetachFolder(_) | LocalVideo(_) | Drive(_) | Pair(_) => {
                self.media_action(env, command)?
            }
            Open(Page::Tracks(sub)) => self.tracks(env, sub)?,
            Open(page) => self.push(page),
            Back => self.back(env)?,
            Batch(action) => {
                self.browser.batch.apply(
                    action,
                    &mut self.house.current,
                    &self.browser.catalog,
                    &self.scope,
                );
                self.menu.clear();
                self.browser.toolbar = None;
                self.save();
                self.refresh();
            }
            Browse => {
                self.menu.clear();
                self.refresh();
            }
            Edit(field) => self.edit(field),
            Select(filter, deck) => self.reset(filter, deck),
            Jump(index) => self.jump(env, index, false)?,
            Demo => self.demo(),
            PickFile => self.choose_file(env, false)?,
            PickVideo => self.choose_file(env, true)?,
            ToggleKeep => self.options.volatile = !self.options.volatile,
            ToggleFormat => self.options.mpeg = !self.options.mpeg,
            Paste => {
                let s = Zeroizing::new(self.view.clipboard(env)?);
                self.submit(env, &s)?;
            }
            Source(i, refresh) => self.restore(env, i, refresh)?,
            LastLive => {
                self.browse_with(1, Selection::default(), String::new());
                if let Some(i) =
                    self.browser.matches.iter().position(|&i| {
                        self.browser.catalog.items[i].id == self.house.current.last_live
                    })
                {
                    self.switch_item(env, i)?;
                } else {
                    self.note = "Dernière chaîne absente de cette sélection.".into();
                }
            }
            Play(resume) => self.play_item(env, resume)?,
            StartIndex(i) => self.switch_item(env, i)?,
            Guide => {
                self.open_grid(env)?;
                if self.play.is_some() {
                    self.open_archive(true);
                }
            }
            TryVersion(id) => {
                // Permission and identity are checked again at confirmation.
                if let Some(choice) = self
                    .recovery
                    .choices(&self.browser, &self.house.current, &self.scope)
                    .into_iter()
                    .find(|c| c.item.id == id)
                {
                    self.start_at(env, choice.item.clone(), choice.at)?;
                } else {
                    self.note = "Version indisponible.".into();
                    self.back(env)?;
                }
            }
            Version(request) => {
                if request.apply(&self.browser, &mut self.house.current, &self.scope) {
                    self.save();
                    self.menu.pop();
                    while self
                        .menu
                        .last()
                        .is_some_and(|m| matches!(m.page, Page::Tools | Page::Item))
                    {
                        self.menu.pop();
                    }
                    if let Some(item) = self.browser.current().cloned() {
                        self.details(&item);
                    }
                } else {
                    self.note = "Version indisponible.".into();
                    self.back(env)?;
                }
            }
            Trailer => self.trailer(env)?,
            SearchFilm => self.search_film(env),
            Favorite | Pin | Follow | Hide | HideGroup | See | Grant(_) | Save(_) => {
                if let Some(item) = self.browser.current() {
                    let p = &mut self.house.current;
                    match command {
                        Favorite => p.library.favorite(&item.id),
                        Pin if !self.browser.episodes => {
                            if !p.dock.toggle(&item.id) {
                                self.note = "Limite de raccourcis atteinte.".into();
                            }
                        }
                        Follow => {
                            if p.follows.remove(&item.id).is_none() {
                                let name = label(&item.title).unwrap_or_else(|| "Série".into());
                                p.follows.insert(
                                    item.id.clone(),
                                    super::super::house::Follow {
                                        name,
                                        ..Default::default()
                                    },
                                );
                            }
                        }
                        Hide if !p.child => toggle(&mut p.hidden, &item.id),
                        HideGroup if !p.child => {
                            let key = (self.scope.clone(), item.group.clone());
                            if !p.groups.remove(&key) {
                                p.groups.insert(key);
                            }
                        }
                        See => p.toggle_seen(&item.id),
                        Grant(i) if !p.child => {
                            if let Some(u) = self.house.others.get_mut(i).filter(|u| u.child) {
                                toggle(&mut u.allowed, &item.id);
                            }
                        }
                        Save(i) => {
                            if let Some(f) = p.folders.get_mut(i) {
                                f.toggle(&item.id);
                            }
                        }
                        _ => {}
                    }
                    self.save();
                    if matches!(command, Hide | HideGroup) {
                        self.menu.clear();
                    }
                    if self.menu.is_empty() {
                        self.refresh();
                    } else {
                        self.rebuild();
                    }
                }
            }
            Rule(i) => {
                if let Some(mut r) = self.house.current.smart.get(i).cloned() {
                    let query = std::mem::take(&mut r.text);
                    self.browse_with(kind_filter(r.kind), Selection::from_rule(r), query);
                }
            }
            Switch(i) => {
                if self.house.current.child {
                    self.edit(Field::Unlock(i))
                } else {
                    self.switch(i, "")
                }
            }
            PinCategory(name) => self.change_category(Some(name)),
            ResetCategories => self.change_category(None),
            MoveList(i, delta) => {
                if self.house.current.move_list(i, delta) {
                    self.changed_lists(env)?;
                }
            }
            PinList(i) => {
                self.house.current.pin_list(i);
                self.changed_lists(env)?;
            }
            Facet(LANGUAGE | COUNTRY, code) => {
                if let Some(menu) = self.menu.last_mut() {
                    menu.regions.toggle(code);
                    menu.mark_regions(self.house.current.settings.language);
                }
            }
            ApplyFacet(k) => {
                let Some(menu) = self.menu.pop() else {
                    return Ok(());
                };
                let filter = self.root().filter;
                self.leave_details();
                let codes = menu.regions.0;
                if self.selection.deck == Deck::All {
                    self.house
                        .current
                        .remember_region(&self.scope, filter, k, &codes);
                    self.save();
                }
                if k == COUNTRY {
                    self.selection.countries = codes;
                } else {
                    self.selection.languages = codes;
                }
                self.selection.group.clear();
                self.menu.clear();
                self.browser.selected = 0;
                self.refresh();
            }
            Facet(_, v) => {
                self.selection.group = v;
                self.menu.pop();
                self.browser.selected = 0;
                if self.menu.is_empty() {
                    self.refresh();
                } else {
                    self.rebuild();
                }
            }
            Genre(_) | Year(_) => {
                match command {
                    Genre(v) => self.selection.criteria.genre = v,
                    Year(year) => self.selection.criteria.set_year(year),
                    _ => {}
                }
                self.menu.clear();
                self.browser.selected = 0;
                self.refresh();
            }
            Sort => {
                self.selection.sort = (self.selection.sort.min(6) + 1) % 7;
                self.rebuild();
            }
            Watch => {
                self.selection.watched = (self.selection.watched + 1) % 4;
                self.rebuild();
            }
            Clear => {
                let filter = self.root().filter;
                self.house.current.clear_regions(&self.scope, filter);
                self.save();
                self.reset(0, Deck::All)
            }
            Run(action) => self.confirm(env, action)?,
            Import => {
                let data = Zeroizing::new(self.view.clipboard(env)?);
                match backup::Preview::parse(data.as_bytes()) {
                    Ok(v) => {
                        self.pending_backup = Some(v);
                        self.push(Page::Pair);
                    }
                    Err(e) => self.note = e,
                }
            }
            Pref(which) => self.preference(env, which)?,
            Track(sub, id, choice) => {
                if let Some(v) = self.player.as_mut() {
                    self.note = if v.track(env, sub, id)? {
                        v.pending_tracks[sub as usize] = 0;
                        if let (Some(choice), Some(p)) = (choice, self.play.as_ref()) {
                            if !self.house.current.settings.private {
                                self.house.current.tracks.remember(
                                    &p.item,
                                    self.parent.as_ref().and_then(Browser::current),
                                    sub,
                                    choice,
                                );
                            }
                        }
                        "Piste sélectionnée.".into()
                    } else {
                        "Piste indisponible.".into()
                    };
                    self.menu.clear();
                    if let Some(p) = self.play.as_mut() {
                        p.show_until = Instant::now() + Duration::from_secs(4);
                    }
                }
            }
            Resync => self.resync(env)?,
            Restart => self.restart(env)?,
            Season(name) => {
                let b = &mut self.browser;
                b.matches = (0..b.catalog.items.len())
                    .filter(|&i| name.is_empty() || season(&b.catalog.items[i]) == name)
                    .collect();
                b.selected = 0;
                self.menu.clear();
            }
        }
        Ok(())
    }
    fn jump(&mut self, env: &mut JNIEnv, index: usize, play: bool) -> Result<()> {
        let Some(item) = self
            .root()
            .catalog
            .items
            .get(index)
            .filter(|it| self.house.current.visible(it, &self.scope))
            .cloned()
        else {
            return Ok(());
        };
        self.shelf = None;
        // A direct title shortcut must still open outside the saved filter.
        self.browse_with(kind_filter(item.kind), Selection::default(), String::new());
        if let Some(at) = self.browser.work_position(index) {
            self.browser.selected = at;
            if play || item.kind == Kind::Live {
                self.play_item(env, true)?;
            } else {
                self.details(&item);
            }
        } else {
            self.note = "Titre indisponible avec les réglages actuels.".into();
        }
        Ok(())
    }
    fn dock_key(&mut self, env: &mut JNIEnv, key: i32, fresh: bool) -> Result<()> {
        let loaded = !self.browser.catalog.items.is_empty();
        let Some(m) = self.menu.last_mut() else {
            return Ok(());
        };
        let key = if matches!(m.page, Page::Quick) {
            let settings = &self.house.current.settings;
            remote::in_bar(settings.dock_side, settings.dock_top, key)
        } else {
            key
        };
        let index = m.selected.saturating_sub(1);
        let Some(tile) = self.bar.tiles.get(index) else {
            return Ok(());
        };
        if let Some(i) = self.shelf {
            match key {
                4 | 19..=22 => {
                    self.shelf = tile.step(Some(i), key, fresh);
                    if !self.house.current.settings.private {
                        tile.remember(&self.browser, &mut self.house.current.dock, self.shelf);
                    }
                }
                82 | 186 => {
                    self.shelf = None;
                    self.push(Page::Home);
                }
                23 | 66 | 85 | 126 => {
                    if let Some(&j) = tile.items.get(i) {
                        self.jump(env, j, matches!(key, 85 | 126))?;
                    }
                }
                _ => {}
            }
            return Ok(());
        }
        match key {
            4 => self.back(env)?,
            19 if !loaded => m.selected = 0,
            19 if !tile.items.is_empty() => {
                self.shelf = if self.house.current.settings.private {
                    Some(0)
                } else {
                    tile.entry(&self.browser, &self.house.current.dock)
                }
            }
            186 if self.bar.editable.contains(&tile.key) && m.selected > 0 => {
                self.house.current.dock.focus = Some(tile.key.clone());
                self.push(Page::Order)
            }
            19 | 82 | 186 => self.push(Page::Home),
            20..=22 if m.selected == 0 => {
                m.selected = 1;
                self.house.current.dock.focus = Some(tile.key.clone());
            }
            21 | 22 => {
                let at = self.bar.shift(index, key, fresh);
                m.selected = at + 1;
                self.house.current.dock.focus = Some(self.bar.tiles[at].key.clone());
            }
            23 | 66 | 85 | 126 => {
                if let Some((_, a)) = m.rows.get(m.selected).cloned() {
                    if m.selected > 0 {
                        self.house.current.dock.focus = Some(tile.key.clone());
                    }
                    if let Command::Jump(at) = a {
                        self.jump(env, at, matches!(key, 85 | 126))?;
                    } else {
                        self.handle(env, a)?;
                    }
                }
            }
            84 | 185 if loaded => self.edit(Field::Search),
            _ => {}
        }
        Ok(())
    }
    fn order_key(&mut self, key: i32) -> bool {
        let Some(m) = self
            .menu
            .last_mut()
            .filter(|m| matches!(m.page, Page::Order))
        else {
            return false;
        };
        let Some(delta) = (match key {
            21 => Some(-1),
            22 => Some(1),
            _ => None,
        }) else {
            return false;
        };
        let i = m.selected;
        let j = i.saturating_add_signed(delta);
        let keys = &self.bar.editable;
        if let (Some(a), Some(b)) = (keys.get(i), keys.get(j)) {
            if i != j && self.house.current.dock.swap(a, b) {
                self.house.current.dock.focus = Some(a.clone());
                self.bar.editable.swap(i, j);
                m.rows.swap(i, j);
                m.selected = j;
                self.save();
            }
        }
        true
    }
    pub(super) fn button(&mut self, env: &mut JNIEnv, code: i32, fresh: bool) -> Result<()> {
        if let Some(action) = self.bind_key {
            if !fresh {
                return Ok(());
            }
            if matches!(code, 4 | 111) {
                self.bind_key = None;
                self.note.clear();
            } else if self.house.current.settings.remote.bind(code, action) {
                self.bind_key = None;
                self.note = "Télécommande mémorisée".into();
                self.save();
                self.rebuild();
            } else {
                self.note = "Touche réservée ou six touches déjà associées".into();
            }
            return self.draw(env);
        }
        let key = if self.entry.is_some() && code != 111 {
            code
        } else {
            self.house.current.settings.remote.map(code)
        };
        if !fresh && !matches!(key, 19..=22 | 67 | 89 | 90 | 92 | 93) {
            return Ok(());
        }
        self.key(env, key, fresh)
    }
    pub(super) fn key(&mut self, env: &mut JNIEnv, key: i32, fresh: bool) -> Result<()> {
        self.note.clear();
        if self.blocked {
            if key == 4 {
                env.call_method(&self.view.activity, "finish", "()V", &[])?;
            }
            return Ok(());
        }
        if self.waiting.is_some() {
            if self.loading == "Écriture de la sauvegarde…" {
                return Ok(());
            }
            if key == 4 || (fresh && matches!(key, 23 | 66)) {
                let movie = self.loading.contains("film");
                self.waiting = None;
                self.restoring = None;
                self.lookup = None;
                self.timer_mode();
                self.note = "Chargement annulé.".into();
                if movie {
                    self.push(Page::Item);
                }
                return self.draw(env);
            }
            return Ok(());
        }
        if key == 86 && self.entry.is_none() && self.play.is_some() {
            return self.stop(env);
        }
        if self.grid.is_some() {
            return self.grid_key(env, key);
        }
        if let Some(Page::Studio(mut state)) = self.menu.last().map(|m| m.page) {
            use crate::scene::studio::Event;
            let event = state.key(key, &mut self.house.current.settings);
            if event == Event::Close {
                self.back(env)?;
            } else {
                self.menu.pop();
                self.push(Page::Studio(state));
                if event == Event::Save {
                    self.save();
                }
            }
            return self.draw(env);
        }
        if self.entry.is_none() && self.play.is_none() {
            if let (Some(source), Some(ch)) = (
                self.source.as_deref(),
                self.parent
                    .as_ref()
                    .and_then(Browser::current)
                    .filter(|it| it.kind == Kind::Live),
            ) {
                self.browser.update_guide(source, ch, epoch() as i64);
            }
            if matches!(key, remote::HOME..=remote::SETTINGS) {
                if self.browser.catalog.items.is_empty()
                    && !matches!(key, remote::HOME | remote::SETTINGS)
                {
                    self.push(if self.house.current.child {
                        Page::Profiles
                    } else {
                        Page::MediaSources
                    });
                } else {
                    match key {
                        remote::HOME => self.home(),
                        remote::SETTINGS => self.push(Page::Settings),
                        n => self.reset((n - remote::LIVE + 1) as usize, Deck::All),
                    }
                }
                return self.draw(env);
            }
            if self.menu.is_empty() && !self.browser.episodes {
                let s = &self.house.current.settings;
                let b = &self.browser;
                if let Some(tool) = b.toolbar {
                    match key {
                        19 if fresh && s.dock_top && s.dock_side == 0 && !b.batch.active => {
                            self.browser.toolbar = None;
                            self.push(Page::Quick);
                        }
                        4 | 20 => self.browser.toolbar = None,
                        21 | 22 => {
                            self.browser.toolbar = Some(tool.advance(
                                self.house.current.child,
                                crate::scene::room(b) == 0,
                                key == 22,
                            ))
                        }
                        23 | 66 | 85 | 126 => {
                            self.browser.toolbar = None;
                            match tool {
                                Tool::Query => self.edit(Field::Search),
                                Tool::Filters => self.push(Page::Filter),
                                Tool::Several if !self.house.current.child => {
                                    if self.browser.batch.active {
                                        self.push(Page::Several);
                                    } else {
                                        self.browser.batch.active = true;
                                    }
                                }
                                Tool::Order => {
                                    self.selection.sort = match self.selection.sort {
                                        0 => 1,
                                        1 if self.browser.matches.iter().any(|&i| {
                                            self.browser.catalog.items[i].added_on.is_some()
                                        }) =>
                                        {
                                            4
                                        }
                                        _ => 0,
                                    };
                                    self.refresh();
                                }
                                Tool::Refresh if !self.house.current.child => {
                                    if let Some(slot) = self.house.slot {
                                        self.restore(env, slot, true)?;
                                    } else {
                                        self.refresh()
                                    }
                                }
                                Tool::Axis => {
                                    self.house.current.settings.horizontal = !s.horizontal;
                                    self.save();
                                }
                                _ => {}
                            }
                        }
                        _ => {}
                    }
                    return self.draw(env);
                }
                if b.batch.active {
                    match key {
                        4 | 82 | 186 => {
                            self.push(Page::Several);
                            return self.draw(env);
                        }
                        23 | 66 => {
                            if let Some(&n) = b.matches.get(b.selected) {
                                self.browser.batch.toggle(n);
                            }
                            return self.draw(env);
                        }
                        19..=22 | 92 | 93 | 166 | 167 => {}
                        _ => return Ok(()),
                    }
                }
                if fresh
                    && key == 19
                    && crate::browse_grid::Grid::for_settings(b, s)
                        .neighbour(b.selected, b.matches.len(), 19)
                        .is_none()
                {
                    self.browser.toolbar = Some(if b.batch.active {
                        Tool::Several
                    } else {
                        Tool::Query
                    });
                    return self.draw(env);
                }
                let at_edge = fresh
                    && crate::browse_grid::Grid::for_settings(b, s).edge(
                        s.dock_side,
                        s.dock_top,
                        key,
                        b.selected,
                        b.matches.len(),
                    );
                if (key == remote::DOCK || at_edge) && !b.batch.active {
                    self.shelf = None;
                    self.push(Page::Quick);
                    return self.draw(env);
                }
                if key == remote::ZONES {
                    self.push(Page::Facet(0));
                    return self.draw(env);
                }
            }
        }
        // The native fallback is a vertical list even when the Dock is on
        // a side. Only remap the keys for a visible WebView fan.
        if self.entry.is_none()
            && self.play.is_none()
            && self
                .menu
                .last()
                .is_some_and(|m| matches!(m.page, Page::Fan(_)))
            && matches!(key, 19..=22 | 92 | 93 | 166 | 167)
            && self.view.web.as_ref().is_some_and(|w| !w.broken.get())
        {
            let quick = self.menu.iter().any(|m| matches!(m.page, Page::Quick));
            let axis = crate::dock::FanDirection::from_dock(&self.house.current.settings, quick);
            if let Some(m) = self.menu.last_mut() {
                let next = axis.step(m.selected, m.rows.len(), key);
                if next == m.selected {
                    return Ok(());
                }
                m.selected = next;
            }
            return self.draw(env);
        }
        if let Some(editor) = self.entry.as_mut() {
            match editor.remote(key) {
                EditAction::Continue => {}
                EditAction::Cancel => {
                    let _ = Zeroizing::new(std::mem::take(&mut editor.value));
                    self.entry = None;
                    self.login = Default::default();
                }
                EditAction::Paste => {
                    let value = Zeroizing::new(self.view.clipboard(env)?);
                    if editor.value.len() + value.len() <= 32000 {
                        editor.value.push_str(&value);
                    }
                }
                EditAction::Submit => {
                    if let Some(editor) = self.entry.take() {
                        self.submit_field(env, &Zeroizing::new(editor.value))?;
                    }
                }
            }
        } else if self
            .menu
            .last()
            .is_some_and(|m| matches!(m.page, Page::Dock | Page::Quick))
        {
            self.dock_key(env, key, fresh)?;
        } else if self.order_key(key) || self.category_key(key) {
            return self.draw(env);
        } else if let Some(m) = self.menu.last_mut() {
            if let Some(layout) = m
                .page
                .library()
                .filter(|_| self.view.web.as_ref().is_some_and(|w| !w.broken.get()))
            {
                if matches!(m.page, Page::Pair) && matches!(key, 92 | 93 | 166 | 167) {
                    let pages = self
                        .pending_backup
                        .as_ref()
                        .map_or(0, |p| p.summaries().len().div_ceil(3));
                    m.preview_page = m
                        .preview_page
                        .saturating_add_signed(if matches!(key, 92 | 166) { -1 } else { 1 })
                        .min(pages.saturating_sub(1));
                    return self.draw(env);
                }
                if matches!(key, 19..=22 | 92 | 93 | 166 | 167) {
                    m.selected = layout.step(m.selected, m.rows.len(), key, &self.bar);
                    return self.draw(env);
                }
            }
            if let Some(direction) = crate::house::choices::Direction::from_key(key) {
                if let Some((_, Command::Pref(choice))) = m.rows.get(m.selected) {
                    let choice = *choice;
                    if choice.horizontal() {
                        self.adjust_preference(env, choice, direction)?;
                        return self.draw(env);
                    }
                }
                if matches!(
                    m.page,
                    Page::Appearance
                        | Page::Graphics
                        | Page::DockPreferences
                        | Page::Remote
                        | Page::Image
                        | Page::Network
                        | Page::Sound
                        | Page::Privacy
                        | Page::Diagnostic
                ) {
                    if key == 21 {
                        self.back(env)?;
                        return self.draw(env);
                    }
                    // Right on a toggle must not jump over six controls.
                    return Ok(());
                }
            }
            if matches!(m.page, Page::Add) && matches!(key, 21 | 22) {
                self.format = (self.format + if key == 21 { 2 } else { 1 }) % 3;
                m.selected = 0;
                self.rebuild();
                return self.draw(env);
            }
            let jump = match key {
                22 if matches!(m.page, Page::Settings) => 0,
                21 if matches!(m.page, Page::Item) => -1,
                22 if matches!(m.page, Page::Item) => 1,
                19 => -1,
                20 => 1,
                21 | 92 | 166 => -(PAGE as isize),
                22 | 93 | 167 => PAGE as isize,
                _ => 0,
            };
            m.selected = m
                .selected
                .saturating_add_signed(jump)
                .min(m.rows.len().saturating_sub(1));
            if matches!(m.page, Page::DockPreferences) {
                m.selected = self.house.current.settings.dock_row(m.selected, jump);
            }
            match key {
                4 => self.back(env)?,
                82 | 186 if !matches!(m.page, Page::Home) && self.play.is_none() => {
                    self.push(Page::Home)
                }
                23 | 66 | 85 | 126 | 22 if key != 22 || matches!(m.page, Page::Settings) => {
                    if let Some((_, a)) = m.rows.get(m.selected).cloned() {
                        if let Command::Jump(i) = a {
                            let resume = matches!(m.page, Page::Library)
                                && (2..2 + self.bar.resume.len()).contains(&m.selected);
                            self.jump(env, i, resume || matches!(key, 85 | 126))?;
                        } else {
                            self.handle(env, a)?;
                        }
                    }
                }
                86 if self.play.is_some() => return self.stop(env),
                _ => {}
            }
        } else if self.play.is_some() {
            return self.play_key(env, key);
        } else {
            let b = &mut self.browser;
            match key {
                4 => self.back(env)?,
                19..=22 if !b.episodes => {
                    let grid =
                        crate::browse_grid::Grid::for_settings(b, &self.house.current.settings);
                    if let Some(i) = grid.neighbour(b.selected, b.matches.len(), key) {
                        b.selected = i;
                    } else if fresh && key == 21 && !b.batch.active {
                        self.push(Page::Facet(0));
                    }
                }
                19..=22 if b.episodes && b.current().is_some_and(|it| it.kind == Kind::Episode) => {
                    b.episode_key(key)
                }
                19 => b.step(-(crate::scene::lanes(b) as isize)),
                20 => b.step(crate::scene::lanes(b) as isize),
                92 | 93 | 166 | 167 => {
                    let step = if b.episodes {
                        PAGE
                    } else {
                        crate::browse_grid::Grid::for_settings(b, &self.house.current.settings)
                            .count()
                    } as isize;
                    b.step(if matches!(key, 92 | 166) { -step } else { step });
                }
                21 | 22 if !b.broadcasts.is_empty() => b.jump_day(key == 22, web::day),
                184 if !b.broadcasts.is_empty() => b.on_air(epoch() as i64),
                21 | 22 => b.step(if key == 21 { -1 } else { 1 }),
                87 | 88 => {
                    if !b.episodes {
                        b.switch(if key == 88 { -1 } else { 1 }, &self.house.current.library);
                        self.selection = Selection::for_room(
                            &self.house.current,
                            &self.scope,
                            b.filter,
                            Deck::All,
                        );
                        self.selection.refine(b, &self.house.current, &self.scope);
                    }
                }
                23 | 66 => {
                    if let Some(item) = b.current().cloned() {
                        if self.selection.deck == Deck::Hidden {
                            self.push(Page::Item);
                        } else if item.kind == Kind::Movie && !b.episodes {
                            self.details(&item);
                        } else {
                            self.play_item(env, true)?;
                        }
                    } else {
                        self.push(Page::Filter);
                    }
                }
                85 | 126 => self.play_item(env, true)?,
                82 | 186 => {
                    if let Some(item) = b.current().cloned() {
                        if self.selection.deck == Deck::Hidden {
                            self.push(Page::Item);
                        } else {
                            self.details(&item);
                        }
                    } else {
                        self.push(Page::Filter);
                    }
                }
                84 | 185 => self.edit(Field::Search),
                35 | 165 | 172 => {
                    if let Some(item) = b.current().cloned() {
                        if item.kind == Kind::Live && self.selection.deck != Deck::Hidden {
                            self.open_grid(env)?;
                        } else {
                            self.details(&item);
                        }
                    }
                }
                183 => match self.house.current.settings.red {
                    1 => self.edit(Field::Search),
                    2 => self.open_grid(env)?,
                    3 => self.home(),
                    _ => self.handle(env, Command::Favorite)?,
                },
                184 => {
                    let page = if b.episodes {
                        Page::Seasons
                    } else {
                        Page::Filter
                    };
                    self.push(page);
                }
                _ => {}
            }
        }
        self.draw(env)
    }
}
