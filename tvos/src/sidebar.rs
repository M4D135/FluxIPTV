//! Native focus targets in the catalogue column. The name becomes the pin
//! button while organising. Arrow buttons follow the moved item across pages.
use super::*;
use desktop::{GOLD, TEAL};

const ROW: isize = 400;
const UP: isize = 420;
const DOWN: isize = 440;
const ORGANIZE: isize = 476;
const RESET: isize = 477;
const PREV: isize = 478;
const NEXT: isize = 479;

impl Tv {
    fn order_key(&self) -> String {
        format!("{}-{}", self.source_id, self.desk.tab)
    }
    fn sidebar_len(&self) -> usize {
        if self.desk.tab >= 4 {
            self.library.lists.len()
        } else {
            self.desk.group_keys.len()
        }
    }
    fn target(&self, at: usize, step: isize) -> Option<usize> {
        if self.desk.tab >= 4 {
            return self.library.list_neighbor(at, step);
        }
        let d = &self.desk;
        let to = at.checked_add_signed(step)?;
        let a = *d.group_keys.get(at)?;
        let b = *d.group_keys.get(to)?;
        if let Some(order) = self.library.group_order.get(&self.order_key()) {
            if order.pinned(&d.groups[a].0) != order.pinned(&d.groups[b].0) {
                return None;
            }
        }
        Some(to)
    }
    pub fn finish_organizing(&mut self) {
        self.desk.organizing = false;
        if !self.desk.group_query.is_empty() {
            self.desk.group_query.clear();
            self.refresh_groups();
            self.desk.sidebar_start = 0;
        }
        self.draw(ORGANIZE)
    }
    fn edit_group(&mut self, at: usize, step: isize) -> Option<usize> {
        let key = self.order_key();
        let d = &mut self.desk;
        let a = *d.group_keys.get(at)?;
        let name = d.groups[a].0.clone();
        let order = self.library.group_order.entry(key).or_default();
        if step == 0 {
            order.pin(&name);
            // Rebuild the base alphabetical order when a star is removed.
            d.groups.sort_unstable_by(|a, b| a.0.cmp(&b.0));
            order.arrange(&mut d.groups, |row| &row.0);
        } else {
            let b = *d.group_keys.get(at.checked_add_signed(step)?)?;
            if !order.swap(&d.groups, a, b, |row| &row.0) {
                return None;
            }
            d.groups.swap(a, b);
        }
        self.refresh_groups();
        self.desk
            .group_keys
            .iter()
            .position(|&i| self.desk.groups[i].0 == name)
    }
    fn edit_list(&mut self, at: usize, step: isize) -> Option<usize> {
        if step == 0 {
            let list = self.library.lists.get_mut(at)?;
            list.pinned = !list.pinned;
            return Some(at);
        }
        let to = self.library.reorder_list(at, step)?;
        let d = &mut self.desk;
        remap_list(&mut d.list, at, to);
        remap_list(&mut d.folder, at, to);
        for position in d.nav.positions.values_mut() {
            remap_list(&mut position.list, at, to);
        }
        Some(to)
    }
    pub fn sidebar_action(&mut self, tag: isize) {
        if self.control(tag).is_null() {
            return;
        }
        if tag == ORGANIZE && self.desk.screen == Panel::Groups {
            self.desk.group_query = self.text(0).trim().to_owned();
            self.refresh_groups();
            self.desk.stack.pop();
            self.desk.screen = Panel::Browse;
            self.desk.sidebar_start = 0;
            self.desk.organizing = true;
            return self.draw(if self.sidebar_len() == 0 {
                ORGANIZE
            } else {
                ROW
            });
        }
        if self.desk.screen != Panel::Browse {
            return;
        }
        let lists = self.desk.tab >= 4;
        let fit = self.desk.sidebar_fit;
        match tag {
            ORGANIZE => {
                if self.desk.organizing {
                    return self.finish_organizing();
                }
                self.desk.organizing = true;
                self.draw(if self.sidebar_len() == 0 {
                    ORGANIZE
                } else {
                    ROW
                });
            }
            RESET if !lists && self.desk.organizing => {
                let key = self.order_key();
                self.library.group_order.remove(&key);
                self.desk.groups.sort_unstable_by(|a, b| a.0.cmp(&b.0));
                self.refresh_groups();
                self.desk.sidebar_start = 0;
                self.persist();
                self.draw(ORGANIZE);
            }
            PREV | NEXT => {
                if tag == PREV {
                    self.desk.sidebar_start = self.desk.sidebar_start.saturating_sub(fit);
                } else {
                    self.desk.sidebar_start += fit;
                }
                self.draw(ROW)
            }
            ROW..=459 => {
                let at = self.desk.sidebar_start + ((tag - ROW) % 20) as usize;
                if !self.desk.organizing {
                    if lists {
                        return self.open_list(at);
                    }
                    let name = &self.desk.groups[self.desk.group_keys[at]].0;
                    self.desk.group =
                        (self.desk.group.as_ref() != Some(name)).then(|| name.clone());
                    return self.open_results(true, 100);
                }
                let step = match tag {
                    DOWN.. => 1,
                    UP.. => -1,
                    _ => 0,
                };
                let Some(to) = (if lists {
                    self.edit_list(at, step)
                } else {
                    self.edit_group(at, step)
                }) else {
                    return;
                };
                self.desk.sidebar_start = to / fit * fit;
                let base = if step != 0 && self.target(to, step).is_some() {
                    if step == 1 {
                        DOWN
                    } else {
                        UP
                    }
                } else {
                    ROW
                };
                self.persist();
                self.draw(base + (to % fit) as isize);
            }
            _ => {}
        }
    }
    pub fn sidebar_rows(&mut self, x: f64, mut y: f64, bottom: f64) {
        let lists = self.desk.tab >= 4;
        let editing = self.desk.organizing;
        let section = label(
            self.canvas,
            rect(x + 10., y, 162., 42.),
            if lists { "MES LISTES" } else { "CATÉGORIES" },
            16.,
            0.36,
            GOLD,
        );
        typography(section, 1.2, 0.);
        let title = if editing { "Terminé" } else { "Organiser" };
        let b = self.hit(rect(x + 177., y, 127., 42.), ORGANIZE, title);
        panel(b, rect(0., 0., 127., 42.), TEAL, 0.14, 12.);
        center(lines(b, rect(4., 0., 119., 42.), title, 18., 0.4, INK, 1));
        y += 49.;
        let key = self.order_key();
        if editing && !lists {
            let enabled = self
                .library
                .group_order
                .get(&key)
                .is_some_and(|o| o.custom());
            let title = "Rétablir l’ordre initial";
            let area = rect(x, y, 304., 43.);
            let b = if enabled {
                self.hit(area, RESET, title)
            } else {
                view(self.canvas, "UIView", area)
            };
            panel(b, rect(0., 0., 304., 43.), INK, 0.12, 12.);
            center(lines(b, rect(6., 0., 292., 43.), title, 18., 0.24, INK, 1));
            if !enabled {
                v!(b,"setAlpha:",f64=>0.43);
            }
            y += 51.;
        }
        let total = self.sidebar_len();
        let capacity = ((bottom - y - 6.) / 54.).floor() as usize;
        let fit = capacity
            .saturating_sub(usize::from(total > capacity))
            .clamp(1, 20);
        let start = self.desk.sidebar_start.min(total.saturating_sub(1)) / fit * fit;
        self.desk.sidebar_start = start;
        self.desk.sidebar_fit = fit;
        for at in start..total.min(start + fit) {
            let n = (at - start) as isize;
            let (name, count, chosen, pin) = if lists {
                let list = &self.library.lists[at];
                (
                    list.name.clone(),
                    None,
                    self.desk.list == Some(at),
                    list.pinned,
                )
            } else {
                let (name, count) = &self.desk.groups[self.desk.group_keys[at]];
                let pin = self
                    .library
                    .group_order
                    .get(&key)
                    .is_some_and(|o| o.pinned(name));
                (
                    name.clone(),
                    Some(*count),
                    self.desk.group.as_ref() == Some(name),
                    pin,
                )
            };
            let w = if editing { 204. } else { 304. };
            let b = self.hit(rect(x, y, w, 48.), ROW + n, &name);
            let tint = if chosen { TEAL } else { INK };
            if chosen {
                panel(b, rect(0., 0., w, 48.), TEAL, 0.22, 12.);
            }
            let icon = match (lists, pin) {
                (true, true) => "pin.fill",
                (false, true) => "star.fill",
                (true, false) if editing => "pin",
                (false, false) if editing => "star",
                _ => "folder",
            };
            image(
                b,
                rect(11., 13., 22., 22.),
                symbol(icon, if pin { GOLD } else { tint }),
                true,
            );
            let show_count = !editing && count.is_some();
            literal_lines(
                b,
                rect(41., 0., w - if show_count { 102. } else { 48. }, 48.),
                &name,
                20.,
                0.2,
                tint,
                1,
            );
            if editing {
                let action = match (lists, pin) {
                    (true, true) => "Retirer du Dock",
                    (true, false) => "Épingler au dock",
                    (false, true) => "Désépingler",
                    (false, false) => "Épingler en haut",
                };
                let text = format!("{} · {name}", language::text(action));
                v!(b,"setAccessibilityLabel:",Obj=>string(&text));
                for (offset, base, step, icon, title) in [
                    (210., UP, -1, "arrow.up", "Monter"),
                    (260., DOWN, 1, "arrow.down", "Descendre"),
                ] {
                    let area = rect(x + offset, y + 2., 44., 44.);
                    if self.target(at, step).is_some() {
                        let arrow = self.glyph(area, base + n, title, icon);
                        v!(arrow,"setAccessibilityValue:",Obj=>string(&name));
                    } else {
                        let arrow = image(
                            self.canvas,
                            rect(area.x + 11., area.y + 11., 22., 22.),
                            symbol(icon, INK),
                            true,
                        );
                        v!(arrow,"setAlpha:",f64=>0.26);
                    }
                }
            } else if let Some(count) = count {
                let l = lines(
                    b,
                    rect(w - 61., 0., 51., 48.),
                    &count.to_string(),
                    16.,
                    0.12,
                    MUTE,
                    1,
                );
                v!(l,"setTextAlignment:",isize=>2);
            }
            y += 54.;
        }
        if total > fit {
            if start > 0 {
                self.glyph(rect(x, y, 44., 44.), PREV, "Précédent", "chevron.left");
            }
            if start + fit < total {
                self.glyph(
                    rect(x + 260., y, 44., 44.),
                    NEXT,
                    "Suivant",
                    "chevron.right",
                );
            }
            let page = format!("{} / {}", start / fit + 1, total.div_ceil(fit));
            center(lines(
                self.canvas,
                rect(x + 49., y, 206., 44.),
                &page,
                18.,
                0.2,
                MUTE,
                1,
            ));
        }
    }
}
