//! Native tvOS keyboard hosted on the existing tray. The shared programme
//! search only reads the local, filtered EPG. No provider request on typing.
use super::*;
use dock_tv::epg_cursor::GuideCursor;

const INPUT: isize = -7100;
impl Tv {
    pub(super) fn open_guide_input(&mut self) {
        let Some(p) = self.player.as_ref() else {
            return;
        };
        let tray = p.tray;
        // While the system keyboard is up its focus owns the clickpad.
        p.hud_input(false);
        let hud = &mut self.cinema.controls;
        hud.mode = 9;
        let area = rect(384., 115., 1152., 92.);
        panel(tray, rect(0., 0., 1920., 1080.), 0, 0.64, 0.);
        v!(tray,"setUserInteractionEnabled:",bool=>true);
        let input = field(tray, area, "Rechercher un programme", &hud.query, false);
        v!(input,"setTag:",isize=>INPUT);
        v!(input,"setReturnKeyType:",isize=>6);
        v!(input, "becomeFirstResponder");
    }
    pub(super) fn guide_input_tick(&mut self) {
        let Some(p) = self.player.as_ref() else {
            return;
        };
        let input = o!(p.tray,"viewWithTag:",isize=>INPUT);
        if input.is_null() || send!(input,"isFirstResponder";bool) {
            return;
        }
        v!(p.tray,"setUserInteractionEnabled:",bool=>false);
        p.hud_input(true);
        let text = rust_string(o!(input, "text"));
        let query = text.trim().chars().take(128).collect::<String>();
        let guide = &self.cinema.controls.guide;
        let found = self.find_programmes(
            self.cinema.channels.ids(),
            guide.row / epg::ROWS,
            guide.start,
            &query,
        );
        let hud = &mut self.cinema.controls;
        if query.is_empty() {
            hud.mode = 6;
        }
        hud.found = found;
        hud.query = query;
        hud.at = 0;
        self.draw_controls();
    }
    pub(super) fn guide_match_key(&mut self, key: isize) {
        let Some(p) = self.player.as_ref() else {
            return;
        };
        let input = o!(p.tray,"viewWithTag:",isize=>INPUT);
        if !input.is_null() {
            if key == 5 {
                v!(input,"setText:",Obj=>string(""));
                v!(input, "resignFirstResponder");
                self.guide_input_tick();
            }
            return;
        }
        let hud = &mut self.cinema.controls;
        match key {
            0 => hud.at = hud.at.saturating_sub(1),
            1 => hud.at = (hud.at + 1).min(hud.found.len().saturating_sub(1)),
            4 if hud.found.is_empty() => return self.open_guide_input(),
            4 => {
                let (id, n) = hud.found[hud.at];
                let Some(row) = self.cinema.channels.ids().iter().position(|&i| i == id) else {
                    return;
                };
                let Some(programme) = self.guide.rows(id, &self.catalog.items[id]).get(n) else {
                    return;
                };
                hud.guide = GuideCursor::new(row, programme.start.max(hud.guide.start));
                hud.mode = 8;
                hud.at = 0;
                hud.page = 0;
            }
            5 => {
                hud.mode = 6;
                hud.at = 0;
            }
            6 => return self.open_guide_input(),
            _ => return,
        }
        self.draw_controls();
    }
    pub(super) fn draw_guide_matches(&self) {
        let Some(p) = self.player.as_ref() else {
            return;
        };
        let hud = &self.cinema.controls;
        let col = settings::COLORS[self.library.settings.color % 8].1;
        panel(p.tray, rect(0., 0., 1920., 1080.), 0x020712, 0.68, 0.);
        let c = glass(
            p.tray,
            rect(120., 78., 1680., 920.),
            0x09131f,
            0.83,
            33.,
            !is_hd(),
        );
        let title = format!(
            "{}    ·    {}    ({})",
            language::text("Guide TV"),
            hud.query,
            hud.found.len()
        );
        lines(c, rect(44., 31., 1592., 58.), &title, 33., 0.43, INK, 1);
        let hint = if language::english() {
            "Play/Pause    ·    Edit search           Back    ·    TV Guide"
        } else {
            "Lecture/pause    ·    Modifier la recherche           Retour    ·    Guide TV"
        };
        lines(c, rect(44., 91., 1592., 40.), hint, 21., 0.16, MUTE, 1);
        if hud.found.is_empty() {
            lines(
                c,
                rect(44., 180., 1592., 62.),
                "Aucun résultat",
                29.,
                0.28,
                INK,
                1,
            );
            return;
        }
        let first = strip_first(hud.at, 0, hud.found.len(), epg::ROWS);
        for (i, &(id, n)) in hud.found.iter().enumerate().skip(first).take(epg::ROWS) {
            let Some(show) = self.schedule_for(id).get(n) else {
                continue;
            };
            let row = panel(
                c,
                rect(44., 155. + (i - first) as f64 * 105., 1592., 90.),
                INK,
                0.08,
                14.,
            );
            if i == hud.at {
                stroke(row, col, 1., 4.);
            }
            lines(
                row,
                rect(20., 0., 168., 90.),
                &local_time(show.start),
                22.,
                0.24,
                TEAL,
                1,
            );
            lines(
                row,
                rect(205., 0., 381., 90.),
                &self.catalog.items[id].title,
                22.,
                0.27,
                MUTE,
                1,
            );
            lines(
                row,
                rect(610., 0., 958., 90.),
                &show.title,
                26.,
                0.38,
                INK,
                1,
            );
        }
    }
}
