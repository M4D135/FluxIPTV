//! Retain just two small canvases in memory. Geometry and ranges are refreshed
//! together after layout changes, never on a frame-by-frame video readback.
use super::*;
use palette::{linear, Marks};
use web_sys::{MutationObserver, MutationObserverInit, Node};

thread_local! {
    static WALL:RefCell<Option<Frame>>=const{RefCell::new(None)};
    static SELECTED:RefCell<Option<Frame>>=const{RefCell::new(None)};
    static GENERATION:Cell<u32>=const{Cell::new(0)};
    static QUEUED:Cell<bool>=const{Cell::new(false)};
}

pub(super) fn light(rgb: [f64; 3]) -> f64 {
    0.2126 * linear(rgb[0]) + 0.7152 * linear(rgb[1]) + 0.0722 * linear(rgb[2])
}

// Accumulate the solid CSS backgrounds above the scene in display sRGB.
#[derive(Clone, Copy, Default)]
struct Layer([f64; 3], f64);
impl Layer {
    fn paint(self, css: &str) -> Self {
        if css == "rgba(0, 0, 0, 0)" {
            return self;
        }
        let Some((kind, values)) = css.split_once('(') else {
            return self;
        };
        let scale = match kind {
            "rgb" | "rgba" => 1.,
            "color" if values.starts_with("srgb ") => 255.,
            _ => return self,
        };
        let mut values = values
            .split([',', ' ', ')', '/'])
            .filter_map(|s| s.parse::<f64>().ok());
        let (Some(r), Some(g), Some(b)) = (values.next(), values.next(), values.next()) else {
            return self;
        };
        let alpha = values.next().unwrap_or(1.).clamp(0., 1.);
        let rgb = [r, g, b];
        Self(
            std::array::from_fn(|i| rgb[i] * scale * alpha + self.0[i] * (1. - alpha)),
            alpha + self.1 * (1. - alpha),
        )
    }
    fn over(self, base: [f64; 3]) -> [f64; 3] {
        std::array::from_fn(|i| self.0[i] + base[i] * (1. - self.1))
    }
}

impl Frame {
    fn pixel(&self, x: f64, y: f64) -> [f64; 3] {
        let left = ((x * self.w as f64) as u32).min(self.w - 1);
        let top = ((y * self.h as f64) as u32).min(self.h - 1);
        let at = (4 * (top * self.w + left)) as usize;
        std::array::from_fn(|i| f64::from(self.data[at + i]))
    }
}

pub(super) fn selected(img: Option<Frame>) {
    SELECTED.replace(img);
    queue()
}

pub fn reload() {
    let ticket = GENERATION.get().wrapping_add(1);
    GENERATION.set(ticket);
    WALL.replace(None);
    queue();
    spawn_local(async move {
        if GENERATION.get() != ticket {
            return;
        }
        let Some(style) = window().get_computed_style(&element("wall")).ok().flatten() else {
            return;
        };
        let css = style
            .get_property_value("background-image")
            .unwrap_or_default();
        let Some(src) = css
            .strip_prefix("url(")
            .and_then(|v| v.strip_suffix(')'))
            .map(|v| v.trim_matches('"'))
        else {
            return;
        };
        // Only decode bundled images. No request or credential is needed.
        if !src.starts_with("data:image/jpeg;base64,") && !src.starts_with("data:image/png;base64,")
        {
            return;
        }
        let Ok(img) = HtmlImageElement::new() else {
            return;
        };
        img.set_src(src);
        if wasm_bindgen_futures::JsFuture::from(img.decode())
            .await
            .is_ok()
            && GENERATION.get() == ticket
        {
            WALL.replace(frame(&img));
            queue();
        }
    })
}

struct Scene<'a> {
    wall: Option<&'a Frame>,
    art: bool,
    title: bool,
    shade: bool,
    width: f64,
    height: f64,
    left: usize,
    marks: Marks,
}
impl Scene<'_> {
    fn sample(&self, x: f64, y: f64) -> [f64; 3] {
        let (x, y) = (x / self.width, y / self.height);
        let mut base = self.wall.map_or([17., 21., 26.], |w| w.pixel(x, y));
        if self.art {
            base = backdrop(base, x, y)
        } else if self.title {
            // The unrevealed catalogue backdrop has a dark scrim across every row.
            base = base.map(|v| v.min(26.) * 0.70 + v * 0.30);
        }
        if self.shade {
            base = base.map(|v| v * (1. - (y - 0.5).clamp(0., 0.5) * 0.26667))
        }
        base
    }
    fn visit(&mut self, el: &Element, layer: Layer, banner: bool) {
        if self.left == 0
            || el.has_attribute("hidden")
            || matches!(
                el.tag_name().as_str(),
                "SCRIPT"
                    | "STYLE"
                    | "SVG"
                    | "svg"
                    | "I"
                    | "IMG"
                    | "VIDEO"
                    | "AUDIO"
                    | "CANVAS"
                    | "INPUT"
                    | "SELECT"
                    | "TEXTAREA"
                    | "PRE"
                    | "NOSCRIPT"
                    | "IFRAME"
            )
        {
            return;
        }
        let b = el.get_bounding_client_rect();
        if b.right() <= 0. || b.left() >= self.width || b.top() >= self.height || b.bottom() <= 0. {
            return;
        }
        let Some(style) = window().get_computed_style(el).ok().flatten() else {
            return;
        };
        let layer = layer.paint(
            &style
                .get_property_value("background-color")
                .unwrap_or_default(),
        );
        let banner = banner || el.id() == "banner";
        let nodes = el.child_nodes();
        for n in 0..nodes.length() {
            if self.left == 0 {
                break;
            }
            let Some(node) = nodes.item(n) else { continue };
            if let Some(child) = node.dyn_ref::<Element>() {
                self.visit(child, layer, banner);
            } else if node.node_type() == Node::TEXT_NODE {
                let text = node.node_value().unwrap_or_default();
                if text.trim().is_empty() {
                    continue;
                }
                if layer.1 == 1. && !banner {
                    self.marks.solid(&node, light(layer.0));
                    continue;
                }
                let text = text.chars().take(self.left.min(1024)).collect::<String>();
                self.left = self.left.saturating_sub(text.len());
                self.marks.letters(&node, &text, banner, |x, y| {
                    light(layer.over(self.sample(x, y)))
                });
            }
        }
    }
}

fn update() -> Option<()> {
    let marks = Marks::new()?;
    let body = doc().body()?;
    if body.class_list().contains("profile-contrast") || body.class_list().contains("contrast") {
        return marks.publish();
    }
    let bounds = element("wall").get_bounding_client_rect();
    let roots = doc()
        .query_selector_all("body > dialog[open], #home-bar, #main, #desk-bar, #status")
        .ok()?;
    let modal = doc()
        .query_selector("dialog[open]")
        .ok()
        .flatten()
        .is_some();
    SELECTED.with_borrow(|art| {
        WALL.with_borrow(|wall| {
            let mut scene = Scene {
                wall: art.as_ref().or(wall.as_ref()),
                art: art.is_some(),
                title: element("wall").class_list().contains("title-wall"),
                shade: element("shade").offset_height() > 0,
                width: bounds.width(),
                height: bounds.height(),
                left: 6000,
                marks,
            };
            for n in 0..roots.length() {
                let Some(el) = roots
                    .item(n)
                    .and_then(|node| node.dyn_into::<Element>().ok())
                else {
                    continue;
                };
                let dialog = el.tag_name() == "DIALOG";
                if modal && !dialog {
                    continue;
                }
                // Browser video pixels and the operating system's native controls
                // are not sampled. Dialog text uses its own dark backing.
                let layer = if dialog {
                    Layer([18., 20., 25.], 1.)
                } else {
                    Layer::default()
                };
                scene.visit(&el, layer, false);
            }
            scene.marks.publish()
        })
    })
}

fn queue() {
    if QUEUED.replace(true) {
        return;
    }
    events::defer(
        || {
            QUEUED.set(false);
            if !doc().hidden() {
                update();
            }
        },
        65,
    )
}

pub(super) fn install() {
    if Marks::new().is_none() {
        return;
    }
    listen(&window(), "resize", |_| {
        reload();
        if let Some(img) = doc()
            .get_element_by_id("selected-art")
            .and_then(|el| el.dyn_into::<HtmlImageElement>().ok())
        {
            contrast(&img);
        }
    });
    let changes = Closure::<dyn Fn()>::new(queue);
    if let Ok(observer) = MutationObserver::new(changes.as_ref().unchecked_ref()) {
        let options = MutationObserverInit::new();
        options.set_subtree(true);
        options.set_child_list(true);
        options.set_character_data(true);
        options.set_attribute_filter(
            &["class", "hidden", "open", "aria-pressed", "aria-selected"]
                .into_iter()
                .map(JsValue::from)
                .collect::<Array>(),
        );
        let _ = observer.observe_with_options(&doc().body().unwrap(), &options);
    }
    for event in ["scroll", "focusin", "focusout", "visibilitychange"] {
        let _ = doc().add_event_listener_with_callback_and_bool(
            event,
            changes.as_ref().unchecked_ref(),
            true,
        );
    }
    changes.forget();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn glass_and_solid_controls_are_composited_before_choosing_ink() {
        let glass = Layer::default().paint("rgba(0, 0, 0, 0.25)");
        assert!(light(glass.over([255.; 3])) > 0.179);
        assert!(light(glass.over([0.; 3])) < 0.179);
        let control = glass.paint("color(srgb 1 1 1 / 0.75)");
        assert!(light(control.over([0.; 3])) > 0.179);
        assert_eq!(control.paint("rgb(0, 0, 0)").over([255.; 3]), [0.; 3]);
    }
}
