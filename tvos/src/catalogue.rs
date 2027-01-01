use super::*;
use desktop::{tile, GOLD, TEAL};

pub(crate) const PANORAMA: isize = -734;
pub(crate) const CARD_SURFACE: isize = -735;

fn landscape_caption(host: Obj, item: &Item, facts: &str, area: Rect) {
    positioned_gradient(host, area, &[(0, 0.), (0, 0.88)], &[0.30, 1.], false);
    let width = area.w - 28.;
    let bottom = area.h - 12.;
    let title = literal_lines(
        host,
        rect(14., 0., width, 58.),
        &item.title,
        23.,
        0.42,
        INK,
        2,
    );
    let height = send!(title,"sizeThatFits:",Point=>Point{x:width,y:58.};Point)
        .y
        .ceil()
        .min(58.);
    v!(title,"setFrame:",Rect=>rect(14.,bottom-25.-height,width,height));
    literal_lines(
        host,
        rect(14., bottom - 22., width, 22.),
        facts,
        17.,
        0.14,
        0xbdbdbd,
        1,
    );
}

pub(crate) struct Grid {
    pub columns: usize,
    pub rows: usize,
    pub live: bool,
    pub left: f64,
    pub top: f64,
    pub bottom: f64,
    pub right: f64,
    pub x: f64,
    pub banner_y: f64,
    pub banner_h: f64,
    pub grid_top: f64,
    pub cell_w: f64,
    pub cell_h: f64,
    pub caption: f64,
    pub col_gap: f64,
    pub row_gap: f64,
    pub pad_x: f64,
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
    pub(crate) fn grid(&self) -> Grid {
        let opt = &self.library.settings;
        let edge = opt.edge % 5;
        let left = if edge == 2 { 192. } else { 44. };
        let right = if edge == 3 { 1728. } else { 1876. };
        let top = match edge {
            1 => 173.,
            4 => 38.,
            _ => 40.,
        };
        let bottom = if edge == 0 { 898. } else { 1050. };
        let x = left + if opt.hide_sidebar { 86. } else { 345. };
        let width = right - x;
        let search = self.desk.tab == 0;
        let live = self.desk.tab == 1 || matches!(self.desk.tab, 0 | 4) && self.search_scope() == 1;
        if live {
            let columns = if opt.hide_sidebar {
                6
            } else if matches!(edge, 2 | 3) {
                4
            } else {
                5
            };
            let rows = 4;
            let grid_top = top + 82.;
            let free = bottom - grid_top + 2.;
            let col_gap = [2., 5., 10.][opt.spacing % 3];
            let pad_x = 12.;
            let cell_w = (width - 2. * pad_x - col_gap * (columns - 1) as f64) / columns as f64;
            let pitch = free / rows as f64;
            let caption = 44.75;
            let cell_h = (pitch - 53.).min(cell_w * 9. / 16.);
            let row_gap = (pitch - cell_h - caption).max(4.);
            Grid {
                columns,
                rows,
                live,
                left,
                top,
                bottom,
                right,
                x,
                banner_y: grid_top,
                banner_h: 0.,
                grid_top,
                cell_w,
                cell_h,
                caption,
                col_gap,
                row_gap,
                pad_x,
            }
        } else {
            let banner_y = top + if search { 78. } else { 66. };
            let area_h = (bottom - 6. - banner_y).max(320.);
            let banner_floor = opt.look.banner_floor(opt.expanded, search || edge == 4);
            let plan = opt.look.plan(
                width,
                area_h,
                banner_floor,
                opt.spacing,
                opt.expanded,
                opt.sleeve_names,
            );
            Grid {
                columns: plan.cols,
                rows: plan.rows,
                live,
                left,
                top,
                bottom,
                right,
                x,
                banner_y,
                banner_h: plan.banner,
                // Reserve enough room for the first row's focus ring.
                grid_top: banner_y + plan.banner + if plan.banner < 206. { 18. } else { 14. },
                cell_w: plan.width,
                cell_h: plan.height,
                caption: plan.caption,
                col_gap: plan.col_gap,
                row_gap: plan.row_gap,
                pad_x: plan.inset,
            }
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
        let skin = self.window_skin();
        surface::plate(
            self.canvas,
            rect(
                g.left,
                g.top,
                if small { 73. } else { 329. },
                g.bottom - g.top,
            ),
            32.,
            skin,
            surface::Surface::Window,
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
            &language::caption(TABS[tab]).to_uppercase(),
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
                    self.desk.current == tag && self.desk.list.is_none(),
                );
                y += 55.;
            }
            if !self.library.lists.is_empty() {
                self.sidebar_rows(left, y, g.bottom);
            }
            return;
        }
        let row_height = if g.live { 48. } else { 44. };
        let pitch = if g.live { 59. } else { 49. };
        let query = if self.desk.group_query.is_empty() {
            "Filtrer les catégories".to_owned()
        } else {
            self.desk.group_query.clone()
        };
        self.line_choice(
            rect(left, y, 304., row_height),
            &query,
            31,
            "magnifyingglass",
            TEAL,
            !self.desk.group_query.is_empty(),
        );
        y += pitch;
        let code = self.desk.facet.as_deref();
        let name: String = match code {
            Some(values) => {
                let mut selected = values.split(',');
                let first = facet_name(selected.next().unwrap_or_default(), g.live);
                match selected.count() {
                    0 => first.into(),
                    extra => format!("{first}    +{extra}"),
                }
            }
            None if g.live => "Tous les pays".into(),
            None => "Toutes les langues".into(),
        };
        let menu = self.line_choice(
            rect(left, y, 304., row_height),
            &name,
            33,
            if g.live { "globe" } else { "character.bubble" },
            TEAL,
            code.is_some(),
        );
        if self.desk.facet.is_none() {
            image(
                menu,
                rect(272., row_height / 2. - 10., 17., 20.),
                symbol("chevron.up.chevron.down", TEAL),
                true,
            );
        }
        y += pitch;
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
            let button = self.line_choice(
                rect(left, y, 304., row_height),
                text,
                tag,
                icon,
                TEAL,
                selected,
            );
            let number = lines(
                button,
                rect(if selected { 214. } else { 232. }, 0., 60., row_height),
                &total.to_string(),
                16.,
                0.12,
                TEAL,
                1,
            );
            v!(number,"setTextAlignment:",isize=>2);
            y += pitch.min(55.);
        }
        self.sidebar_rows(left, y, g.bottom);
    }
    fn top_bar(&mut self, g: &Grid) {
        let n = self.matches.len();
        let tab = self.desk.tab;
        let title = match tab {
            2 => "Cinéma",
            4 if g.live => "Favoris · Chaînes TV",
            _ => TABS[tab],
        };
        let y = g.top - if tab == 0 { 3. } else { 7. };
        let category = if g.live {
            1
        } else if tab == 0 {
            self.search_scope()
        } else {
            tab
        };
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
            324.
        } else if g.live {
            354.
        } else {
            334.
        };
        let right = g.right;
        let reserve = if g.live { 312. } else { 370. };
        let field_w = (right - reserve - start).clamp(260., if tab == 0 { 492. } else { 576. });
        surface::plate(
            self.canvas,
            rect(start, y + 10., field_w, 52.),
            24.,
            self.window_skin(),
            surface::Surface::Small,
        );
        let facets = matches!(tab, 1..=3) && self.library.settings.hide_sidebar;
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
                if g.live { "Pays" } else { "Langues" },
            );
            image(
                globe,
                rect(12., 12., 20., 20.),
                symbol("globe", 0xc6c6d0),
                true,
            );
        }
        let zones = self.hit(
            rect(right - 114., y + 17., 111., 38.),
            466,
            "Changer de zone",
        );
        let capsule = panel(zones, rect(0., 0., 111., 38.), 0x222533, 0.28, 19.);
        stroke(capsule, 0xadcae5, 0.28, 1.);
        let plan = panel(zones, rect(8., 5., 50., 28.), 0, 0.28, 5.);
        stroke(plan, INK, 0.45, 1.5);
        let mut area = rect(4., 4., 42., 20.);
        let raw_edge = self.library.settings.edge % 5;
        let edge = if self.desk.temp_dock { 0 } else { raw_edge };
        let bar = if edge == 1 {
            area.h -= 6.;
            area.y += 6.;
            rect(14., 4., 22., 4.)
        } else if edge == 2 || edge == 3 {
            area.w -= 6.;
            if edge == 2 {
                area.x += 6.;
            }
            rect(if edge == 2 { 4. } else { 42. }, 8., 4., 12.)
        } else {
            if edge == 0 {
                area.h -= 6.;
            }
            rect(14., 20., 22., 4.)
        };
        let dock_part = panel(plan, bar, INK, 1., 2.);
        v!(dock_part,"setHidden:",bool=>raw_edge == 4 && !self.desk.temp_dock);
        self.layout.zone_parts[1] = dock_part;
        self.layout.zone_parts[3] = panel(plan, rect(area.x, area.y, area.w, 3.5), INK, 1., 1.7);
        area.y += 5.5;
        area.h -= 5.5;
        let side = if self.library.settings.hide_sidebar {
            3.
        } else {
            area.w * 0.22
        };
        self.layout.zone_parts[2] = panel(plan, rect(area.x, area.y, side, area.h), INK, 1., 1.5);
        if !self.matches.is_empty() {
            self.layout.zone_parts[0] = panel(
                plan,
                rect(area.x + side + 2., area.y, area.w - side - 2., area.h),
                INK,
                1.,
                2.,
            );
        }
        let plate = panel(zones, rect(70., 6., 34., 26.), 0, 0.33, 6.);
        stroke(plate, INK, 0.50, 1.5);
        image(
            zones,
            rect(74., 10., 26., 18.),
            symbol("playpause.fill", INK),
            true,
        );
        let horizontal = self.horizontal_grid();
        let axis = self.glyph(
            rect(right - 296., y + 14., 52., 44.),
            464,
            "Sens du défilement",
            if horizontal {
                "arrow.left.arrow.right"
            } else {
                "arrow.up.arrow.down"
            },
        );
        v!(axis,"setAccessibilityValue:",Obj=>ui(if horizontal{"Horizontal"}else{"Vertical"}));
        for (x_pos, tag, title, sys) in [
            (right - 236., 34, "Trier", "line.3.horizontal.decrease"),
            (right - 176., 60, "Actualiser", "arrow.clockwise"),
        ] {
            self.glyph(rect(x_pos, y + 14., 52., 44.), tag, title, sys);
        }
        if !g.live {
            self.glyph(
                rect(right - 356., y + 14., 52., 44.),
                465,
                "Lire tout le résumé",
                "text.alignleft",
            );
        }
    }

    fn media_card(&mut self, button: Obj, item: &Item, area: Rect, caption: f64) {
        let (w, h) = (area.w, area.h);
        let ring = panel(button, rect(-4., -4., w + 8., h + caption + 8.), 0, 0., 15.);
        v!(ring,"setTag:",isize=>-121);
        let look = self.library.settings.look;
        if look.is_sleeve() {
            tile(button, item, area, &mut self.art);
            if caption > 0. {
                center(literal_lines(
                    button,
                    rect(1., h + 2., w - 2., caption - 2.),
                    dock_core::sleeve::printed_name(&item.title).0,
                    17.,
                    0.23,
                    INK,
                    2,
                ));
            }
            return;
        }
        let wide = look == CatalogLook::Wide;
        let card = panel(button, area, 0, 0.46, 15.);
        v!(card,"setTag:",isize=>CARD_SURFACE);
        stroke(card, INK, 0.10, 1.);
        v!(card,"setClipsToBounds:",bool=>true);
        let facts = cinema_info::card_facts(item);
        v!(button,"setAccessibilityLabel:",Obj=>string(&format!("{}, {}",item.title,facts)));
        let demo = match item.kind {
            Kind::Series if item.id == "demo_series" => Some(2),
            _ if item.url == "demo" => item
                .id
                .strip_prefix("demo")
                .and_then(|n| n.parse::<usize>().ok())
                .filter(|&n| n < 4),
            _ => None,
        };
        if let Some(index) = demo.filter(|_| wide && !self.art.hide_posters) {
            let scene = panel(card, rect(0., 0., 1920., 1080.), 0, 0., 0.);
            demo::scenery(scene, index);
            scale(scene, w / 1920.);
            v!(scene,"setCenter:",Point=>Point{x:w/2.,y:h/2.});
            landscape_caption(card, item, &facts, area);
            return;
        }

        // This card remains readable while a panorama is arriving, on failure
        // and for a source with no wide art. Keep the true sleeve aspect ratio.
        let margin = 7.;
        let left = if self.art.hide_posters {
            14.
        } else {
            let cover_h = h - margin * 2.;
            let sleeve = cover_h / 1.5;
            tile(
                card,
                item,
                rect(margin, margin, sleeve, cover_h),
                &mut self.art,
            );
            margin + sleeve + 14.
        };
        let width = w - left - if wide { 14. } else { 44. };
        let title_lines = if wide {
            3
        } else if h < 96. {
            1
        } else {
            2
        };
        let story = if wide && !item.description.trim().is_empty() {
            Some(literal_lines(
                card,
                rect(left, 0., width, 92.),
                &item.description,
                18.,
                0.,
                0xc7c7c7,
                4,
            ))
        } else {
            None
        };
        let title = literal_lines(
            card,
            rect(left, 0., width, h),
            &item.title,
            23.,
            0.42,
            INK,
            title_lines,
        );
        let measured = send!(title,"sizeThatFits:",Point=>Point{x:width,y:h};Point);
        let gap = if wide { 7. } else { 4. };
        let title_h = measured
            .y
            .ceil()
            .clamp(28., (h - 2. * margin - gap - 22.).max(28.));
        let copy_room = h - 2. * margin - title_h - 22. - 2. * gap;
        let story_h = story.filter(|_| copy_room >= 22.).map_or(0., |label| {
            let measured = send!(label,"sizeThatFits:",Point=>Point{x:width,y:92.};Point);
            measured
                .y
                .ceil()
                .min((copy_room / 22.).floor() * 22.)
                .min(92.)
        });
        let height = title_h + gap + 22. + if story_h > 0. { gap + story_h } else { 0. };
        let top = ((h - height) * 0.5).max(0.);
        v!(title,"setFrame:",Rect=>rect(left,top,width,title_h));
        literal_lines(
            card,
            rect(left, top + title_h + gap, width, 22.),
            &facts,
            17.,
            0.14,
            0xbdbdbd,
            1,
        );
        if let Some(label) = story {
            v!(label,"setFrame:",Rect=>rect(left,top+height-story_h,width,story_h));
        }
        if wide && !self.art.hide_posters {
            let picture = image(card, area, NIL, false);
            v!(picture,"setTag:",isize=>PANORAMA);
            v!(picture,"setHidden:",bool=>true);
            landscape_caption(picture, item, &facts, area);
            if let Some(url) = self.art.scene(item).map(str::to_owned) {
                self.art.panorama(picture, &url);
            }
        }
    }

    /// The movie details may supply better art than the initial catalogue.
    /// Resolve the current slot again: a scroll can have replaced its views.
    pub(crate) fn update_panorama(&mut self, id: usize, url: &str) {
        if self.library.settings.look != CatalogLook::Wide {
            return;
        }
        let first = self.desk.first;
        let n = self
            .matches
            .iter()
            .skip(first)
            .take(self.grid_slots())
            .position(|&i| i == id);
        if let Some(n) = n {
            let button = self.control(100 + n as isize);
            let image = o!(button,"viewWithTag:",isize=>PANORAMA);
            if !image.is_null() {
                self.art.panorama(image, url);
            }
        }
    }

    pub(crate) fn install_edge_sentinels(&self) {
        for (tag, area) in [
            (-901, rect(0., 0., 1920., 2.)),
            (-902, rect(0., 1078., 1920., 2.)),
            (-904, rect(0., 0., 2., 1080.)),
            (-908, rect(1918., 0., 2., 1080.)),
        ] {
            let s = o!(class("UIButton"),"buttonWithType:",isize=>0);
            v!(s,"setFrame:",Rect=>area);
            v!(s,"setTag:",isize=>tag);
            v!(s,"setAlpha:",f64=>0.02);
            v!(s,"setIsAccessibilityElement:",bool=>false);
            v!(self.canvas,"addSubview:",Obj=>s);
        }
    }

    fn render_browse_tiles(&mut self, g: &Grid, retained: &[Obj]) {
        let host = self.layout.grid_host;
        if host.is_null() {
            return;
        }
        let slots = g.columns * g.rows;
        let first = self.desk.first;
        let ids = self
            .matches
            .iter()
            .skip(first)
            .take(slots)
            .copied()
            .collect::<Vec<_>>();
        let x = g.x + g.pad_x;
        let top = g.grid_top;
        let w = g.cell_w;
        let h = g.cell_h;
        let caption = g.caption;
        let col_stride = w + g.col_gap;
        let row_stride = h + caption + g.row_gap;
        let horizontal = self.horizontal_grid();
        if ids.is_empty() {
            label(
                host,
                rect(g.x + 30., top + 40., (g.right - g.x) - 50., 64.),
                "Aucun titre dans cette sélection",
                29.,
                0.25,
                INK,
            );
            return;
        }
        for (n, id) in ids.into_iter().enumerate() {
            let (col, row) = if !horizontal {
                (n % g.columns, n / g.columns)
            } else {
                (n / g.rows, n % g.rows)
            };
            let frame = rect(
                x + col as f64 * col_stride,
                top + row as f64 * row_stride,
                w,
                h + caption,
            );
            let tag = 100 + n as isize;
            if let Some(&button) = retained.get(n).filter(|b| !b.is_null()) {
                // A focused cover is scaled, so move its centre, not its frame.
                v!(button,"setCenter:",Point=>Point{x:frame.x + w/2.,y:frame.y + frame.h/2.});
                self.add_control(button, tag);
                continue;
            }
            let item = self.catalog.items[id].clone();
            let b = self.hit(frame, tag, &item.title);
            v!(host,"addSubview:",Obj=>b);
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
                let mut cap = number.clone();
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
                    cap.push_str(if language::english() {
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
                    cap.push_str(&format!(", replay {days} {suffix}"));
                }
                let programme = epg::on_air(self.guide.rows(id, &item), now());
                let detail = programme
                    .current
                    .filter(|p| !p.title.trim().is_empty())
                    .map_or(item.group.as_str(), |p| p.title.as_str());
                v!(b,"setAccessibilityLabel:",Obj=>string(&format!("{cap}, {}, {detail}",item.title)));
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
                let subtitle = literal_lines(
                    b,
                    rect(inset, h + 27.25, w - 2. * inset, 17.5),
                    detail,
                    14.,
                    0.,
                    0xcacace,
                    1,
                );
                shadow(subtitle);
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
                let badge = if !g.live && !self.library.settings.look.is_sleeve() {
                    rect(10., 10., 26., 26.)
                } else {
                    rect(w - 36., h - 34., 26., 26.)
                };
                image(b, badge, symbol("checkmark.circle.fill", TEAL), true);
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
    }

    pub(crate) fn refresh_browse_tiles(&mut self, first: usize, slot: usize) {
        let g = self.grid();
        let host = self.layout.grid_host;
        let slots = (g.columns * g.rows).min(self.matches.len().saturating_sub(first));
        if self.desk.screen != Panel::Browse || host.is_null() || slot >= slots {
            return;
        }
        let previous = self.desk.first;
        self.desk.first = first;
        let tag = 100 + slot as isize;
        self.preview_target = None;
        self.preview = None;
        self.focus = NIL;
        FOCUS.with(|f| f.set(NIL));

        // Scrolling only changes the window on the same results. Keep the
        // overlapping rows (or columns), including their pending artwork.
        let mut retained = vec![NIL; slots];
        self.buttons.retain(|&(t, button)| {
            if !(100..desk::BROWSE_TILE_END).contains(&t) {
                return true;
            }
            let index = previous + (t - 100) as usize;
            if (first..first + slots).contains(&index) {
                retained[index - first] = button;
            } else {
                self.art.detach(button);
                v!(button, "removeFromSuperview");
            }
            false
        });
        // A newly mounted strip needs its initial styling, including
        // the tiles that were previously outside the visible window.
        self.layout.highlighted = NIL;
        self.layout.dock_return = NIL;
        self.render_browse_tiles(&g, &retained);
        self.focus_tag(tag);
    }

    pub fn catalogue(&mut self) {
        self.layout.custom = true;
        if !self.matches.is_empty() && self.desk.first >= self.matches.len() {
            self.sync_browse_window(false);
        }
        let c = self.canvas;
        let g = self.grid();
        let x = g.x + if g.live { -1. } else { 1. };
        let width = g.right - g.x;
        let demo = self.source_id == "demo";
        let active_id = self
            .browse_active_match()
            .and_then(|idx| self.matches.get(idx).copied());
        if g.live && !matches!(self.window_skin().0, "Verre" | "Couleurs") {
            surface::plate(
                c,
                rect(g.x - 6., g.top, g.right - g.x + 6., g.bottom - g.top),
                28.,
                self.window_skin(),
                surface::Surface::Window,
            );
        }
        if !g.live {
            let posters = self.library.settings.artwork;
            let backdrop = panel(
                c,
                rect(0., 0., 1920., 1080.),
                0x1a232e,
                if posters && !self.matches.is_empty() {
                    1.
                } else {
                    0.
                },
                0.,
            );
            let area = rect(441.6, 0., 1612.8, 907.2);
            if demo && posters && !self.matches.is_empty() {
                let scene = panel(backdrop, rect(0., 0., 1920., 1080.), 0, 0., 0.);
                let item = active_id.map(|id| &self.catalog.items[id]);
                let palette = match item {
                    Some(item) if item.kind == Kind::Series => 2,
                    Some(item) => item
                        .id
                        .strip_prefix("demo")
                        .and_then(|id| id.parse().ok())
                        .unwrap_or_default(),
                    None => 0,
                };
                demo::scenery(scene, palette);
                scale(scene, 0.84);
                v!(scene,"setCenter:",Point=>Point{x:area.x+area.w/2.,y:area.h/2.});
            }
            let art = image(backdrop, area, NIL, false);
            self.layout.art = Some(art);
            if posters {
                self.layout.ink.update(art, &[], true);
            }
            if let Some(id) = active_id {
                // On a 16:9 screen the second row needs some of the banner.
                // Keep credits beside the facts and give the synopsis the full width.
                let short = g.banner_h < 206.;
                let y = g.banner_y - if short { 4. } else { 0. };
                let (title_y, title_h, facts_y, syn_y) = if short {
                    (18., 36., 54., 84.)
                } else {
                    (22., 46., 70., 103.)
                };
                let (credits_x, credits_y, credits_w, syn_h) = if short {
                    (940., facts_y + 2., width - 948., g.banner_h - syn_y)
                } else {
                    (0., g.banner_h - 27., 901., g.banner_h - 28. - syn_y)
                };
                let max_lines = if self.library.settings.expanded {
                    12
                } else {
                    5
                };
                let (line_h, min_lines) = if short { (24., 2) } else { (26., 3) };
                let syn_lines = ((syn_h / line_h).floor() as isize).clamp(min_lines, max_lines);
                for (idx, (area, size, weight, lines_n)) in [
                    (
                        rect(x, y, 901., if short { 18. } else { 24. }),
                        16.,
                        0.46,
                        1,
                    ),
                    (
                        rect(x, y + title_y, 901., title_h),
                        if short { 31. } else { 36. },
                        0.44,
                        1,
                    ),
                    (rect(x, y + facts_y, 901., 30.), 20., 0.23, 1),
                    (
                        rect(
                            x,
                            y + syn_y,
                            if short { width.min(1280.) } else { 901. },
                            syn_h,
                        ),
                        if short { 19. } else { 21. },
                        0.,
                        syn_lines,
                    ),
                    (
                        rect(x + credits_x, y + credits_y, credits_w, 26.),
                        18.,
                        0.,
                        1,
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let l = lines(c, area, "", size, weight, INK, lines_n);
                    if idx == 1 {
                        v!(l,"setMinimumScaleFactor:",f64=>0.55);
                    }
                    if lines_n > 1 {
                        v!(l,"setAdjustsFontSizeToFitWidth:",bool=>false);
                    }
                    self.layout.headline.push(l);
                }
                let score = lines(
                    c,
                    rect(x, y + facts_y - 1., 104., 32.),
                    "",
                    20.,
                    0.23,
                    INK,
                    1,
                );
                center(score);
                v!(score,"setBackgroundColor:",Obj=>opacity(0,0.65));
                v!(score,"setClipsToBounds:",bool=>true);
                v!(o!(score,"layer"),"setCornerRadius:",f64=>16.);
                let star = image(
                    c,
                    rect(x, y + facts_y + 3., 24., 24.),
                    symbol("star.fill", GOLD),
                    true,
                );
                self.layout.rating = Some((score, star));
                self.headline(id, None);
            }
        }
        self.sidebar(&g);
        self.top_bar(&g);
        self.install_edge_sentinels();
        // A full-screen interactive view in front of the sidebar and toolbar
        // hides their buttons from the tvOS focus engine. Keep tile coordinates
        // in canvas space, but limit hit-testing to the actual grid.
        let area = rect(g.x, g.grid_top, g.right - g.x, g.bottom - g.grid_top);
        self.layout.grid_host = view(c, "UIView", area);
        v!(self.layout.grid_host,"setBounds:",Rect=>area);
        self.render_browse_tiles(&g, &[]);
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
            lines[2] = format!(
                "{}  ·  1 h 48  ·  Aventure · Drame",
                item.year.unwrap_or(2011)
            );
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
                v!(score,"setFrame:",Rect=>rect(x,r.y-1.,105.,32.));
                x += 119.;
            }
            v!(star,"setHidden:",bool=>!fav);
            v!(star,"setFrame:",Rect=>rect(x,r.y+3.,24.,24.));
        }
        if let Some(art) = self.layout.art.filter(|_| self.library.settings.artwork) {
            self.layout.ink.update(art, &self.layout.headline, true);
        }
        if self.layout.focus_index != Some(id) {
            self.layout.focus_index = Some(id);
            if let Some(im) = self.layout.art {
                self.art.detach(im);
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
                self.sync_browse_window(false);
                self.draw(464)
            }
            465 => {
                self.library.settings.expanded = !self.library.settings.expanded;
                self.persist();
                self.sync_browse_window(false);
                self.draw(465)
            }
            466 => self.next_zone(true),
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
    pub(crate) fn dock_entry_tag(&self) -> Option<isize> {
        self.layout
            .dock
            .iter()
            .find(|&&(t, _, _, _)| t == self.desk.current)
            .or_else(|| self.layout.dock.first())
            .map(|&(t, _, _, _)| t)
    }

    fn dock_entry_deferred(&self, next: Obj) -> Option<desk::Deferred> {
        if self.layout.dock.is_empty() && self.library.settings.edge % 5 == 4 {
            return Some(desk::Deferred::RevealDock);
        }
        let target = self.dock_button(self.desk.current);
        (!target.is_null() && target != next).then_some(desk::Deferred::View(target))
    }

    pub(crate) fn dock_redirect(
        &self,
        old: Obj,
        next: Obj,
        edge: usize,
        heading: usize,
        fresh: bool,
    ) -> Option<desk::Deferred> {
        let dock = &self.layout.dock;
        let index = dock.iter().position(|entry| entry.1 == old)?;
        // An automatic repeat at the end of the dock must stay on the
        // current icon. UIKit may otherwise select a poster under the dock.
        let step = window::dock_step(edge, heading, index, dock.len(), fresh)
            .unwrap_or(window::DockStep::Icon(index));
        let target = match step {
            window::DockStep::Icon(i) => dock[i].1,
            window::DockStep::Search => self.control(29),
            window::DockStep::Return => {
                let origin = self.layout.dock_return;
                if self.buttons.iter().any(|v| v.1 == origin) {
                    origin
                } else {
                    self.control(self.remembered_browse_tile())
                }
            }
        };
        (!target.is_null() && target != next).then_some(desk::Deferred::View(target))
    }

    // The row beside a poster depends on the artwork size. Enter the applied
    // filter, even if the user browsed other rows without selecting one.
    fn sidebar_entry(&self, next: Obj) -> Option<desk::Deferred> {
        let d = &self.desk;
        let mut target = if self.library.settings.hide_sidebar {
            35
        } else if d.tab == 0 {
            459 + self.search_scope().max(1) as isize
        } else if d.tab >= 4 {
            match d.current {
                14 | 15 | 66..=68 => d.current,
                _ => 14,
            }
        } else {
            36
        };
        if !self.library.settings.hide_sidebar && d.tab != 0 && d.sidebar_fit > 0 {
            let selected = if d.tab >= 4 {
                d.list.filter(|&i| i < self.library.lists.len())
            } else {
                d.group
                    .as_ref()
                    .and_then(|name| d.group_keys.iter().position(|&i| &d.groups[i].0 == name))
            };
            if let Some(at) = selected {
                let first = d
                    .sidebar_start
                    .clamp((at + 1).saturating_sub(d.sidebar_fit), at);
                target = 400 + (at - first) as isize;
                if first != d.sidebar_start {
                    return Some(desk::Deferred::Sidebar(first, target));
                }
            }
        }
        let button = self.control(target);
        (!button.is_null() && button != next).then_some(desk::Deferred::View(button))
    }

    pub(crate) fn remembered_browse_tile(&self) -> isize {
        if self.matches.is_empty() {
            return 29;
        }
        let max_slot = self
            .matches
            .len()
            .saturating_sub(self.desk.first)
            .min(self.grid_slots())
            .saturating_sub(1);
        self.desk.remembered_tag.clamp(100, 100 + max_slot as isize)
    }

    pub(crate) fn browse_focus_redirect(
        &mut self,
        old: Obj,
        tag: isize,
        heading: usize,
        next: Obj,
    ) -> Option<desk::Deferred> {
        if !matches!(heading, 1 | 2 | 4 | 8) {
            return None;
        }
        let next_tag = self
            .buttons
            .iter()
            .find(|&&(_, b)| b == next)
            .map(|&(t, _)| t);
        let next_zone = next_tag.map(|nt| self.zone_for(nt, next));
        // The temporary dock opens at the bottom, without resizing the grid.
        let edge = match self.library.settings.edge % 5 {
            4 => 0,
            edge => edge,
        };
        let old_zone = self.zone_for(tag, old);
        let now = Instant::now();
        let fresh = self
            .layout
            .last_arrow
            .replace(now)
            .is_none_or(|last| now.duration_since(last).as_millis() >= 400);
        if old_zone == 1 {
            return self.dock_redirect(old, next, edge, heading, fresh);
        }
        if old_zone == 2 {
            if let Some(action) = self.sidebar_step(tag, heading) {
                return Some(action);
            }
        }
        if old_zone == 0 && (100..desk::BROWSE_TILE_END).contains(&tag) {
            let slot = (tag - 100) as usize;
            if let Some((new_first, new_slot)) = self.browse_window().step(slot, heading) {
                if new_first != self.desk.first {
                    return Some(desk::Deferred::Scroll(new_first, new_slot));
                }
                let want = 100 + new_slot as isize;
                return (next_tag != Some(want)).then_some(desk::Deferred::Tag(want));
            }
            return match heading {
                1 => (next_tag != Some(464)).then_some(desk::Deferred::Tag(464)),
                2 if edge == 0 => self.dock_entry_deferred(next),
                4 => self.sidebar_entry(next),
                8 if edge == 3 => self.dock_entry_deferred(next),
                _ => None,
            };
        }
        match old_zone {
            3 => match heading {
                2 => {
                    if !self.matches.is_empty() {
                        let want = self.remembered_browse_tile();
                        (next_tag != Some(want)).then_some(desk::Deferred::Tag(want))
                    } else {
                        self.sidebar_entry(next)
                    }
                }
                1 if edge == 1 || (edge == 0 && fresh) => self.dock_entry_deferred(next),
                4 if next_zone != Some(3) => self.sidebar_entry(next),
                8 if edge == 3 && next_zone != Some(1) && next_tag.is_none() => {
                    self.dock_entry_deferred(next)
                }
                _ => None,
            },
            2 => match heading {
                8 if !self.desk.organizing && (!matches!(tag, 8 | 9) || next_zone != Some(2)) => {
                    if !self.matches.is_empty() {
                        let want = self.remembered_browse_tile();
                        (next_tag != Some(want)).then_some(desk::Deferred::Tag(want))
                    } else {
                        (next_zone != Some(3)).then_some(desk::Deferred::Tag(29))
                    }
                }
                4 if next_zone != Some(2) => {
                    if edge == 2 {
                        self.dock_entry_deferred(next)
                    } else if !matches!(tag, 8 | 9 | 35) && !self.desk.organizing {
                        Some(desk::Deferred::Tag(8))
                    } else {
                        None
                    }
                }
                1 if edge == 1 && next_zone != Some(2) => self.dock_entry_deferred(next),
                2 if edge == 0 && next_zone != Some(2) => self.dock_entry_deferred(next),
                _ => None,
            },

            _ => None,
        }
    }
}
