//! Open a folder in place. Keep the underlying dock alive so Back returns
//! to the same tile, including when a folder was reached via More.
use super::*;
use dock_fan::{Entry, Fan, FIRST, SLOTS};

pub struct OpenFan {
    pub geometry: Fan,
    pub rows: Vec<Entry>,
    anchor: isize,
    path: Vec<Option<usize>>,
    overlay: Obj,
    underlying: Vec<(isize, Obj)>,
    pub art: artwork::Artwork,
}

impl Tv {
    fn fan_entries(&self, folder: Option<usize>, nested: bool) -> Vec<Entry> {
        let mut rows = Vec::with_capacity(SLOTS);
        if nested {
            rows.push(Entry::Parent);
        }
        let mut folders = self
            .library
            .lists
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                if folder.is_some() {
                    l.parent == folder
                } else {
                    l.pinned
                }
            })
            .map(|(i, _)| Entry::Folder(i));
        rows.extend(folders.by_ref().take(SLOTS - 1 - rows.len()));
        // Apply the same profile restrictions as the catalogue before a
        // title (or even its cover) may appear in an open folder.
        if let Some(i) = folder {
            rows.extend(
                self.library.lists[i]
                    .ids
                    .iter()
                    .filter_map(|key| self.index.lookup.get(key).copied())
                    .filter(|&id| {
                        self.library
                            .permits(&self.source_id, &self.catalog.items[id])
                    })
                    .take(SLOTS - 1 - rows.len())
                    .map(Entry::Title),
            );
        } else {
            let shown = self
                .layout
                .dock
                .iter()
                .filter(|(tag, ..)| (500..=509).contains(tag))
                .count();
            rows.extend(
                self.desk
                    .quick
                    .iter()
                    .skip(shown)
                    .copied()
                    .take(SLOTS - 1 - rows.len())
                    .map(Entry::Title),
            );
        }
        rows.push(Entry::All);
        rows
    }

    pub fn open_fan(&mut self, tag: isize, folder: Option<usize>) {
        let Some(plate) = self.layout.plate else {
            return;
        };
        let Some(&(_, button, icon, _)) = self.layout.dock.iter().find(|row| row.0 == tag) else {
            return;
        };
        let edge = if self.desk.screen == Panel::Home {
            0
        } else {
            self.library.settings.edge % 5
        };
        if edge == 4 {
            return;
        }
        // Convert after magnification, including the raised focus style.
        let center = send!(button,"convertPoint:toView:",Point=>send!(icon,"center";Point),Obj=>self.canvas;Point);
        let geometry = Fan {
            edge,
            anchor: if edge >= 2 { center.y } else { center.x },
            boundary: match edge {
                1 => plate.y + plate.h,
                2 => plate.x + plate.w,
                3 => plate.x,
                _ => plate.y,
            },
        };
        let overlay = view(self.canvas, "UIView", rect(0., 0., 1920., 1080.));
        paint(overlay, 0, 0.43, 0.);
        v!(overlay,"setAccessibilityViewIsModal:",bool=>true);
        v!(overlay,"setAccessibilityIdentifier:",Obj=>string("dock-fan"));
        v!(o!(overlay,"layer"),"setZPosition:",f64=>16.);
        if !self.cursor_view.is_null() {
            v!(o!(self.cursor_view,"layer"),"setZPosition:",f64=>17.);
        }
        self.preview = None;
        self.preview_target = None;
        // The menu recognizer is normally disabled on the Home screen.
        v!(self.menu,"setEnabled:",bool=>true);
        let mut art = artwork::Artwork::default();
        art.hide_posters = !self.library.settings.artwork;
        self.layout.fan = Some(OpenFan {
            geometry,
            anchor: tag,
            overlay,
            art,
            path: vec![folder],
            rows: vec![],
            underlying: std::mem::take(&mut self.buttons),
        });
        self.render_fan(None);
    }

    fn render_fan(&mut self, restore: Option<Entry>) {
        let mut fan = self.layout.fan.take().unwrap();
        let folder = *fan.path.last().unwrap();
        let nested = fan.path.len() > 1;
        fan.rows = self.fan_entries(folder, nested);
        fan.art.reset();
        FOCUS.with(|f| f.set(NIL));
        self.focus = NIL;
        for (_, view) in self.buttons.drain(..) {
            v!(view, "removeFromSuperview");
        }
        let host = std::mem::replace(&mut self.canvas, fan.overlay);
        let g = fan.geometry;
        for (i, &entry) in fan.rows.iter().enumerate() {
            let (name, symbol_name) = match entry {
                Entry::Parent => ("Dossier parent".to_owned(), "arrow.uturn.backward"),
                Entry::Folder(index) => {
                    let list = &self.library.lists[index];
                    let icons = presentation::FOLDER_ICONS;
                    (list.name.clone(), icons[list.icon % icons.len()])
                }
                Entry::Title(id) => (self.catalog.items[id].title.clone(), ""),
                Entry::All => (
                    if folder.is_some() {
                        "Ouvrir la liste"
                    } else {
                        "Tout afficher"
                    }
                    .into(),
                    "square.grid.2x2.fill",
                ),
            };
            let cell = g.cell(i);
            let button = self.hit(
                rect(cell.x, cell.y, cell.w, cell.h),
                FIRST + i as isize,
                &name,
            );
            let side = cell.side;
            let surface = rect(cell.icon_x, cell.icon_y, side, side);
            if let Entry::Title(id) = entry {
                let item = &self.catalog.items[id];
                let width = if item.kind == Kind::Live {
                    side
                } else {
                    side / 1.5
                };
                let r = rect(surface.x + (side - width) / 2., surface.y, width, side);
                desktop::tile(button, item, r, &mut fan.art);
            } else {
                let tile = chrome(button, surface, 0x19526d, 0.92, side * 0.23, !is_hd());
                stroke(tile, INK, 0.36, 1.3);
                image(
                    tile,
                    rect(side * 0.21, side * 0.21, side * 0.58, side * 0.58),
                    symbol(symbol_name, INK),
                    true,
                );
            }
            let caption = rect(cell.caption_x, cell.caption_y, cell.caption_w, 62.);
            let plate = glass(button, caption, 0x10121a, 0.88, 19., false);
            stroke(plate, INK, 0.20, 1.);
            center(literal_lines(
                plate,
                rect(7., 2., caption.w - 14., 58.),
                &name,
                21.,
                0.35,
                INK,
                2,
            ));
            if !unsafe { UIAccessibilityIsReduceMotionEnabled() } {
                // A side fan unfolds strictly along X, with no vertical lift.
                let (axis, end) = if g.horizontal() {
                    ("position.x", cell.x + cell.w / 2.)
                } else {
                    ("position.y", cell.y + cell.h / 2.)
                };
                let motion =
                    o!(class("CABasicAnimation"),"animationWithKeyPath:",Obj=>string(axis));
                v!(motion,"setFromValue:",Obj=>o!(class("NSNumber"),"numberWithDouble:",f64=>end-g.direction()*(34.+i as f64*9.)));
                v!(motion,"setToValue:",Obj=>o!(class("NSNumber"),"numberWithDouble:",f64=>end));
                v!(motion,"setDuration:",f64=>0.17+i as f64*0.018);
                v!(o!(button,"layer"),"addAnimation:forKey:",Obj=>motion,Obj=>string("dock-fan"));
            }
        }
        self.canvas = host;
        let focus = restore
            .and_then(|row| fan.rows.iter().position(|&e| e == row))
            .unwrap_or(usize::from(nested));
        self.layout.fan = Some(fan);
        self.focus_tag(FIRST + focus as isize);
    }

    pub fn highlight_fan(&self) {
        for &(_, v) in &self.buttons {
            let selected = v == self.focus;
            let layer = o!(v, "layer");
            v!(layer,"setCornerRadius:",f64=>19.);
            stroke(v, desktop::TEAL, 1., if selected { 4. } else { 0. });
            scale(v, if selected { 1.07 } else { 1. });
        }
    }

    fn close_fan(&mut self) {
        let Some(fan) = self.layout.fan.take() else {
            return;
        };
        FOCUS.with(|f| f.set(NIL));
        self.buttons = fan.underlying;
        v!(fan.overlay, "removeFromSuperview");
        v!(self.menu,"setEnabled:",bool=>self.desk.screen!=Panel::Home);
        self.focus_tag(fan.anchor);
    }

    pub fn back_fan(&mut self) {
        if let Some(fan) = self.layout.fan.as_mut() {
            if fan.path.len() > 1 {
                let folder = fan.path.pop().flatten().map(Entry::Folder);
                return self.render_fan(folder);
            }
        }
        self.close_fan()
    }

    pub fn select_fan(&mut self, tag: isize) {
        let Some(fan) = self.layout.fan.as_mut() else {
            return;
        };
        let Some(&entry) = fan.rows.get((tag - FIRST) as usize) else {
            return;
        };
        match entry {
            Entry::Parent => self.back_fan(),
            Entry::Folder(idx) => {
                fan.path.push(Some(idx));
                self.render_fan(None)
            }
            Entry::Title(id) => {
                self.close_fan();
                self.open_shortcut(id)
            }
            Entry::All => {
                let folder = *fan.path.last().unwrap();
                self.close_fan();
                if let Some(idx) = folder {
                    self.open_list(idx)
                } else {
                    self.go(Panel::Shortcuts, 100)
                }
            }
        }
    }
}
