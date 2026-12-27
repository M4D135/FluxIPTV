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
            let pane = chrome(
                pane,
                rect(0., 0., 620., 933.),
                0x190f11,
                if is_hd() { 0.88 } else { 0.27 },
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
                    if selected { 0.85 } else { 0.11 },
                    1.6,
                );
                panel(row, rect(14., 11., 60., 60.), 0xffffff, 0.10, 13.);
                let area = rect(20., 27., 48., 29.);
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
                    rect(91., 9., width, 33.),
                    &item.title,
                    if selected { 22. } else { 20. },
                    0.30,
                    INK,
                    1,
                );
                literal_lines(
                    row,
                    rect(91., 41., width, 29.),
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
            paint(pane, 0x0d111a, 0.84, 33.);
            self.cinema.channels.locate(self.selection);
            let live = &self.catalog.items[self.selection];
            v!(pane,"setFrame:",Rect=>rect(104.,800.,1712.,188.));
            let info = self
                .schedule()
                .iter()
                .filter(|v| v.end > time)
                .take(2)
                .map(|v| format!("{}   {}", local_time(v.start), v.title))
                .collect::<Vec<_>>()
                .join("      ·      ");
            lines(
                pane,
                rect(38., 14., 1400., 56.),
                &live.title,
                35.,
                0.42,
                INK,
                1,
            );
            lines(
                pane,
                rect(38., 72., 1636., 42.),
                &format!("{}    ·    {info}", live.group),
                23.,
                0.22,
                INK,
                1,
            );
            label(
                pane,
                rect(1460., 20., 215., 45.),
                if p.paused { "Pause" } else { "●  EN DIRECT" },
                23.,
                0.41,
                if p.paused { MUTE } else { 0xff6262 },
            );
            lines(pane,rect(38.,122.,1636.,43.),&format!("↑ ↓    Zapper      ←    Liste des chaînes      →    Audio   {}      OK    Commandes      Sous-titres   {}      Menu    Retour",p.tracks[0],p.tracks[1]),21.,0.14,MUTE,1);
        }
        v!(pane,"setHidden:",bool=>false);
        self.cinema.list = list;
        self.cinema.visible_until = time + if list { 12 } else { 4 }
    }
}
