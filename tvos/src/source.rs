use super::*;

impl Tv {
    pub fn reveal_password(&self, visible: bool) {
        let input = self.fields[2];
        let button = self.control(316);
        if input.is_null()
            || button.is_null()
            || self.desk.screen != Panel::Connect
            || self.library.child
            || send!(input,"isSecureTextEntry";bool) != visible
        {
            return;
        }
        v!(input,"setSecureTextEntry:",bool=>!visible);
        let glyph = o!(button,"viewWithTag:",isize=>-316);
        v!(glyph,"setImage:",Obj=>symbol(if visible{"eye.slash"}else{"eye"},0xffffff));
        v!(button,"setAccessibilityLabel:",Obj=>ui(if visible{"Masquer le mot de passe"}else{"Afficher le mot de passe"}));
    }
    pub fn remember_draft(&mut self) {
        let mut values = self.desk.draft.take().unwrap_or_default();
        for (i, &f) in self.fields.iter().enumerate() {
            if !f.is_null() {
                values[i] = rust_string(o!(f, "text"));
            }
        }
        self.desk.draft = Some(values)
    }
    fn segment(&mut self, r: Rect, first: isize, labels: [&str; 2], right: bool) {
        let p = panel(self.canvas, r, 0xffffff, 0.09, r.h * 0.49);
        stroke(p, INK, 0.12, 1.);
        for (i, title) in labels.into_iter().enumerate() {
            let w = r.w * 0.5;
            let b = self.hit(
                rect(r.x + 8. + i as f64 * w, r.y + 8., w - 16., r.h - 16.),
                first + i as isize,
                title,
            );
            if right == (i == 1) {
                panel(
                    b,
                    rect(0., 0., w - 16., r.h - 16.),
                    INK,
                    0.19,
                    (r.h - 16.) * 0.5,
                );
            }
            center(lines(
                b,
                rect(3., 0., w - 22., r.h - 16.),
                title,
                28.,
                0.26,
                INK,
                1,
            ));
        }
    }
    pub fn source_form(&mut self, values: [String; 5], existing: bool) {
        self.layout.custom = true;
        let c = self.canvas;
        let playlist = self.desk.playlist;
        let wall = panel(c, rect(0., 0., 1920., 1080.), 0x050308, 1., 0.);
        gradient(
            wall,
            rect(0., 0., 1920., 950.),
            &[(0x0b3743, 0.97), (0x06030b, 1.), (0x501334, 0.74)],
            true,
        );
        gradient(
            wall,
            rect(0., 0., 1920., 686.),
            &[(0x050308, 0.), (0x050308, 1.)],
            false,
        );
        panel(wall, rect(0., 686., 1920., 394.), 0x050308, 1., 0.);
        image(
            c,
            rect(97., 91., 81., 62.),
            symbol("server.rack", 0x35d3f0),
            true,
        );
        lines(
            c,
            rect(97., 166., 580., 73.),
            if existing {
                "Modifier la source"
            } else {
                "Ouvrir une source"
            },
            50.,
            0.36,
            INK,
            1,
        );
        lines(
            c,
            rect(97., 244., 525., 83.),
            "Ouvrez une vidéo de votre réseau, une liste M3U ou votre abonnement.",
            26.,
            0.,
            0x9395a0,
            2,
        );
        typography(
            label(
                c,
                rect(97., 348., 532., 42.),
                "TYPE DE SOURCE",
                21.,
                0.39,
                0x9898a5,
            ),
            1.3,
            0.,
        );
        self.segment(
            rect(96., 402., 560., 84.),
            311,
            ["Xtream Codes", "Vidéo ou M3U"],
            playlist,
        );
        let guide = self.hit(rect(96., 505., 344., 54.), 315, "Guide des programmes");
        panel(guide, rect(0., 0., 68., 54.), INK, 0.1, 18.);
        image(
            guide,
            rect(20., 13., 28., 28.),
            symbol("calendar", INK),
            true,
        );
        lines(
            guide,
            rect(84., 0., 230., 54.),
            "Guide des programmes",
            21.,
            0.09,
            INK,
            1,
        );
        if self.desk.custom_guide {
            image(
                guide,
                rect(319., 16., 22., 22.),
                symbol("checkmark", desktop::TEAL),
                true,
            );
        }
        self.line_choice(
            rect(96., 585., 246., 54.),
            "Démonstration",
            3,
            "play.rectangle",
            0x8ac9c8,
            false,
        );
        if !self.sources.entries.is_empty() || !self.catalog.items.is_empty() {
            self.line_choice(
                rect(96., 652., 246., 54.),
                "Mes sources",
                4,
                "server.rack",
                INK,
                false,
            );
        }
        let memory = self.hit(rect(96., 725., 385., 56.), 2, self.memory_text());
        v!(memory,"setTitle:forState:",Obj=>ui(self.memory_text()),usize=>0);
        v!(memory,"setTitleColor:forState:",Obj=>color(INK),usize=>0);
        v!(o!(memory,"titleLabel"),"setFont:",Obj=>font(20.,0.15));
        paint(memory, INK, 0.06, 19.);
        lines(
            c,
            rect(142., 945., 464., 79.),
            "En HTTP, les identifiants ne sont pas chiffrés sur le réseau.",
            20.,
            0.08,
            0xa0a1a8,
            2,
        );
        image(
            c,
            rect(96., 959., 25., 28.),
            symbol("lock.shield", 0x96939e),
            true,
        );
        let pane = panel(c, rect(713., 67., 1110., 946.), 0x17141a, 0.56, 35.);
        gradient(
            pane,
            rect(0., 0., 1110., 446.),
            &[(0x271327, 0.06), (0, 0.)],
            false,
        );
        v!(pane,"setClipsToBounds:",bool=>true);
        stroke(pane, INK, 0.17, 1.5);
        for (i, title, hint, y) in [
            (
                3,
                "Nom de la source (facultatif)",
                "Ex. Mon abonnement",
                97.,
            ),
            (
                0,
                if playlist {
                    "URL vidéo ou M3U"
                } else {
                    "Serveur"
                },
                if playlist {
                    "http://nas.local/film.mp4"
                } else {
                    "https://serveur.exemple:8080"
                },
                218.,
            ),
            (1, "Identifiant", "Votre identifiant", 369.),
            (2, "Mot de passe", "Votre mot de passe", 490.),
            (
                4,
                "Guide XMLTV",
                "Adresse du guide ou du fichier gzip",
                if playlist { 373. } else { 749. },
            ),
        ] {
            if (i == 1 || i == 2) && playlist || i == 4 && !self.desk.custom_guide {
                continue;
            }
            label(c, rect(746., y, 1005., 36.), title, 23., 0.30, 0xada9b2);
            self.input(
                i,
                rect(746., y + 39., if i == 2 { 920. } else { 1043. }, 73.),
                hint,
                &values[i],
                i != 3,
                291 + i as isize,
            );
            v!(self.fields[i],"setFont:",Obj=>font(28.,0.15));
            v!(self.fields[i],"setClipsToBounds:",bool=>true);
            if i == 2 && !self.library.child {
                let b = self.hit(
                    rect(1684., y + 42., 105., 65.),
                    316,
                    "Afficher le mot de passe",
                );
                panel(b, rect(0., 0., 105., 65.), 0xffffff, 0.11, 32.);
                let eye = image(b, rect(33., 14., 39., 37.), symbol("eye", 0xffffff), true);
                v!(eye,"setTag:",isize=>-316);
            }
        }
        lines(
            c,
            rect(746., 330., 1041., 32.),
            "Adresse complète, avec le port si nécessaire. Sans protocole, HTTPS.",
            19.,
            0.09,
            0xb5afb8,
            1,
        );
        if !playlist {
            label(
                c,
                rect(746., 609., 880., 37.),
                "Format TV",
                23.,
                0.30,
                0xada9b2,
            );
            self.segment(
                rect(746., 648., 1044., 84.),
                313,
                ["HLS (.m3u8) — recommandé", "MPEG-TS (.ts)"],
                self.library.settings.live_format % 3 == 2,
            );
        }
        for (x, tag, title, glyph, tint) in [
            (746., 40, "Annuler", "xmark", 0xffcd9f),
            (1695., 1, "Valider", "checkmark", 0xace5c5),
        ] {
            if tag == 40 && self.catalog.items.is_empty() && self.desk.stack.is_empty() {
                continue;
            }
            let b = self.hit(rect(x, 914., 95., 64.), tag, title);
            panel(b, rect(0., 0., 95., 64.), tint, 1., 32.);
            image(b, rect(33., 17., 29., 30.), symbol(glyph, 0x111111), true);
        }
        v!(c,"bringSubviewToFront:",Obj=>self.status);
    }
}
