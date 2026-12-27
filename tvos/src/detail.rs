use super::*;
use desktop::{GOLD, TEAL};
/// Shared date, duration, format and genre chips for cinema and series.
pub fn badge(c: Obj, x: f64, y: f64, right: f64, title: &str, icon: &str) -> Option<f64> {
    let outlined = icon == "format";
    let glyph = !outlined && !icon.is_empty();
    let spacing = if glyph { 27. } else { 0. };
    let w = (title.chars().count() as f64 * 10.1 + 34. + spacing).clamp(54., 288.);
    if x + w > right {
        return None;
    }
    let pill = panel(
        c,
        rect(x, y, w, 41.),
        0xffffff,
        if outlined { 0.0 } else { 0.12 },
        20.5,
    );
    if outlined {
        stroke(pill, 0xffffff, 0.27, 1.35);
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
        20.,
        0.19,
        0xffffff,
        1,
    ));
    Some(x + w + 11.)
}

impl Tv {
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
                release_date: "18 mars 2026".into(),
                country: "France".into(),
                duration: "1 h 58 min".into(),
                rating: Some(8.4),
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
        if demo {
            demo::scenery(c, self.selection);
        } else if !item.logo.is_empty() {
            let im = image(c, rect(0., 0., 1920., 1080.), NIL, false);
            self.art.show(im, &item.logo);
        }
        reading_scrim(c);
        self.glyph(rect(42., 62., 48., 66.), 8, "Retour", "chevron.left");
        image(
            c,
            rect(112., 82., 24., 24.),
            symbol(
                if item.kind == Kind::Live {
                    "tv"
                } else {
                    "ticket.fill"
                },
                GOLD,
            ),
            true,
        );
        lines(
            c,
            rect(157., 66., 620., 55.),
            &item.group.to_uppercase(),
            19.,
            0.46,
            0xd7d8df,
            1,
        );
        literal_lines(
            c,
            rect(42., 132., 927., 54.),
            &item.title,
            32.,
            0.43,
            INK,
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
        let mut y = 187.;
        let mut badge_line = |entries: &[(String, &str)]| {
            if entries.is_empty() {
                return;
            }
            let mut x = 42.;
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
        let mut x = 42.;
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
                rect(42., y + 76., 354., 37.),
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
            rect(42., y + 109., 679., 277.),
            &synopsis,
            24.,
            0.,
            0xf3f3f3,
            8,
        );
        v!(l,"setAdjustsFontSizeToFitWidth:",bool=>false);
        if !synopsis.is_empty() {
            typography(l, 0., 5.);
        }
        v!(l, "sizeToFit");
        if !info.director.is_empty() {
            lines(
                c,
                rect(42., y + 410., 680., 35.),
                &format!("Réalisation    {}", info.director),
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
                    let area = rect(x, y + 507., 48., 64.);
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
                panel(c, rect(x, y + 483., 78., 78.), 0xffffff, 0.14, 39.);
                center(label(
                    c,
                    rect(x, y + 483., 78., 78.),
                    &initials,
                    28.,
                    0.43,
                    INK,
                ));
                if let Some(link) = self.sleeve.faces.get(name) {
                    let photo = image(c, rect(x, y + 483., 78., 78.), NIL, false);
                    v!(o!(photo,"layer"),"setCornerRadius:",f64=>39.);
                    self.art.show(photo, link);
                }
                let credit = literal_lines(
                    c,
                    rect(x, y + 565., 148., 48.),
                    name,
                    18.,
                    0.26,
                    0xffffff,
                    2,
                );
                v!(credit, "sizeToFit");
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
            let poster = panel(c, rect(1051., 65., 502., 716.), 0x0d1017, 1., 13.);
            sleeve_perspective(poster);
            shadow(poster);
            stroke(poster, 0xffffff, 0.26, 1.);
            desktop::tile(
                poster,
                &item,
                if item.kind == Kind::Live {
                    rect(8., 212., 486., 280.)
                } else {
                    rect(33., 6., 464., 703.)
                },
                &mut self.art,
            );
            gradient(
                poster,
                rect(0., 0., 37., 716.),
                &[(0x2d2d2d, 1.), (0, 0.96), (0x4f4f4f, 1.)],
                true,
            );
            let side = literal_lines(
                poster,
                rect(-249., 341., 530., 25.),
                &item.title,
                17.,
                0.43,
                INK,
                1,
            );
            center(side);
            v!(side,"setTransform:",Scale=>Scale{a:0.,b:-1.,c:1.,d:0.,tx:0.,ty:0.});
            if item.kind != Kind::Live {
                self.hit(rect(1051., 65., 502., 716.), 950, "Examiner le boîtier 3D");
            }
        }
        let note = lines(c, rect(150., 996., 1620., 50.), "", 21., 0.04, 0xcacdd3, 1);
        center(note);
        self.layout.summary = Some(note);
        v!(self.status,"setTextColor:",Obj=>color(TEAL));
    }
}
