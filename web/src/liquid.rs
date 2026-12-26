//! Continuous Dock lens, ported from FluxDockMagnifier (DockModel.swift).
//! Coordinates refer to the unscaled row so enlarging one icon never moves the
//! point underneath a stationary pointer.
use super::*;

pub const THEME: &str = "liquidGlass";
#[derive(Default)]
pub struct Lens {
    pub cells: Vec<(f64, f64)>,
    pub leading: f64,
    pub trailing: f64,
}
pub fn layout(
    count: usize,
    cell: f64,
    spacing: f64,
    pointer: Option<f64>,
    maximum: f64,
    radius: f64,
) -> Lens {
    let rest = || Lens {
        cells: vec![(1., 0.); count],
        ..Lens::default()
    };
    let Some(pointer) = pointer.filter(|n| n.is_finite() && count > 0 && maximum > 1.) else {
        return rest();
    };
    let cell = cell.max(1.);
    let pitch = cell + spacing.max(0.);
    let mut out = Lens::default();
    let mut total = 0.;
    let mut anchor = 0.;
    for i in 0..count {
        let start = i as f64 * pitch;
        let distance = ((start + cell / 2. - pointer).abs() / radius.max(1.)).min(1.);
        let scale = 1. + (maximum - 1.) * (1. + (distance * std::f64::consts::PI).cos()) / 2.;
        let growth = cell * (scale - 1.);
        out.cells.push((scale, total + growth / 2.));
        anchor += growth * ((pointer - start) / cell).clamp(0., 1.);
        total += growth;
    }
    for (_, offset) in &mut out.cells {
        *offset -= anchor
    }
    out.leading = -anchor;
    out.trailing = total - anchor;
    out
}
fn pixels(e: &HtmlElement, key: &str, v: f64) {
    let _ = e.style().set_property(key, &format!("{v:.3}px"));
}
impl App {
    pub fn glass_dock(&self) -> bool {
        self.family
            .options
            .get(&self.me().id)
            .is_some_and(|p| p.theme == THEME)
    }
    pub fn glass_lens(&self, id: &str, mouse: Option<&Event>) {
        let dock = element("dock");
        let nodes = dock.children();
        let count = nodes.length() as usize;
        let Some(first) = nodes.item(0) else { return };
        let p = self.pref();
        let side = !matches!(self.mode.as_str(), "home" | "source")
            && matches!(p.position.as_str(), "left" | "right");
        let rect = dock.get_bounding_client_rect();
        let span = if side { rect.height() } else { rect.width() };
        let tile = first.get_bounding_client_rect();
        let pitch = if side { tile.height() } else { tile.width() };
        if pitch <= 0. {
            return;
        }
        let cell = pitch * 0.75;
        let gap = pitch - cell;
        let focused = (0..count).find(|&n| nodes.item(n as u32).is_some_and(|e| e.id() == id));
        let pointer = if let Some(event) = mouse {
            let event = event.unchecked_ref::<web_sys::MouseEvent>();
            let raw = if side {
                event.client_y() as f64 - rect.top()
            } else {
                event.client_x() as f64 - rect.left()
            };
            Some(raw - (span - pitch * count as f64) / 2. - gap / 2.)
        } else {
            focused.map(|n| n as f64 * pitch + cell / 2.)
        };
        let max = if p.fluid || self.me().preferences.reduce_motion || p.zoom == "off" {
            1.
        } else if p.zoom == "large" {
            2.
        } else {
            1.75
        };
        let lens = layout(count, cell, gap, pointer, max, pitch * 3.1);
        pixels(&dock, "--lg-before", lens.leading);
        pixels(&dock, "--lg-after", -lens.trailing);
        for (n, (scale, offset)) in lens.cells.iter().enumerate() {
            let el: HtmlElement = nodes.item(n as u32).unwrap().unchecked_into();
            pixels(&el, "--lg-offset", *offset);
            let _ = el
                .style()
                .set_property("--dock-scale", &format!("{scale:.5}"));
            toggle_class(&el, "magnified", focused == Some(n));
            let active = if self.mode == "home" {
                if id.is_empty() {
                    if self.home_room.is_empty() {
                        "live"
                    } else {
                        &self.home_room
                    }
                } else {
                    id
                }
            } else {
                &self.mode
            };
            toggle_class(&el, "lg-active", el.id() == active);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn centered_lens_grows_symmetrically() {
        let l = layout(7, 84., 28., Some(378.), 1.75, 347.2);
        assert_eq!(l.cells[3].0, 1.75);
        assert!(l.cells[3].1.abs() < 1e-8);
        assert!((l.leading + l.trailing).abs() < 1e-8);
        for i in 0..3 {
            assert_eq!(l.cells[i].0, l.cells[6 - i].0);
            assert!(l.cells[i].0 < l.cells[i + 1].0);
            assert!((l.cells[i].1 + l.cells[6 - i].1).abs() < 1e-8);
        }
    }
    #[test]
    fn cursor_keeps_its_position_and_cells_keep_their_spacing() {
        for pointer in [2., 44., 81., 113., 162., 271., 456., 637.] {
            let l = layout(6, 84., 28., Some(pointer), 1.75, 347.2);
            for i in 0..6 {
                let (scale, offset) = l.cells[i];
                let center = 112. * i as f64 + 42.;
                if (pointer - center).abs() <= 42. {
                    assert!((center + offset + scale * (pointer - center) - pointer).abs() < 1e-8);
                }
                if i > 0 {
                    let (s, d) = l.cells[i - 1];
                    assert!((112. + offset - d - (s + scale) * 42. - 28.).abs() < 1e-8);
                }
            }
        }
        assert_eq!(layout(4, 84., 28., None, 1.75, 300.).cells, [(1., 0.); 4]);
    }
}
