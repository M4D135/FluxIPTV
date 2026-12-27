use super::*;
use desktop::{GOLD, TEAL};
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
            self.metadata.clone().unwrap_or_default()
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
        lines(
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
                let outlined = *icon == "format";
                let glyph = !outlined && !icon.is_empty();
                let spacing = if glyph { 25. } else { 0. };
                let w = (title.chars().count() as f64 * 10.6 + 32. + spacing).clamp(54., 288.);
                if x + w > 900. {
                    break;
                }
                let pill = panel(
                    c,
                    rect(x, y, w, 41.),
                    0xffffff,
                    if outlined { 0.0 } else { 0.12 },
                    20.5,
                );
                if outlined {
                    stroke(pill, INK, 0.27, 1.35);
                }
                if glyph {
                    image(
                        pill,
                        rect(16., 11., 19., 19.),
                        symbol(icon, if *icon == "star.fill" { 0xffdb0d } else { INK }),
                        true,
                    );
                }
                center(lines(
                    pill,
                    rect(9. + spacing, 0., w - 18. - spacing, 41.),
                    title,
                    20.,
                    0.17,
                    INK,
                    1,
                ));
                x += w + 11.;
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
        label(c, rect(42., y + 76., 354., 37.), "SYNOPSIS", 18., 0.47, INK);
        let synopsis = if !info.description.is_empty() {
            info.description.clone()
        } else {
            self.synopsis_text()
        };
        let l = lines(
            c,
            rect(42., y + 109., 671., 260.),
            &synopsis,
            25.8,
            0.,
            INK,
            8,
        );
        v!(l,"setAdjustsFontSizeToFitWidth:",bool=>false);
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
        if !info.cast.is_empty() {
            label(
                c,
                rect(42., y + 445., 450., 35.),
                "DISTRIBUTION",
                18.,
                0.45,
                INK,
            );
            for (n, name) in cinema_info::names(&info.cast).take(4).enumerate() {
                let x = 42. + n as f64 * 165.;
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
                lines(c, rect(x, y + 564., 158., 34.), name, 18., 0.26, INK, 1);
            }
        }
        if !self.inline_video() {
            let poster = panel(c, rect(1054., 65., 502., 710.), 0x0d1017, 1., 13.);
            sleeve_perspective(poster);
            shadow(poster);
            stroke(poster, 0xffffff, 0.26, 1.);
            desktop::tile(
                poster,
                &item,
                if item.kind == Kind::Live {
                    rect(8., 212., 486., 280.)
                } else {
                    rect(30., 6., 465., 697.)
                },
                &mut self.art,
            );
            gradient(
                poster,
                rect(0., 0., 37., 710.),
                &[(0xffffff, 0.20), (0, 0.9), (0xffffff, 0.19), (0, 0.69)],
                true,
            );
            let side = lines(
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
                self.hit(rect(1054., 65., 502., 710.), 950, "Examiner le boîtier 3D");
            }
        }
        let note = lines(c, rect(150., 996., 1620., 50.), "", 21., 0.04, 0xcacdd3, 1);
        center(note);
        self.layout.summary = Some(note);
        v!(self.status,"setTextColor:",Obj=>color(TEAL));
    }
}
