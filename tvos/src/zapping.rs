//! Remote-controlled channel list over the current video. Logo views live
//! inside the player, never across replacement of the presentation controller.
use super::*;

impl Tv {
    pub fn banner(&mut self, list: bool) {
        let Some(p) = &self.player else { return };
        let pane = p.live_panel;
        if pane.is_null() {
            return;
        }
        let time = now();
        const MUTE: u32 = 0xb6b0b4;
        self.cinema.logos.reset();
        let old = o!(pane, "subviews");
        for i in (0..send!(old,"count";usize)).rev() {
            v!(o!(old,"objectAtIndex:",usize=>i), "removeFromSuperview")
        }
        if list {
            v!(pane,"setFrame:",Rect=>rect(71.,83.,620.,933.));
            // The reusable host survives zapping. Recreate only its contents
            // so the backing material follows each panel size.
            paint(pane, 0, 0., 33.);
            stroke(pane, INK, 0.07, 1.);
            let pane = chrome(
                pane,
                rect(0., 0., 620., 933.),
                0x190f11,
                if is_hd() { 0.88 } else { 0.22 },
                33.,
                !is_hd(),
            );
            let channels = &self.cinema.channels;
            let ids = channels.ids();
            let title = lines(
                pane,
                rect(70., 11., 480., 32.),
                channels.title(),
                22.,
                0.35,
                INK,
                1,
            );
            center(title);
            center(label(
                pane,
                rect(70., 43., 480., 27.),
                &format!("{} chaînes", ids.len()),
                18.,
                0.11,
                MUTE,
            ));
            for (x, name) in [(16., "chevron.left"), (560., "chevron.right")] {
                panel(pane, rect(x, 19., 44., 44.), 0xffffff, 0.12, 22.);
                image(pane, rect(x + 13., 30., 18., 22.), symbol(name, INK), true);
            }
            let start = strip_first(channels.row, 0, ids.len(), 8);
            for (index, &id) in ids.iter().enumerate().skip(start).take(8) {
                let item = &self.catalog.items[id];
                let selected = index == channels.row;
                let active = self.selection == id;
                let w = 540.;
                let row = panel(
                    pane,
                    rect((620. - w) / 2., 89. + (index - start) as f64 * 91.7, w, 83.),
                    if selected { 0x155963 } else { 0 },
                    if selected { 0.95 } else { 0.29 },
                    19.,
                );
                if selected {
                    scale(row, 1.075);
                }
                stroke(
                    row,
                    if selected {
                        settings::COLORS[self.library.settings.color % 8].1
                    } else {
                        0xffffff
                    },
                    if selected { 0.56 } else { 0.09 },
                    1.6,
                );
                panel(
                    row,
                    rect(if selected { 6. } else { 13. }, 11., 60., 60.),
                    0xffffff,
                    0.10,
                    13.,
                );
                let area = rect(if selected { 12. } else { 19. }, 26., 48., 30.);
                if item.url == "demo" {
                    demo::poster(row, item, area)
                } else if item.logo.is_empty() {
                    image(row, area, symbol("tv", MUTE), true);
                } else {
                    let logo = image(row, area, NIL, true);
                    self.cinema.logos.show(logo, &item.logo);
                }
                let days = item.catchup.as_ref().map_or(0, |v| v.days);
                let width = w - if active || days > 0 { 199. } else { 145. };
                literal_lines(
                    row,
                    rect(if selected { 82. } else { 89. }, 12., width, 33.),
                    &item.title,
                    if selected { 22. } else { 20. },
                    0.26,
                    INK,
                    1,
                );
                literal_lines(
                    row,
                    rect(if selected { 82. } else { 89. }, 42., width, 29.),
                    &item.group,
                    if selected { 20. } else { 17. },
                    0.08,
                    MUTE,
                    1,
                );
                if active {
                    panel(row, rect(w - 97., 25., 32., 32.), 0, 0.64, 16.);
                    image(
                        row,
                        rect(w - 88., 33., 15., 16.),
                        symbol("play.fill", desktop::TEAL),
                        true,
                    );
                } else if days > 0 {
                    image(
                        row,
                        rect(w - 112., 34., 16., 16.),
                        symbol("clock.arrow.circlepath", MUTE),
                        true,
                    );
                    label(
                        row,
                        rect(w - 91., 28., 40., 27.),
                        &format!("{days} j"),
                        15.,
                        0.11,
                        MUTE,
                    );
                }
                let number = lines(
                    row,
                    rect(w - 57., 22., 48., 38.),
                    &item
                        .channel_number
                        .map_or(index + 1, |n| n as usize)
                        .to_string(),
                    18.,
                    0.16,
                    if selected { INK } else { MUTE },
                    1,
                );
                v!(number,"setTextAlignment:",isize=>2);
            }
            center(lines(pane,rect(24.,867.,572.,56.),"Haut, bas · choisir    ·    OK · regarder\nGauche, droite · catégorie    ·    Retour · fermer",18.,0.12,MUTE,2));
        } else {
            // PlayerChannelBanner. The source may have no listing in the
            // gap between two shows, even with a perfectly valid guide.
            paint(pane, 0, 0., 40.);
            stroke(pane, INK, 0.14, 1.);
            self.cinema.channels.locate(self.selection);
            let channel = &self.catalog.items[self.selection];
            let number = channel
                .channel_number
                .map_or(self.cinema.channels.row + 1, |n| n as usize);
            let favourite = self.library.data.favorites.contains(&self.catalog_key());
            let state = if p.paused {
                "En pause"
            } else if p.window.ready() && p.window.range.end - p.position > 1.5 {
                "En différé"
            } else {
                "EN DIRECT"
            };
            let accent = desktop::TEAL;
            v!(pane,"setFrame:",Rect=>rect(104.,749.,1712.,237.));
            let card = chrome(
                pane,
                rect(0., 0., 1712., 237.),
                0x151114,
                if is_hd() { 0.88 } else { 0.47 },
                40.,
                !is_hd(),
            );
            let number_text = number.to_string();
            let gutter = (number_text.len() as f64 * 32.).clamp(54., 188.);
            center(lines(
                card,
                rect(27., 67., gutter, 103.),
                &number_text,
                53.,
                0.4,
                accent,
                1,
            ));
            let logo = panel(card, rect(47. + gutter, 70., 149., 97.), 0, 0.38, 20.);
            let area = rect(9., 10., 131., 77.);
            if channel.url == "demo" {
                demo::poster(logo, channel, area)
            } else if channel.logo.is_empty() {
                image(logo, area, symbol("tv", INK), true);
            } else {
                self.cinema
                    .logos
                    .show(image(logo, area, NIL, true), &channel.logo);
            }
            let x = 219. + gutter;
            let name = literal_lines(
                card,
                rect(x, 16., 1532. - x, 55.),
                &channel.title,
                36.,
                0.4,
                INK,
                1,
            );
            v!(name,"setMinimumScaleFactor:",f64=>0.6);
            let clock = label(
                card,
                rect(1549., 18., 127., 52.),
                &time_clock(),
                30.,
                0.21,
                INK,
            );
            v!(clock,"setTextAlignment:",isize=>2);
            let paused = p.paused;
            panel(
                card,
                rect(x, 88., 11., 11.),
                if paused { 0xffcd6a } else { 0xff4a5a },
                1.,
                5.5,
            );
            lines(
                card,
                rect(x + 20., 75., 158., 37.),
                state,
                23.,
                0.33,
                INK,
                1,
            );
            if favourite {
                image(
                    card,
                    rect(x + 178., 82., 24., 24.),
                    symbol("star.fill", desktop::GOLD),
                    true,
                );
            }
            let start = x + if favourite { 212. } else { 180. };
            literal_lines(
                card,
                rect(start, 75., 945. - start, 37.),
                &channel.group,
                21.,
                0.07,
                0xc0bfc2,
                1,
            );
            let hint = lines(
                card,
                rect(965., 75., 705., 37.),
                "↑ ↓  Zapper      ←  Chaînes      →  Audio      OK  Commandes",
                21.,
                0.1,
                0xc0bfc2,
                1,
            );
            v!(hint,"setTextAlignment:",isize=>2);
            let schedule = epg::on_air(self.schedule(), time);
            let mut voice = vec![language::text(state).to_owned(), channel.group.clone()];
            if favourite {
                voice.push(language::text("Favori").into())
            }
            if let Some(show) = schedule.current {
                let hours = format!("{} – {}", clock_for(show.start), clock_for(show.end));
                voice.extend([hours.clone(), show.title.clone()]);
                lines(card, rect(x, 122., 175., 45.), &hours, 23., 0.28, accent, 1);
                literal_lines(
                    card,
                    rect(x + 194., 122., 1475. - x, 45.),
                    &show.title,
                    29.,
                    0.35,
                    INK,
                    1,
                );
            } else {
                let note = if self.cinema.guide_task.is_some() {
                    "Chargement des programmes…"
                } else if self.guide.resting(time) {
                    "Le guide est momentanément indisponible"
                } else {
                    "Programme en cours non communiqué"
                };
                voice.push(language::text(note).into());
                lines(card, rect(x, 122., 1660. - x, 45.), note, 25., 0.23, INK, 1);
            }
            let mut offset = x;
            if let Some(fraction) = schedule.progress {
                panel(card, rect(x, 193., 162., 8.), INK, 0.19, 4.);
                panel(card, rect(x, 193., 162. * fraction, 8.), accent, 1., 4.);
                voice.push(format!("{:.0} %", 100. * fraction));
                offset += 184.;
            }
            if let Some(show) = schedule.next {
                let title = format!(
                    "{}   {}    {}",
                    language::text("À suivre"),
                    clock_for(show.start),
                    show.title
                );
                literal_lines(
                    card,
                    rect(offset, 175., 1665. - offset, 42.),
                    &title,
                    22.,
                    0.14,
                    0xd4d3d5,
                    1,
                );
                voice.push(title);
            }
            v!(card,"setIsAccessibilityElement:",bool=>true);
            v!(card,"setAccessibilityIdentifier:",Obj=>string("player-banner"));
            v!(card,"setAccessibilityLabel:",Obj=>string(&format!("{}  {}",number,channel.title)));
            v!(card,"setAccessibilityValue:",Obj=>string(&voice.join(", ")));
        }
        v!(pane,"setHidden:",bool=>false);
        self.cinema.list = list;
        self.cinema.visible_until = time + if list { 12 } else { 4 }
    }
}

fn clock_for(seconds: i64) -> String {
    local_time(seconds)
        .split_whitespace()
        .last()
        .unwrap_or("")
        .into()
}
