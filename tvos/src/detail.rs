use super::*;
use desktop::{GOLD, TEAL};
/// Shared date, duration, format and genre chips for cinema and series.
pub fn badge(c: Obj, x: f64, y: f64, right: f64, title: &str, icon: &str) -> Option<f64> {
    let outlined = icon == "format";
    let glyph = !outlined && !icon.is_empty();
    let spacing = if glyph { 27. } else { 0. };
    // DeskFlow sizes a chip by the shaped text. A fixed per-character
    // width shifts every following chip, especially for narrow digits.
    let attrs = o!(class("NSDictionary"),"dictionaryWithObject:forKey:",Obj=>font(19.5,0.3),Obj=>string("NSFont"));
    let measured = send!(string(title),"sizeWithAttributes:",Obj=>attrs;Point).x;
    let w = (measured.ceil() + 33. + spacing).clamp(54., 288.);
    if x + w > right {
        return None;
    }
    let pill = panel(
        c,
        rect(x, y, w, 41.),
        0xffffff,
        if outlined { 0.0 } else { 0.09 },
        20.5,
    );
    if outlined {
        stroke(pill, 0xffffff, 0.36, 1.);
    }
    if glyph {
        image(
            pill,
            rect(15., 10., 21., 21.),
            symbol(
                icon,
                if icon == "star.fill" {
                    0xffdb0d
                } else {
                    0xffffff
                },
            ),
            true,
        );
    }
    center(lines(
        pill,
        rect(9. + spacing, 0., w - 18. - spacing, 41.),
        title,
        19.5,
        0.30,
        if outlined { 0xe1e1e1 } else { 0xebebeb },
        1,
    ));
    Some(x + w + 12.)
}

impl Tv {
    /// One sleeve for film, series and episode sheets. Keep the whole
    /// poster visible inside its format even for square provider artwork.
    pub fn sheet_cover(&mut self, item: &Item, release: &str, cx: f64, top: f64, h: f64) {
        let size = case_model::Format::resolve(release, item.year).sleeve(h);
        let (w, edge, pad) = (size.width, size.spine, size.inset);
        let area = rect(cx - w / 2., top, w, h);
        let poster = panel(self.canvas, area, 0x141414, 1., size.radius);
        let inside = panel(poster, rect(0., 0., w, h), 0, 0., size.radius);
        v!(inside,"setClipsToBounds:",bool=>true);
        gradient(
            inside,
            rect(0., 0., edge, h),
            &[(0, 1.), (0x333333, 1.), (0x131313, 1.)],
            true,
        );
        panel(inside, rect(edge - 1., 0., 1., h), 0xffffff, 0.26, 0.);
        let side = literal_lines(
            inside,
            rect((edge - h * 0.78) / 2., (h - edge) / 2., h * 0.78, edge),
            &item.title,
            (h * 0.026).max(6.),
            0.30,
            0xd7d7d7,
            1,
        );
        center(side);
        v!(side,"setMinimumScaleFactor:",f64=>0.65);
        v!(side,"setTransform:",Scale=>Scale{a:0.,b:-1.,c:1.,d:0.,tx:0.,ty:0.});
        let (cw, ch) = (w - edge - pad, h - 2. * pad);
        let front = panel(
            inside,
            rect(edge, pad, cw, ch),
            0,
            1.,
            (size.radius * 0.55).max(2.),
        );
        v!(front,"setClipsToBounds:",bool=>true);
        if item.kind == Kind::Live {
            desktop::tile(
                front,
                item,
                rect(0., (ch - 280.) / 2., cw, 280.),
                &mut self.art,
            );
        } else if !self.art.hide_posters && (item.url == "demo" || item.id == "demo_series") {
            let width = cw.min(ch / 1.5);
            demo::poster(
                front,
                item,
                rect(
                    (cw - width) / 2.,
                    (ch - width * 1.5) / 2.,
                    width,
                    width * 1.5,
                ),
            );
        } else if !self.art.hide_posters && !item.logo.is_empty() {
            let im = image(front, rect(0., 0., cw, ch), NIL, true);
            self.art.show(im, &item.logo);
        } else {
            gradient(
                front,
                rect(0., 0., cw, ch),
                &[(0x172936, 1.), (0, 1.)],
                false,
            );
            let sys = if item.kind == Kind::Series {
                "square.stack.3d.up"
            } else {
                "film"
            };
            image(
                front,
                rect(cw / 2. - h * 0.045, h * 0.34, h * 0.09, h * 0.09),
                symbol(sys, 0xdadada),
                true,
            );
            center(literal_lines(
                front,
                rect(0.07 * cw, h * 0.46, 0.86 * cw, h * 0.18),
                &item.title,
                h * 0.045,
                0.32,
                0xdadada,
                3,
            ));
        }
        sleeve_finish(
            poster,
            w,
            h,
            size.radius,
            is_hd() && self.library.settings.profile == 0,
        );
        if item.kind != Kind::Live {
            self.hit(area, 950, "Examiner le boîtier 3D");
        }
    }
    pub fn detail(&mut self) {
        self.layout.custom = true;
        let item = self.item().clone();
        let c = self.canvas;
        let key = item_key(&self.source_id, &item);
        let demo = item.kind == Kind::Movie && item.url == "demo" && self.source_id == "demo";
        let info = if demo {
            MovieInfo {
                description: item.description.clone(),
                director: "Alexandre Laurent".into(),
                cast: "Camille Morel, Gabriel Martin, Louise Perrin".into(),
                genre: "Aventure, Drame".into(),
                release_date: if arg("--vhs") {
                    "1995".into()
                } else {
                    item.year.unwrap_or(2011).to_string()
                },
                duration: "1 h 48".into(),
                ..Default::default()
            }
        } else {
            self.details_with_catalogue()
        };
        #[cfg(target_abi = "sim")]
        let info = if demo && arg("--test-cast-pages") {
            MovieInfo {
                cast: (1..=21)
                    .map(|i| format!("Personne {i}"))
                    .collect::<Vec<_>>()
                    .join(", "),
                ..info
            }
        } else {
            info
        };
        if demo && !self.art.hide_posters {
            demo::scenery(c, self.selection);
        } else if !self.art.hide_posters {
            let im = image(c, rect(0., 0., 1920., 1080.), NIL, false);
            self.art.banner(
                im,
                info.backdrop.as_deref().or(item.backdrop.as_deref()),
                &item.logo,
            );
        }
        reading_scrim(c);
        self.glyph(rect(37., 46., 48., 66.), 8, "Retour", "chevron.left");
        image(
            c,
            rect(104., 67., 24., 24.),
            symbol(
                if item.kind == Kind::Live {
                    "tv"
                } else {
                    "film.fill"
                },
                GOLD,
            ),
            true,
        );
        typography(
            literal_lines(
                c,
                rect(145., 52., 620., 55.),
                &item.group.to_uppercase(),
                19.,
                0.36,
                0xd7d8df,
                1,
            ),
            1.3,
            0.,
        );
        literal_lines(
            c,
            rect(38., 111., 929., 54.),
            &item.title,
            30.5,
            0.41,
            0xffffff,
            1,
        );
        let mut badges = vec![];
        if !matches!(info.release_date.trim(), "" | "0") {
            badges.push((info.release_date.trim().to_owned(), "calendar"));
        }
        let length = dock_core::enrichment::title_duration(&info.duration);
        if !length.is_empty() {
            badges.push((length, "clock"))
        }
        if let Some(rating) = cinema_info::rating(&info) {
            badges.push((rating, "star.fill"));
        }
        if item.kind == Kind::Live {
            badges.push(("En direct".into(), "tv.fill"));
        }
        if !matches!(info.country.trim(), "" | "0") {
            badges.push((info.country.trim().to_owned(), "globe"));
        }
        if demo {
            badges.push(("4K".into(), "format"));
        }
        let preferred = if item.kind == Kind::Movie {
            self.playback_urls(&item)
                .first()
                .map(|url| self.playback_key(&item, url))
                .filter(|edition| self.library.data.history.contains_key(edition))
                .unwrap_or(key)
        } else {
            key
        };
        let at = self.library.data.resume(&preferred) / 1000;
        if at > 0 && item.kind != Kind::Live {
            badges.push((format!("Reprendre à {}", duration(at)), "play.fill"))
        }
        let mut y = 167.;
        let mut badge_line = |entries: &[(String, &str)]| {
            if entries.is_empty() {
                return;
            }
            let mut x = 38.;
            for (title, icon) in entries {
                let Some(next) = badge(c, x, y, 900., title, icon) else {
                    break;
                };
                x = next;
            }
            y += 51.;
        };
        badge_line(&badges);
        if demo {
            badge_line(&[
                ("Dolby Vision".into(), "format"),
                ("HEVC".into(), "format"),
                ("Dolby Digital Plus Atmos".into(), "format"),
                ("5.1".into(), "format"),
            ]);
        }
        let genres: Vec<_> = cinema_info::names(&info.genre)
            .take(5)
            .map(|name| (name.to_string(), ""))
            .collect();
        badge_line(&genres);
        if y < 243. {
            y = 243.
        }
        let mut x = 44.;
        let fav = self.library.data.favorites.contains(&self.catalog_key());
        for (tag, icon, title) in [
            (
                50,
                if item.kind == Kind::Series && item.url.is_empty() {
                    "list.bullet"
                } else {
                    "play.fill"
                },
                "Lire",
            ),
            (51, if fav { "star.fill" } else { "star" }, "Favori"),
            (26, "text.alignleft", "Description complète"),
        ] {
            let width = if tag == 50 { 64. } else { 48. };
            self.glyph(rect(x, y, width, 64.), tag, title, icon);
            x += width + 12.;
        }
        if item.kind == Kind::Live {
            self.glyph(rect(x, y, 48., 64.), 54, "Guide TV", "calendar");
            x += 60.;
        } else {
            if at > 0 {
                self.glyph(
                    rect(x, y, 48., 64.),
                    52,
                    "Depuis le début",
                    "backward.end.fill",
                );
                x += 60.;
            }
            if item.kind == Kind::Movie && self.replay.is_none() {
                x += self.trailer_command(x, y);
            }
        }
        self.glyph(
            rect(x, y, 48., 64.),
            23,
            "Favoris, listes et dock",
            "books.vertical",
        );
        panel(c, rect(42., y + 73., 679., 1.5), 0xffffff, 0.27, 0.);
        typography(
            label(
                c,
                rect(44., y + 75., 354., 37.),
                "SYNOPSIS",
                18.,
                0.42,
                0xd5d5d5,
            ),
            1.3,
            0.,
        );
        let synopsis = if !info.description.is_empty() {
            info.description.clone()
        } else {
            self.synopsis_text()
        };
        let l = literal_lines(
            c,
            rect(42., y + 112., 676., 277.),
            &synopsis,
            23.8,
            0.,
            0xf3f3f3,
            8,
        );
        v!(l,"setAdjustsFontSizeToFitWidth:",bool=>false);
        if !synopsis.is_empty() {
            typography(l, 0., 5.35);
        }
        v!(l, "sizeToFit");
        if !info.director.is_empty() {
            lines(
                c,
                rect(43., y + 410., 680., 35.),
                &format!("Réalisation  {}", info.director),
                18.,
                0.10,
                INK,
                1,
            );
        }
        let (page, pages, people) = cinema_info::cast_page(&info.cast, self.sleeve.cast_page);
        self.sleeve.cast_page = page;
        if !people.is_empty() {
            typography(
                label(
                    c,
                    rect(42., y + 445., 450., 35.),
                    "DISTRIBUTION",
                    18.,
                    0.42,
                    0xd5d5d5,
                ),
                1.3,
                0.,
            );
            // The sixth face reaches the movie sleeve. Keep the entire
            // strip below the case, even with no genre or date badges.
            let cast_top = if people.len() > 5 || pages > 1 {
                861.
            } else {
                y + 483.
            };
            let mut start = 42.;
            if pages > 1 {
                start += 66.;
                for (x, tag, title, icon, available) in [
                    (42., 970, "Acteurs précédents", "chevron.left", page > 0),
                    (
                        1830.,
                        971,
                        "Acteurs suivants",
                        "chevron.right",
                        page + 1 < pages,
                    ),
                ] {
                    let area = rect(x, cast_top + 8., 48., 64.);
                    if available {
                        self.glyph(area, tag, title, icon);
                    } else {
                        let muted = panel(c, area, 0xffffff, 0.04, 12.);
                        stroke(muted, INK, 0.14, 1.);
                        image(
                            muted,
                            rect(10., 18., 28., 28.),
                            symbol(icon, 0x64666a),
                            true,
                        );
                    }
                }
            }
            for (n, name) in people.into_iter().enumerate() {
                let x = start + n as f64 * 166.;
                let initials = name
                    .split_whitespace()
                    .take(2)
                    .filter_map(|s| s.chars().next())
                    .collect::<String>()
                    .to_uppercase();
                panel(c, rect(x, cast_top, 78., 78.), 0xffffff, 0.14, 39.);
                center(label(
                    c,
                    rect(x, cast_top, 78., 78.),
                    &initials,
                    28.,
                    0.22,
                    0xe6e6e6,
                ));
                if let Some(link) = self.sleeve.faces.get(name) {
                    let photo = image(c, rect(x, cast_top, 78., 78.), NIL, false);
                    v!(o!(photo,"layer"),"setCornerRadius:",f64=>39.);
                    self.art.show(photo, link);
                }
                let credit = literal_lines(
                    c,
                    rect(x, cast_top + 82., 148., 48.),
                    name,
                    18.,
                    0.26,
                    0xffffff,
                    2,
                );
                v!(credit,"setAdjustsFontSizeToFitWidth:",bool=>false);
                v!(credit,"setLineBreakMode:",isize=>4);
            }
        }
        // An unavailable arrow never captures focus at a page boundary.
        if matches!(self.focused_tag, 970 | 971) && self.control(self.focused_tag).is_null() {
            self.focus = self.control(if pages <= 1 {
                50
            } else if page == 0 {
                971
            } else {
                970
            });
        }
        if !self.inline_video() {
            self.sheet_cover(&item, &info.release_date, 1302., 37., 817.);
        }
        let note = lines(c, rect(147., 1001., 1620., 50.), "", 20., 0.04, 0xb7b7b7, 1);
        center(note);
        self.layout.summary = Some(note);
        v!(self.status,"setTextColor:",Obj=>color(TEAL));
    }
}
