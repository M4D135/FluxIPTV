//! tvOS episode browser. The empty parent series remains the library key,
//! while playback and resume use the provider's exact episode identifier.
use super::*;
const SEASON_SLOTS: usize = 9;

fn episode_name(title: &str, n: usize) -> String {
    let own = title
        .strip_prefix(&format!("E{n} · "))
        .unwrap_or(title)
        .trim();
    let label = own.to_lowercase().replace('é', "e");
    if label == format!("episode {n}") || label == n.to_string() {
        String::new()
    } else {
        own.to_owned()
    }
}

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
                        900 + (next - strip_first(next, 0, self.desk.seasons.len(), SEASON_SLOTS))
                            as isize,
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
        }
        let bg = image(panel_wall, rect(441.6, 0., 1612.8, 907.2), NIL, false);
        if !demo && !series.logo.is_empty() {
            self.art.show(bg, &series.logo);
        }
        self.layout.art = Some(bg);
        self.layout.ink.update(bg, &[], true);
        reading_scrim(c);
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
                if self
                    .library
                    .watched
                    .contains(&item_key(&self.source_id, &item))
                {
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
        panel(c, rect(42., 353., 900., 1.), 0xffffff, 0.43, 0.);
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
        let own = episode_name(&item.title, number);
        lines(c, rect(42., 395., 900., 44.), &own, 29., 0.46, INK, 1);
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
        sleeve_perspective(poster);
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
        // SwiftUI centres a selection when possible and clamps the ends of
        // the scroll view. Keep the same spacing and show adjacent slivers.
        let season_count = self.desk.seasons.len();
        self.desk.season_start = strip_first(index, 0, season_count, SEASON_SLOTS);
        let tabs: Vec<_> = self
            .desk
            .seasons
            .iter()
            .skip(self.desk.season_start)
            .take(SEASON_SLOTS)
            .cloned()
            .collect();
        let first_season = self.desk.season_start;
        let has_cover = |n: usize| demo && (n + 1).is_multiple_of(2);
        // Keep nine tabs reachable. A cover and a two-digit season each
        // get their own space, without shrinking names on short tabs.
        let tab_width =
            |n: usize| 169. + if has_cover(n) { 31. } else { 0. } + if n >= 9 { 12. } else { 0. };
        let run: f64 = (first_season..first_season + tabs.len())
            .map(|n| tab_width(n) + 10.)
            .sum();
        let mut x = if first_season + tabs.len() == season_count && first_season > 0 {
            1888. - run
        } else {
            42.
        };
        for (j, range) in tabs.into_iter().enumerate() {
            let title = self.episodes[range.start]
                .group
                .rsplit(" · ")
                .next()
                .unwrap_or("")
                .to_string();
            let active = range.contains(&k);
            let seen = self.episodes[range.clone()]
                .iter()
                .filter(|episode| {
                    self.library
                        .watched
                        .contains(&item_key(&self.source_id, episode))
                })
                .count();
            let n = first_season + j;
            let w = tab_width(n);
            let b = self.hit(rect(x, 702., w, 46.), 900 + j as isize, &title);
            let back = panel(
                b,
                rect(0., 0., w, 46.),
                if active { 0xad9bff } else { 0xffffff },
                if active { 0.30 } else { 0.08 },
                23.,
            );
            if active {
                stroke(back, 0xad9bff, 0.75, 2.);
            }
            let tally = if seen == 0 {
                range.len().to_string()
            } else {
                format!("{seen}/{}", range.len())
            };
            let whole = seen == range.len();
            let badge = if whole {
                24.
            } else if seen == 0 {
                40.
            } else {
                57.
            };
            let leading = if has_cover(n) {
                let cover = panel(b, rect(18., 7., 22., 32.), 0, 1., 3.);
                v!(cover,"setClipsToBounds:",bool=>true);
                let still = panel(cover, rect(0., 0., 1920., 1080.), 0, 0., 0.);
                demo::scenery(still, (n + 1) % 3);
                scale(still, 32. / 1080.);
                v!(still,"setCenter:",Point=>Point{x:11.,y:16.});
                49.
            } else {
                18.
            };
            lines(
                b,
                rect(leading, 0., w - leading - 20. - badge, 46.),
                &title,
                24.,
                if active { 0.30 } else { 0.23 },
                INK,
                1,
            );
            if whole {
                image(
                    b,
                    rect(w - 36., 11., 24., 24.),
                    symbol("checkmark.circle.fill", 0xad9bff),
                    true,
                );
            } else {
                let r = rect(w - 12. - badge, 10., badge, 26.);
                panel(b, r, 0xffffff, 0.12, 13.);
                center(lines(b, r, &tally, 18., 0.30, INK, 1));
            }
            x += w + 10.;
        }
        let first = strip_first(k, range.start, range.end, 5);
        self.desk.episode_start = first;
        let origin = if first == range.start {
            42.
        } else if first + 5 == range.end {
            126.
        } else {
            84.
        };
        let lo = first.saturating_sub(1).max(range.start);
        for n in lo..range.end.min(first + 6) {
            let item = &self.episodes[n];
            let number = n - range.start + 1;
            let name = episode_name(&item.title, number);
            let title = if name.is_empty() {
                format!("Épisode {number}")
            } else {
                format!("{number}  {name}")
            };
            let logo = item.logo.clone();
            let id = item_key(&self.source_id, item);
            let at = self.library.data.resume(&id);
            let progress = self
                .library
                .data
                .history
                .get(&id)
                .filter(|b| b.length > 0)
                .map(|b| (b.at as f64 / b.length as f64).clamp(0., 1.));
            let watched = self.library.watched.contains(&id);
            let x = origin + (n as f64 - first as f64) * 354.;
            let r = rect(x, 772., 336., 259.);
            let b = if (first..first + 5).contains(&n) {
                self.hit(r, 940 + (n - first) as isize, &title)
            } else {
                panel(c, r, 0, 0., 0.)
            };
            let base = panel(b, rect(0., 0., 336., 259.), 0x0b0c10, 0.92, 16.);
            stroke(base, INK, 0.15, 1.);
            let clip = panel(base, rect(0., 0., 336., 189.), 0x232531, 1., 16.);
            v!(clip,"setClipsToBounds:",bool=>true);
            if demo {
                let still = panel(clip, rect(0., 0., 1920., 1080.), 0, 0., 0.);
                demo::scenery(still, (index + 1 + number) % 3);
                scale(still, 336. / 1920.);
                v!(still,"setCenter:",Point=>Point{x:168.,y:94.5});
            } else if !logo.is_empty() || !series.logo.is_empty() {
                let im = image(clip, rect(0., 0., 336., 189.), NIL, false);
                self.art
                    .show(im, if logo.is_empty() { &series.logo } else { &logo });
            }
            if k == n {
                panel(clip, rect(8., 8., 33., 33.), 0, 0.65, 16.5);
                image(
                    clip,
                    rect(15., 15., 19., 19.),
                    symbol("play.fill", INK),
                    true,
                );
            }
            if watched {
                image(
                    clip,
                    rect(294., 10., 29., 29.),
                    symbol("checkmark.circle.fill", 0xad9bff),
                    true,
                );
            } else if let Some(p) = progress.filter(|_| at > 0) {
                panel(clip, rect(0., 184., 336. * p, 5.), 0xad9bff, 1., 2.);
            }
            let caption = if name.is_empty() { &title } else { &name };
            let indent = if name.is_empty() {
                10.
            } else {
                let width = number.to_string().len() as f64 * 14.;
                label(
                    b,
                    rect(10., 196., width + 4., 28.),
                    &number.to_string(),
                    22.,
                    0.4,
                    if n == k { 0xad9bff } else { 0xa0a0a0 },
                );
                width + 18.
            };
            label(
                b,
                rect(indent, 196., 326. - indent, 28.),
                caption,
                22.,
                0.30,
                INK,
            );
            let mut facts = Vec::new();
            if demo {
                facts.push("42 min".into())
            }
            if watched {
                facts.push("Vu".into());
            } else if let Some(p) = progress.filter(|_| at > 0) {
                facts.push(format!("{:.0} %", p * 100.));
            }
            lines(
                b,
                rect(10., 229., 316., 25.),
                &facts.join("  ·  "),
                19.,
                0.,
                MUTE,
                1,
            );
        }
    }
}
