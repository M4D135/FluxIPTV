use super::*;
use desktop::TEAL;
#[derive(Default)]
pub struct Controls {
    pub mode: usize,
    at: usize,
    column: usize,
    until: i64,
    last: i64,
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
    if let Ok(key) = rust_string(o!(g, "name")).parse() {
        with_tv(|tv| {
            if tv.player.is_some() {
                tv.video_key(key)
            }
        })
    }
}
impl Tv {
    pub fn controls_open(&mut self) {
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
        self.cinema.controls.mode = 0;
    }
    pub fn controls_tick(&mut self) {
        if self.cinema.controls.mode == 0 {
            return;
        }
        let Some(p) = &self.player else { return };
        if self.cinema.controls.mode == 1 && !p.paused && now() > self.cinema.controls.until {
            self.close_controls()
        } else if self.cinema.controls.last != now() {
            self.draw_controls()
        }
    }
    /// Keep a private in-memory position even when history is disabled.
    pub fn switch_engine(&mut self) {
        self.save_video();
        self.cinema.logos.reset();
        let Some(p) = self.player.take() else { return };
        let item = self.item();
        let mut urls = variants(
            item,
            self.metadata
                .as_ref()
                .filter(|_| self.desk.trailer.is_none() && self.replay.is_none())
                .map_or(&[][..], |m| m.playback_urls.as_slice()),
            self.library.settings.live_format,
        );
        if urls.is_empty() {
            urls.push(item.url.clone());
        }
        self.cinema.resume = if item.kind == Kind::Live {
            0.
        } else {
            p.current_position().max(0.)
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
        let hud = &self.cinema.controls;
        let c = p.tray;
        let old = o!(c, "subviews");
        for i in (0..send!(old,"count";usize)).rev() {
            v!(o!(old,"objectAtIndex:",usize=>i), "removeFromSuperview")
        }
        let item = self.item();
        let live = item.kind == Kind::Live;
        let col = settings::COLORS[self.library.settings.color % 8].1;
        let title = lines(
            c,
            rect(142., 76., 1340., 48.),
            &item.title,
            31.,
            0.54,
            INK,
            1,
        );
        shadow(title);
        let sub = format!(
            "{}    ·    {}",
            item.group,
            if p.vlc { "VLC" } else { "AVPlayer" }
        );
        shadow(lines(
            c,
            rect(142., 120., 1450., 32.),
            &sub,
            18.,
            0.1,
            0xd3cdd5,
            1,
        ));
        let back = panel(c, rect(70., 87., 52., 52.), 0x0a0b0c, 0.66, 26.);
        stroke(back, INK, 0.36, 1.);
        image(
            back,
            rect(14., 14., 24., 24.),
            symbol("chevron.left", INK),
            true,
        );
        shadow(label(
            c,
            rect(1705., 87., 159., 48.),
            &time_clock(),
            28.,
            0.32,
            INK,
        ));
        if hud.mode == 1 {
            let labels = if live {
                [
                    "Précédente",
                    "Pause",
                    "Suivante",
                    "Favori",
                    "Langues",
                    "Réglages",
                    "Chaînes",
                ]
            } else {
                [
                    "Reculer",
                    "Pause",
                    "Avancer",
                    "Favori",
                    "Langues",
                    "Réglages",
                    "Recaler",
                ]
            };
            let icons = if live {
                [
                    "backward.end",
                    "pause.fill",
                    "forward.end",
                    "star",
                    "captions.bubble",
                    "gearshape",
                    "list.bullet",
                ]
            } else {
                [
                    "gobackward.15",
                    "pause.fill",
                    "goforward.15",
                    "star",
                    "captions.bubble",
                    "gearshape",
                    "arrow.triangle.2.circlepath",
                ]
            };
            let row = glass(
                c,
                rect(508., 847., 904., 170.),
                0x151114,
                0.48,
                38.,
                !is_hd(),
            );
            let total = duration(p.length as u64);
            let pos = duration(p.position as u64);
            lines(
                row,
                rect(19., 9., 97., 35.),
                if live { "Direct" } else { &pos },
                19.,
                0.22,
                INK,
                1,
            );
            if !live {
                lines(row, rect(813., 9., 91., 35.), &total, 19., 0.22, INK, 1);
                panel(row, rect(105., 25., 686., 8.), INK, 0.23, 4.);
                panel(
                    row,
                    rect(
                        105.,
                        25.,
                        686. * (p.position / p.length.max(1.)).min(1.),
                        8.,
                    ),
                    INK,
                    1.,
                    4.,
                );
            }
            for n in 0..7 {
                let active = n == hud.at;
                let side = if active { 82. } else { 63. };
                let x = 74. + n as f64 * 126.;
                let b = panel(
                    row,
                    rect(x - side / 2., 91. - side / 2., side, side),
                    INK,
                    if active { 0.19 } else { 0.08 },
                    side / 2.,
                );
                stroke(
                    b,
                    if active { col } else { INK },
                    if active { 1. } else { 0.15 },
                    if active { 5. } else { 1. },
                );
                let icon = if n == 1 && p.paused {
                    "play.fill"
                } else if n == 3 && self.library.data.favorites.contains(&self.catalog_key()) {
                    "star.fill"
                } else {
                    icons[n]
                };
                image(
                    b,
                    rect(side * 0.25, side * 0.25, side * 0.50, side * 0.50),
                    symbol(icon, INK),
                    true,
                );
                if active {
                    center(lines(
                        row,
                        rect(x - 62., 132., 124., 34.),
                        if n == 1 && p.paused {
                            "Lecture"
                        } else {
                            labels[n]
                        },
                        18.,
                        0.31,
                        INK,
                        1,
                    ))
                }
            }
            return;
        }
        let boxview = glass(
            c,
            rect(252., 195., 1416., 716.),
            0x101419,
            0.72,
            33.,
            !is_hd(),
        );
        if hud.mode == 2 {
            for n in 0..2 {
                let x = 40. + 694. * n as f64;
                label(
                    boxview,
                    rect(x, 26., 624., 76.),
                    if n == 0 { "Audio" } else { "Sous-titres" },
                    36.,
                    0.53,
                    INK,
                );
                let choices = p.track_names(n);
                let start = if n == hud.column {
                    hud.at.saturating_sub(6)
                } else {
                    0
                };
                if choices.is_empty() {
                    label(
                        boxview,
                        rect(x, 125., 520., 58.),
                        "Pas de piste disponible",
                        25.,
                        0.15,
                        MUTE,
                    );
                }
                for (i, (name, selected)) in choices.iter().enumerate().skip(start).take(7) {
                    let b = panel(
                        boxview,
                        rect(x, 125. + (i - start) as f64 * 78., 642., 68.),
                        INK,
                        0.08,
                        14.,
                    );
                    if i == hud.at && n == hud.column {
                        stroke(b, col, 1., 4.)
                    }
                    lines(
                        b,
                        rect(22., 0., 584., 68.),
                        &format!("{}  {name}", if *selected { "✓" } else { "   " }),
                        24.,
                        0.16,
                        if *selected { TEAL } else { INK },
                        1,
                    );
                }
            }
        } else {
            label(
                boxview,
                rect(41., 28., 954., 64.),
                "Réglages de lecture",
                38.,
                0.57,
                INK,
            );
            let d = self.library.data.delay_ms;
            for (n, title) in [
                format!("Passer à {}", if p.vlc { "AVPlayer" } else { "VLC" }),
                "Audio et sous-titres".into(),
                format!("Son VLC  − 50 ms    ·    {d:+} ms"),
                "Son VLC  + 50 ms".into(),
                format!(
                    "Image vive VLC au prochain démarrage    ·    {}",
                    if self.library.data.enhance {
                        "Oui"
                    } else {
                        "Non"
                    }
                ),
                format!(
                    "Passer à l’épisode suivant automatiquement    ·    {}",
                    if self.library.settings.autoplay {
                        "Oui"
                    } else {
                        "Non"
                    }
                ),
                "Fermer".into(),
            ]
            .iter()
            .enumerate()
            {
                let b = panel(
                    boxview,
                    rect(41., 115. + 77. * n as f64, 1334., 64.),
                    INK,
                    0.07,
                    15.,
                );
                if hud.at == n {
                    stroke(b, col, 1., 4.)
                }
                lines(b, rect(21., 0., 1295., 64.), title, 25., 0.19, INK, 1);
            }
            lines(
                boxview,
                rect(42., 652., 1311., 44.),
                &format!(
                    "Images affichées par VLC    {}       Perdues    {}       Recalages    {}",
                    p.shown, p.lost, p.corrections
                ),
                20.,
                0.07,
                MUTE,
                1,
            );
        }
    }
    pub fn control_key(&mut self, key: isize) {
        let live = self.item().kind == Kind::Live;
        let hud = &mut self.cinema.controls;
        hud.until = now() + 5;
        let Some(p) = self.player.as_mut() else {
            return;
        };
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
                0 => {
                    hud.mode = 3;
                    hud.at = 0
                }
                1 => return self.close_controls(),
                2 => hud.at = (hud.at + 6) % 7,
                3 => hud.at = (hud.at + 1) % 7,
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
                        hud.at = 0
                    }
                    5 => {
                        hud.mode = 3;
                        hud.at = 0
                    }
                    _ if live => {
                        self.close_controls();
                        return self.video_key(2);
                    }
                    _ => p.sync(),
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
                        hud.at = 0
                    }
                    4 => p.pick_track(hud.column, hud.at),
                    _ => {}
                }
            }
            3 => match key {
                0 | 2 => hud.at = (hud.at + 6) % 7,
                1 | 3 => hud.at = (hud.at + 1) % 7,
                4 => match hud.at {
                    0 => return self.switch_engine(),
                    1 => {
                        hud.mode = 2;
                        hud.column = 0;
                        hud.at = 0
                    }
                    2 | 3 => {
                        let next = self
                            .library
                            .data
                            .delay_ms
                            .saturating_add(if hud.at == 2 { -50 } else { 50 })
                            .clamp(-3000, 3000);
                        self.library.data.delay_ms = next;
                        p.delay(next);
                        self.persist();
                    }
                    4 => {
                        self.library.data.enhance = !self.library.data.enhance;
                        self.persist()
                    }
                    5 => {
                        self.library.settings.autoplay = !self.library.settings.autoplay;
                        self.persist()
                    }
                    _ => return self.controls_open(),
                },
                _ => {}
            },
            _ => {}
        }
        self.draw_controls();
    }
}
