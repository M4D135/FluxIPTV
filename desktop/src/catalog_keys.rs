//! Focus in the catalogue is independent of the selected title. A trip to the
//! toolbar, the programme guide or the Dock must not move that title.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Back,
    Home,
    Fold,
    Search,
    Axis,
    Reload,
    Guide,
    Languages,
}

impl Dock {
    pub fn toggle_axis(&mut self) {
        let d = &mut self.desk;
        d.home.horizontal = !d.home.horizontal;
        d.home.grid = true;
        d.jump = true;
        d.changed = true;
    }

    pub fn reload_catalogue(&mut self, ctx: &Context) {
        if self.import.is_some() || self.desk.store.is_some() || self.desk.person.child {
            return;
        }
        if let Some(src) = self.source.clone() {
            if matches!(&src, Source::Playlist(p) if p == "demo") {
                self.demo(ctx)
            } else {
                self.desk.remember = self.desk.home.sources.iter().any(|s| s.id == src.id());
                self.begin(ctx, src)
            }
        }
    }

    pub fn target(&mut self, target: Target) {
        self.desk.zone = 3;
        self.desk.bar = false;
        self.desk.search_focus = false;
        self.desk.target = Some(target);
    }

    pub fn catalogue_dock(&mut self, ctx: &Context) {
        if self.desk.home.hide_bar {
            self.target(Target::Back);
        } else {
            self.desk.focus = self
                .desk
                .home
                .order
                .iter()
                .position(|&s| s == self.desk.space)
                .unwrap_or_default();
            self.set_zone(ctx, 1);
        }
    }

    /// The top row is navigable without giving a text editor the arrow keys.
    /// Activate Search to start editing, or Down to return to the same tile.
    pub fn catalogue_key(&mut self, ctx: &Context, x: isize, y: isize, activate: bool) -> bool {
        use Target::*;
        let d = &self.desk;
        if !matches!(d.space, 1..=3) || (!activate && x == 0 && y == 0) {
            return false;
        }
        let live = d.space == 1;
        let languages = live || d.totals.len() > 1 || !d.locale.is_empty();
        if let Some(key) = d.target {
            if activate {
                match key {
                    Back => self.back(),
                    Home => self.go(0),
                    Fold => {
                        self.desk.folded = !self.desk.folded;
                        self.set_zone(ctx, 0);
                    }
                    Search => {
                        self.desk.target = None;
                        self.desk.search_focus = true;
                    }
                    Axis => self.toggle_axis(),
                    Reload => self.reload_catalogue(ctx),
                    Guide => self.go(7),
                    Languages => {
                        self.set_zone(ctx, 2);
                        chrome::open_locales(ctx);
                    }
                }
            } else if key == Guide || key == Languages {
                if x < 0 || (y < 0 && (key == Guide || !live)) {
                    self.target(Back);
                } else if y < 0 {
                    self.target(Guide);
                } else if y > 0 && key == Guide {
                    self.target(Languages);
                } else {
                    self.set_zone(ctx, 2);
                }
            } else if y < 0 {
                self.catalogue_dock(ctx);
            } else if y > 0 {
                if matches!(key, Back | Home | Fold) && !d.folded {
                    if live {
                        self.target(Guide);
                    } else if languages {
                        self.target(Languages);
                    } else {
                        self.set_zone(ctx, 2);
                    }
                } else {
                    self.set_zone(ctx, 0);
                }
            } else {
                let mut row = vec![Back, Home, Fold, Search, Axis];
                if !d.person.child && self.import.is_none() && d.store.is_none() {
                    row.push(Reload);
                }
                let i = row.iter().position(|&v| v == key).unwrap_or(0);
                self.target(row[(i as isize + x).rem_euclid(row.len() as isize) as usize]);
            }
            return true;
        }
        if d.bar {
            if y > 0 {
                self.target(Search);
            } else if y < 0 {
                self.set_zone(ctx, 0);
            } else {
                return false;
            }
        } else if d.zone == 2 && d.category == 0 && (x < 0 || y < 0) {
            if live && x < 0 {
                self.target(Guide);
            } else if languages {
                self.target(Languages);
            } else {
                self.target(Back);
            }
        } else if d.zone == 0 {
            let span = d.columns.max(1);
            let across = d.home.horizontal && (!live || d.home.grid);
            let (col, row) = if across {
                (d.cursor / span, d.cursor % span)
            } else {
                (d.cursor % span, d.cursor / span)
            };
            if y < 0 && row == 0 {
                self.target(Axis);
            } else if x < 0 && col == 0 {
                if d.folded {
                    self.target(Fold);
                } else {
                    self.desk.category = 0;
                    self.set_zone(ctx, 2);
                }
            } else if y > 0
                && (if across {
                    row + 1 == span || d.cursor + 1 >= self.results.len()
                } else {
                    d.cursor + span >= self.results.len()
                })
            {
                self.catalogue_dock(ctx);
            } else {
                return false;
            }
        } else {
            return false;
        }
        true
    }
}

impl Dock {
    pub fn zone_map(&self, ctx: &Context) {
        use egui::{Align2, Rect, Stroke, StrokeKind};
        let screen = ctx.screen_rect();
        let k = chrome::unit(screen.size());
        let p = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("catalogue-zones"),
        ));
        p.rect_filled(screen, 0, Color::from_black_alpha(110));
        let bounds = self
            .desk
            .catalog_bounds
            .unwrap_or(screen)
            .shrink2(egui::vec2(34., 24.) * k);
        let boundary =
            (bounds.left() + if self.desk.folded { 74. } else { 328. } * k).min(bounds.center().x);
        let top = bounds.top() + 76. * k;
        let zones = [
            Rect::from_min_max(egui::pos2(boundary, top), bounds.max),
            self.desk.dock_rect.unwrap_or(Rect::NOTHING),
            Rect::from_min_max(
                egui::pos2(bounds.left(), top),
                egui::pos2(boundary, bounds.bottom()),
            ),
            Rect::from_min_max(bounds.min, egui::pos2(bounds.right(), top)),
        ];
        for (i, r) in zones
            .into_iter()
            .enumerate()
            .filter(|(_, r)| r.is_positive())
        {
            let tint = if i == self.desk.zone {
                chrome::selection(self.desk.home.selection)
            } else {
                Color::from_white_alpha(96)
            };
            p.rect_stroke(
                r.shrink(5. * k),
                28. * k,
                Stroke::new(2. * k, tint),
                StrokeKind::Inside,
            );
        }
        let cursor = screen.center();
        p.rect_filled(
            Rect::from_center_size(cursor, egui::vec2(278., 54.) * k),
            26. * k,
            Color::from_black_alpha(180),
        );
        p.text(
            cursor,
            Align2::CENTER_CENTER,
            self.desk.t("‹ Retour · Accueil"),
            chrome::bold(21. * k),
            Color::from_rgb(105, 231, 236),
        );
    }
}
