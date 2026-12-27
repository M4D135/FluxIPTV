use super::*;
use desktop::{tile, GOLD, TEAL};

struct Grid {
    columns: usize,
    rows: usize,
    live: bool,
    left: f64,
    top: f64,
    bottom: f64,
    right: f64,
    x: f64,
}
impl Tv {
    fn search_scope(&self) -> usize {
        if self.desk.scope > 0 {
            return self.desk.scope;
        }
        let mut available = self
            .desk
            .result_counts
            .iter()
            .enumerate()
            .filter(|(_, count)| **count > 0);
        match (available.next(), available.next()) {
            (Some((index, _)), None) => index + 1,
            _ => 0,
        }
    }
    fn grid(&self) -> Grid {
        let opt = &self.library.settings;
        let edge = opt.edge % 5;
        let left = if edge == 2 { 192. } else { 44. };
        let right = if edge == 3 { 1728. } else { 1876. };
        let top = match edge {
            1 => 183.,
            4 => 49.,
            _ => 55.,
        };
        let bottom = if edge == 0 { 890. } else { 1050. };
        let x = left + if opt.hide_sidebar { 86. } else { 345. };
        let live = self.desk.tab == 1 || self.desk.tab == 0 && self.search_scope() == 1;
        let (columns, rows) = if live {
            (
                if opt.hide_sidebar { 6 } else { 5 },
                if matches!(edge, 0 | 1) { 3 } else { 4 },
            )
        } else {
            opt.look.grid(edge, opt.expanded)
        };
        Grid {
            columns,
            rows,
            live,
            left,
            top,
            bottom,
            right,
            x,
        }
    }
    pub fn grid_slots(&self) -> usize {
        let g = self.grid();
        g.columns * g.rows
    }
    pub fn slots(&self) -> usize {
        if self.desk.screen == Panel::Browse {
            self.grid_slots()
        } else {
            PAGE
        }
    }
    pub fn line_choice(
        &mut self,
        area: Rect,
        title: &str,
        tag: isize,
        icon: &str,
        tint: u32,
        selected: bool,
    ) -> Obj {
        let b = self.hit(area, tag, title);
        let y = area.h / 2. - 10.;
        if selected || tint == TEAL {
            panel(
                b,
                rect(0., 0., area.w, area.h),
                tint,
                if selected { 0.25 } else { 0.09 },
                12.,
            );
        }
        if !icon.is_empty() {
            image(
                b,
                rect(14., y, 20., 20.),
                symbol(icon, if tag == 14 { GOLD } else { tint }),
                true,
            );
        }
        lines(
            b,
            rect(44., 0., area.w - 75., area.h),
            title,
            20.,
            if selected { 0.31 } else { 0.07 },
            tint,
            1,
        );
        if selected {
            image(
                b,
                rect(area.w - 25., y, 17., 18.),
                symbol("checkmark", tint),
                true,
            );
        }
        b
    }
    fn sidebar(&mut self, g: &Grid) {
        let s = &self.library.settings;
        let tab = self.desk.tab;
        let left = g.left + 13.;
        let top = g.top + 13.;
        let small = s.hide_sidebar;
        chrome(
            self.canvas,
            rect(
                g.left,
                g.top,
                if small { 73. } else { 329. },
                g.bottom - g.top,
            ),
            0x101217,
            if is_hd() { 0.86 } else { 0.22 },
            32.,
            !is_hd(),
        );
        self.glyph(rect(left, top, 39., 39.), 8, "Retour", "chevron.left");
        self.glyph(
            rect(
                left + if small { 0. } else { 46. },
                top + if small { 49. } else { 0. },
                39.,
                39.,
            ),
            9,
            "Accueil",
            "house.fill",
        );
        self.glyph(
            rect(
                left + if small { 0. } else { 266. },
                top + if small { 98. } else { 0. },
                39.,
                39.,
            ),
            35,
            if small { "Ouvrir" } else { "Replier" },
            "sidebar.left",
        );
        if small {
            return;
        }
        let heading = lines(
            self.canvas,
            rect(left + 92., top, 173., 39.),
            &TABS[tab].to_uppercase(),
            21.,
            0.46,
            GOLD,
            1,
        );
        typography(heading, 1.3, 0.);
        let mut y = top + if tab == 0 { 47. } else { 49. };
        if tab == 0 {
            let scope = label(
                self.canvas,
                rect(left + 11., y + 3., 290., 30.),
                "CHERCHER DANS",
                16.,
                0.46,
                GOLD,
            );
            typography(scope, 1.3, 0.);
            panel(
                self.canvas,
                rect(left + 181., y + 18., 110., 1.),
                GOLD,
                0.60,
                0.,
            );
            y += 38.;
            for (n, title) in ["Chaînes", "Films", "Séries"].iter().enumerate() {
                let count = self.desk.result_counts[n];
                let row = self.line_choice(
                    rect(left, y, 304., 50.),
                    title,
                    460 + n as isize,
                    ["tv.fill", "film.fill", "square.stack.3d.up.fill"][n],
                    TEAL,
                    self.search_scope() == n + 1,
                );
                let x = if self.search_scope() == n + 1 {
                    214.
                } else {
                    232.
                };
                let number = lines(
                    row,
                    rect(x, 0., 60., 50.),
                    &count.to_string(),
                    16.,
                    0.12,
                    TEAL,
                    1,
                );
                v!(number,"setTextAlignment:",isize=>2);
                y += 56.;
            }
            self.line_choice(
                rect(left, y + 12., 304., 50.),
                "Effacer la recherche",
                463,
                "xmark.circle",
                TEAL,
                false,
            );
            y += 82.;
            for (n, title) in self
                .library
                .settings
                .search_history
                .iter()
                .take(6)
                .cloned()
                .collect::<Vec<_>>()
                .iter()
                .enumerate()
            {
                self.line_choice(
                    rect(left, y, 304., 46.),
                    title,
                    470 + n as isize,
                    "clock",
                    INK,
                    false,
                );
                y += 49.;
            }
            return;
        }
        if tab == 1 {
            let b = self.hit(rect(left, y, 304., 50.), 19, "Guide TV");
            let card = panel(b, rect(0., 0., 304., 50.), GOLD, 1., 25.);
            gradient(
                card,
                rect(0., 0., 304., 50.),
                &[(0xffea8c, 0.65), (GOLD, 0.2)],
                true,
            );
            v!(card,"setClipsToBounds:",bool=>true);
            image(
                b,
                rect(91., 11., 27., 26.),
                symbol("list.and.film", 0x211606),
                true,
            );
            label(
                b,
                rect(127., 0., 150., 50.),
                "Guide TV",
                22.,
                0.44,
                0x211606,
            );
            y += 66.;
        }
        if tab >= 4 {
            for (tag, title, icon) in [
                (14, "Favoris", "star.fill"),
                (21, "Mes listes", "list.bullet"),
                (66, "À reprendre", "clock.arrow.circlepath"),
                (15, "Récents", "clock"),
                (67, "Déjà vus", "checkmark.circle"),
                (68, "Épinglés", "pin"),
                (378, "Dossiers", "folder.fill"),
                (24, "Profils", "person.2.fill"),
            ] {
                self.line_choice(
                    rect(left, y, 304., 49.),
                    title,
                    tag,
                    icon,
                    TEAL,
                    self.desk.current == tag,
                );
                y += 55.;
            }
            return;
        }
        self.line_choice(
            rect(left, y, 304., 48.),
            "Filtrer les catégories",
            31,
            "magnifyingglass",
            TEAL,
            false,
        );
        y += 59.;
        let code = self.desk.facet.as_deref();
        if g.live || code.is_some() {
            let name = code
                .map(|v| {
                    v.split(',')
                        .map(|code| facet_name(code, g.live))
                        .collect::<Vec<_>>()
                        .join(" · ")
                })
                .unwrap_or_else(|| "Tous les pays".into());
            let menu = self.line_choice(
                rect(left, y, 304., 47.),
                &name,
                33,
                "globe",
                TEAL,
                code.is_some(),
            );
            if self.desk.facet.is_none() {
                image(
                    menu,
                    rect(272., 13., 17., 20.),
                    symbol("chevron.up.chevron.down", TEAL),
                    true,
                );
            }
            y += 59.;
        }
        let title = if tab == 1 {
            "Toutes les chaînes"
        } else if tab == 2 {
            "Tous les films"
        } else {
            "Toutes les séries"
        };
        let count = self.desk.sidebar_counts;
        for (text, tag, icon, total) in [
            (title, 36, "square.grid.2x2", count.all),
            ("Favoris", 14, "star.fill", count.favorites),
            (
                "À reprendre",
                66,
                "clock.arrow.circlepath",
                count.continue_watching,
            ),
        ] {
            if tag == 66 && g.live {
                continue;
            }
            let selected = tag == 36 && self.desk.group.is_none();
            let button =
                self.line_choice(rect(left, y, 304., 49.), text, tag, icon, TEAL, selected);
            let number = lines(
                button,
                rect(if selected { 214. } else { 232. }, 0., 60., 49.),
                &total.to_string(),
                16.,
                0.12,
                TEAL,
                1,
            );
            v!(number,"setTextAlignment:",isize=>2);
            y += 55.;
        }
        let section = label(
            self.canvas,
            rect(left + 13., y + 5., 212., 33.),
            "CATÉGORIES",
            16.,
            0.36,
            GOLD,
        );
        typography(section, 1.2, 0.);
        panel(
            self.canvas,
            rect(left + 137., y + 21., 154., 1.),
            GOLD,
            0.7,
            0.,
        );
        y += 40.;
        let fit = ((g.bottom - y - 8.) / 54.).floor() as usize;
        let start = self.desk.group_page;
        for (n, (name, count)) in self
            .desk
            .groups
            .iter()
            .skip(start)
            .take(fit)
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .enumerate()
        {
            let chosen = self.desk.group.as_ref() == Some(&name);
            let b = self.line_choice(
                rect(left, y, 304., 48.),
                &name,
                400 + n as isize,
                "folder",
                if chosen { TEAL } else { INK },
                chosen,
            );
            if !chosen {
                let l = lines(
                    b,
                    rect(252., 0., 40., 48.),
                    &count.to_string(),
                    16.,
                    0.12,
                    0xb7bac4,
                    1,
                );
                v!(l,"setTextAlignment:",isize=>2);
            }
            y += 54.;
        }
    }
    fn top_bar(&mut self, g: &Grid) {
        let n = self.matches.len();
        let tab = self.desk.tab;
        let title = if tab == 2 { "Cinéma" } else { TABS[tab] };
        let y = g.top - if tab == 0 { 3. } else { 7. };
        let category = if tab == 0 { self.search_scope() } else { tab };
        let prefix = match category {
            1 => "chaîne",
            2 => "film",
            3 => "série",
            _ => "titre",
        };
        let line = format!(
            "{n} {prefix}{} · {}",
            if n > 1 { "s" } else { "" },
            self.source_name
        );
        let x = g.x;
        lines(
            self.canvas,
            rect(x - 1., y + 2., 338., 40.),
            title,
            27.,
            0.44,
            INK,
            1,
        );
        lines(
            self.canvas,
            rect(x, y + 38., 340., 30.),
            &line,
            17.,
            0.05,
            0xbcc0c5,
            1,
        );
        let start = x + if tab == 0 {
            330.
        } else if g.live {
            371.
        } else {
            340.
        };
        let field_w = if tab == 0 { 492. } else { 597. };
        let lane = panel(
            self.canvas,
            rect(start, y + 10., field_w, 52.),
            0x141722,
            0.41,
            24.,
        );
        stroke(lane, 0x93d4ff, 0.25, 1.5);
        let facets = matches!(tab, 2 | 3)
            && (self.desk.facet.is_none() || self.library.settings.hide_sidebar);
        self.input(
            0,
            rect(
                start + 71.,
                y + 11.,
                field_w - if facets { 132. } else { 91. },
                50.,
            ),
            match tab {
                1 => "Rechercher une chaîne",
                2 => "Rechercher un film",
                3 => "Rechercher une série",
                _ => "Rechercher",
            },
            &self.desk.search.clone(),
            false,
            29,
        );
        let field = self.fields[0];
        v!(field,"setBorderStyle:",isize=>0);
        v!(field,"setFont:",Obj=>font(20.,0.06));
        v!(field,"setTextColor:",Obj=>color(INK));
        let lens = self.hit(rect(start + 3., y + 14., 44., 44.), 30, "Rechercher");
        image(
            lens,
            rect(12., 12., 20., 20.),
            symbol("magnifyingglass", 0xd3d2db),
            true,
        );
        if facets {
            let globe = self.hit(
                rect(start + field_w - 49., y + 14., 44., 44.),
                33,
                "Langues",
            );
            image(
                globe,
                rect(12., 12., 20., 20.),
                symbol("globe", 0xc6c6d0),
                true,
            );
        }
        let right = g.right;
        let zones = panel(
            self.canvas,
            rect(right - 114., y + 17., 111., 38.),
            0x222533,
            0.28,
            19.,
        );
        stroke(zones, 0xadcae5, 0.28, 1.);
        for (x, w, tag, title, icon) in [
            (
                right - 113.,
                65.,
                464,
                "Sens du défilement",
                if self.library.settings.layout.is_multiple_of(2) {
                    "rectangle.bottomthird.inset.filled"
                } else {
                    "rectangle.leadingthird.inset.filled"
                },
            ),
            (right - 47., 44., 466, "Zones", "playpause.fill"),
        ] {
            let button = self.hit(rect(x, y + 17., w, 38.), tag, title);
            let plate = panel(button, rect(5., 6., w - 10., 26.), 0, 0.33, 6.);
            stroke(plate, INK, 0.46, 1.);
            image(button, rect(7., 10., w - 14., 18.), symbol(icon, INK), true);
        }
        for (dx, tag, title, sys) in [
            (165., 60, "Actualiser", "arrow.clockwise"),
            (237., 34, "Trier", "arrow.up.arrow.down"),
        ] {
            self.glyph(rect(right - dx - 26., y + 14., 52., 44.), tag, title, sys);
        }
        if !g.live {
            let area = if tab == 0 {
                rect(start + field_w + 10., y + 3., 98., 65.)
            } else {
                rect(right - 330., y + 14., 52., 44.)
            };
            self.glyph(area, 465, "Lire tout le résumé", "text.alignleft");
        }
    }

    fn media_card(&mut self, button: Obj, item: &Item, area: Rect, caption: f64) {
        let (w, h) = (area.w, area.h);
        let ring = panel(button, rect(-4., -4., w + 8., h + caption + 8.), 0, 0., 15.);
        v!(ring,"setTag:",isize=>-121);
        let look = self.library.settings.look;
        let (x, y) = match look {
            CatalogLook::Sleeves | CatalogLook::Large => {
                tile(button, item, area, &mut self.art);
                if caption > 0. {
                    center(literal_lines(
                        button,
                        rect(1., h, w - 2., caption),
                        &item.title,
                        17.,
                        0.23,
                        INK,
                        1,
                    ));
                }
                return;
            }
            CatalogLook::Wide => {
                let landscape = panel(button, area, 0x151b26, 1., 15.);
                v!(landscape,"setClipsToBounds:",bool=>true);
                if !self.art.hide_posters {
                    if item.url == "demo" || item.id == "demo_series" {
                        let scene = panel(landscape, rect(0., 0., 1920., 1080.), 0, 0., 0.);
                        demo::scenery(scene, usize::from(item.kind == Kind::Movie));
                        scale(scene, w / 1920.);
                        v!(scene,"setCenter:",Point=>Point{x:w/2.,y:h/2.});
                    } else if !item.logo.is_empty() {
                        self.art
                            .show(image(landscape, area, NIL, false), &item.logo);
                    }
                }
                gradient(landscape, area, &[(0, 0.), (0, 0.12), (0, 0.93)], false);
                (14., h - 69.)
            }
            CatalogLook::List => {
                let card = panel(button, area, 0x151b26, 0.8, 15.);
                let sleeve = (h - 14.) / 1.5;
                tile(card, item, rect(7., 7., sleeve, h - 14.), &mut self.art);
                (sleeve + 25., h / 2. - 32.)
            }
        };
        let mut facts = Vec::new();
        if let Some(year) = item.year {
            facts.push(year.to_string());
        }
        let genre = cinema_info::genre_or_group(item);
        if !genre.is_empty() {
            facts.push(genre.into());
        }
        if let Some(score) = item.rating_milli {
            facts.push(format!("★ {:.1}", f64::from(score) / 1000.));
        }
        let facts = facts.join("   ·   ");
        let width = w - x - 39.;
        literal_lines(
            button,
            rect(x, y, width, 34.),
            &item.title,
            23.,
            0.42,
            INK,
            1,
        );
        literal_lines(
            button,
            rect(x, y + 35., width, 24.),
            &facts,
            17.,
            0.14,
            0xd1d3d9,
            1,
        );
        v!(button,"setAccessibilityLabel:",Obj=>string(&format!("{}, {}",item.title,facts)));
    }

    pub fn catalogue(&mut self) {
        self.layout.custom = true;
        let c = self.canvas;
        let g = self.grid();
        let slots = self.slots();
        let x = g.x + if g.live { -1. } else { 1. };
        let width = g.right - g.x;
        let spread = self.library.settings.spacing % 3;
        let look = self.library.settings.look;
        let expanded = self.library.settings.expanded;
        let gap = if g.live {
            [2., 5., 10.][spread]
        } else {
            look.gap(spread)
        };
        let demo = self.source_id == "demo";
        let search = self.desk.tab == 0;
        if !g.live {
            let posters = self.library.settings.artwork;
            let backdrop = panel(
                c,
                rect(0., 0., 1920., 1080.),
                0x1a232e,
                if posters { 1. } else { 0. },
                0.,
            );
            let area = rect(441.6, 0., 1612.8, 907.2);
            if demo && posters {
                let scene = panel(backdrop, rect(0., 0., 1920., 1080.), 0, 0., 0.);
                demo::scenery(scene, if self.desk.tab == 0 { 0 } else { 1 });
                scale(scene, 0.84);
                v!(scene,"setCenter:",Point=>Point{x:area.x+area.w/2.,y:area.h/2.});
            }
            let art = image(backdrop, area, NIL, false);
            self.layout.art = Some(art);
            if posters {
                self.layout.ink.update(art, &[], true);
            }
            if let Some(&id) = self.matches.get(self.desk.page * slots) {
                let y = g.top + if search { 82. } else { 73. };
                let extra_line = search || self.library.settings.edge % 5 == 4;
                for (offset, h, size, weight, lines_n) in [
                    (0., 32., 18., 0.46, 1),
                    (30., 52., 39., 0.42, 1),
                    (86., 34., 22., 0.23, 1),
                    (
                        122.,
                        if expanded {
                            264.
                        } else if extra_line {
                            111.
                        } else {
                            86.
                        },
                        22.,
                        0.,
                        if expanded {
                            9
                        } else if extra_line {
                            4
                        } else {
                            3
                        },
                    ),
                    (
                        if expanded {
                            390.
                        } else if extra_line {
                            234.
                        } else {
                            207.
                        },
                        31.,
                        19.,
                        0.,
                        1,
                    ),
                ] {
                    let l = lines(
                        c,
                        rect(x, y + offset, width.min(901.), h),
                        "",
                        size,
                        weight,
                        INK,
                        lines_n,
                    );
                    if offset == 30. {
                        v!(l,"setMinimumScaleFactor:",f64=>0.55);
                    }
                    if lines_n > 1 {
                        v!(l,"setAdjustsFontSizeToFitWidth:",bool=>false);
                    }
                    self.layout.headline.push(l);
                }
                let score = lines(c, rect(x, y + 86., 104., 34.), "", 22., 0.23, INK, 1);
                center(score);
                v!(score,"setBackgroundColor:",Obj=>opacity(0,0.65));
                v!(score,"setClipsToBounds:",bool=>true);
                v!(o!(score,"layer"),"setCornerRadius:",f64=>17.);
                let star = image(
                    c,
                    rect(x, y + 90., 26., 26.),
                    symbol("star.fill", GOLD),
                    true,
                );
                self.layout.rating = Some((score, star));
                self.headline(id, None);
            }
        } else {
            chrome(
                c,
                rect(x - 9., g.top + 76., width + 8., g.bottom - g.top - 76.),
                0x161118,
                if is_hd() { 0.78 } else { 0.16 },
                31.,
                !is_hd(),
            );
        }
        self.sidebar(&g);
        self.top_bar(&g);
        let top = g.top
            + if g.live {
                if self.library.settings.edge % 5 == 4 {
                    98.
                } else {
                    112.
                }
            } else if expanded {
                504.
            } else if search {
                383.
            } else if self.library.settings.edge % 5 == 4 {
                364.
            } else {
                336.
            };
        let height = g.bottom - top + if g.live { 2. } else { -7. };
        let has_next = (self.desk.page + 1) * slots < self.matches.len();
        let paging = self.desk.page > 0 || has_next;
        let free = height - if paging && !g.live { 57. } else { 0. };
        let pitch = free / g.rows as f64;
        let column = (width - if g.live { 32. } else { 15. } - gap * (g.columns - 1) as f64)
            / g.columns as f64;
        let (w, h, caption) = if g.live {
            (column, (pitch - 63.).min(column * 9. / 16.), 44.75)
        } else {
            look.size(
                column,
                pitch - if search { 7. } else { 0. },
                self.library.settings.sleeve_names,
            )
        };
        let first = self.desk.page * slots;
        let ids = self
            .matches
            .iter()
            .skip(first)
            .take(slots)
            .copied()
            .collect::<Vec<_>>();
        if ids.is_empty() {
            label(
                c,
                rect(x + 30., top + 40., width - 50., 64.),
                "Aucun titre dans cette sélection",
                29.,
                0.25,
                INK,
            );
        }
        for (n, id) in ids.into_iter().enumerate() {
            let (col, row) = if self.library.settings.layout.is_multiple_of(2) {
                (n % g.columns, n / g.columns)
            } else {
                (n / g.rows, n % g.rows)
            };
            let item = self.catalog.items[id].clone();
            let b = self.hit(
                rect(
                    x + if g.live {
                        15.
                    } else if search {
                        8.
                    } else {
                        7.
                    } + col as f64 * (w + gap),
                    top + row as f64 * pitch,
                    w,
                    h + caption,
                ),
                100 + n as isize,
                &item.title,
            );
            let area = rect(0., 0., w, h);
            if g.live {
                tile(b, &item, area, &mut self.art);
            } else {
                self.media_card(b, &item, area, caption);
            }
            let key = &self.index.keys[id];
            let favorite = self.library.data.favorites.contains(key);
            if g.live {
                // CALayer paints its border inward. Keep all of the caption visible.
                let halo = panel(b, rect(-5., -5., w + 10., h + 54.75), 0, 0., 22.);
                v!(halo,"setTag:",isize=>-121);
                v!(halo,"setUserInteractionEnabled:",bool=>false);
                let number = item
                    .channel_number
                    .map_or(first + n + 1, |v| v as usize)
                    .to_string();
                let mut caption = number.clone();
                let mut offset = 7. + number.len() as f64 * 8.;
                let days = item.catchup.as_ref().map(|c| c.days).filter(|v| *v > 0);
                let mut badge_width = offset + 7. + if favorite { 16. } else { 0. };
                if let Some(days) = days {
                    badge_width += 34. + (days.to_string().len() - 1) as f64 * 8.;
                }
                let badge = panel(b, rect(8., 8., badge_width, 23.), 0, 0.55, 11.5);
                let digits = lines(
                    badge,
                    rect(7., 0., offset - 6., 23.),
                    &number,
                    13.,
                    0.23,
                    INK,
                    1,
                );
                v!(digits,"setFont:",Obj=>o!(class("UIFont"),"monospacedDigitSystemFontOfSize:weight:",f64=>13.,f64=>0.23));
                if favorite {
                    image(
                        badge,
                        rect(offset + 5., 6., 11., 11.),
                        symbol("star.fill", GOLD),
                        true,
                    );
                    offset += 16.;
                    caption.push_str(if language::english() {
                        ", favorite"
                    } else {
                        ", favori"
                    });
                }
                if let Some(days) = days {
                    image(
                        badge,
                        rect(offset + 5., 5., 12., 12.),
                        symbol("clock.arrow.circlepath", INK),
                        true,
                    );
                    let suffix = if language::english() { "d" } else { "j" };
                    lines(
                        badge,
                        rect(offset + 20., 0., badge_width - offset - 24., 23.),
                        &format!("{days} {suffix}"),
                        12.,
                        0.14,
                        INK,
                        1,
                    );
                    caption.push_str(&format!(", replay {days} {suffix}"));
                }
                v!(b,"setAccessibilityLabel:",Obj=>string(&format!("{caption}, {}, {}",item.title,item.group)));
                let inset = w * 0.04 + 6.;
                lines(
                    b,
                    rect(inset, h + 5., w - 2. * inset, 21.25),
                    &item.title,
                    17.,
                    0.23,
                    0xe0e0e0,
                    1,
                );
                lines(
                    b,
                    rect(inset, h + 27.25, w - 2. * inset, 17.5),
                    &item.group,
                    14.,
                    0.,
                    0x9b989b,
                    1,
                );
            }
            if favorite && !g.live {
                image(
                    b,
                    rect(w - 36., 8., 26., 26.),
                    symbol("star.fill", GOLD),
                    true,
                );
            }
            if self.library.watched.contains(key) {
                image(
                    b,
                    rect(w - 36., h - 34., 26., 26.),
                    symbol("checkmark.circle.fill", TEAL),
                    true,
                );
            }
            if let Some(a) = self.library.data.history.get(key).filter(|v| v.length > 0) {
                panel(
                    b,
                    rect(0., h - 5., w * (a.at as f64 / a.length as f64).min(1.), 5.),
                    TEAL,
                    1.,
                    2.,
                );
            }
        }
        if paging && g.live {
            if self.desk.page > 0 {
                self.glyph(
                    rect(g.right - 449., g.top + 8., 46., 44.),
                    41,
                    "Page précédente",
                    "chevron.left",
                );
            }
            if has_next {
                self.glyph(
                    rect(g.right - 385., g.top + 8., 46., 44.),
                    42,
                    "Page suivante",
                    "chevron.right",
                );
            }
        } else if paging {
            self.pagination(self.desk.page, self.matches.len(), x, g.bottom - 62., width);
        }
    }
    pub fn headline(&mut self, id: usize, m: Option<&MovieInfo>) {
        if self.layout.headline.len() != 5 {
            return;
        }
        let item = &self.catalog.items[id];
        let demo = item.url == "demo" && item.kind == Kind::Movie;
        let mut lines = [
            item.group.to_uppercase(),
            item.title.clone(),
            String::new(),
            item.description.clone(),
            String::new(),
        ];
        let mut rating = None;
        if demo {
            if !lines[0].contains("AVENTURE") {
                lines[0].push_str(" · AVENTURE");
            }
            lines[2] = "2024  ·  1 h 58 min  ·  Aventure, Drame".into();
            rating = Some("8,4".into());
            lines[4]="Avec Camille Morel, Gabriel Martin, Louise Perrin   ·   Réalisation : Alexandre Laurent".into();
        }
        let mut fallback;
        let display = if demo {
            m
        } else {
            fallback = m.cloned().unwrap_or_default();
            cinema_info::complete_from_catalogue(&mut fallback, item);
            Some(&fallback)
        };
        if let Some(m) = display {
            lines[2] = cinema_info::facts(m);
            if !m.description.is_empty() {
                lines[3] = m.description.clone();
            }
            lines[4] = cinema_info::credits(m);
            rating = cinema_info::rating(m);
        }
        for (&label, text) in self.layout.headline.iter().zip(lines) {
            v!(label,"setText:",Obj=>string(&text));
        }
        if let Some((score, star)) = self.layout.rating {
            let facts = self.layout.headline[2];
            let mut r = send!(facts,"frame";Rect);
            let fav = self.library.data.favorites.contains(&self.index.keys[id]);
            let has = rating.is_some();
            let reserve = if has { 119. } else { 0. } + if fav { 41. } else { 0. };
            r.w = 901. - reserve;
            v!(facts,"setFrame:",Rect=>r);
            let size = send!(facts,"intrinsicContentSize";Point);
            let mut x = r.x + size.x.clamp(0., r.w) + if size.x > 0. { 14. } else { 0. };
            v!(score,"setHidden:",bool=>!has);
            if let Some(rating) = rating {
                v!(score,"setText:",Obj=>ui(&format!("Note {rating}")));
                v!(score,"setFrame:",Rect=>rect(x,r.y,105.,34.));
                x += 119.;
            }
            v!(star,"setHidden:",bool=>!fav);
            v!(star,"setFrame:",Rect=>rect(x,r.y+4.,26.,26.));
        }
        if let Some(art) = self.layout.art.filter(|_| self.library.settings.artwork) {
            self.layout.ink.update(art, &self.layout.headline, true);
        }
        if self.layout.focus_index != Some(id) {
            self.layout.focus_index = Some(id);
            if let Some(im) = self.layout.art {
                self.layout.scene = Some((Instant::now(), id, im));
            }
        }
    }
    pub fn search_field(&mut self) {
        let value = rust_string(o!(self.fields[0], "text")).trim().to_string();
        self.desk.search = value.clone();
        if !value.is_empty() && self.library.settings.history && valid_name(&value).is_some() {
            let history = &mut self.library.settings.search_history;
            history.retain(|v| v != &value);
            history.insert(0, value);
            history.truncate(6);
            self.persist();
        }
        self.open_results(true, 100)
    }
    pub fn catalogue_action(&mut self, tag: isize) {
        match tag {
            400..=449 => {
                self.desk.group = self
                    .desk
                    .groups
                    .get(self.desk.group_page + (tag - 400) as usize)
                    .map(|p| p.0.clone());
                self.open_results(true, 100)
            }
            460..=462 => {
                let n = (tag - 459) as usize;
                self.desk.scope = if n == self.desk.scope { 0 } else { n };
                self.open_results(true, 100)
            }
            463 => {
                self.desk.search.clear();
                self.desk.scope = 0;
                self.open_results(true, 29)
            }
            464 => {
                self.library.settings.layout ^= 1;
                self.persist();
                self.draw(464)
            }
            465 => {
                self.library.settings.expanded = !self.library.settings.expanded;
                self.persist();
                self.open_results(true, 465)
            }
            466 => self.focus_tag(if self.desk.screen == Panel::Browse {
                if self.desk.zone == 0 {
                    8
                } else {
                    100
                }
            } else {
                800
            }),
            467 if !self.library.child => {
                if let Some(source) = &self.source {
                    self.desk.source_edit = self
                        .sources
                        .entries
                        .iter()
                        .position(|v| v.source.id() == source.id());
                    if self.desk.source_edit.is_some() {
                        self.confirm(61)
                    }
                }
            }
            470..=475 => {
                if let Some(q) = self
                    .library
                    .settings
                    .search_history
                    .get((tag - 470) as usize)
                {
                    self.desk.search = q.clone();
                    self.open_results(true, 100)
                }
            }
            _ => {}
        }
    }
}
impl Tv {
    pub fn move_across_edge(&self, tag: isize, heading: usize) -> Option<isize> {
        let g = self.grid();
        if (100..140).contains(&tag) {
            let slots = self.slots();
            let n = self
                .matches
                .len()
                .saturating_sub(self.desk.page * slots)
                .min(slots);
            let page = if !self.control(42).is_null() {
                Some(42)
            } else if !self.control(41).is_null() {
                Some(41)
            } else {
                None
            };
            return grid_edge(
                tag,
                heading,
                g.columns,
                g.rows,
                n,
                self.library.settings.layout % 2 == 1,
                page,
            );
        }
        if heading == 2
            && self.library.settings.edge.is_multiple_of(5)
            && self.layout.dock.iter().any(|&(t, _, _, _)| t == tag)
        {
            return Some(29);
        }
        if heading == 4 && (400..450).contains(&tag) {
            return Some(8);
        }
        if heading == 8 && (400..450).contains(&tag) {
            return Some(self.desk.remembered_tag.max(100));
        }
        None
    }
}
