mod content;
mod guide_search;
mod player_guide;
mod settings_panel;
use super::*;
use desktop::TEAL;
use dock_tv::transport_bar::{Bar, Pad};
#[derive(Default)]
pub struct Controls {
    pub mode: usize,
    pad: Pad,
    pub guide: dock_tv::epg_cursor::GuideCursor,
    attempted: std::collections::BTreeSet<usize>,
    query: String,
    found: Vec<(usize, usize)>,
    at: usize,
    column: usize,
    until: i64,
    last: i64,
    episodes: u8,
    minutes: usize,
    section: usize,
    page: usize,
}
pub extern "C" fn hold(_: Obj, _: Obj, g: Obj) {
    if send!(g,"state";isize) == 1 {
        with_tv(|tv| {
            if tv.player.is_some() {
                tv.controls_open()
            }
        })
    }
}
pub extern "C" fn tap(_: Obj, _: Obj, g: Obj) {
    with_tv(|tv| tv.control_tap(g))
}
pub extern "C" fn pan(_: Obj, _: Obj, g: Obj) {
    let delta = send!(g,"translationInView:",Obj=>o!(g,"view");Point);
    with_tv(|tv| tv.control_pan(send!(g,"state";isize), delta.x, delta.y))
}
impl Tv {
    fn control_tap(&mut self, g: Obj) {
        if self.cinema.controls.mode != 0 {
            if let Ok(key) = rust_string(o!(g, "name")).parse() {
                self.control_key(key)
            }
        }
    }
    fn control_pan(&mut self, state: isize, x: f64, y: f64) {
        let hud = &mut self.cinema.controls;
        if hud.mode != 0 {
            if let Some(key) = hud.pad.pan(state, x, y) {
                self.control_key(key)
            }
        }
    }
    #[cfg(target_abi = "sim")]
    pub fn check_hud_navigation(&mut self) {
        let p = self.player.as_ref().unwrap();
        let arrows = p.check_hud_input(true);
        let bar = Bar::new(
            self.item().kind == Kind::Live,
            self.episode.is_some(),
            p.window.ready(),
        );
        assert_eq!(self.cinema.controls.at, 1);
        for (tap, delta) in [(2, 60.), (3, -60.)] {
            self.control_tap(arrows[tap]);
            assert_eq!(self.cinema.controls.at, bar.adjacent(1, tap == 3));
            self.control_pan(1, 0., 0.);
            self.control_pan(2, delta, 1.);
            self.control_pan(3, delta * 2., 2.);
            assert_eq!(self.cinema.controls.at, 1);
        }
        self.control_key(5);
        self.player.as_ref().unwrap().check_hud_input(false);
        self.controls_open();
        self.player.as_ref().unwrap().check_hud_input(true);
        eprintln!("PASS flèches et pavé tactile du lecteur, aller-retour sur Pause et masquage");
    }
    pub fn controls_open(&mut self) {
        // The channel banner and controls share a logo cache. Its old
        // expiry must not clear an in-flight guide or its live keyboard.
        self.cinema.visible_until = 0;
        if self.cinema.list {
            self.cinema.list = false;
            self.cinema.channels.locate(self.selection);
            self.cinema.logos.reset();
        }
        if let Some(p) = &self.player {
            p.controls(true);
            self.cinema.controls = Controls {
                mode: 1,
                at: 1,
                until: now() + 5,
                ..Default::default()
            };
            self.draw_controls()
        }
    }
    fn close_controls(&mut self) {
        if let Some(p) = &self.player {
            p.controls(false)
        }
        self.cinema.logos.reset();
        self.cinema.controls.mode = 0;
    }
    pub fn controls_tick(&mut self) {
        if self.cinema.controls.mode == 9 {
            return self.guide_input_tick();
        }
        self.player_guide_tick();
        if self.cinema.controls.mode == 0 {
            return;
        }
        let Some(p) = &self.player else { return };
        if matches!(self.cinema.controls.mode, 1 | 4)
            && !p.paused
            && now() > self.cinema.controls.until
        {
            self.close_controls()
        } else {
            // Fixed panels only change on a key press. Refresh guides by the
            // minute, active timers and decoder counters by the second.
            let hud = &self.cinema.controls;
            let tick = if matches!(hud.mode, 6 | 8) { 60 } else { 1 };
            if !hud.static_overlay(self.cinema.timer.deadline.is_some())
                && hud.last / tick != now() / tick
            {
                self.draw_controls();
            }
        }
    }
    #[cfg(target_abi = "sim")]
    pub fn check_static_overlay(&mut self) {
        assert_eq!(self.cinema.controls.mode, 3);
        assert!(self.cinema.controls.static_overlay(false));
        assert!(!self.cinema.controls.static_overlay(true));
        self.cinema.controls.last = now() - 2;
        let old = self.cinema.controls.last;
        self.controls_tick();
        assert_eq!(self.cinema.controls.last, old);
        self.control_key(1);
        assert!(self.cinema.controls.last > old);
        self.control_key(0);
        eprintln!("PASS panneau stable sans reconstruction périodique, rafraîchissement par la télécommande");
    }
    /// Keep a private in-memory position even when history is disabled.
    pub fn switch_engine(&mut self) {
        self.save_video();
        self.cinema.logos.reset();
        let Some(p) = self.player.take() else { return };
        let item = self.item();
        let mut urls = self.playback_urls(item);
        if urls.is_empty() {
            urls.push(item.url.clone());
        }
        let live = item.kind == Kind::Live;
        self.cinema.routes.prefer_playing(&mut urls);
        self.cinema.timeline = (!live).then(|| editions::Timeline::new(p.id.clone(), p.length));
        self.cinema.resume_paused = !live && p.wants_pause();
        self.cinema.resume = if live {
            0.
        } else {
            p.current_position()
                .max(if self.cinema.resume_paused { 0.001 } else { 0. })
        };
        self.cinema.routes = Routes::new(&urls, !p.vlc, self.library.settings.retries.max(1));
        p.dismiss();
        drop(p);
        self.cinema.waiting = true;
        self.schedule_resume();
    }
    fn draw_controls(&mut self) {
        let Some(p) = &self.player else { return };
        self.cinema.controls.last = now();
        self.cinema.logos.reset();
        let hud = &self.cinema.controls;
        let c = p.tray;
        let old = o!(c, "subviews");
        for i in (0..send!(old,"count";usize)).rev() {
            v!(o!(old,"objectAtIndex:",usize=>i), "removeFromSuperview")
        }
        let item = self.item().clone();
        let live = item.kind == Kind::Live;
        let col = settings::COLORS[self.library.settings.color % 8].1;
        if hud.mode == 9 {
            return self.draw_guide_matches();
        }
        if matches!(hud.mode, 6..=8) {
            return self.draw_playback_content();
        }
        if hud.mode == 3 {
            return self.draw_playback_settings();
        }
        // PlayerChrome.swift. Both fades belong to the controls overlay,
        // never the decoded picture. Leave the middle of the frame untouched.
        for (start, height, stops) in [
            (0., 0.26, [(0, 0.66), (0, 0.)]),
            (0.6, 0.4, [(0, 0.), (0, 0.67)]),
        ] {
            let frame = rect(0., 1080. * start, 1920., 1080. * height);
            gradient(
                panel(c, frame, 0, 0., 0.),
                rect(0., 0., frame.w, frame.h),
                &stops,
                false,
            );
        }
        if live {
            let area = rect(145., 65., 70., 42.);
            if item.url == "demo" {
                demo::poster(c, &item, area)
            } else {
                let target = image(c, area, NIL, true);
                self.cinema.logos.show(target, &item.logo);
            }
            panel(c, rect(237., 97., 11., 11.), 0xff4650, 1., 5.5);
        }
        let title = literal_lines(
            c,
            rect(if live { 237. } else { 135. }, 51., 1340., 48.),
            &item.title,
            29.5,
            0.40,
            INK,
            1,
        );
        shadow(title);
        let mut sub = if live {
            format!(
                "EN DIRECT   N° {}   ·   {}",
                item.channel_number
                    .map_or(self.cinema.channels.row + 1, |n| n as usize),
                item.group
            )
        } else {
            let mut labels = Vec::new();
            if let Some(year) = self
                .metadata
                .as_ref()
                .and_then(|m| dock_core::discovery::year(&m.release_date))
                .or(item.year)
            {
                labels.push(year.to_string());
            }
            if p.length >= 3600. {
                let minutes = p.length as u64 / 60;
                labels.push(format!("{} h {:02} min", minutes / 60, minutes % 60));
            } else if p.length >= 60. {
                labels.push(format!("{} min", p.length as u64 / 60));
            } else if let Some(length) = self
                .metadata
                .as_ref()
                .map(|m| dock_core::enrichment::title_duration(&m.duration))
                .filter(|v| !v.is_empty())
            {
                labels.push(length);
            }
            labels.push(
                self.metadata
                    .as_ref()
                    .map(|m| m.genre.replace(", ", " · "))
                    .filter(|v| !v.is_empty())
                    .unwrap_or_else(|| cinema_info::genre_or_group(&item).into()),
            );
            labels.join("  ·  ")
        };
        if let Some(deadline) = self.cinema.timer.deadline {
            sub.push_str(&format!(
                "     ·     Minuterie {}",
                duration((deadline - now()).max(0) as u64)
            ));
        }
        if let Some(left) = self.cinema.timer.remaining {
            sub.push_str(&format!("     ·     Arrêt après {left} ép."));
        }
        shadow(lines(
            c,
            rect(if live { 263. } else { 135. }, 89., 1450., 32.),
            &sub,
            18.,
            0.1,
            0xd3cdd5,
            1,
        ));
        let back = chrome(c, rect(62., 57., 54., 54.), 0x151114, 0.32, 27., !is_hd());
        stroke(back, INK, 0.36, 1.);
        image(
            back,
            rect(14., 14., 24., 24.),
            symbol("chevron.left", INK),
            true,
        );
        if live {
            let b = chrome(c, rect(1726., 57., 58., 54.), 0x151114, 0.32, 27., !is_hd());
            stroke(
                b,
                if hud.at == 7 { col } else { INK },
                if hud.at == 7 { 1. } else { 0.36 },
                if hud.at == 7 { 3. } else { 1. },
            );
            image(
                b,
                rect(15., 14., 28., 26.),
                symbol("rectangle.stack", INK),
                true,
            );
        }
        if hud.mode == 4 {
            let range = p.window.range;
            let surface = glass(
                c,
                rect(305., 758., 1310., 256.),
                0x0b1219,
                0.83,
                39.,
                !is_hd(),
            );
            let lag = (range.end - p.position).max(0.);
            let status = if !p.window.ready() {
                if range.duration() > 0. {
                    format!(
                        "Constitution du différé    ·    {} / 30 s",
                        range.duration() as u64
                    )
                } else {
                    "Différé indisponible sur ce flux".into()
                }
            } else if lag < 1.5 {
                "En direct".into()
            } else {
                format!("En différé    ·    −{}", duration(lag as u64))
            };
            lines(
                surface,
                rect(42., 18., 930., 52.),
                &status,
                29.,
                0.5,
                INK,
                1,
            );
            let edge = if p.paused { "En pause" } else { "Direct" };
            panel(
                surface,
                rect(1106., 36., 14., 14.),
                if p.paused { 0xf6c868 } else { 0xff445c },
                1.,
                7.,
            );
            lines(
                surface,
                rect(1135., 19., 145., 46.),
                edge,
                23.,
                0.52,
                INK,
                1,
            );
            let fraction = range.fraction(p.position);
            let oldest = format!("−{}", duration(range.duration() as u64));
            lines(
                surface,
                rect(42., 75., 125., 50.),
                &oldest,
                22.,
                0.18,
                MUTE,
                1,
            );
            panel(surface, rect(174., 96., 1085., 8.), INK, 0.21, 4.);
            if range.duration() > 0. {
                panel(surface, rect(174., 96., 1085. * fraction, 8.), TEAL, 1., 4.);
                panel(
                    surface,
                    rect(163. + 1085. * fraction, 89., 22., 22.),
                    INK,
                    1.,
                    11.,
                );
            }
            let step = self.library.settings.skip;
            for (i, (icon, text)) in [
                ("gobackward", format!("Reculer {step} s")),
                (
                    if p.paused { "play.fill" } else { "pause.fill" },
                    if p.paused {
                        "Lire".into()
                    } else {
                        "Pause".into()
                    },
                ),
                ("goforward", format!("Avancer {step} s")),
                ("forward.end.fill", "Au direct".into()),
                ("chevron.down", "Fermer".into()),
            ]
            .into_iter()
            .enumerate()
            {
                let active = i == hud.at;
                let x = 38. + i as f64 * 249.;
                let button = panel(
                    surface,
                    rect(x, 146., 234., 76.),
                    INK,
                    if active { 0.20 } else { 0.07 },
                    21.,
                );
                if active {
                    stroke(button, col, 1., 4.);
                }
                let tint = if !p.window.ready() && matches!(i, 0 | 2 | 3) {
                    MUTE
                } else {
                    INK
                };
                image(button, rect(16., 21., 32., 32.), symbol(icon, tint), true);
                center(lines(
                    button,
                    rect(50., 9., 168., 58.),
                    &text,
                    22.,
                    0.32,
                    tint,
                    1,
                ));
            }
            return;
        }
        if hud.mode == 1 {
            let bar = Bar::new(live, self.episode.is_some(), p.window.ready());
            let w = bar.width();
            let timeline = !live || p.window.ready();
            let (top, h) = if timeline { (865., 171.) } else { (915., 134.) };
            let row = playback_glass(
                c,
                rect((1920. - w) / 2. - 1., top, w, h),
                0x08070b,
                if timeline { 0.37 } else { 0.22 },
                39.,
            );
            stroke(row, INK, 0.035, 1.);
            let order = bar.buttons();
            let skip = self.library.settings.skip;
            let back = format!("gobackward.{skip}");
            let forward = format!("goforward.{skip}");
            let icons = [
                if skip <= 60 { &back } else { "gobackward" },
                "pause.fill",
                if skip <= 60 { &forward } else { "goforward" },
                "star",
                "captions.bubble",
                "gearshape",
                "list.bullet",
                "list.and.film",
                "backward.end.fill",
                "forward.end.fill",
                if skip <= 60 { &back } else { "gobackward" },
                "dot.radiowaves.left.and.right",
            ];
            let labels = [
                "Reculer",
                "Pause",
                "Avancer",
                "Favori",
                "Langues",
                "Réglages",
                "Chaînes",
                "Guide TV",
                "Précédent",
                "Suivant",
                "Reculer",
                "Direct",
            ];
            if timeline {
                let (left, right, fraction) = if live {
                    let range = p.window.range;
                    (
                        format!("−{}", duration(range.duration() as u64)),
                        format!("−{}", duration((range.end - p.position).max(0.) as u64)),
                        range.fraction(p.position),
                    )
                } else {
                    (
                        duration(p.position as u64),
                        duration(p.length as u64),
                        (p.position / p.length.max(1.)).clamp(0., 1.),
                    )
                };
                lines(row, rect(20., 8., 88., 35.), &left, 19., 0.22, INK, 1);
                lines(row, rect(w - 97., 8., 88., 35.), &right, 19., 0.22, INK, 1);
                let rail = w - 230.;
                panel(row, rect(115., 22., rail, 8.), INK, 0.23, 4.);
                panel(row, rect(115., 22., rail * fraction, 8.), INK, 1., 4.);
                panel(
                    row,
                    rect(105. + rail * fraction, 16., 20., 20.),
                    INK,
                    1.,
                    10.,
                );
            }
            let y = if timeline { 91. } else { 55. };
            for &x in bar.separators() {
                panel(row, rect(x, y - 26., 1.5, 52.), INK, 0.19, 1.);
            }
            for &(n, x) in order {
                let active = n == hud.at;
                let side = if active { 86. } else { 64. };
                let b = panel(
                    row,
                    rect(x - side / 2., y - side / 2., side, side),
                    INK,
                    if active { 0.21 } else { 0.105 },
                    side / 2.,
                );
                stroke(
                    b,
                    if active { col } else { INK },
                    if active { 1. } else { 0.15 },
                    if active { 4. } else { 1. },
                );
                let (icon, text) = match n {
                    0 if live => ("backward.end.fill", "Précédente"),
                    2 if live => ("forward.end.fill", "Suivante"),
                    6 if !live => ("list.bullet", "Épisodes"),
                    1 if p.paused => ("play.fill", "Lecture"),
                    3 if self.library.data.favorites.contains(&self.catalog_key()) => {
                        ("star.fill", "Favori")
                    }
                    _ => (icons[n], labels[n]),
                };
                image(
                    b,
                    if active {
                        rect(26., 26., 34., 34.)
                    } else {
                        rect(16., 16., 32., 32.)
                    },
                    symbol(icon, INK),
                    true,
                );
                if active {
                    center(lines(
                        row,
                        rect(x - 62., y + 40., 124., 34.),
                        text,
                        18.,
                        0.31,
                        INK,
                        1,
                    ));
                }
            }
            return;
        }
        if hud.mode == 5 {
            let boxview = glass(
                c,
                rect(395., 180., 1130., 700.),
                0x0d111a,
                0.92,
                36.,
                !is_hd(),
            );
            label(
                boxview,
                rect(45., 26., 945., 65.),
                "Minuterie",
                39.,
                0.54,
                INK,
            );
            lines(
                boxview,
                rect(45., 91., 1030., 55.),
                "La durée continue en pause. L’arrêt par épisodes suit la série en cours.",
                23.,
                0.17,
                MUTE,
                2,
            );
            for (i, duration) in sleep::MINUTES.iter().enumerate() {
                let active = hud.at == i;
                let button = panel(
                    boxview,
                    rect(
                        45. + (i % 5) as f64 * 210.,
                        155. + (i / 5) as f64 * 88.,
                        193.,
                        68.,
                    ),
                    if active { TEAL } else { INK },
                    if active { 0.3 } else { 0.10 },
                    34.,
                );
                stroke(
                    button,
                    if active { col } else { INK },
                    if active { 1. } else { 0.2 },
                    if active { 4. } else { 1. },
                );
                center(lines(
                    button,
                    rect(0., 2., 193., 64.),
                    &format!("{duration} min"),
                    25.,
                    0.28,
                    INK,
                    1,
                ));
            }
            for (i, text) in [
                if self.episode.is_some() {
                    format!("Arrêter après  ‹  {}  ›  épisode(s)", hud.episodes)
                } else {
                    "Arrêt par épisodes disponible pendant une série".into()
                },
                "Annuler la minuterie".into(),
                "Retour aux commandes".into(),
            ]
            .iter()
            .enumerate()
            {
                let active = hud.at == i + 10;
                let b = panel(
                    boxview,
                    rect(45., 353. + i as f64 * 86., 1035., 68.),
                    INK,
                    if active { 0.18 } else { 0.08 },
                    17.,
                );
                if active {
                    stroke(b, col, 1., 4.);
                }
                center(lines(
                    b,
                    rect(8., 4., 1019., 60.),
                    text,
                    24.,
                    0.25,
                    if i == 0 && self.episode.is_none() {
                        MUTE
                    } else {
                        INK
                    },
                    1,
                ));
            }
            let notice = if let Some(end) = self.cinema.timer.deadline {
                format!("Arrêt dans {}", duration((end - now()).max(0) as u64))
            } else if let Some(n) = self.cinema.timer.remaining {
                format!("Arrêt après {n} épisode(s)")
            } else {
                "Choisissez une durée puis validez.".into()
            };
            center(lines(
                boxview,
                rect(45., 618., 1035., 52.),
                &notice,
                23.,
                0.27,
                TEAL,
                1,
            ));
            return;
        }
        if hud.mode == 2 {
            let tracks = [p.track_names(0), p.track_names(1)];
            let rows = tracks.iter().map(Vec::len).max().unwrap_or(1).clamp(1, 7);
            let h = 132. + rows as f64 * 61.;
            let boxview = playback_glass(
                c,
                rect(480., 1042. - h, 960., h),
                0x080509,
                if is_hd() { 0.78 } else { 0.54 },
                28.,
            );
            image(
                boxview,
                rect(23., 23., 30., 30.),
                symbol("captions.bubble", INK),
                true,
            );
            label(
                boxview,
                rect(64., 14., 800., 46.),
                "Audio et sous-titres",
                24.,
                0.4,
                INK,
            );
            for (n, choices) in tracks.iter().enumerate() {
                let x = 22. + 467. * n as f64;
                label(
                    boxview,
                    rect(x, 66., 440., 34.),
                    if n == 0 { "Audio" } else { "Sous-titres" },
                    18.,
                    0.3,
                    MUTE,
                );
                let start = if n == hud.column {
                    hud.at.saturating_sub(6)
                } else {
                    choices
                        .iter()
                        .position(|(_, sel)| *sel)
                        .unwrap_or(0)
                        .saturating_sub(6)
                };
                if choices.is_empty() {
                    label(
                        boxview,
                        rect(x, 109., 440., 54.),
                        "Pas de piste disponible",
                        25.,
                        0.15,
                        MUTE,
                    );
                }
                for (i, (name, selected)) in choices.iter().enumerate().skip(start).take(7) {
                    let b = panel(
                        boxview,
                        rect(x, 109. + (i - start) as f64 * 61., 449., 54.),
                        INK,
                        if *selected { 0.15 } else { 0.075 },
                        12.,
                    );
                    if i == hud.at && n == hud.column {
                        stroke(b, col, 1., 4.)
                    }
                    image(
                        b,
                        rect(13., 15., 24., 24.),
                        symbol(
                            if *selected {
                                "checkmark.circle.fill"
                            } else {
                                "circle"
                            },
                            if *selected { TEAL } else { MUTE },
                        ),
                        true,
                    );
                    literal_lines(
                        b,
                        rect(49., 0., 390., 54.),
                        name,
                        21.,
                        0.16,
                        if *selected { TEAL } else { INK },
                        1,
                    );
                }
            }
        }
    }
    pub fn control_key(&mut self, key: isize) {
        let live = self.item().kind == Kind::Live;
        let hud = &mut self.cinema.controls;
        hud.until = now() + 5;
        let Some(p) = self.player.as_mut() else {
            return;
        };
        if hud.mode == 9 {
            return self.guide_match_key(key);
        }
        if matches!(hud.mode, 6 | 8) || (hud.mode == 7 && key != 6) {
            return self.playback_content_key(key);
        }
        if key == 5 {
            if hud.mode == 1 {
                self.close_controls()
            } else {
                self.controls_open()
            }
            return;
        }
        if key == 6 {
            p.command(6);
            self.draw_controls();
            return;
        }
        match hud.mode {
            1 => match key {
                0 if live && hud.at == 7 => return self.open_player_guide(true),
                0 if live => {
                    hud.mode = 4;
                    hud.at = 1;
                }
                0 => hud.open_settings(),
                1 => return self.close_controls(),
                2 | 3 => {
                    hud.at = Bar::new(live, self.episode.is_some(), p.window.ready())
                        .adjacent(hud.at, key == 3);
                }
                4 => match hud.at {
                    0 | 2 if live => {
                        let k = if hud.at == 0 { 0 } else { 1 };
                        self.close_controls();
                        return self.video_key(k);
                    }
                    0 | 2 => p.command(if hud.at == 0 { 2 } else { 3 }),
                    1 => p.command(6),
                    3 => {
                        let key = self.catalog_key();
                        self.library.data.favorite(&key);
                        self.persist();
                    }
                    4 => {
                        hud.mode = 2;
                        hud.column = 0;
                        hud.at = p.selected_track(0)
                    }
                    5 => hud.open_settings(),
                    7 if live => return self.open_player_guide(false),
                    6 if self.episode.is_some() => {
                        hud.mode = 7;
                        hud.at = self.episode.unwrap();
                    }
                    8 | 9 if self.episode.is_some() => {
                        if let Some(n) = self.episode.unwrap().checked_add_signed(if hud.at == 8 {
                            -1
                        } else {
                            1
                        }) {
                            return self.play_episode_in_place(n);
                        }
                    }
                    10 if live => p.move_live(-1),
                    11 if live => p.move_live(0),
                    _ if live => {
                        self.close_controls();
                        return self.video_key(2);
                    }
                    _ => p.sync(),
                },
                _ => {}
            },
            4 => match key {
                0 => p.move_live(0),
                1 => return self.controls_open(),
                2 => hud.at = (hud.at + 4) % 5,
                3 => hud.at = (hud.at + 1) % 5,
                4 => match hud.at {
                    0 => p.move_live(-1),
                    1 => p.command(6),
                    2 => p.move_live(1),
                    3 => p.move_live(0),
                    _ => return self.close_controls(),
                },
                _ => {}
            },
            2 => {
                let count = p.track_names(hud.column).len().max(1);
                match key {
                    0 => hud.at = (hud.at + count - 1) % count,
                    1 => hud.at = (hud.at + 1) % count,
                    2 | 3 => {
                        hud.column = 1 - hud.column;
                        hud.at = p.selected_track(hud.column)
                    }
                    4 => p.pick_track(hud.column, hud.at),
                    _ => {}
                }
            }
            5 => match key {
                0 => {
                    hud.at = match hud.at {
                        0..=4 => 12,
                        5..=9 => hud.at - 5,
                        10 => 9,
                        11 if self.episode.is_none() => 9,
                        _ => hud.at - 1,
                    }
                }
                1 => {
                    hud.at = match hud.at {
                        0..=4 => hud.at + 5,
                        5..=9 => {
                            if self.episode.is_some() {
                                10
                            } else {
                                11
                            }
                        }
                        12 => 4,
                        _ => hud.at + 1,
                    }
                }
                2 | 3 if hud.at == 10 => {
                    hud.episodes =
                        ((hud.episodes as i16 + if key == 2 { -1 } else { 1 }).clamp(1, 20)) as u8
                }
                2 | 3 if hud.at < 10 => hud.at = (hud.at + if key == 2 { 9 } else { 1 }) % 10,
                4 => match hud.at {
                    0..=9 => self.cinema.timer.minutes(sleep::MINUTES[hud.at], now()),
                    10 if self.episode.is_some() => self.cinema.timer.episodes(hud.episodes),
                    11 => self.cinema.timer = Default::default(),
                    _ => return self.controls_open(),
                },
                _ => {}
            },
            3 => return self.playback_setting_key(key),
            _ => {}
        }
        self.draw_controls();
    }
}
