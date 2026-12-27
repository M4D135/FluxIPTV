//! Two-hour channel grid, shared channel / time selection and local search.
//! Only the visible controls are materialized as UIKit objects.
use super::*;
use desktop::{GOLD, TEAL};
use epg::{ROWS, WINDOW};

#[derive(Default)]
pub struct Grid {
    channels: Vec<usize>,
    choices: Vec<(usize, Option<usize>)>,
    start: i64,
    page: usize,
    search: String,
    search_page: usize,
    matches: Vec<(usize, usize)>,
    origin: usize,
    // At most one background request and no retries until an explicit reload.
    loading: Option<(usize, Receiver<Reply>)>,
    attempted: std::collections::BTreeSet<usize>,
    drawn: i64,
    deferred: bool,
}
fn hhmm(t: i64) -> String {
    let stamp = local_time(t);
    stamp.rsplit(' ').next().unwrap_or(&stamp).to_owned()
}

// Keep the full label independent of the width of the programme cell.
// The normal three-line preview retains a separate metadata and synopsis
// row. A long programme title borrows a little of the vertical spacing.
fn preview_text(title: Obj, summary: Obj, name: &str, description: &str) {
    v!(title,"setText:",Obj=>string(name));
    v!(title,"setAccessibilityLabel:",Obj=>string(name));
    v!(summary,"setText:",Obj=>string(description));
    v!(title,"setFont:",Obj=>font(26.,0.45));
    v!(title,"setNumberOfLines:",isize=>1);
    v!(title,"setLineBreakMode:",isize=>4);
    let width = send!(title,"intrinsicContentSize";Point).x;
    let wrap = width > 1708.;
    if wrap {
        // Measure the actual lines with no limit before applying the two-line
        // cap. The size of an EPG cell never constrains the focus preview.
        v!(title,"setLineBreakMode:",isize=>0);
        v!(title,"setNumberOfLines:",isize=>0);
        for size in (18..=22).rev() {
            v!(title,"setFont:",Obj=>font(size as f64,0.42));
            let need = send!(title,"sizeThatFits:",Point=>Point{x:1708.,y:2048.};Point);
            if need.y <= 55. {
                break;
            }
            if size == 18 {
                v!(title,"setLineBreakMode:",isize=>4);
            }
        }
        v!(title,"setNumberOfLines:",isize=>2);
    }
    v!(title,"setFrame:",Rect=>if wrap{rect(104.,895.,1708.,55.)}else{rect(104.,898.,1708.,36.)});
    v!(summary,"setFrame:",Rect=>rect(104.,if wrap{952.}else{939.},1708.,33.));
}

impl Tv {
    pub fn open_guide(&mut self) {
        if self.desk.screen != Panel::Guide {
            self.desk
                .stack
                .push((self.desk.screen, self.desk.last_tag, self.desk.extra_page));
            self.desk.screen = Panel::Guide;
            let visible = |id: usize| {
                let item = &self.catalog.items[id];
                item.kind == Kind::Live && self.library.permits(&self.source_id, item)
            };
            let channels: Vec<_> = if self.matches.contains(&self.selection) {
                self.matches
                    .iter()
                    .copied()
                    .filter(|id| visible(*id))
                    .collect()
            } else {
                (0..self.catalog.items.len())
                    .filter(|id| visible(*id))
                    .collect()
            };
            let page = channels
                .iter()
                .position(|id| *id == self.selection)
                .unwrap_or(0)
                / ROWS;
            self.grid = Grid {
                origin: self.selection,
                channels,
                page,
                start: now().div_euclid(1800) * 1800,
                ..Default::default()
            };
        }
        if !self.grid.search.is_empty() {
            self.guide_search();
        }
        if !self.guide.resting(now()) || !self.guide.retry_visible() {
            self.grid.attempted.insert(self.selection);
        }
        let current = epg::cursor(self.schedule(), now());
        self.program = current;
        self.desk.extra_page = current / PAGE;
        self.draw(100 + (current % PAGE) as isize);
    }
    pub fn guide_tick(&mut self) {
        if self.desk.screen != Panel::Guide
            || self.pending.is_some()
            || !self.grid.search.is_empty()
        {
            return;
        }
        let t = now();
        // Keep the text field stable while the system keyboard is open.
        if self.focused_tag == 1000 || send!(self.fields[0],"isFirstResponder";bool) {
            return;
        }
        if let Some((id, rx)) = &self.grid.loading {
            let channel = *id;
            match rx.try_recv() {
                Err(TryRecvError::Empty) => return,
                Ok(Reply::Guide(Err(error))) if epg::asks_to_wait(&error) => {
                    self.guide.refused(t);
                    self.grid.deferred = true;
                    if self.guide.retry_visible() {
                        self.grid.attempted.remove(&channel);
                    } else {
                        self.grid.attempted.extend(
                            self.grid
                                .channels
                                .iter()
                                .skip(self.grid.page * ROWS)
                                .take(ROWS),
                        );
                    }
                }
                Ok(Reply::Channel(rows)) if !rows.is_empty() => {
                    self.guide.install_channel(channel, rows, t);
                    self.grid.deferred = true;
                }
                _ => {}
            }
            self.grid.loading = None;
        }
        if self.grid.deferred || t / 60 != self.grid.drawn / 60 {
            // Recover focus by channel and programme, not by the number of
            // controls ahead of it. Earlier rows may have just gained cells.
            let prior = self.focused_tag;
            let old = self.grid.choices.get((prior - 1100) as usize).copied();
            let text = self.text(0);
            self.draw(prior);
            if !text.is_empty() {
                v!(self.fields[0],"setText:",Obj=>string(&text));
            }
            if let Some((id, n)) = old {
                if let Some(pos) = self
                    .grid
                    .choices
                    .iter()
                    .position(|choice| *choice == (id, n))
                    .or_else(|| self.grid.choices.iter().position(|choice| choice.0 == id))
                {
                    self.focus_tag(1100 + pos as isize);
                }
            }
        }
        if self.guide_override.is_some() || testing() || self.guide.resting(t) {
            return;
        }
        let Some(Source::Xtream { .. }) = self.source.as_ref() else {
            return;
        };
        let candidate = self
            .grid
            .channels
            .iter()
            .skip(self.grid.page * ROWS)
            .take(ROWS)
            .copied()
            .find(|&id| {
                !self.grid.attempted.contains(&id)
                    && !self.guide.fresh(id, &self.catalog.items[id], t)
            });
        if let Some(id) = candidate {
            self.grid.attempted.insert(id);
            self.grid.loading = Some((id, self.request_schedule(id, false)));
        }
    }
    pub fn restore_guide_origin(&mut self) {
        self.selection = self.grid.origin;
        self.grid = Default::default();
    }
    fn guide_hit(&mut self, id: usize, index: Option<usize>, rect: Rect, title: &str) -> Obj {
        let tag = 1100 + self.grid.choices.len() as isize;
        self.grid.choices.push((id, index));
        if id == self.selection
            && index == Some(self.program)
            && (100..140).contains(&self.focused_tag)
        {
            self.focused_tag = tag;
        }
        self.hit(rect, tag, title)
    }
    fn guide_search(&mut self) {
        self.grid.matches = self.find_programmes(
            &self.grid.channels,
            self.grid.search_page,
            self.grid.start,
            &self.grid.search,
        );
    }
    pub fn find_programmes(
        &self,
        channels: &[usize],
        page: usize,
        start: i64,
        text: &str,
    ) -> Vec<(usize, usize)> {
        let q = dock_core::discovery::fold(text);
        if q.is_empty() {
            return Vec::new();
        }
        let mut found = Vec::new();
        let range = epg::search_page(page, channels.len());
        for &id in &channels[range] {
            let channel = &self.catalog.items[id].title;
            let nearby = self
                .schedule_for(id)
                .iter()
                .enumerate()
                .take_while(|(_, p)| p.start < start + WINDOW)
                .filter(|(_, p)| p.end > start)
                .take(128);
            for (n, p) in nearby {
                if epg::matches(p, channel, &q) {
                    found.push((id, n));
                }
            }
        }
        found.sort_by_key(|&(id, n)| self.schedule_for(id)[n].start);
        found
    }
    pub fn guide_action(&mut self, tag: isize) {
        let g = &mut self.grid;
        match tag {
            1001 | 1002 => {
                if self.grid.search.is_empty() {
                    self.grid.search_page = self.grid.page;
                }
                self.grid.search = if tag == 1002 {
                    String::new()
                } else {
                    self.text(0).trim().chars().take(128).collect()
                };
                self.grid.page = if self.grid.search.is_empty() {
                    self.grid.search_page
                } else {
                    0
                };
                self.guide_search();
            }
            1003 => g.start = day_offset(g.start, -1),
            1004 => g.start = now().div_euclid(1800) * 1800,
            1005 => g.start = day_offset(g.start, 1),
            1006 => g.start -= WINDOW,
            1007 => g.start += WINDOW,
            1008 => g.page = g.page.saturating_sub(1),
            1009 => g.page += 1,
            1010 if self.guide.resting(now()) => return,
            1010 => {
                self.grid.attempted.clear();
                self.grid.loading = None;
                self.desk.last_tag = tag;
                return self.busy("Chargement du guide…", self.guide_task());
            }
            1020..=1026 => {
                if let Some(&id) = self
                    .grid
                    .channels
                    .get(self.grid.page * ROWS + (tag - 1020) as usize)
                {
                    if self
                        .library
                        .permits(&self.source_id, &self.catalog.items[id])
                    {
                        self.selection = id;
                        self.replay = None;
                        self.episode = None;
                        self.start_video(true);
                    }
                }
                return;
            }
            1100.. => {
                let Some(&(id, n)) = g.choices.get((tag - 1100) as usize) else {
                    return;
                };
                let item = &self.catalog.items[id];
                if !self.library.permits(&self.source_id, item) {
                    return;
                }
                self.selection = id;
                self.episode = None;
                self.replay = None;
                if let Some(n) = n {
                    self.program = n;
                    let dest = if self.schedule().get(n).is_some_and(|p| p.end <= now())
                        && self.replay_item(n).is_some()
                    {
                        356
                    } else {
                        355
                    };
                    return self.go(Panel::Programme, dest);
                }
                if !self.fresh_guide() {
                    if self
                        .grid
                        .loading
                        .as_ref()
                        .is_some_and(|(key, _)| *key == id)
                    {
                        return;
                    }
                    return self.guide_request();
                }
                return self.start_video(true);
            }
            _ => return,
        }
        self.draw(tag);
    }
    pub fn programme_preview(&self, tag: isize) {
        let Some([metadata, title, summary]) = self.layout.guide_preview else {
            return;
        };
        let row = if (1020..=1026).contains(&tag) {
            self.grid
                .channels
                .get(self.grid.page * ROWS + (tag - 1020) as usize)
                .map(|id| (*id, None))
        } else {
            self.grid.choices.get((tag - 1100) as usize).copied()
        };
        let Some((id, n)) = row else { return };
        self.preview_schedule([metadata, title, summary], id, n);
    }

    pub fn preview_schedule(
        &self,
        [metadata, title, summary]: [Obj; 3],
        id: usize,
        n: Option<usize>,
    ) {
        let channel = &self.catalog.items[id].title;
        let shows = self.schedule_for(id);
        let t = now();
        if let Some(p) = shows.get(n.unwrap_or_else(|| epg::cursor(shows, t))) {
            let time = format!("{} – {}", hhmm(p.start), hhmm(p.end));
            let status = if (p.start..p.end).contains(&t) {
                language::text("En direct")
            } else {
                ""
            };
            let text = [channel.as_str(), time.as_str(), status, p.category.as_str()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("   ·   ");
            v!(metadata,"setText:",Obj=>string(&text));
            preview_text(title, summary, &p.title, &p.description);
        } else {
            v!(metadata,"setText:",Obj=>string(channel));
            preview_text(
                title,
                summary,
                language::text("Aucun programme pour cette chaîne."),
                "",
            );
        }
    }
    pub fn guide_grid(&mut self) {
        self.layout.custom = true;
        self.grid.choices.clear();
        self.grid.drawn = now();
        self.grid.deferred = false;
        let c = self.canvas;
        let start = self.grid.start;
        let search = !self.grid.search.is_empty();
        let count = if search {
            self.grid.matches.len()
        } else {
            self.grid.channels.len()
        };
        let last = count.saturating_sub(1) / ROWS;
        self.grid.page = self.grid.page.min(last);
        let first = self.grid.page * ROWS;
        self.glyph(rect(70., 54., 54., 54.), 8, "Retour", "chevron.left");
        lines(c, rect(145., 45., 380., 48.), "Guide TV", 32., 0.48, INK, 1);
        lines(
            c,
            rect(145., 91., 530., 32.),
            &format!(
                "{}   ·   {} {}",
                self.source_name,
                self.grid.channels.len(),
                language::text(if self.grid.channels.len() == 1 {
                    "chaîne"
                } else {
                    "chaînes"
                })
            ),
            18.,
            0.1,
            MUTE,
            1,
        );
        let field = panel(c, rect(645., 55., 602., 61.), 0x0b121e, 0.78, 30.);
        stroke(field, INK, 0.18, 1.);
        self.input(
            0,
            rect(666., 55., 481., 61.),
            "Rechercher un programme",
            &self.grid.search.clone(),
            false,
            1000,
        );
        v!(self.fields[0],"setFont:",Obj=>font(22.,0.12));
        self.glyph(
            rect(1150., 61., 49., 48.),
            1001,
            "Rechercher",
            "magnifyingglass",
        );
        self.glyph(
            rect(1200., 61., 43., 48.),
            1002,
            "Effacer la recherche",
            "xmark",
        );
        self.glyph(
            rect(1771., 55., 62., 58.),
            1010,
            "Actualiser",
            "arrow.clockwise",
        );
        let page = format!("{} / {}", self.grid.page + 1, last + 1);
        center(lines(
            c,
            rect(1507., 67., 162., 42.),
            &page,
            22.,
            0.25,
            INK,
            1,
        ));
        if first > 0 {
            self.glyph(
                rect(1445., 61., 54., 48.),
                1008,
                "Page précédente",
                "chevron.up",
            );
        }
        if self.grid.page < last {
            self.glyph(
                rect(1677., 61., 54., 48.),
                1009,
                "Page suivante",
                "chevron.down",
            );
        }
        let shell = glass(
            c,
            rect(65., 146., 1790., 852.),
            0x09131f,
            if is_hd() { 0.93 } else { 0.52 },
            34.,
            !is_hd(),
        );
        stroke(shell, INK, 0.24, 1.3);
        if search {
            let n = epg::search_page(self.grid.search_page, self.grid.channels.len()).len();
            let count = if language::english() {
                format!(
                    "{count} {}   ·   {} – {}   ·   Loaded schedules for {n} {}",
                    if count == 1 { "match" } else { "matches" },
                    local_time(start),
                    hhmm(start + WINDOW),
                    if n == 1 { "channel" } else { "channels" }
                )
            } else {
                format!(
                    "{count} résultat{}   ·   {} – {}   ·   Grilles chargées pour {n} chaîne{}",
                    if count > 1 { "s" } else { "" },
                    local_time(start),
                    hhmm(start + WINDOW),
                    if n > 1 { "s" } else { "" }
                )
            };
            lines(c, rect(106., 166., 1590., 62.), &count, 26., 0.35, TEAL, 1);
            let found = self
                .grid
                .matches
                .iter()
                .skip(first)
                .take(ROWS)
                .copied()
                .collect::<Vec<_>>();
            for (r, (id, n)) in found.into_iter().enumerate() {
                let Some(p) = self.schedule_for(id).get(n) else {
                    continue;
                };
                let title = p.title.clone();
                let when = local_time(p.start);
                let b = self.guide_hit(
                    id,
                    Some(n),
                    rect(105., 250. + r as f64 * 102., 1712., 90.),
                    &title,
                );
                paint(b, INK, 0.07, 15.);
                lines(b, rect(22., 10., 163., 68.), &when, 22., 0.27, TEAL, 1);
                literal_lines(
                    b,
                    rect(202., 10., 333., 68.),
                    &self.catalog.items[id].title,
                    22.,
                    0.19,
                    MUTE,
                    1,
                );
                literal_lines(b, rect(550., 10., 1138., 68.), &title, 25., 0.43, INK, 2);
            }
            return;
        }
        let visible = self
            .grid
            .channels
            .iter()
            .skip(first)
            .take(ROWS)
            .copied()
            .collect::<Vec<_>>();
        self.layout.guide_preview = Some(self.timetable(c, start, first, visible, None));
        self.programme_preview(self.focused_tag);
    }

    /// The player receives remote events from its own controller, so its
    /// overlay must not register UIKit targets on the catalogue behind it.
    pub fn timetable(
        &mut self,
        c: Obj,
        start: i64,
        first: usize,
        visible: Vec<usize>,
        player: Option<usize>,
    ) -> [Obj; 3] {
        let t = now();
        let col = settings::COLORS[self.library.settings.color % 8].1;
        let focus = player.and_then(|id| self.cinema.controls.guide.cell(self.schedule_for(id)));
        let toolbar = self.cinema.controls.guide.toolbar;
        let in_grid = player.is_some() && toolbar.is_none();
        lines(
            c,
            rect(104., 164., 391., 50.),
            &local_day(start),
            25.,
            0.4,
            TEAL,
            1,
        );
        for (x, w, tag, name) in [
            (516., 244., 1003, "Jour précédent"),
            (778., 182., 1006, "‹  2 h"),
            (979., 235., 1004, "Maintenant"),
            (1232., 182., 1007, "2 h  ›"),
            (1433., 242., 1005, "Jour suivant"),
        ] {
            let frame = rect(x, 165., w, 51.);
            let b = if player.is_some() {
                let b = panel(c, frame, INK, 0., 24.);
                let selected = match tag {
                    1003 => 1,
                    1006 => 2,
                    1004 => 3,
                    1007 => 4,
                    _ => 5,
                };
                if toolbar == Some(selected) {
                    stroke(b, col, 1., 4.);
                }
                b
            } else {
                self.hit(frame, tag, name)
            };
            paint(
                b,
                if tag == 1004 { TEAL } else { INK },
                if tag == 1004 { 0.21 } else { 0.09 },
                24.,
            );
            center(lines(
                b,
                rect(8., 0., w - 16., 51.),
                name,
                21.,
                0.27,
                INK,
                1,
            ));
        }
        let x = 397.;
        let w = 1419.;
        let offset = |sec: i64| x + (sec - start) as f64 * w / WINDOW as f64;
        for i in 0..4 {
            let sec = start + i * 1800;
            let x = offset(sec);
            lines(
                c,
                rect(x + 9., 226., 169., 44.),
                &hhmm(sec),
                22.,
                0.29,
                INK,
                1,
            );
            panel(c, rect(x, 236., 1., 599.), INK, 0.18, 0.);
        }
        for (r, id) in visible.into_iter().enumerate() {
            let y = 275. + r as f64 * 81.;
            let title = self.catalog.items[id].title.clone();
            let frame = rect(101., y, 279., 73.);
            let b = if player.is_some() {
                let b = panel(c, frame, INK, 0., 15.);
                if in_grid && player == Some(id) && focus.is_none() {
                    stroke(b, col, 1., 4.);
                }
                if id == self.selection {
                    image(b, rect(234., 9., 18., 18.), symbol("play.fill", TEAL), true);
                }
                b
            } else {
                self.hit(frame, 1020 + r as isize, &title)
            };
            paint(b, INK, 0.10, 15.);
            let item = &self.catalog.items[id];
            let number = item.channel_number.map_or(first + r + 1, |v| v as usize);
            let logo = rect(11., 16., 62., 42.);
            if item.url == "demo" {
                demo::poster(b, item, logo);
            } else if !item.logo.is_empty() {
                let im = image(b, logo, NIL, true);
                if player.is_some() {
                    self.cinema.logos.show(im, &item.logo);
                } else {
                    self.art.show(im, &item.logo);
                }
            } else {
                image(b, logo, symbol("tv", MUTE), true);
            }
            lines(
                b,
                rect(85., 4., 180., 28.),
                &number.to_string(),
                18.,
                0.27,
                TEAL,
                1,
            );
            literal_lines(b, rect(85., 30., 180., 34.), &title, 22., 0.32, INK, 1);
            let entries = epg::spans(self.schedule_for(id), start);
            if entries.is_empty() {
                let msg = if self.guide.resting(t) {
                    if language::english() {
                        "Guide temporarily rate limited"
                    } else {
                        "Guide temporairement limité"
                    }
                } else if self.schedule_for(id).is_empty() {
                    if player.is_some() {
                        if self
                            .cinema
                            .guide_task
                            .as_ref()
                            .is_some_and(|(loading, _)| *loading == id)
                        {
                            "Chargement des programmes…"
                        } else {
                            "Aucun programme pour cette chaîne."
                        }
                    } else {
                        "Charger les programmes"
                    }
                } else {
                    "Aucun programme sur cette plage"
                };
                let frame = rect(x + 3., y, w - 6., 73.);
                let b = if player.is_some() {
                    panel(c, frame, INK, 0., 15.)
                } else {
                    self.guide_hit(id, None, frame, msg)
                };
                paint(b, INK, 0.035, 15.);
                lines(b, rect(19., 0., w - 50., 73.), msg, 20., 0.13, MUTE, 1);
                continue;
            }
            for (n, left, right) in entries {
                let p = &self.schedule_for(id)[n];
                let on_air = (left..right).contains(&t);
                let replay = p.end <= t
                    && self
                        .source
                        .as_ref()
                        .and_then(|s| dock_core::replay_url(s, &self.catalog.items[id], p, t))
                        .is_some();
                let title = p.title.clone();
                let start = p.start;
                let time = format!("{} – {}", hhmm(p.start), hhmm(p.end));
                let action = if on_air {
                    language::text("EN DIRECT")
                } else if replay {
                    "REPLAY"
                } else {
                    ""
                };
                let width = (offset(right) - offset(left) - 6.).max(2.);
                let frame = rect(offset(left) + 3., y, width, 73.);
                let b = if player.is_some() {
                    let b = panel(c, frame, INK, 0., 12.);
                    if in_grid && player == Some(id) && focus == Some((n, left)) {
                        stroke(b, col, 1., 4.);
                    }
                    b
                } else {
                    self.guide_hit(id, Some(n), frame, &format!("{title}, {time}, {action}"))
                };
                paint(
                    b,
                    if on_air { TEAL } else { INK },
                    if on_air { 0.18 } else { 0.08 },
                    12.,
                );
                let inset = (width * 0.18).min(10.);
                if on_air {
                    let elapsed = (t - left) as f64 / (right - left) as f64;
                    panel(b, rect(0., 0., 3_f64.min(width), 73.), TEAL, 0.90, 1.);
                    panel(b, rect(0., 0., width * elapsed, 73.), TEAL, 0.12, 3.);
                    panel(b, rect(0., 70., width * elapsed, 2.5), TEAL, 0.85, 1.);
                }
                // A short cell still has its own focus target and complete
                // accessibility label. Do not squeeze a fragment into it.
                if width <= 56. {
                    continue;
                }
                let clock = width > 96.;
                let line = if width < 115. {
                    hhmm(start)
                } else if width > 220. && !action.is_empty() {
                    format!("{time}   ·   {action}")
                } else {
                    time
                };
                if clock {
                    lines(
                        b,
                        rect(inset, 3., width - 2. * inset, 27.),
                        &line,
                        17.,
                        0.28,
                        if on_air {
                            TEAL
                        } else if replay {
                            GOLD
                        } else {
                            MUTE
                        },
                        1,
                    );
                }
                literal_lines(
                    b,
                    rect(
                        inset,
                        if clock { 28. } else { 16. },
                        width - 2. * inset,
                        36.,
                    ),
                    &title,
                    22.,
                    if on_air { 0.35 } else { 0.23 },
                    INK,
                    1,
                );
            }
        }
        if (start..start + WINDOW).contains(&t) {
            let x = offset(t);
            panel(c, rect(x, 262., 2., 575.), 0xff5061, 0.92, 1.);
            panel(c, rect(x - 5., 256., 12., 12.), 0xff5061, 1., 6.);
        }
        panel(c, rect(104., 853., 1708., 1.), INK, 0.20, 0.);
        let heading = lines(c, rect(104., 898., 1708., 36.), "", 26., 0.45, INK, 1);
        #[cfg(target_abi = "sim")]
        v!(heading,"setTag:",isize=>-7211);
        [
            lines(c, rect(104., 866., 1708., 30.), "", 19., 0.24, TEAL, 1),
            heading,
            lines(c, rect(104., 939., 1708., 33.), "", 20., 0.12, MUTE, 1),
        ]
    }
}
