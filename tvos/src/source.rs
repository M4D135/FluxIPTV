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
                0.38,
                INK,
                1,
            ));
        }
    }
    pub fn source_form(&mut self, values: [String; 5], existing: bool) {
        self.layout.custom = true;
        let c = self.canvas;
        let playlist = self.desk.playlist;
        let wall = panel(c, rect(0., 0., 1920., 1080.), 0x07040b, 1., 0.);
        gradient(
            wall,
            rect(0., 0., 1920., 950.),
            &[(0x063340, 0.85), (0, 0.), (0x410a2d, 0.72)],
            true,
        );
        gradient(
            wall,
            rect(0., 0., 1920., 950.),
            &[(0x07040b, 0.), (0x07040b, 1.)],
            false,
        );
        image(
            c,
            rect(96., 95., 77., 57.),
            symbol("server.rack", 0x35d3f0),
            true,
        );
        lines(
            c,
            rect(96., 166., 580., 73.),
            if existing {
                "Modifier la source"
            } else {
                "Charger une liste"
            },
            49.,
            0.42,
            INK,
            1,
        );
        lines(
            c,
            rect(96., 244., 530., 83.),
            "Connectez votre propre abonnement ou playlist IPTV.",
            26.,
            0.06,
            0x9395a0,
            2,
        );
        typography(
            label(
                c,
                rect(96., 346., 532., 42.),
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
            ["Xtream Codes", "URL M3U"],
            playlist,
        );
        self.line_choice(
            rect(96., 505., 539., 54.),
            "Guide des programmes",
            315,
            "calendar",
            INK,
            self.desk.custom_guide,
        );
        self.line_choice(
            rect(96., 585., 539., 54.),
            "Démonstration",
            3,
            "play.rectangle",
            desktop::TEAL,
            false,
        );
        if !self.sources.entries.is_empty() || !self.catalog.items.is_empty() {
            self.line_choice(
                rect(96., 652., 539., 54.),
                "Mes sources",
                4,
                "server.rack",
                INK,
                false,
            );
        }
        self.card(rect(96., 748., 535., 63.), self.memory_text(), 2, false);
        lines(
            c,
            rect(140., 945., 464., 79.),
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
        let pane = panel(c, rect(713., 67., 1110., 946.), 0x141219, 0.62, 35.);
        stroke(pane, INK, 0.16, 1.3);
        for (i, title, hint, y) in [
            (
                3,
                "Nom de la source (facultatif)",
                "Ex. Mon abonnement",
                97.,
            ),
            (
                0,
                if playlist { "Adresse M3U" } else { "Serveur" },
                "https://serveur.exemple:8080",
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
                rect(746., y + 36., if i == 2 { 920. } else { 1043. }, 73.),
                hint,
                &values[i],
                i != 3,
                291 + i as isize,
            );
            v!(self.fields[i],"setFont:",Obj=>font(28.,0.15));
            v!(self.fields[i],"setClipsToBounds:",bool=>true);
            if i == 2 && !self.library.child {
                let b = self.hit(
                    rect(1684., y + 40., 105., 65.),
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
            rect(746., 329., 1041., 32.),
            "Adresse complète, avec le port si nécessaire. Sans protocole, HTTPS.",
            19.,
            0.09,
            0xb5afb8,
            1,
        );
        if !playlist {
            label(
                c,
                rect(746., 607., 880., 37.),
                "Format TV",
                23.,
                0.30,
                0xada9b2,
            );
            self.segment(
                rect(746., 647., 1044., 84.),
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
