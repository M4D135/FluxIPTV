//! tvOS episode browser. The empty parent series remains the library key,
//! while playback and resume use the provider's exact episode identifier.
use super::*;

impl Tv {
    pub fn select_clip(&mut self, n: usize) {
        if n >= self.episodes.len() {
            return;
        }
        self.desk.clip = n;
        self.episode = Some(n)
    }
    pub fn clip_action(&mut self, tag: isize) {
        let Some(range) = self
            .desk
            .seasons
            .iter()
            .find(|r| r.contains(&self.desk.clip))
            .cloned()
        else {
            return;
        };
        match tag {
            900..=909 => {
                let Some(next) = self
                    .desk
                    .seasons
                    .get(self.desk.season_start + (tag - 900) as usize)
                else {
                    return;
                };
                if !next.contains(&self.desk.clip) {
                    self.select_clip(next.start);
                    self.draw(940);
                } else {
                    self.focus_tag(940 + (self.desk.clip - self.desk.episode_start) as isize)
                }
            }
            920 | 921 => {
                let n = if tag == 921 {
                    self.desk.clip.saturating_add(1)
                } else {
                    self.desk.clip.saturating_sub(1)
                };
                if n == self.desk.clip || !range.contains(&n) {
                    return;
                }
                self.select_clip(n);
                self.draw(tag)
            }
            940..=944 => {
                let n = self.desk.episode_start + (tag - 940) as usize;
                if range.contains(&n) {
                    self.select_clip(n);
                    self.go(Panel::Detail, 50);
                }
            }
            _ => {}
        }
    }
    pub fn clip_focus(&mut self, tag: isize) {
        if (900..910).contains(&tag) {
            let next = self.desk.season_start + (tag - 900) as usize;
            if let Some(range) = self.desk.seasons.get(next) {
                if !range.contains(&self.desk.clip) {
                    let i = range.start;
                    self.select_clip(i);
                    self.draw(
                        900 + (next - strip_first(next, 0, self.desk.seasons.len(), 8)) as isize,
                    );
                }
            }
        } else if (940..945).contains(&tag) {
            let n = self.desk.episode_start + (tag - 940) as usize;
            if n != self.desk.clip && n < self.episodes.len() {
                self.select_clip(n);
                let Some(r) = self.desk.seasons.iter().find(|r| r.contains(&n)) else {
                    return;
                };
                let start = strip_first(n, r.start, r.end, 5);
                self.draw(940 + (n - start) as isize);
            }
        }
    }
    pub fn episode_panel(&mut self) {
        self.layout.custom = true;
        let c = self.canvas;
        let series = self.catalog.items[self.selection].clone();
        let k = self.desk.clip.min(self.episodes.len().saturating_sub(1));
        let Some(index) = self.desk.seasons.iter().position(|r| r.contains(&k)) else {
            return;
        };
        let range = self.desk.seasons[index].clone();
        self.select_clip(k);
        let item = self.episodes[k].clone();
        let demo = item.url == "demo";
        let season_title = item.group.rsplit(" · ").next().unwrap_or(&item.group);
        let season = season_title.rsplit(' ').next().unwrap_or("");
        let number = 1 + k - range.start;
        let panel_wall = panel(c, rect(0., 0., 1920., 1080.), 0x0d1118, 1., 0.);
        if demo {
            let sky = panel(panel_wall, rect(0., 0., 1920., 1080.), 0, 0., 0.);
            demo::scenery(sky, 2);
            scale(sky, 0.84);
            v!(sky,"setCenter:",Point=>Point{x:1248.,y:454.});
        } else if !series.logo.is_empty() {
            let bg = image(panel_wall, rect(444., 0., 1612., 905.), NIL, false);
            self.art.show(bg, &series.logo);
        }
        gradient(
            panel_wall,
            rect(0., 0., 1920., 1080.),
            &[(0, 1.), (0, 0.91), (0, 0.41), (0, 0.10)],
            true,
        );
        gradient(
            panel_wall,
            rect(0., 0., 1920., 190.),
            &[(0x0d1118, 0.96), (0x0d1118, 0.90), (0x0d1118, 0.)],
            false,
        );
        gradient(
            panel_wall,
            rect(0., 398., 1920., 580.),
            &[(0x0c1016, 0.), (0x0c1016, 0.48), (0x0c1016, 1.)],
            false,
        );
        self.glyph(rect(42., 70., 48., 64.), 8, "Retour", "chevron.left");
        image(
            c,
            rect(112., 90., 22., 22.),
            symbol("square.3.layers.3d", 0xc5afff),
            true,
        );
        label(c, rect(157., 76., 643., 53.), "SÉRIE", 18., 0.46, INK);
        lines(
            c,
            rect(42., 141., 1104., 83.),
            &series.title,
            52.,
            0.52,
            INK,
            1,
        );
        let mut x = 42.;
        let chips: Vec<String> = if demo {
            [
                "2014",
                "42 min",
                "1080p",
                "H.264",
                "Dolby Digital",
                "5.1",
                "Drame",
                "Famille",
            ]
            .into_iter()
            .map(str::to_string)
            .collect()
        } else {
            vec![
                series.group.clone(),
                format!("{} saisons", self.desk.seasons.len()),
                format!("{} épisodes", self.episodes.len()),
            ]
        };
        for title in chips {
            let w = (title.chars().count() as f64 * 11.4 + 37.).min(344.);
            if x + w >= 1150. {
                break;
            }
            let badge = panel(c, rect(x, 226., w, 42.), 0xffffff, 0.09, 21.);
            stroke(badge, INK, 0.25, 1.3);
            center(lines(
                badge,
                rect(6., 0., w - 12., 42.),
                &title,
                19.,
                0.30,
                INK,
                1,
            ));
            x += w + 12.;
        }
        self.glyph(
            rect(42., 278., 64., 64.),
            50,
            "Regarder l’épisode",
            "play.fill",
        );
        lines(
            c,
            rect(119., 277., 103., 64.),
            &format!("S{season} · E{number}"),
            19.,
            0.31,
            INK,
            1,
        );
        let fav = self.library.data.favorites.contains(&self.catalog_key());
        for (i, (tag, sys, name)) in [
            (51, if fav { "star.fill" } else { "star" }, "Favori"),
            (
                59,
                if self.library.watched.contains(&self.catalog_key()) {
                    "checkmark.circle.fill"
                } else {
                    "checkmark.circle"
                },
                "Déjà vu",
            ),
            (26, "text.alignleft", "Description complète"),
            (23, "books.vertical", "Favoris, listes et dock"),
            (
                57,
                if self.library.settings.autoplay {
                    "forward.end.fill"
                } else {
                    "forward.end"
                },
                "Enchaîner les épisodes",
            ),
            (53, "gearshape", "Lecteur"),
        ]
        .into_iter()
        .enumerate()
        {
            self.glyph(rect(220. + i as f64 * 61., 278., 51., 64.), tag, name, sys);
        }
        let resume = self.library.data.resume(&item_key(&self.source_id, &item));
        if resume > 0 {
            self.line_choice(
                rect(611., 283., 320., 52.),
                "Depuis le début",
                52,
                "backward.end.fill",
                INK,
                false,
            );
            lines(
                c,
                rect(950., 278., 213., 61.),
                &duration(resume / 1000),
                22.,
                0.29,
                INK,
                1,
            );
        }
        panel(c, rect(42., 353., 1042., 1.), 0xffffff, 0.43, 0.);
        let name = if demo && index == 11 {
            format!("{season_title} — La dernière tournée")
        } else {
            season_title.into()
        };
        lines(
            c,
            rect(42., 359., 1080., 32.),
            &format!("{}  ·  ÉPISODE {number}", name.to_uppercase()),
            18.,
            0.45,
            0xd1d2d7,
            1,
        );
        lines(
            c,
            rect(42., 395., 1080., 44.),
            &item.title,
            29.,
            0.46,
            INK,
            1,
        );
        let synopsis = lines(
            c,
            rect(42., 445., 1080., 133.),
            &item.description,
            22.,
            0.09,
            INK,
            5,
        );
        let limit = rect(42., 445., 1080., 133.);
        v!(synopsis, "sizeToFit");
        let text_bounds = send!(synopsis,"bounds";Rect);
        v!(synopsis,"setFrame:",Rect=>rect(limit.x,limit.y,limit.w,limit.h.min(text_bounds.h)));
        let poster = panel(c, rect(1211., 69., 428., 600.), 0x16131e, 1., 9.);
        shadow(poster);
        stroke(poster, INK, 0.24, 1.);
        desktop::tile(poster, &series, rect(31., 6., 393., 589.), &mut self.art);
        gradient(
            poster,
            rect(0., 0., 34., 600.),
            &[(0xffffff, 0.23), (0, 0.88), (0xffffff, 0.11)],
            true,
        );
        let spine = lines(
            poster,
            rect(-225., 280., 479., 29.),
            &series.title,
            16.,
            0.32,
            INK,
            1,
        );
        center(spine);
        v!(spine,"setTransform:",Scale=>Scale{a:0.,b:-1.,c:1.,d:0.,tx:0.,ty:0.});
        self.hit(rect(1211., 69., 428., 600.), 950, "Examiner le boîtier 3D");
        self.desk.season_start = strip_first(index, 0, self.desk.seasons.len(), 8);
        self.glyph(
            rect(42., 703., 46., 47.),
            55,
            "Saison précédente",
            "chevron.left",
        );
        for (j, range) in self
            .desk
            .seasons
            .iter()
            .skip(self.desk.season_start)
            .take(8)
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .enumerate()
        {
            let title = self.episodes[range.start]
                .group
                .rsplit(" · ")
                .next()
                .unwrap_or("")
                .to_string();
            let b = self.hit(
                rect(98. + 216. * j as f64, 704., 204., 46.),
                900 + j as isize,
                &title,
            );
            let active = range.contains(&k);
            let back = panel(
                b,
                rect(0., 0., 204., 46.),
                if active { 0x9b90df } else { 0xffffff },
                if active { 0.51 } else { 0.08 },
                23.,
            );
            if active {
                stroke(back, 0xd4caff, 0.56, 2.)
            }
            lines(b, rect(16., 0., 132., 46.), &title, 22., 0.19, INK, 1);
            panel(b, rect(152., 8., 39., 30.), 0xffffff, 0.11, 15.);
            center(lines(
                b,
                rect(152., 8., 39., 30.),
                &range.len().to_string(),
                17.,
                0.23,
                INK,
                1,
            ));
        }
        self.glyph(
            rect(1828., 703., 47., 47.),
            56,
            "Saison suivante",
            "chevron.right",
        );
        let first = strip_first(k, range.start, range.end, 5);
        self.desk.episode_start = first;
        if first > range.start {
            self.glyph(
                rect(21., 868., 68., 75.),
                920,
                "Épisode précédent",
                "chevron.left",
            );
        }
        if first + 5 < range.end {
            self.glyph(
                rect(1834., 868., 68., 75.),
                921,
                "Épisode suivant",
                "chevron.right",
            );
        }
        for (j, n) in (first..range.end.min(first + 5)).enumerate() {
            let item = &self.episodes[n];
            let title = item.title.clone();
            let logo = item.logo.clone();
            let at = self.library.data.resume(&item_key(&self.source_id, item));
            let x = 110. + j as f64 * 342.;
            let b = self.hit(rect(x, 774., 325., 253.), 940 + j as isize, &title);
            let base = panel(b, rect(0., 0., 325., 253.), 0x10121a, 0.89, 14.);
            stroke(base, INK, 0.18, 1.);
            let clip = panel(base, rect(0., 0., 325., 184.), 0x232531, 1., 13.);
            v!(clip,"setClipsToBounds:",bool=>true);
            if demo {
                let still = panel(clip, rect(0., 0., 1920., 1080.), 0, 0., 0.);
                demo::scenery(still, (n + 2) % 3);
                scale(still, 0.171);
                v!(still,"setCenter:",Point=>Point{x:162.5,y:92.});
            } else if !logo.is_empty() || !series.logo.is_empty() {
                let im = image(clip, rect(0., 0., 325., 184.), NIL, false);
                self.art
                    .show(im, if logo.is_empty() { &series.logo } else { &logo });
            }
            if k == n {
                panel(clip, rect(7., 7., 35., 35.), 0, 0.83, 18.);
                image(
                    clip,
                    rect(14., 13., 20., 20.),
                    symbol("play.fill", INK),
                    true,
                );
            }
            lines(
                b,
                rect(12., 190., 302., 34.),
                &format!("{}  {title}", n - range.start + 1),
                20.,
                0.36,
                INK,
                1,
            );
            let caption = if at > 0 {
                format!("Reprendre à {}", duration(at / 1000))
            } else if demo {
                "42 min".into()
            } else {
                season_title.into()
            };
            lines(b, rect(12., 222., 302., 26.), &caption, 17., 0.12, MUTE, 1);
        }
        self.layout.summary = Some(lines(
            c,
            rect(42., 606., 1065., 54.),
            "",
            20.,
            0.12,
            MUTE,
            1,
        ));
    }
}
