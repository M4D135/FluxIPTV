//! The pinned rail stores only catalogue identifiers. Every entry, including
//! a shortcut to an episode, goes through the active profile before display.
use super::*;
use egui::{vec2, Align2, Rect, Sense, Stroke, StrokeKind};
use personal::{Person, Shelf};
#[derive(Clone, Debug, PartialEq, Eq)]
enum Destination {
    Title(usize),
    Episode(usize, String),
    Resume(usize, String),
    Folder(usize),
    List(usize),
    More,
    Up,
    Page,
}
#[derive(Clone, Debug)]
struct Cover {
    logo: String,
    icon: usize,
    item: usize,
}
impl Cover {
    fn paint(&self, art: &mut art::Art, p: &egui::Painter, tile: Rect, radius: f32) {
        let live = self.icon == 1;
        let tint = chrome::color(self.icon);
        let rim = (Color::WHITE.gamma_multiply(0.42), tint.gamma_multiply(0.26));
        let image = art.get(p.ctx(), &self.logo);
        if live || image.is_none() {
            p.rect_filled(tile, radius, Color::from_rgb(12, 14, 18));
            chrome::tile_gradient(
                p,
                tile,
                radius as u8,
                Some((tint.gamma_multiply(0.46), tint.gamma_multiply(0.16))),
                rim,
            );
        }
        let Some((id, size)) = image else {
            if let Some(icon) = art.symbol(p.ctx(), self.icon) {
                art::paint(p, tile.shrink(tile.width() * 0.18), icon, false);
            }
            return;
        };
        if live {
            let fit = size * (tile.width() * 0.74 / size.max_elem());
            p.image(
                id,
                Rect::from_center_size(tile.center(), fit),
                Rect::from_min_size(egui::Pos2::ZERO, Vec2::splat(1.)),
                Color::WHITE,
            );
        } else {
            let ratio = tile.size() / size;
            let uv = Rect::from_center_size(egui::pos2(0.5, 0.5), ratio / ratio.max_elem());
            p.add(egui::epaint::RectShape::filled(tile, radius, Color::WHITE).with_texture(id, uv));
            chrome::tile_gradient(p, tile, radius as u8, None, rim);
        }
    }
}
#[derive(Clone, Debug)]
pub struct Entry {
    dest: Destination,
    title: String,
    covers: Vec<Cover>,
    badge: String,
    progress: f32,
    symbol: Option<usize>,
    pinned: Option<usize>,
}
impl Entry {
    fn new(dest: Destination, title: &str) -> Self {
        Self {
            dest,
            title: title.into(),
            covers: Vec::new(),
            badge: String::new(),
            progress: 0.,
            symbol: None,
            pinned: None,
        }
    }
    pub fn paint(&self, art: &mut art::Art, p: &egui::Painter, r: Rect, hover: bool, theme: usize) {
        let side = r.width();
        let round = side * 0.28125;
        let folder = matches!(self.dest, Destination::Folder(_) | Destination::More);
        let tint = chrome::color(if folder {
            5
        } else {
            self.covers.first().map_or(2, |c| c.icon)
        });
        if folder {
            chrome::tile(p, r, round as u8, tint, false, 0);
        }
        if let Some(idx) = self.symbol {
            if let Some(tex) = art.symbol(p.ctx(), 43 + idx) {
                art::paint(p, r.shrink(round * 0.68), tex, false);
            } else {
                let initials: String = art::FOLDERS[idx].1.chars().take(2).collect();
                p.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    initials,
                    chrome::bold(r.width() * 0.32),
                    Color::WHITE,
                );
            }
        } else if self.covers.is_empty() {
            if let Some(icon) = art.symbol(p.ctx(), if folder { 39 } else { 26 }) {
                art::paint(p, r.shrink(round * 0.68), icon, false);
            }
        } else if folder {
            if (10..=14).contains(&theme) {
                retro::paint(p, r, theme, 7, hover);
            }
            // FluxDockCell.folder draws the first three permitted titles back to front.
            let center = (self.covers.len() - 1) as f32 * 0.5;
            for (index, cover) in self.covers.iter().enumerate().rev() {
                // Swift identifies the cover by title, including for several episodes
                // of a single series. Keep a single card at its backmost depth.
                if self.covers[index + 1..]
                    .iter()
                    .any(|other| other.item == cover.item)
                {
                    continue;
                }
                let depth = index as f32;
                let scale = 1. - depth * 0.10;
                let offset = vec2((depth - center) * 0.17, -depth * 0.035) * side;
                let tile = Rect::from_center_size(r.center() + offset, r.size() * 0.66 * scale);
                let mut layer = p.clone();
                layer.multiply_opacity(1. - depth * 0.16);
                cover.paint(art, &layer, tile, round * 0.55 * scale);
            }
        } else {
            self.covers[0].paint(art, p, r, round);
        }
        if hover {
            p.rect_stroke(r, round, Stroke::new(2., Color::WHITE), StrokeKind::Inside);
        }
        if !self.badge.is_empty() {
            let g = p.layout_no_wrap(
                self.badge.clone(),
                chrome::bold((side * if folder { 0.20 } else { 0.21 }).max(9.)),
                Color::BLACK,
            );
            let size = g.size() + vec2(0.18, 0.06) * side;
            let pill = Rect::from_min_size(
                r.right_top() + vec2(side * 0.10 - size.x, -side * 0.08),
                size,
            );
            p.rect_filled(pill, round, tint);
            p.rect_stroke(
                pill,
                round,
                Stroke::new(0.8, Color::from_black_alpha(89)),
                StrokeKind::Inside,
            );
            p.galley(pill.center() - g.size() * 0.5, g, Color::BLACK);
        }
        if self.progress > 0. {
            let h = (side * 0.075).max(3.);
            let area = Rect::from_center_size(
                r.center_bottom() + vec2(0., side * 0.035 - h * 0.5),
                vec2(side * 0.78, h),
            );
            p.rect_filled(area, h, Color::from_black_alpha(158));
            p.rect_filled(
                Rect::from_min_size(
                    area.min,
                    vec2((area.width() * self.progress.min(1.)).max(h), h),
                ),
                h,
                tint,
            );
        }
    }
}
#[derive(Default)]
pub struct Rail {
    pub visible: Vec<Entry>,
    more: Vec<Entry>,
    path: Vec<Destination>,
    pages: Vec<usize>,
    parents: Vec<usize>,
    cursor: usize,
    pub chosen: Option<usize>,
    pub manage: Option<usize>,
    opened: Option<Instant>,
    anchor: Option<Rect>,
    drag: Option<usize>,
}
impl Rail {
    pub(super) fn preview_folder(&mut self, more: bool) {
        self.chosen = self.visible.iter().position(|e| {
            matches!(
                (&e.dest, more),
                (Destination::More, true) | (Destination::Folder(_), false)
            )
        });
    }
    pub(super) fn preview_stack(
        &mut self,
        mode: &str,
        nested: bool,
        overflow: bool,
    ) -> Option<usize> {
        let first = if overflow {
            Destination::More
        } else {
            Destination::Folder(usize::from(nested))
        };
        let i = self.visible.iter().position(|e| e.dest == first)?;
        if mode == "keys-folder-back" {
            return Some(i);
        }
        self.enter(first);
        if overflow {
            let page = usize::from(mode.ends_with("back") && self.more.len() > 6);
            self.pages[0] = page;
            let entry = self
                .more
                .iter()
                .skip(6 * page)
                .position(|e| matches!(e.dest, Destination::Folder(_)))?;
            self.cursor = entry;
            self.enter(self.more[6 * page + entry].dest.clone());
            if mode.ends_with("back") {
                self.up();
            }
        } else if matches!(mode, "keys-dossier" | "keys-dossier-back") {
            self.enter(Destination::Folder(2));
            if mode.ends_with("back") {
                self.up();
            }
        } else if mode == "keys-folder" {
            self.cursor = 1;
        }
        Some(i)
    }
    pub fn open(&self) -> bool {
        !self.path.is_empty()
    }
    pub fn close(&mut self) {
        self.anchor = None;
        self.path.clear();
        self.pages.clear();
        self.parents.clear();
        self.cursor = 0;
    }
    fn up(&mut self) {
        self.path.pop();
        self.pages.pop();
        self.cursor = self.parents.pop().unwrap_or_default();
    }
    fn enter(&mut self, d: Destination) {
        if self.path.len() < 5 {
            self.parents.push(self.cursor);
            self.path.push(d);
            self.pages.push(0);
            self.opened = Some(Instant::now());
            // Nested fans begin with the "previous folder" control. Focus the
            // first usable item. Going back restores the parent page and row.
            self.cursor = usize::from(self.path.len() > 1);
        }
    }
    pub fn breaks(&self, count: usize) -> Vec<usize> {
        let mut breaks = vec![];
        let mut last = None;
        for (i, e) in self.visible.iter().enumerate() {
            let group = if e.pinned.is_some() || matches!(e.dest, Destination::More) {
                0
            } else if matches!(e.dest, Destination::Folder(_)) {
                2
            } else {
                1
            };
            if last != Some(group) {
                breaks.push(count + i);
                last = Some(group)
            }
        }
        breaks
    }
    fn fill(
        &mut self,
        mut pins: Vec<Entry>,
        mut recent: Vec<Entry>,
        folders: Vec<Entry>,
        capacity: usize,
    ) {
        self.more.clear();
        let spare = capacity.saturating_sub(recent.len() + folders.len());
        self.visible = if pins.len() + folders.len() + recent.len() <= capacity {
            pins
        } else {
            let mut left = pins.split_off(spare.saturating_sub(1).min(pins.len()));
            let remaining = capacity.saturating_sub(pins.len() + 1);
            let keep = folders.len().min(remaining);
            let mut folders = folders;
            let lost = folders.split_off(keep);
            left.extend(lost);
            if recent.len() > remaining - keep {
                left.extend(recent.split_off(remaining - keep))
            }
            let mut more = Entry::new(Destination::More, "Autres");
            more.covers = left
                .iter()
                .filter(|e| e.pinned.is_some())
                .flat_map(|e| &e.covers)
                .take(3)
                .cloned()
                .collect();
            more.badge = left.len().to_string();
            self.more = left;
            pins.push(more);
            pins.extend(recent);
            pins.extend(folders);
            self.visible = pins;
            return;
        };
        self.visible.append(&mut recent);
        self.visible.extend(folders);
    }
}
impl Person {
    pub fn valid_parent(&self, title: &str, parent: &str) -> bool {
        let mut current = parent;
        let mut depth = 1;
        while !current.is_empty() {
            if depth >= 4 || current == title {
                return false;
            }
            let Some(s) = self.shelves.iter().find(|s| s.dock && s.title == current) else {
                return false;
            };
            current = &s.parent;
            depth += 1;
        }
        // Moving a folder moves its entire subtree.
        for s in &self.shelves {
            let mut from = &s.parent;
            for height in 1..=4 {
                if from.is_empty() {
                    break;
                }
                if from == title {
                    if depth + height > 4 {
                        return false;
                    }
                    break;
                }
                let Some(next) = self.shelves.iter().find(|sh| sh.title == *from) else {
                    break;
                };
                from = &next.parent;
            }
        }
        true
    }
    pub fn move_shelf(&mut self, n: usize, parent: String) -> bool {
        if !self
            .shelves
            .get(n)
            .is_some_and(|s| self.valid_parent(&s.title, &parent))
        {
            return false;
        }
        self.shelves[n].parent = parent;
        true
    }
    pub fn rename_shelf(&mut self, n: usize, title: &str) -> bool {
        let title = title.trim();
        if title.is_empty()
            || title.chars().count() > 60
            || title.contains("://")
            || self.shelves.iter().any(|s| s.title == title)
        {
            return false;
        }
        let Some(s) = self.shelves.get_mut(n) else {
            return false;
        };
        let old = std::mem::replace(&mut s.title, title.to_string());
        for sub in &mut self.shelves {
            if sub.parent == old {
                sub.parent = title.into();
            }
        }
        true
    }
}
impl Dock {
    fn title_entry(&self, id: &str, resume: bool) -> Option<Entry> {
        let parent = id.split_once(":episode:").map_or(id, |(s, _)| s);
        let i = *self.desk.by_id.get(parent)?;
        let it = self.catalog.items.get(i)?;
        if !self.desk.person.permits(it) {
            return None;
        }
        let dest = if resume {
            Destination::Resume(i, id.into())
        } else if parent != id {
            Destination::Episode(i, id.into())
        } else {
            Destination::Title(i)
        };
        let mut e = Entry::new(dest, self.desk.person.caption(it));
        e.covers.push(Cover {
            logo: it.logo.clone(),
            item: i,
            icon: match it.kind {
                Kind::Live => 1,
                Kind::Series | Kind::Episode => 3,
                _ => 2,
            },
        });
        if parent != id {
            e.badge = self
                .desk
                .person
                .episode_labels
                .get(id)
                .cloned()
                .unwrap_or_else(|| "Ép.".into());
        }
        if let Some(b) = self.lib.history.get(id).filter(|_| self.lib.resume(id) > 0) {
            e.progress = b.at as f32 / b.length.max(1) as f32;
        }
        Some(e)
    }
    fn folder_entry(&self, i: usize, s: &Shelf) -> Entry {
        let mut e = Entry::new(Destination::Folder(i), &s.title);
        let children = self
            .desk
            .person
            .shelves
            .iter()
            .filter(|sh| {
                sh.dock && sh.parent == s.title && sh.available(&self.desk.person.active_source)
            })
            .count();
        let items = s.items.iter().filter_map(|id| self.title_entry(id, false));
        let mut total = children;
        for it in items {
            if e.covers.len() < 3 {
                e.covers.extend(it.covers);
            }
            total += 1;
        }
        e.symbol = art::FOLDERS.iter().position(|f| s.symbol == f.0);
        if total > 0 {
            e.badge = total.to_string();
        }
        e
    }
    pub fn refresh_rail(&mut self) {
        let person = &self.desk.person;
        let pins = person
            .pinned
            .iter()
            .enumerate()
            .filter_map(|(index, id)| {
                let mut e = self.title_entry(id, false)?;
                e.pinned = Some(index);
                Some(e)
            })
            .collect();
        let folders = person
            .shelves
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                s.dock
                    && s.available(&person.active_source)
                    && (s.parent.is_empty()
                        || !person.shelves.iter().any(|a| a.dock && a.title == s.parent))
            })
            .map(|(i, s)| self.folder_entry(i, s))
            .collect();
        let mut recent = vec![];
        if !self.desk.home.recent_off {
            let mut ids: Vec<_> = self
                .lib
                .history
                .iter()
                .map(|(id, b)| (id, b.seen))
                .collect();
            ids.sort_by_key(|(_, t)| std::cmp::Reverse(*t));
            let mut resume = false;
            for (id, _) in ids {
                if person.pinned.contains(id) && self.lib.resume(id) == 0 {
                    continue;
                }
                let live_resume = !resume && self.lib.resume(id) > 0;
                if let Some(e) = self.title_entry(id, live_resume) {
                    if live_resume {
                        recent.insert(0, e);
                        resume = true
                    } else if recent.len() < 3 + resume as usize {
                        recent.push(e);
                    }
                    if recent.len() == 4 {
                        break;
                    }
                }
            }
        }
        self.desk.rail.fill(pins, recent, folders, 6);
    }
    fn open_entry(&mut self, ctx: &Context, d: Destination) {
        match d {
            Destination::Folder(_) | Destination::More => {
                self.desk.rail.enter(d);
                return;
            }
            Destination::Up => {
                self.desk.rail.up();
                return;
            }
            Destination::Page => {
                if let Some(page) = self.desk.rail.pages.last_mut() {
                    *page += 1;
                }
                self.desk.rail.cursor = 0;
                return;
            }
            _ => {}
        }
        let resume_action = matches!(d, Destination::Resume(_, _));
        self.desk.rail.close();
        match d {
            Destination::Title(i) => self.show_title(ctx, i),
            Destination::List(i) => self.open_shelf(i),
            Destination::Episode(i, id) | Destination::Resume(i, id)
                if id.contains(":episode:") =>
            {
                let resume = self.lib.resume(&id) > 0;
                self.select(ctx, i);
                self.series.target = Some((id, resume_action && resume));
            }
            Destination::Resume(i, id) => {
                if let Some(it) = self
                    .catalog
                    .items
                    .get(i)
                    .filter(|it| it.id == id && self.desk.person.permits(it))
                {
                    self.watch(ctx, it.clone(), self.lib.resume(&id));
                }
            }
            _ => {}
        }
    }
    pub fn quick_actions(&mut self, ctx: &Context) {
        if ctx.input(|i| i.pointer.any_released()) {
            self.desk.rail.drag = None;
        }
        let opening = self.desk.rail.chosen.is_some();
        if let Some(n) = self.desk.rail.chosen.take() {
            if let Some(e) = self.desk.rail.visible.get(n) {
                self.open_entry(ctx, e.dest.clone());
            }
        }
        if let Some(n) = self.desk.rail.manage.take() {
            if let Some(e) = self.desk.rail.visible.get(n) {
                match &e.dest {
                    Destination::Title(i) | Destination::Resume(i, _) => self.organise(*i),
                    Destination::Episode(i, id) => {
                        let id = id.clone();
                        self.select(ctx, *i);
                        self.series.target = Some((id, false));
                    }
                    Destination::Folder(_) => {
                        self.go(6);
                        self.desk.settings = 3;
                    }
                    _ => {}
                }
            }
        }
        let Some(parent) = self.desk.rail.path.last().cloned() else {
            return;
        };
        let mut rows = match parent {
            Destination::More => self.desk.rail.more.clone(),
            Destination::Folder(n) => {
                let Some(s) = self.desk.person.shelves.get(n) else {
                    self.desk.rail.close();
                    return;
                };
                let mut entries: Vec<_> = self
                    .desk
                    .person
                    .shelves
                    .iter()
                    .enumerate()
                    .filter(|(_, sh)| sh.dock && sh.parent == s.title)
                    .map(|(i, sh)| self.folder_entry(i, sh))
                    .collect();
                entries.extend(s.items.iter().filter_map(|id| self.title_entry(id, false)));
                entries.push(Entry::new(Destination::List(n), "Ouvrir la liste entière"));
                entries
            }
            _ => return,
        };
        let rail = &mut self.desk.rail;
        let page = rail.pages.last_mut().unwrap();
        let pages = rows.len().div_ceil(6).max(1);
        *page %= pages;
        let start = (*page * 6).min(rows.len());
        let mut entries: Vec<_> = rows.drain(start..).take(6).collect();
        if rail.path.len() > 1 {
            entries.insert(0, Entry::new(Destination::Up, "‹  Dossier précédent"))
        }
        if pages > 1 {
            entries.push(Entry::new(
                Destination::Page,
                &format!("Page suivante   {} / {pages}", *page + 1),
            ))
        }
        let screen = ctx.screen_rect();
        let edge = if self.desk.space == 0 {
            0
        } else {
            self.desk.home.edge
        };
        let anchor = rail.anchor.unwrap_or_else(|| {
            let at = match edge {
                1 => screen.center_top() + vec2(0., 60.),
                2 => screen.left_center() + vec2(60., 0.),
                3 => screen.right_center() - vec2(60., 0.),
                _ => screen.center_bottom() - vec2(0., 60.),
            };
            Rect::from_center_size(at, Vec2::splat(56.))
        });
        let fan = Fan::layout(screen, anchor, edge, entries.len());
        let k = fan.scale;
        let key = |key| !opening && ctx.input(|i| i.key_pressed(key));
        if key(Key::Escape) || key(Key::Backspace) || (!fan.horizontal() && key(Key::ArrowLeft)) {
            rail.up();
            return;
        }
        let activate =
            key(Key::Enter) || key(Key::Space) || (!fan.horizontal() && key(Key::ArrowRight));
        let (forward, backward) = fan.keys();
        let delta = key(forward) as isize - key(backward) as isize;
        if delta != 0 {
            self.desk.keys = true;
        } else if ctx.input(|i| i.pointer.delta() != Vec2::ZERO) {
            self.desk.keys = false;
        }
        rail.cursor =
            (rail.cursor as isize + delta).rem_euclid(entries.len().max(1) as isize) as usize;
        let mut action = None;
        let age = rail.opened.map_or(1., |t| t.elapsed().as_secs_f32());
        let id = egui::Id::new("dock-folder");
        let popup = egui::Modal::new(id)
            .area(
                egui::Modal::default_area(id).anchor(Align2::LEFT_TOP, fan.bounds.min - screen.min),
            )
            .backdrop_color(Color::TRANSPARENT)
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                ui.set_min_size(fan.bounds.size());
                if fan.horizontal() {
                    // A horizontal row crosses programme titles. Isolate the open
                    // folder from that text without changing the catalogue layout.
                    let p = ui.painter();
                    let radius = 23. * k;
                    if self.desk.home.disable_glass || self.desk.person.contrast {
                        p.rect_filled(fan.bounds, radius, Color::from_rgb(25, 27, 34));
                    } else {
                        liquid::Glass::plate(self.liquid.as_ref(), p, fan.bounds, radius);
                        p.rect_filled(fan.bounds, radius, Color::from_black_alpha(112));
                    }
                }
                for (j, e) in entries.iter().enumerate() {
                    let ratio = if self.desk.person.still {
                        1.
                    } else {
                        ((age - j as f32 * 0.025) * 6.).clamp(0., 1.)
                    };
                    if ratio < 1. {
                        ctx.request_repaint();
                    }
                    let row = fan.animated_row(j, ratio);
                    let response = ui
                        .interact(row, id.with(j), Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    let on = if self.desk.keys {
                        rail.cursor == j
                    } else {
                        response.hovered()
                    };
                    let p = ui.painter();
                    let mut job = egui::text::LayoutJob::simple(
                        e.title.clone(),
                        chrome::bold(17. * k),
                        Color::WHITE,
                        row.width() - if fan.horizontal() { 26. } else { 106. } * k,
                    );
                    job.wrap.max_rows = if fan.horizontal() { 2 } else { 1 };
                    if fan.horizontal() {
                        job.halign = egui::Align::Center;
                    }
                    let text = p.layout_job(job);
                    let (tile, label) = fan.content(row, text.size());
                    e.paint(&mut self.desk.art, p, tile, on, 0);
                    p.rect(
                        label,
                        15. * k,
                        Color::from_black_alpha(217),
                        Stroke::new(
                            if on { 2. } else { 1. },
                            if on {
                                MINT
                            } else {
                                Color::from_white_alpha(48)
                            },
                        ),
                        StrokeKind::Inside,
                    );
                    p.galley(
                        label.center() - text.rect.center().to_vec2(),
                        text,
                        Color::WHITE,
                    );
                    if response.clicked() || (j == rail.cursor && activate) {
                        action = Some(e.dest.clone())
                    }
                }
            });
        if popup.should_close() {
            rail.close()
        }
        if let Some(d) = action {
            self.open_entry(ctx, d)
        }
    }
}
// Keep the first shortcut next to its folder, opening into the window.
struct Fan {
    bounds: Rect,
    scale: f32,
    start: bool,
    edge: usize,
    pitch: f32,
    labels_above: bool,
}
impl Fan {
    fn layout(screen: Rect, anchor: Rect, edge: usize, count: usize) -> Self {
        let safe = screen.shrink(5.);
        let unit = chrome::unit(screen.size());
        let slots = count.max(1) as f32;
        // A side Dock opens perpendicularly into the window. Keep all covers
        // level with the folder, even when the captions must go above them.
        if matches!(edge, 2 | 3) {
            let start = edge == 2;
            let near = if start {
                anchor.right() + 12. * unit
            } else {
                anchor.left() - 12. * unit
            };
            let room = if start {
                safe.right() - near
            } else {
                near - safe.left()
            };
            let scale = unit
                .min(room / (84. * slots))
                .min(safe.height() / 132.)
                .max(0.01);
            let pitch = (room / slots).min(156. * scale).max(1.);
            let size = vec2(pitch * slots, 132. * scale);
            let x = if start { near } else { near - size.x };
            let labels_above = anchor.center().y + 96. * scale > safe.bottom();
            let y = anchor.center().y - if labels_above { 96. } else { 36. } * scale;
            let min = egui::pos2(x, y).max(safe.min).min(safe.max - size);
            return Self {
                bounds: Rect::from_min_size(min, size),
                scale,
                start,
                edge,
                pitch,
                labels_above,
            };
        }
        let bottom_up = edge != 1;
        let start = anchor.center().x < screen.center().x;
        let y = if bottom_up {
            anchor.top() - 8.
        } else {
            anchor.bottom() + 24.
        };
        let available = if bottom_up {
            y - safe.top()
        } else {
            safe.bottom() - y
        };
        let height = 68. * slots;
        let scale = unit
            .min(available.max(1.) / height)
            .min(safe.width() / 360.)
            .max(0.01);
        let size = vec2(360., height) * scale;
        let x = anchor.center().x
            - if start {
                29. * scale
            } else {
                size.x - 29. * scale
            };
        let top = if bottom_up { y - size.y } else { y };
        let min = egui::pos2(x, top).max(safe.min).min(safe.max - size);
        Self {
            bounds: Rect::from_min_size(min, size),
            scale,
            start,
            edge,
            pitch: 68. * scale,
            labels_above: false,
        }
    }
    fn horizontal(&self) -> bool {
        matches!(self.edge, 2 | 3)
    }
    fn keys(&self) -> (Key, Key) {
        match self.edge {
            1 => (Key::ArrowDown, Key::ArrowUp),
            2 => (Key::ArrowRight, Key::ArrowLeft),
            3 => (Key::ArrowLeft, Key::ArrowRight),
            _ => (Key::ArrowUp, Key::ArrowDown),
        }
    }
    fn animated_row(&self, n: usize, ratio: f32) -> Rect {
        let b = self.bounds;
        let step = self.pitch * n as f32 - (1. - ratio) * 32. * self.scale;
        let at = match self.edge {
            1 => b.left_top() + vec2(0., step),
            2 => b.left_top() + vec2(step, 0.),
            3 => b.right_top() - vec2(step + self.pitch, 0.),
            _ => b.left_bottom() - vec2(0., step + self.pitch),
        };
        let size = if self.horizontal() {
            vec2(self.pitch, b.height())
        } else {
            vec2(b.width(), self.pitch)
        };
        Rect::from_min_size(at, size)
    }
    fn content(&self, row: Rect, text: Vec2) -> (Rect, Rect) {
        let k = self.scale;
        if self.horizontal() {
            let direction = if self.labels_above { -1. } else { 1. };
            let cover = row.center() - vec2(0., direction * 30. * k);
            let center = cover + vec2(0., direction * (44. * k + text.y / 2.));
            (
                Rect::from_center_size(cover, Vec2::splat(62. * k)),
                Rect::from_center_size(center, text + vec2(20., 12.) * k),
            )
        } else {
            let (origin, sign) = if self.start {
                (row.left_center(), 1.)
            } else {
                (row.right_center(), -1.)
            };
            (
                Rect::from_center_size(origin + vec2(sign * 29. * k, 0.), Vec2::splat(54. * k)),
                Rect::from_center_size(
                    origin + vec2(sign * (84. * k + text.x / 2.), 0.),
                    vec2(text.x + 28. * k, 36. * k),
                ),
            )
        }
    }
}
#[test]
fn dock_fans_fit_every_edge_and_keep_the_first_shortcut_nearest_the_plate() {
    for size in [vec2(680., 400.), vec2(1024., 768.), vec2(1440., 900.)] {
        let screen = Rect::from_min_size(egui::Pos2::ZERO, size);
        for (edge, xy) in [
            vec2(size.x - 54., size.y - 64.),
            vec2(46., 52.),
            vec2(46., size.y - 124.),
            vec2(size.x - 46., size.y - 124.),
        ]
        .into_iter()
        .enumerate()
        {
            let tile = Rect::from_center_size(xy.to_pos2(), Vec2::splat(48.));
            let fan = Fan::layout(screen, tile, edge, 8);
            for j in 0..8 {
                let row = fan.animated_row(j, 1.);
                assert!(screen.contains_rect(row));
                assert!(!row.intersects(tile));
                if j == 0 {
                    continue;
                }
                let delta = row.center() - fan.animated_row(j - 1, 1.).center();
                let direction = [vec2(0., -1.), vec2(0., 1.), vec2(1., 0.), vec2(-1., 0.)][edge];
                assert!((delta - direction * fan.pitch).length() < 0.001);
                let movement = row.center() - fan.animated_row(j, 0.).center();
                assert!((movement - direction * 32. * fan.scale).length() < 0.001);
            }
        }
    }
}

#[test]
fn side_fans_keep_every_icon_on_the_folder_axis_and_captions_inside_their_hit_targets() {
    for size in [vec2(680., 400.), vec2(1024., 768.), vec2(1440., 900.)] {
        let screen = Rect::from_min_size(egui::pos2(11., 17.), size);
        for edge in [2, 3] {
            for y in [screen.top() + 42., screen.center().y, screen.bottom() - 42.] {
                let x = if edge == 2 {
                    screen.left() + 44.
                } else {
                    screen.right() - 44.
                };
                let anchor = Rect::from_center_size(egui::pos2(x, y), Vec2::splat(48.));
                for count in 1..=8 {
                    let fan = Fan::layout(screen, anchor, edge, count);
                    assert_eq!(
                        fan.keys(),
                        if edge == 2 {
                            (Key::ArrowRight, Key::ArrowLeft)
                        } else {
                            (Key::ArrowLeft, Key::ArrowRight)
                        }
                    );
                    for j in 0..count {
                        let row = fan.animated_row(j, 1.);
                        let (tile, label) =
                            fan.content(row, vec2(row.width() - 26. * fan.scale, 40. * fan.scale));
                        assert!((tile.center().y - y).abs() < 0.001);
                        assert!(row.contains_rect(tile) && row.contains_rect(label));
                        assert!(!tile.intersects(label));
                        assert!(if edge == 2 {
                            row.left() > anchor.right()
                        } else {
                            row.right() < anchor.left()
                        });
                        assert!(screen.contains_rect(row));
                    }
                }
            }
        }
    }
}
#[test]
fn side_fans_follow_physical_arrows_and_open_the_clicked_caption_or_cover() {
    use egui::{Event, PointerButton, RawInput};
    for (edge, inward, outward) in [
        (2, Key::ArrowRight, Key::ArrowLeft),
        (3, Key::ArrowLeft, Key::ArrowRight),
    ] {
        let ctx = Context::default();
        let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(1024., 768.));
        let anchor = Rect::from_center_size(
            egui::pos2(if edge == 2 { 42. } else { 982. }, 712.),
            Vec2::splat(44.),
        );
        let mut dock = Dock::default();
        dock.desk.space = 2;
        dock.desk.home.edge = edge;
        dock.desk.person.still = true;
        dock.desk.rail.anchor = Some(anchor);
        for n in 0..3 {
            let name = format!("Dossier {n}");
            dock.desk.person.shelves.push(Shelf {
                title: name.clone(),
                dock: true,
                ..Default::default()
            });
            dock.desk
                .rail
                .more
                .push(Entry::new(Destination::Folder(n), &name));
        }
        dock.desk.rail.enter(Destination::More);
        let draw = |dock: &mut Dock, events| {
            let input = RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| dock.quick_actions(ctx));
        };
        let press = |dock: &mut Dock, key| {
            for pressed in [true, false] {
                draw(
                    dock,
                    vec![Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers: Default::default(),
                    }],
                );
            }
        };
        draw(&mut dock, vec![]);
        press(&mut dock, inward);
        assert_eq!(dock.desk.rail.cursor, 1);
        press(&mut dock, outward);
        assert_eq!(dock.desk.rail.cursor, 0);
        press(&mut dock, inward);
        press(&mut dock, Key::Enter);
        assert_eq!(dock.desk.rail.path.last(), Some(&Destination::Folder(1)));
        press(&mut dock, Key::Escape);
        assert_eq!(dock.desk.rail.cursor, 1);
        let fan = Fan::layout(screen, anchor, edge, 3);
        for n in [2, 0] {
            draw(&mut dock, vec![]);
            let (cover, label) = fan.content(fan.animated_row(n, 1.), vec2(32., 12.));
            let pos = if n == 0 {
                cover.center()
            } else {
                label.center()
            };
            for pressed in [true, false] {
                draw(
                    &mut dock,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
            assert_eq!(dock.desk.rail.path.last(), Some(&Destination::Folder(n)));
            press(&mut dock, Key::Escape);
            assert_eq!(dock.desk.rail.path.last(), Some(&Destination::More));
        }
    }
}

impl desk::Desk {
    #[allow(clippy::too_many_arguments)]
    pub fn draw_extra(
        &mut self,
        ui: &mut Ui,
        n: usize,
        tile: Rect,
        theme: usize,
        p: &egui::Painter,
        label: egui::Pos2,
        text_size: f32,
        label_width: f32,
    ) {
        let Some(e) = self.rail.visible.get(n) else {
            return;
        };
        // Recompute on every layout pass. A zoom or window resize moves
        // the folder even while its fan is still open.
        if self.rail.chosen == Some(n) || self.rail.path.first() == Some(&e.dest) {
            self.rail.anchor = Some(tile);
        }
        let idx = self.home.order.len() + n;
        let r = tile.expand(tile.width() * 0.13);
        let response = ui
            .interact(r, ui.id().with(("rail", idx)), Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let focused = self.keys && self.bar && self.focus == idx;
        if response.clicked() {
            self.rail.chosen = Some(n)
        }
        if response.secondary_clicked() {
            self.rail.manage = Some(n)
        }
        if response.hovered() && !self.keys {
            self.focus = idx;
            self.bar = true;
        }
        if let Some(pin) = e.pinned.filter(|&pin| pin < self.person.pinned.len()) {
            if response.drag_started() {
                self.rail.drag = Some(pin)
            }
            if ui.input(|k| {
                k.pointer.any_released() && k.pointer.hover_pos().is_some_and(|pos| r.contains(pos))
            }) {
                if let Some(from) = self
                    .rail
                    .drag
                    .take()
                    .filter(|&i| i < self.person.pinned.len())
                {
                    self.person.pinned.swap(from, pin);
                    self.changed = true;
                }
            }
        }
        let tile = if focused {
            let dest = if matches!(e.dest, Destination::Folder(_) | Destination::More) {
                5
            } else {
                e.covers.first().map_or(2, |c| c.icon)
            };
            chrome::dock_focus(
                p,
                tile,
                self.home.focus,
                if self.space == 0 { 0 } else { self.home.edge },
                chrome::color(dest),
                tile.width() * 0.28125,
            )
        } else {
            tile
        };
        e.paint(&mut self.art, p, tile, false, theme);
        type_line::Line {
            size: text_size,
            weight: 0.3,
            tracking: 0.,
        }
        .paint(
            p,
            label,
            egui::Align2::CENTER_CENTER,
            &e.title,
            Color::from_white_alpha(224),
            label_width,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn four_levels_allowed_cycles_and_fifth_rejected() {
        let mut d = desk::Desk::default();
        for (name, parent) in [("A", ""), ("B", "A"), ("C", "B"), ("D", "C"), ("E", "")] {
            d.new_shelf(name, true, "", parent.into()).unwrap();
        }
        assert!(d.new_shelf("too deep", true, "", "D".into()).is_err());
        assert!(!d.person.move_shelf(0, "B".into()));
        assert!(!d.person.move_shelf(0, "E".into()));
        assert!(d.person.move_shelf(1, "E".into()));
        assert!(d.person.rename_shelf(4, "new parent"));
        assert_eq!(d.person.shelves[1].parent, "new parent");
        assert!(!d.person.rename_shelf(3, "B"));
    }
    #[test]
    fn dock_breaks_follow_visible_groups() {
        let mut rail = Rail::default();
        assert_eq!(rail.breaks(6), Vec::<usize>::new());
        let mut pins = Vec::new();
        for n in 0..5 {
            let mut entry = Entry::new(Destination::Title(n), "TV");
            entry.pinned = Some(n);
            entry.covers.push(Cover {
                logo: n.to_string(),
                item: n,
                icon: 2,
            });
            pins.push(entry);
        }
        let history = vec![
            Entry::new(Destination::Resume(0, "id".into()), "Film"),
            Entry::new(Destination::Title(7), "TV"),
        ];
        let folder = Entry::new(Destination::Folder(0), "Favoris");
        rail.fill(pins, history, vec![folder], 6);
        assert_eq!(rail.breaks(6), [6, 9, 11]);
        assert_eq!(rail.visible[2].badge, "3");
        assert_eq!(
            rail.visible[2]
                .covers
                .iter()
                .map(|c| c.logo.as_str())
                .collect::<Vec<_>>(),
            ["2", "3", "4"]
        );
    }
    #[test]
    fn stack_covers_and_count_use_only_permitted_items() {
        let mut d = Dock::default();
        for n in 0..6 {
            d.catalog.items.push(Item {
                id: n.to_string(),
                logo: format!("cover{n}"),
                ..Default::default()
            });
        }
        d.desk.index(&d.catalog);
        d.desk.person.child = true;
        d.desk
            .person
            .allowed
            .extend(["1", "2", "4", "5"].map(str::to_string));
        let shelf = Shelf {
            items: (0..6).map(|i| i.to_string()).collect(),
            ..Default::default()
        };
        let e = d.folder_entry(0, &shelf);
        assert_eq!(e.badge, "4");
        assert_eq!(
            e.covers.iter().map(|c| c.item).collect::<Vec<_>>(),
            [1, 2, 4]
        );
        let empty = d.folder_entry(0, &Shelf::default());
        assert!(empty.covers.is_empty() && empty.badge.is_empty());
    }
    #[test]
    fn overflow_and_profile_limits() {
        let mut d = Dock::default();
        for n in 0..12 {
            let id = format!("title-{n}");
            d.desk.person.pinned.push(id.clone());
            d.catalog.items.push(Item {
                id,
                ..Default::default()
            });
        }
        d.desk.index(&d.catalog);
        d.refresh_rail();
        assert_eq!(d.desk.rail.visible.len(), 6);
        assert_eq!(d.desk.rail.more.len(), 7);
        d.desk.person.child = true;
        d.desk.person.allowed.insert("title-3".into());
        d.refresh_rail();
        assert_eq!(d.desk.rail.visible.len(), 1);
        assert!(d.desk.rail.more.is_empty());
        assert!(d.title_entry("title-4:episode:3", false).is_none());
        assert!(d.title_entry("title-3:episode:3", false).is_some());
    }
}
