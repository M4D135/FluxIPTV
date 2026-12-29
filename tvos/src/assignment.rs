//! Favourites and Dock membership above the calling screen. Only the list
//! scrolls. A refocus after a change must reveal the same row, even near 100.
use super::*;

// FavoriteAssignmentSheet uses Desk.pt (1.35 on television) for lengths,
// but its fonts are already expressed in tvOS points.
const WIDTH: f64 = 756.;
const PAD: f64 = 30.;
const INNER: f64 = WIDTH - 2. * PAD;
const ROW: f64 = 60.;
const STEP: f64 = ROW + 10.;
const INSET: f64 = 8.;
const GOLD: u32 = 0xffda28;
const CYAN: u32 = 0x5cdafa;

fn heading(scroll: Obj, y: f64, title: &str) {
    let l = label(
        scroll,
        rect(13., y, INNER - 26., 23.),
        title,
        18.,
        0.3,
        0xc5c5ca,
    );
    typography(l, 1.5, 0.);
}

fn membership(button: Obj, title: &str, chosen: bool, mark: Option<&str>) {
    let (icon, tint, value) = if chosen {
        ("checkmark.circle.fill", CYAN, "Coché")
    } else {
        ("circle", MUTE, "Non coché")
    };
    image(button, rect(19., 16., 28., 28.), symbol(icon, tint), true);
    literal_lines(
        button,
        rect(63., 0., INNER - 140., ROW),
        title,
        23.,
        0.23,
        INK,
        1,
    );
    if let Some(icon) = mark {
        image(
            button,
            rect(INNER - 62., 18., 24., 24.),
            symbol(icon, GOLD),
            true,
        );
    }
    v!(button,"setAccessibilityLabel:",Obj=>string(title));
    v!(button,"setAccessibilityValue:",Obj=>ui(value));
    if chosen {
        v!(button,"setAccessibilityTraits:",u64=>1|1<<3);
    }
}

impl Tv {
    pub fn assignment_sheet(&mut self) {
        let c = self.canvas;
        panel(c, rect(0., 0., 1920., 1080.), 0, 0.45, 0.);
        let mut actions = Vec::new();
        if self.item().kind != Kind::Live {
            let key = if self.episode.is_some() {
                item_key(&self.source_id, self.item())
            } else {
                self.catalog_key()
            };
            let watched = self.library.watched.contains(&key);
            let name = match (watched, language::english()) {
                (true, false) => "Marquer comme non vu",
                (true, true) => "Mark unwatched",
                (false, false) => "Marquer comme vu",
                (false, true) => "Mark watched",
            };
            actions.push((59, if watched { "eye.slash" } else { "eye" }, name));
        }
        if !self.library.child && self.library.others.values().any(|p| p.child) {
            actions.push((280, "figure.and.child.holdinghands", "Accès enfants"));
        }
        if self.desk.versions.len() > 1 {
            actions.push((373, "film.stack", "Version à lire"));
        }

        // Measure the actual title rather than reserving a blank second line.
        let name = literal_lines(
            c,
            rect(0., 0., INNER, 60.),
            &self.item().title,
            23.,
            0.3,
            0xdedee3,
            2,
        );
        let title_size = send!(name,"sizeThatFits:",Point=>Point{x:INNER, y:60.};Point);
        let title_h = title_size.y.ceil().clamp(28., 60.);
        let key = self.catalog_key();
        let pinned = self.library.pinned.contains(&key);
        let action_y = PAD + 44. + title_h + if pinned { 48. } else { 16. };
        let top = action_y + if actions.is_empty() { 0. } else { 120. };
        let count = self.library.lists.len();
        let create_y = INSET + 32. + STEP * (count + 1) as f64;
        let create = self.desk.assign_create;
        let creating = create == Some(365);
        let dock_y = create_y + STEP + 14. + if creating { 2. * STEP + 28. } else { 0. };
        let folder_y = dock_y + 32. + STEP;
        let content_h = folder_y
            + ROW
            + INSET
            + if create == Some(366) {
                2. * STEP + 28.
            } else {
                0.
            };
        let footer = 36.;
        let parent = self.desk.stack.last().map(|pos| pos.0);
        let (cx, cy, max_h) = match (parent, self.library.settings.edge % 5) {
            (Some(Panel::Home), _) => (960., 424., 748.),
            (Some(Panel::Browse), 0) => (960., 460., 832.),
            (Some(Panel::Browse), 1) => (960., 620., 832.),
            (Some(Panel::Browse), 2) => (1045., 540., 864.),
            (Some(Panel::Browse), 3) => (875., 540., 864.),
            _ => (960., 540., 864.),
        };
        let h = (top + content_h + footer).min(max_h);
        let x = cx - WIDTH / 2.;
        let y = cy - h / 2.;
        let frame = rect(x, y, WIDTH, h);
        let shade = panel(c, frame, 0, 0., 38.);
        let layer = o!(shade, "layer");
        let path = o!(class("UIBezierPath"),"bezierPathWithRoundedRect:cornerRadius:",Rect=>rect(0.,0.,WIDTH,h),f64=>38.);
        v!(layer,"setShadowPath:",Obj=>o!(path,"CGPath"));
        v!(layer,"setShadowOpacity:",f32=>0.45);
        v!(layer,"setShadowRadius:",f64=>40.5);
        v!(layer,"setShadowOffset:",Point=>Point{x:0.,y:16.});
        let pane = surface::plate(c, frame, 38., self.window_skin(), surface::Surface::Small);
        v!(pane,"setAccessibilityIdentifier:",Obj=>string("favorite-assignment"));
        let left = x + PAD;
        lines(
            c,
            rect(left, y + PAD, INNER - 62., 39.),
            "Favoris, listes et dock",
            30.,
            0.4,
            INK,
            1,
        );
        v!(name,"setFrame:",Rect=>rect(left,y+PAD+44.,INNER,title_h));
        v!(c,"bringSubviewToFront:",Obj=>name);
        if pinned {
            let line = y + action_y - 42.;
            image(
                c,
                rect(left, line + 2., 22., 22.),
                symbol("star.fill", GOLD),
                true,
            );
            let caption = if language::english() {
                "Pinned to Dock"
            } else {
                "En favori dans le dock"
            };
            lines(
                c,
                rect(left + 31., line, INNER - 31., 27.),
                caption,
                22.,
                0.3,
                GOLD,
                1,
            );
        }
        let close = self.hit(
            rect(x + WIDTH - PAD - 46., y + PAD - 4., 46., 46.),
            40,
            "Fermer",
        );
        image(close, rect(12., 12., 22., 22.), symbol("xmark", INK), true);
        for (i, (tag, icon, text)) in actions.into_iter().enumerate() {
            let b = self.hit(
                rect(left + i as f64 * 162., y + action_y, 151., 104.),
                tag,
                text,
            );
            image(b, rect(58., 13., 35., 30.), symbol(icon, INK), true);
            center(lines(b, rect(4., 48., 143., 49.), text, 19., 0.3, INK, 2));
        }
        let scroll = view(
            c,
            "UIScrollView",
            rect(left, y + top, INNER, h - top - footer),
        );
        v!(scroll,"setContentInsetAdjustmentBehavior:",isize=>2);
        v!(scroll,"setContentSize:",Point=>Point{x:INNER,y:content_h});
        v!(scroll,"setAlwaysBounceHorizontal:",bool=>false);
        v!(scroll,"setShowsHorizontalScrollIndicator:",bool=>false);
        self.canvas = scroll;
        heading(
            scroll,
            INSET,
            if language::english() {
                "LISTS"
            } else {
                "LISTES"
            },
        );
        let row = |y| rect(INSET, y, INNER - 2. * INSET, ROW);
        let fav = self.hit(row(INSET + 32.), 370, "Favoris");
        let selected = self.library.data.favorites.contains(&key);
        membership(
            fav,
            language::text("Favoris"),
            selected,
            Some(if selected { "star.fill" } else { "star" }),
        );
        for n in 0..count {
            let b = self.hit(
                row(INSET + 32. + STEP * (n + 1) as f64),
                100 + n as isize,
                "",
            );
            let list = &self.library.lists[n];
            membership(
                b,
                &list.name,
                list.ids.contains(&key),
                list.pinned.then_some("folder.fill"),
            );
        }
        self.assignment_create_row(scroll, create_y, 365);
        heading(scroll, dock_y, "DOCK");
        let dock = self.hit(row(dock_y + 32.), 371, "Épingler au dock");
        membership(
            dock,
            language::text("Épingler au dock"),
            pinned,
            Some("dock.rectangle"),
        );
        self.assignment_create_row(scroll, folder_y, 366);
        self.canvas = c;
        self.status = lines(
            c,
            rect(left, y + h - footer, INNER, 27.),
            "",
            18.,
            0.2,
            0xffbb60,
            1,
        );
    }

    fn assignment_create_row(&mut self, scroll: Obj, create_y: f64, action: isize) {
        let row = |y| rect(INSET, y, INNER - 2. * INSET, ROW);
        let creating = self.desk.assign_create == Some(action);
        let folder = action == 366;
        let prompt = match (creating, language::english()) {
            (false, false) if folder => "Créer un dossier du dock",
            (false, true) if folder => "Create a Dock folder",
            (true, false) if folder => "Annuler le nouveau dossier",
            (true, true) if folder => "Cancel new folder",
            (false, false) => "Créer une nouvelle liste",
            (false, true) => "Create a new list",
            (true, false) => "Annuler la nouvelle liste",
            (true, true) => "Cancel new list",
        };
        let toggle = self.hit(row(create_y), action + 3, prompt);
        image(
            toggle,
            rect(19., 16., 28., 28.),
            symbol(
                if creating {
                    "minus.circle"
                } else if folder {
                    "folder.badge.plus"
                } else {
                    "plus.circle"
                },
                MUTE,
            ),
            true,
        );
        lines(
            toggle,
            rect(63., 0., INNER - 110., ROW),
            prompt,
            23.,
            0.23,
            INK,
            1,
        );
        if creating {
            self.input(
                0,
                row(create_y + STEP),
                if folder {
                    "Nom du dossier"
                } else {
                    "Nom de la nouvelle liste"
                },
                "",
                false,
                29,
            );
            v!(self.fields[0],"setFont:",Obj=>font(23.,0.15));
            let title = if language::english() {
                "Create"
            } else {
                "Créer"
            };
            let create = self.hit(row(create_y + 2. * STEP), action, title);
            image(create, rect(19., 16., 28., 28.), symbol("plus", CYAN), true);
            lines(
                create,
                rect(63., 0., INNER - 110., ROW),
                title,
                23.,
                0.23,
                INK,
                1,
            );
            let hint = if folder && language::english() {
                "The title will be added to this Dock folder."
            } else if folder {
                "Le titre sera ajouté à ce dossier du dock."
            } else if language::english() {
                "This title will also be added to the new list."
            } else {
                "Le contenu sera également ajouté à cette nouvelle liste."
            };
            lines(
                scroll,
                rect(13., create_y + 3. * STEP, INNER - 26., 24.),
                hint,
                19.,
                0.,
                MUTE,
                1,
            );
        }
    }
    pub fn reveal_assignment(&self, button: Obj) {
        let accent = self.theme().2;
        for &(tag, b) in &self.buttons {
            let focused = b == button;
            if tag != 29 {
                paint(
                    b,
                    0xffffff,
                    if focused { 0.18 } else { 0.07 },
                    if tag == 40 { 23. } else { 19. },
                );
            }
            if focused {
                stroke(b, accent, 1., 4.);
            } else {
                stroke(b, 0xffffff, 0.12, 1.);
            }
        }
        let scroll = o!(button, "superview");
        if !send!(scroll,"isKindOfClass:",Obj=>class("UIScrollView");bool) {
            return;
        }
        let r = send!(button,"frame";Rect);
        let bounds = send!(scroll,"bounds";Rect);
        let size = send!(scroll,"contentSize";Point);
        let y = if r.y < bounds.y + INSET {
            (r.y - 40.).max(0.)
        } else if r.y + r.h + INSET > bounds.y + bounds.h {
            (r.y + r.h + INSET - bounds.h).min(size.y - bounds.h)
        } else {
            return;
        };
        v!(scroll,"setContentOffset:animated:",Point=>Point{x:0.,y:y.max(0.)},bool=>false);
    }
}

#[cfg(target_abi = "sim")]
impl Tv {
    pub fn check_assignment(&mut self) {
        vault::isolated_bundle();
        self.switch(12);
        self.focus_tag(101);
        let grid = self.canvas;
        self.assign_focused(101);
        assert_eq!(self.desk.screen, Panel::Assign);
        assert_eq!(self.layout.picker_background, grid);
        assert!(!send!(grid,"isUserInteractionEnabled";bool));
        let key = self.catalog_key();
        self.select(370);
        self.select(371);
        assert!(self.library.data.favorites.contains(&key) && self.library.pinned.contains(&key));
        self.select(368);
        v!(self.fields[0],"setText:",Obj=>string("À voir"));
        self.select(365);
        assert!(self.library.lists[0].ids.contains(&key));
        self.select(100);
        assert!(!self.library.lists[0].ids.contains(&key));
        assert_eq!(self.layout.picker_background, grid);
        self.select(40);
        assert_eq!(self.desk.screen, Panel::Browse);
        assert_eq!(self.focused_tag, 101);
        self.assign_focused(101);
        self.select(369);
        v!(self.fields[0],"setText:",Obj=>string("Mes films"));
        self.select(366);
        assert!(self.library.lists[1].pinned && self.library.lists[1].ids.contains(&key));
        self.back();
        for i in 2..100 {
            self.library.add_list(&format!("Liste {i}"), None).unwrap();
        }
        self.assign_focused(101);
        self.select(199);
        assert!(self.library.lists[99].ids.contains(&key));
        assert_eq!(self.focused_tag, 199);
        self.back();
        self.switch(13);
        self.select(100);
        self.select(50);
        self.focus_tag(901);
        self.assign_focused(901);
        assert_eq!(self.desk.screen, Panel::Assign);
        self.back();
        assert_eq!(self.desk.screen, Panel::Episodes);
        self.switch(12);
        self.library.lists.truncate(1);
        self.library.add_list("Cinéma en famille", None).unwrap();
        self.library.add_list("Week-end", None).unwrap();
        self.focus_tag(101);
        self.assign_focused(101);
        eprintln!("PASS affectation, grille conservée, synchronisation immédiate, 100 listes, saisons et retour");
    }
}
