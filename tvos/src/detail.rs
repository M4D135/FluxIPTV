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
        gradient(
            c,
            rect(0., 0., 1920., 1080.),
            &[
                (0x05080c, 0.89),
                (0x08131f, 0.74),
                (0x151d27, 0.26),
                (0x151d27, 0.06),
            ],
            true,
        );
        gradient(
            c,
            rect(0., 0., 1920., 1080.),
            &[(0, 0.05), (0, 0.11), (0, 0.55)],
            false,
        );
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
        if !info.release_date.is_empty() {
            badges.push(info.release_date.clone());
        }
        if demo {
            badges.push("1 h 58 min".into())
        }
        if let Some(rating) = info.rating {
            badges.push(format!("★  {rating:.1}").replace('.', ","));
        }
        if item.kind == Kind::Live {
            badges.push("En direct".into());
        }
        if demo {
            badges.extend(["France".into(), "4K".into()]);
        }
        let at = self.library.data.resume(&key) / 1000;
        if at > 0 && item.kind != Kind::Live {
            badges.push(format!("Reprendre à {}", duration(at)))
        }
        let mut y = 187.;
        let mut badge_line = |entries: &[String]| {
            let mut x = 42.;
            if entries.is_empty() {
                return;
            }
            for title in entries {
                let w = (title.chars().count() as f64 * 11.4 + 34.).min(251.);
                if x + w > 900. {
                    break;
                }
                panel(c, rect(x, y, w, 42.), 0xffffff, 0.12, 21.);
                center(lines(
                    c,
                    rect(x + 9., y, w - 18., 42.),
                    title,
                    20.,
                    0.21,
                    INK,
                    1,
                ));
                x += w + 12.;
            }
            y += 52.;
        };
        badge_line(&badges);
        if demo {
            badge_line(&[
                "Dolby Vision".into(),
                "HEVC".into(),
                "Dolby Digital Plus Atmos".into(),
                "5.1".into(),
            ]);
        }
        let genres: Vec<_> = info
            .genre
            .split(',')
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(String::from)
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
            self.glyph(rect(x, y, 64., 64.), tag, title, icon);
            x += 76.;
        }
        if item.kind == Kind::Live {
            self.glyph(rect(x, y, 64., 64.), 54, "Guide TV", "calendar");
            x += 76.;
        } else if at > 0 {
            self.glyph(
                rect(x, y, 64., 64.),
                52,
                "Depuis le début",
                "backward.end.fill",
            );
            x += 76.;
        } else if info.trailer.is_some() {
            self.glyph(rect(x, y, 64., 64.), 27, "Bande-annonce", "film");
            x += 76.;
        } else if item.kind == Kind::Movie {
            image(
                c,
                rect(x + 12., y + 18., 33., 30.),
                symbol("play.rectangle", MUTE),
                true,
            );
            lines(
                c,
                rect(x + 60., y, 224., 64.),
                if self.fetch_info.is_some() {
                    "Recherche en cours…"
                } else {
                    "Pas de bande-annonce"
                },
                19.,
                0.18,
                MUTE,
                1,
            );
            x += 292.;
        }
        self.glyph(
            rect(x, y, 64., 64.),
            23,
            "Favoris, listes et dock",
            "books.vertical",
        );
        x += 76.;
        if !item.url.is_empty() {
            self.glyph(rect(x, y, 64., 64.), 53, "Lecteur", "gearshape");
            x += 76.;
        }
        if item.kind != Kind::Live {
            self.glyph(
                rect(x, y, 64., 64.),
                59,
                "Déjà vu",
                if self.library.watched.contains(&self.catalog_key()) {
                    "checkmark.circle.fill"
                } else {
                    "checkmark.circle"
                },
            );
            x += 76.;
        }
        if self.library.others.values().any(|p| p.child) && !self.library.child {
            self.glyph(rect(x, y, 64., 64.), 280, "Accès enfants", "person.2");
        }
        panel(c, rect(42., y + 73., 679., 1.5), 0xffffff, 0.27, 0.);
        label(c, rect(42., y + 76., 354., 37.), "SYNOPSIS", 18., 0.47, INK);
        let synopsis = if !info.description.is_empty() {
            info.description.clone()
        } else {
            self.synopsis_text()
        };
        let l = lines(
            c,
            rect(42., y + 112., 675., 236.),
            &synopsis,
            23.,
            0.08,
            INK,
            8,
        );
        v!(l,"setAdjustsFontSizeToFitWidth:",bool=>false);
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
            for (n, name) in info.cast.split(',').map(str::trim).take(4).enumerate() {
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
                lines(c, rect(x, y + 564., 158., 34.), name, 18., 0.26, INK, 1);
            }
        }
        let poster = panel(c, rect(1054., 65., 502., 710.), 0x0d1017, 1., 13.);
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
        let note = lines(c, rect(150., 996., 1620., 50.), "", 21., 0.04, 0xcacdd3, 1);
        center(note);
        self.layout.summary = Some(note);
        v!(self.status,"setTextColor:",Obj=>color(TEAL));
    }
}
