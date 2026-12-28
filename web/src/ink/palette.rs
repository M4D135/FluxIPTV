//! Pure black or pure white from the relative luminance in linear sRGB.
use super::*;

pub(super) fn linear(value: f64) -> f64 {
    let v = value / 255.;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn ink(y: f64) -> u8 {
    if y >= 0.179 {
        0
    } else {
        255
    }
}

pub(super) struct Marks {
    groups: [Array; 2],
    catalog: Array,
    constructor: Function,
    registry: JsValue,
    set: Function,
}
impl Marks {
    pub(super) fn new() -> Option<Self> {
        let css = Reflect::get(&window(), &"CSS".into()).ok()?;
        let registry = Reflect::get(&css, &"highlights".into()).ok()?;
        let set = Reflect::get(&registry, &"set".into())
            .ok()?
            .dyn_into()
            .ok()?;
        let constructor = Reflect::get(&window(), &"Highlight".into())
            .ok()?
            .dyn_into()
            .ok()?;
        Some(Self {
            groups: std::array::from_fn(|_| Array::new()),
            catalog: Array::new(),
            constructor,
            registry,
            set,
        })
    }

    pub(super) fn solid(&self, node: &web_sys::Node, y: f64) -> Option<()> {
        let r = doc().create_range().ok()?;
        r.select_node_contents(node).ok()?;
        self.groups[usize::from(ink(y) == 255)].push(&r);
        Some(())
    }

    pub(super) fn letters(
        &self,
        node: &web_sys::Node,
        text: &str,
        banner: bool,
        light: impl Fn(f64, f64) -> f64,
    ) -> Option<()> {
        let r = doc().create_range().ok()?;
        let (mut offset, mut start, mut previous) = (0, 0, None);
        for ch in text.chars() {
            let at = offset;
            offset += ch.len_utf16() as u32;
            if ch.is_whitespace() || unicode_normalization::char::is_combining_mark(ch) {
                continue;
            }
            r.set_start(node, at).ok()?;
            r.set_end(node, offset).ok()?;
            let b = r.get_bounding_client_rect();
            if b.width() <= 0. || b.height() <= 0. {
                continue;
            }
            let (x, y) = (b.left() + b.width() / 2., b.top() + b.height() / 2.);
            let (dx, dy) = (b.width() * 0.27, b.height() * 0.24);
            let lum = (2. * light(x, y)
                + light(x - dx, y - dy)
                + light(x + dx, y - dy)
                + light(x - dx, y + dy)
                + light(x + dx, y + dy))
                / 6.;
            let level = usize::from(ink(lum) == 255);
            // Maintain the historical catalogue mask used by accessibility checks.
            if banner && level == 0 {
                self.catalog.push(&r.clone_range());
            }
            if previous != Some(level) {
                if let Some(old) = previous {
                    r.set_start(node, start).ok()?;
                    r.set_end(node, at).ok()?;
                    self.groups[old].push(&r.clone_range());
                }
                start = at;
                previous = Some(level);
            }
        }
        if let Some(level) = previous {
            r.set_start(node, start).ok()?;
            r.set_end(node, offset).ok()?;
            self.groups[level].push(&r);
        }
        Some(())
    }

    pub(super) fn publish(self) -> Option<()> {
        let send = |name: &str, spans: &Array| {
            let marks = Reflect::construct(&self.constructor, spans).ok()?;
            self.set.call2(&self.registry, &name.into(), &marks).ok()
        };
        send("catalog-ink", &self.catalog)?;
        send("dock-black", &self.groups[0])?;
        send("dock-white", &self.groups[1])?;
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_backgrounds_meet_the_contrast_floor() {
        for n in 0..=10000 {
            let y = n as f64 / 10000.;
            let level = ink(y);
            assert!(matches!(level, 0 | 255));
            let v = linear(level.into());
            let ratio = (y.max(v) + 0.05) / (y.min(v) + 0.05);
            let target = if (0.1001..0.30).contains(&y) { 4.5 } else { 7. };
            assert!(ratio + 1e-8 >= target, "{n}: {level}, {ratio}");
            assert_eq!(level == 0, y >= 0.179);
        }
    }
}
