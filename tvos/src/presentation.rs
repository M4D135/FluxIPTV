use super::*;
pub const SCENES: [&[&str]; 7] = [
    &["recherche-1", "recherche-2", "recherche-3"],
    &[
        "tv-1",
        "tv-2",
        "tv-3",
        "direct-regie",
        "direct-stade",
        "direct-studio",
    ],
    &["films-1", "films-2", "films-nocturne"],
    &["series-2", "series-3", "series-cosmos", "series-enquete"],
    &[
        "recherche-2",
        "favoris-bibliotheque",
        "favoris-festival",
        "favoris-vinyles",
    ],
    &["reglages-3", "reglages-1", "reglages-2", "reglages-patch"],
    &["favoris-festival", "store-1", "store-2", "store-3"],
];
pub const SPACE_NAMES: [&str; 7] = [
    "Recherche",
    "Télévision",
    "Films",
    "Séries",
    "Favoris",
    "Réglages",
    "Accueil",
];
pub const FOLDER_ICONS: [&str; 26] = [
    "folder.fill",
    "star.fill",
    "heart.fill",
    "play.fill",
    "tv",
    "film",
    "theatermasks.fill",
    "sportscourt.fill",
    "music.note",
    "gamecontroller.fill",
    "bolt.fill",
    "car.fill",
    "globe",
    "airplane",
    "moon.fill",
    "sun.max.fill",
    "book.fill",
    "camera.fill",
    "leaf.fill",
    "person.2.fill",
    "figure.walk",
    "sparkles",
    "cloud.fill",
    "house.fill",
    "paintpalette.fill",
    "guitars.fill",
];
pub fn destination(tag: isize) -> (&'static str, &'static str, &'static str) {
    match tag {
        11 => ("TV", "tv", "live"),
        12 => ("Films", "film", "movie"),
        13 => ("Séries", "rectangle.stack", "series"),
        10 => ("Recherche", "magnifyingglass", "search"),
        14 => ("Favoris", "star.fill", "favorites"),
        16 => ("Réglages", "gearshape.fill", "settings"),
        9 => ("Bibliothèque", "books.vertical.fill", ""),
        8 => ("Retour", "chevron.backward", ""),
        19 => ("Guide", "calendar", ""),
        15 => ("Récents", "clock", ""),
        66 => ("À reprendre", "play.circle.fill", ""),
        17 => ("Sources", "antenna.radiowaves.left.and.right", ""),
        24 => ("Profils", "person.2.fill", ""),
        _ => ("Autres", "ellipsis.circle", ""),
    }
}
pub fn space(tag: isize) -> usize {
    match tag {
        10..=14 => (tag - 10) as usize,
        15 | 66..=68 => 4,
        16 | 17 => 5,
        _ => 6,
    }
}
impl Tv {
    pub fn scene(&self) -> usize {
        if self.pending.is_some() && loading::is_list(&self.note) {
            return 6;
        }
        match self.desk.screen {
            Panel::Home => 6,
            Panel::Studio => self.desk.theme_space % 7,
            Panel::Settings
            | Panel::Network
            | Panel::Playback
            | Panel::Remote
            | Panel::Profiles
            | Panel::Sources
            | Panel::Connect
            | Panel::AddSource => 5,
            _ => space(self.desk.current),
        }
    }
    pub fn theme(&self) -> (&'static str, u32, u32, &'static str) {
        let s = &self.library.settings;
        let n = s
            .custom_themes
            .get(&self.scene())
            .copied()
            .unwrap_or(s.theme);
        THEMES[n % THEMES.len()]
    }
    pub fn background(&self, which: usize) -> Obj {
        let Some(name) = self.background_name(which, now()) else {
            return NIL;
        };
        let room = asset(&format!("Backdrops/{name}.jpg"));
        if self.desk.screen == Panel::Settings
            && matches!(self.window_skin().0, "Fumé" | "Givre")
            && !is_hd()
            && !unsafe { UIAccessibilityIsReduceTransparencyEnabled() }
        {
            return defocused_room(name, room).unwrap_or(room);
        }
        room
    }
    pub fn slide_tick(&mut self) {
        let t = now();
        if self.wall.is_null()
            || self.layout.wall_second == t
            || self.player.is_some()
            || self.desk.screen == Panel::Studio && !self.desk.studio.full
            || send!(o!(class("UIApplication"),"sharedApplication"),"applicationState";isize) != 0
        {
            return;
        }
        self.layout.wall_second = t;
        let space = self.layout.space;
        let Some(plan) = self.library.settings.plan(space) else {
            return;
        };
        let picture = self.background_name(space, t);
        if picture == self.layout.picture {
            return;
        }
        if !plan.cut && !is_hd() && !unsafe { UIAccessibilityIsReduceMotionEnabled() } {
            let fade = o!(class("CATransition"), "animation");
            v!(fade,"setType:",Obj=>string("fade"));
            v!(fade,"setDuration:",f64=>1.4);
            v!(o!(self.wall,"layer"),"addAnimation:forKey:",Obj=>fade,Obj=>string("slideshow"));
        }
        self.layout.picture = picture;
        v!(self.wall,"setImage:",Obj=>self.background(space));
        self.refresh_ink();
    }
    pub fn background_name(&self, which: usize, t: i64) -> Option<&'static str> {
        if let Some(plan) = self.library.settings.plan(which) {
            return plan.picture(which, t);
        }
        let scenes = SCENES[which % 7];
        let s = &self.library.settings;
        let n = s
            .custom_backdrops
            .get(&which)
            .copied()
            .unwrap_or(s.backdrop)
            % (scenes.len() + 1);
        if n == scenes.len() {
            return None;
        }
        Some(scenes[n])
    }
    pub fn draw(&mut self, tag: isize) {
        // A queued arrow belongs to the old canvas, even when tags are reused.
        self.desk.deferred = None;
        let host = o!(self.root, "view");
        let bounds = send!(host,"bounds";Rect);
        let picker =
            matches!(self.desk.screen, Panel::Facets | Panel::Assign) && self.pending.is_none();
        let preserve = picker || self.desk.stack.iter().any(|entry| entry.0 == Panel::Assign);
        let background = self.layout.picker_background;
        // A tick in a long list must not rebuild the grid or reload artwork.
        // Leave the catalogue in its original superview, outside the focus tree.
        let opening = picker && background.is_null();
        if opening {
            // The focused poster/row must not stay highlighted through the glass.
            if self.layout.custom {
                self.focus = NIL;
                self.highlight();
            }
            v!(self.canvas,"setUserInteractionEnabled:",bool=>false);
            v!(self.canvas,"setAccessibilityElementsHidden:",bool=>true);
            v!(self.cursor_view, "removeFromSuperview");
        } else if !preserve && !background.is_null() {
            v!(background, "removeFromSuperview");
        }
        self.layout = Default::default();
        if preserve {
            self.layout.picker_background = if opening { self.canvas } else { background };
        }
        self.layout.ink.shade = selection_ink::Shade(self.library.settings.shade);
        self.focus = NIL;
        self.fields = [NIL; 5];
        self.focused_tag = tag;
        self.buttons.clear();
        self.banner = NIL;
        self.subhead = NIL;
        self.art.reset();
        self.art.hide_posters = !self.library.settings.artwork;
        self.preview = None;
        self.preview_target = None;
        self.cursor_view = NIL;
        FOCUS.with(|f| f.set(NIL));
        if !opening {
            v!(self.canvas, "removeFromSuperview");
        }
        self.canvas = view(host, "UIView", bounds);
        let c = self.canvas;
        let inset = (self.library.settings.overscan % 4) as f64;
        if inset > 0. {
            scale(c, 1. - 0.025 * inset)
        }
        if picker {
            self.wall = NIL;
            self.status = NIL;
            self.zone_label = NIL;
            v!(c,"setAccessibilityViewIsModal:",bool=>true);
            if self.desk.screen == Panel::Assign {
                v!(self.menu,"setEnabled:",bool=>true);
                self.assignment_sheet();
            } else {
                self.facet_picker();
            }
            return self.finish_draw(false);
        }
        let scene = self.scene();
        let themed = self.theme();
        v!(c,"setBackgroundColor:",Obj=>color(themed.1));
        self.layout.space = scene;
        self.layout.picture = self.background_name(scene, now());
        self.wall = image(c, bounds, self.background(scene), false);
        let home = self.desk.screen == Panel::Home;
        let form = matches!(
            self.desk.screen,
            Panel::Connect | Panel::AddSource | Panel::Authorize | Panel::Pin
        );
        if home {
            // Swift's homeShade runs from leading to trailing. Keep the
            // headline readable without dimming the entire stage equally.
            gradient(c, bounds, &[(0, 0.66), (0, 0.34), (0, 0.10)], true);
            positioned_gradient(
                c,
                bounds,
                &[(0, 0.59), (0, 0.), (0, 0.), (0, 0.125)],
                &[0., 0.19, 0.5, 1.],
                false,
            );
        } else if matches!(
            self.desk.screen,
            Panel::Sources | Panel::Profiles | Panel::AddSource
        ) {
            gradient(
                c,
                bounds,
                &[(0x030711, 0.62), (0x070b15, 0.29), (0x090714, 0.46)],
                true,
            );
            gradient(c, bounds, &[(0, 0.28), (0, 0.), (0, 0.28)], false);
        } else if self.desk.screen == Panel::Settings {
            let dim = is_hd() || unsafe { UIAccessibilityIsReduceTransparencyEnabled() };
            // Slow Apple TVs dim the room instead of running the blur.
            panel(c, bounds, 0, if dim { 0.46 } else { 0.163 }, 0.);
            gradient(c, bounds, &[(0, 0.), (0, 0.), (0, 0.08)], false);
        } else if matches!(self.desk.screen, Panel::Browse | Panel::Guide) {
            gradient(c, bounds, &[(0, 0.), (0, 0.02), (0, 0.17)], false);
        } else if !matches!(self.desk.screen, Panel::Detail | Panel::Episodes) {
            panel(
                c,
                bounds,
                0x061021,
                if self.desk.screen == Panel::Studio {
                    if self.desk.studio.advanced {
                        0.51
                    } else {
                        0.
                    }
                } else {
                    0.68
                },
                0.,
            );
        }
        let will_back = self.pending.is_some()
            || self.desk.dock_move.is_some()
            || self.desk.temp_dock
            || !home && (!form || !self.catalog.items.is_empty() || !self.desk.stack.is_empty());
        v!(self.menu,"setEnabled:",bool=>will_back);
        self.status = lines(
            c,
            rect(87., 1015., 1730., 46.),
            &self.note,
            24.,
            0.22,
            themed.2,
            1,
        );
        self.zone_label = NIL;
        if self.pending.is_some() {
            v!(self.status,"setHidden:",bool=>true);
            self.loading_panel();
        } else if self.desk.screen == Panel::AddSource && !self.library.child {
            self.source_menu()
        } else if matches!(self.desk.screen, Panel::Sources | Panel::Profiles) {
            self.library_manager()
        } else if form {
            self.connection()
        } else if home {
            self.dashboard()
        } else {
            if !matches!(
                self.desk.screen,
                Panel::Browse
                    | Panel::Detail
                    | Panel::Episodes
                    | Panel::Case
                    | Panel::Settings
                    | Panel::Guide
            ) && (self.desk.screen != Panel::Studio || self.desk.studio.advanced)
            {
                self.header();
            }
            match self.desk.screen {
                Panel::Browse => self.catalogue(),
                Panel::Guide => self.guide_grid(),
                Panel::Case => self.case_panel(),
                Panel::Episodes => self.episode_panel(),
                Panel::Detail => self.detail(),
                Panel::Description => self.synopsis(),
                Panel::Programme => self.programme_detail(),
                Panel::Settings
                | Panel::Network
                | Panel::Playback
                | Panel::Studio
                | Panel::Remote => self.settings(),
                _ => self.collection_page(),
            }
            if matches!(self.desk.screen, Panel::Browse | Panel::Settings)
                && (self.library.settings.edge % 5 != 4 || self.desk.temp_dock)
            {
                self.dock(false)
            }
        }
        self.finish_draw(form);
    }
    fn finish_draw(&mut self, form: bool) {
        let c = self.canvas;
        if self.library.settings.pointer && !form && self.pending.is_none() {
            let size = [34., 48., 66.][self.library.settings.pointer_size % 3];
            self.cursor_view = image(
                c,
                rect(self.desk.cursor.x, self.desk.cursor.y, size, size),
                symbol(
                    if self.library.settings.pointer_circle {
                        "circle.fill"
                    } else {
                        "cursorarrow"
                    },
                    0xfcffed,
                ),
                true,
            );
            v!(self.cursor_view,"setUserInteractionEnabled:",bool=>false);
        }
        remote::pointer(!self.cursor_view.is_null());
        if !self.focus.is_null() {
            self.focused_tag = send!(self.focus,"tag";isize);
            self.on_focus(self.focused_tag);
        }
        self.refresh_ink();
        FOCUS.with(|f| f.set(self.focus));
        v!(self.root, "setNeedsFocusUpdate");
        v!(self.root, "updateFocusIfNeeded");
    }
    pub fn add_control(&mut self, button: Obj, tag: isize) {
        v!(button,"setTag:",isize=>tag);
        if self.focus.is_null() || self.focused_tag == tag {
            self.focus = button;
        }
        self.buttons.push((tag, button));
    }
    pub fn input(
        &mut self,
        idx: usize,
        area: Rect,
        hint: &str,
        value: &str,
        secret: bool,
        tag: isize,
    ) {
        let f = field(self.canvas, area, hint, value, secret);
        if matches!(
            self.desk.screen,
            Panel::Browse | Panel::Groups | Panel::Guide | Panel::Facets | Panel::Assign
        ) {
            v!(f,"addTarget:action:forControlEvents:",Obj=>self.root,Obj=>sel("searchReturn:\0"),usize=>1<<19);
        }
        self.fields[idx] = f;
        self.add_control(f, tag);
    }
    pub fn card(&mut self, area: Rect, text: &str, tag: isize, active: bool) -> Obj {
        let b = button(self.canvas, self.root, area, text, tag, active);
        let (_, tint, accent, _) = if self.library.settings.skin_scope % 3 == 1 {
            THEMES[0]
        } else {
            self.theme()
        };
        let shade = if active { accent } else { tint };
        paint(
            b,
            shade,
            if active { 1. } else { 0.88 },
            (area.h / 2.).min(27.),
        );
        let title = o!(b, "titleLabel");
        v!(title,"setAdjustsFontSizeToFitWidth:",bool=>true);
        v!(title,"setMinimumScaleFactor:",f64=>0.7);
        v!(title,"setFont:",Obj=>font(if area.h<65.{24.}else{28.},0.22));
        self.add_control(b, tag);
        b
    }
    fn header(&mut self) {
        let c = self.canvas;
        let accent = self.theme().2;
        self.card(rect(86., 64., 135., 60.), "‹ Retour", 8, false);
        self.card(rect(244., 64., 144., 60.), "Accueil", 9, false);
        let title = match self.desk.screen {
            Panel::Browse => TABS[self.desk.tab],
            Panel::Detail => match self.item().kind {
                Kind::Live => "Chaîne",
                Kind::Movie => "Film",
                Kind::Episode => "Épisode",
                _ => "Série",
            },
            Panel::Groups => "Catégories",
            Panel::Sort => "Trier",
            Panel::Facets => {
                if self.desk.tab == 1 {
                    "Pays"
                } else {
                    "Langues"
                }
            }
            Panel::Guide => "Guide TV",
            Panel::Programme => "Programme",
            Panel::Episodes => "Saisons et épisodes",
            Panel::Network => "Réseau",
            Panel::Studio => "Studio d’apparence",
            Panel::Playback => "Lecture",
            Panel::Settings => "Réglages",
            Panel::Remote => "Télécommande",
            Panel::Description => "Description",
            Panel::Versions => "Version à lire",
            Panel::Assign => "Favoris, listes et dock",
            Panel::ListSettings => "Modifier la liste",
            Panel::Lists => "Mes listes",
            Panel::Shortcuts => "Autres",
            Panel::Hidden => "Catégories masquées",
            Panel::ChildPermissions => "Accès aux profils",
            Panel::Folders => "Dossiers du dock",
            Panel::ChangeParent => "Ranger dans",
            _ => "Vibe Player",
        };
        label(c, rect(455., 44., 905., 92.), title, 49., 0.58, INK);
        self.zone_label = lines(c, rect(1352., 66., 459., 48.), "", 25., 0.32, accent, 1);
        v!(self.zone_label,"setTextAlignment:",isize=>2);
        panel(c, rect(86., 149., 1736., 2.), 0xe8f5ff, 0.22, 0.);
    }
    pub fn pagination(&mut self, page: usize, len: usize, x: f64, y: f64, w: f64) {
        if page > 0 {
            self.card(rect(x, y, 245., 62.), "‹ Précédent", 41, false);
        }
        if (page + 1) * PAGE < len {
            self.card(rect(x + w - 245., y, 245., 62.), "Suivant ›", 42, false);
        }
        let text = format!(
            "{len} éléments    ·    Page {} / {}",
            page + 1,
            len.div_ceil(PAGE).max(1)
        );
        let l = lines(
            self.canvas,
            rect(x + 252., y, w - 504., 62.),
            &text,
            24.,
            0.08,
            MUTE,
            1,
        );
        v!(l,"setTextAlignment:",isize=>1);
    }
}
