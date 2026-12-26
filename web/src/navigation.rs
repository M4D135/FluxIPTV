//! Public URL fragments and keyboard navigation over the virtualized catalogue.
use super::*;

const LINKS: [(&str, &str); 7] = [
    ("#accueil", "home"),
    ("#direct", "live"),
    ("#films", "films"),
    ("#series", "series"),
    ("#recherche", "all"),
    ("#favoris", "stars"),
    ("#reglages", "settings"),
];
pub fn route(hash: &str) -> Option<&'static str> {
    LINKS
        .iter()
        .find_map(|&(slug, key)| (slug == hash).then_some(key))
}

/// Return no target at a cross-axis boundary to let spatial navigation reach
/// the sidebar or the dock. Along the scroll axis, load the next strip first.
pub fn next_index(
    key: &str,
    at: usize,
    total: usize,
    lanes: usize,
    visible: usize,
    horizontal: bool,
) -> Option<usize> {
    if at >= total || lanes == 0 {
        return None;
    }
    let steps = visible.max(1).saturating_mul(lanes);
    let align = |n: usize| n.min(total - 1);
    match key {
        "Home" => Some(0),
        "End" => Some(total - 1),
        "PageDown" => Some(align(at.saturating_add(steps))),
        "PageUp" => Some(at.saturating_sub(steps)),
        _ => {
            let (before, after, left, right) = if horizontal {
                ("ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown")
            } else {
                ("ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight")
            };
            if key == before {
                at.checked_sub(lanes)
            } else if key == after && at / lanes < (total - 1) / lanes {
                Some(align(at.saturating_add(lanes)))
            } else if key == left && !at.is_multiple_of(lanes) {
                Some(at - 1)
            } else if key == right && at % lanes + 1 < lanes && at + 1 < total {
                Some(at + 1)
            } else {
                None
            }
        }
    }
}

impl App {
    pub fn navigate_link(&mut self, initial: bool) {
        let hash = window().location().hash().unwrap_or_default();
        let destination = if hash == "#demo" {
            "demo"
        } else if hash.is_empty() && !initial {
            "home"
        } else if let Some(room) = route(&hash) {
            room
        } else {
            return;
        };
        if !initial {
            self.stop();
            self.abort_load();
            close();
            self.capturing.clear();
            self.pending = None;
            for id in [
                "media-dialog",
                "filters",
                "notices",
                "source-dialog",
                "detail-dialog",
            ] {
                shut(id)
            }
        }
        self.destination.clear();
        if destination == "demo" {
            self.demo_list();
            return;
        }
        if !initial {
            self.back_stack.clear()
        }
        if self.loading.is_some() && self.head.is_none() {
            self.destination = destination.into();
            return;
        }
        if self.head.is_none() && !matches!(destination, "settings" | "home") {
            if self.admin() {
                self.source_dialog(destination)
            }
        } else {
            self.navigate(destination)
        }
    }
    pub fn change_room(&mut self, room: &str) {
        if let Some(&(hash, _)) = LINKS.iter().find(|(_, key)| *key == room) {
            if window().location().hash().as_deref() != Ok(hash) {
                if let Ok(history) = window().history() {
                    let _ = history.push_state_with_url(&JsValue::NULL, "", Some(hash));
                }
            }
        }
        self.navigate(room)
    }
    pub fn grid_key(&mut self, key: &str, start: &Element) -> bool {
        let Some(n) = start
            .get_attribute("data-catalog-index")
            .and_then(|v| v.parse().ok())
        else {
            return false;
        };
        let list = element("list");
        let data = list.get_attribute("data-grid").unwrap_or_default();
        let parts: Vec<f64> = data.split(',').filter_map(|s| s.parse().ok()).collect();
        let [lanes, w, h, dx, dy] = parts[..] else {
            return false;
        };
        let horizontal = list.get_attribute("data-scroll-axis").as_deref() == Some("horizontal");
        let (offset, stride, viewport) = if horizontal {
            (list.scroll_left(), w + dx, list.client_width())
        } else {
            (list.scroll_top(), h + dy, list.client_height())
        };
        let lanes = lanes as usize;
        let rows = (viewport as f64 / stride).floor() as usize;
        let Some(next) = next_index(key, n, self.matches.len(), lanes, rows, horizontal) else {
            return false;
        };
        let target = self.matches[next];
        let pos = (next / lanes) as f64 * stride;
        let new_offset = (offset as f64)
            .max(pos + stride - viewport as f64)
            .min(pos)
            .max(0.)
            .round() as i32;
        if offset != new_offset {
            if horizontal {
                list.set_scroll_left(new_offset)
            } else {
                list.set_scroll_top(new_offset)
            }
            self.grid_window();
        }
        if let Some(el) = doc().get_element_by_id(&format!("row-{target}")) {
            let _ = el.unchecked_into::<HtmlElement>().focus();
            self.focus_item(target);
            true
        } else {
            false
        }
    }
}

/// Hardware keyboards and remotes reveal the name of the focused icon.
pub fn hint(key: Option<Element>) {
    if let Some(old) = doc().get_element_by_id("key-name") {
        old.remove()
    }
    let Some(key) = key.filter(|el| {
        el.class_list().contains("sign-key") && el.matches(":focus-visible").unwrap_or(true)
    }) else {
        return;
    };
    let Some(title) = key.get_attribute("aria-label") else {
        return;
    };
    let parent = key
        .closest("dialog[open]")
        .ok()
        .flatten()
        .unwrap_or_else(|| doc().body().unwrap().into());
    let tip = styled(&parent, "span", "key-name", &title);
    tip.set_id("key-name");
    attr(&tip, "aria-hidden", "true");
    let r = key.get_bounding_client_rect();
    let size = tip.get_bounding_client_rect();
    let width = window()
        .inner_width()
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or_default();
    let height = window()
        .inner_height()
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or_default();
    let left = (r.left() + (r.width() - size.width()) / 2.)
        .min(width - size.width() - 6.)
        .max(6.);
    let top = if r.bottom() + size.height() + 12. <= height {
        r.bottom() + 6.
    } else {
        (r.top() - size.height() - 6.).max(6.)
    };
    let place = |x: f64, y: f64| tip.style().set_css_text(&format!("left:{x}px;top:{y}px"));
    place(left, top);
    let offset = tip.get_bounding_client_rect();
    place(2. * left - offset.left(), 2. * top - offset.top());
    events::defer(move || tip.remove(), 2500)
}

impl App {
    /// Restore by portable reference, never by row number, including after a refresh.
    pub fn restore_grid(&mut self) {
        if !matches!(self.mode.as_str(), "live" | "films" | "series") {
            return;
        }
        let key = self.room_key();
        let Some(id) = self
            .family
            .options
            .get(&self.me().id)
            .and_then(|o| o.remembered.get(&key))
        else {
            return;
        };
        let Some(n) = self.matches.iter().position(|&i| self.ids[i] == *id) else {
            return;
        };
        let target = self.matches[n];
        let list = element("list");
        let data = list.get_attribute("data-grid").unwrap_or_default();
        let parts: Vec<f64> = data.split(',').filter_map(|s| s.parse().ok()).collect();
        if let [lanes, w, h, dx, dy] = parts[..] {
            let horizontal =
                list.get_attribute("data-scroll-axis").as_deref() == Some("horizontal");
            let pos =
                (n / (lanes as usize).max(1)) as f64 * if horizontal { w + dx } else { h + dy };
            if horizontal {
                list.set_scroll_left(pos as i32)
            } else {
                list.set_scroll_top(pos as i32)
            }
            self.grid_window();
        }
        if let Some(el) = doc().get_element_by_id(&format!("row-{target}")) {
            self.focused = Some(target);
            attr(&el, "aria-selected", "true");
            self.banner(target);
        }
    }
}
