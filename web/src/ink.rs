//! Adapt catalogue text to the luminance of the selected backdrop.
//! An unreadable cross-origin canvas keeps the original dark gradient.
use super::*;
use js_sys::{Array, Function, Reflect};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, HtmlImageElement};

const EDGE: &[(f64, f64)] = &[(0., 0.92), (0.175, 0.92), (0.198, 0.)];
const BANDS: &[(f64, f64)] = &[
    (0., 0.89),
    (0.08, 0.89),
    (0.135, 0.12),
    (0.40, 0.12),
    (0.57, 0.70),
    (0.88, 0.89),
    (1., 0.89),
];
fn opacity(list: &[(f64, f64)], v: f64) -> f64 {
    for d in list.windows(2) {
        let ((a, x), (b, y)) = (d[0], d[1]);
        if v <= b {
            return x + (y - x) * (v - a) / (b - a);
        }
    }
    list.last().unwrap().1
}
fn stops(list: &[(f64, f64)]) -> String {
    list.iter()
        .map(|(v, a)| format!("rgba(18,23,32,{a}) {}%", v * 100.))
        .collect::<Vec<_>>()
        .join(",")
}
fn luminance(rgb: &[u8], x: f64, y: f64) -> f64 {
    let alpha = 1. - (1. - opacity(EDGE, x)) * (1. - opacity(BANDS, y));
    let channel = |i: usize, base: f64| {
        let v = f64::from(rgb[i]);
        let c = (v + (v.min(base) - v) * alpha) / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(0, 18.) + 0.7152 * channel(1, 23.) + 0.0722 * channel(2, 32.)
}
fn contrast(image: &HtmlImageElement) -> Option<()> {
    let wall = element("wall");
    let rect = wall.get_bounding_client_rect();
    let w = rect.width().min(800.) as u32;
    let h = (w as f64 * rect.height() / rect.width())
        .round()
        .clamp(1., 1600.) as u32;
    if image.natural_height() == 0 || image.natural_width() == 0 || w == 0 {
        return None;
    }
    let board = doc()
        .create_element("canvas")
        .ok()?
        .dyn_into::<HtmlCanvasElement>()
        .ok()?;
    board.set_width(w);
    board.set_height(h);
    let ctx = board
        .get_context("2d")
        .ok()??
        .dyn_into::<CanvasRenderingContext2d>()
        .ok()?;
    let (iw, ih) = (image.natural_width() as f64, image.natural_height() as f64);
    let scale = (w as f64 / iw).max(h as f64 / ih);
    ctx.set_fill_style_str("#11151a");
    ctx.fill_rect(0., 0., w as f64, h as f64);
    ctx.draw_image_with_html_image_element_and_dw_and_dh(
        image,
        (w as f64 - iw * scale) / 2.,
        (h as f64 - ih * scale) / 2.,
        iw * scale,
        ih * scale,
    )
    .ok()?;
    let data = ctx
        .get_image_data(0., 0., w as f64, h as f64)
        .ok()?
        .data()
        .0;
    let light = |x: f64, y: f64| {
        let (x, y) = (x / rect.width(), y / rect.height());
        let left = ((x * w as f64) as u32).min(w - 1);
        let top = ((y * h as f64) as u32).min(h - 1);
        let at = (4 * (top * w + left)) as usize;
        luminance(&data[at..], x, y)
    };
    let css = Reflect::get(&window(), &"CSS".into()).ok()?;
    let registry = Reflect::get(&css, &"highlights".into()).ok()?;
    let set = Reflect::get(&registry, &"set".into())
        .ok()?
        .dyn_into::<Function>()
        .ok()?;
    let constructor = Reflect::get(&window(), &"Highlight".into())
        .ok()?
        .dyn_into::<Function>()
        .ok()?;
    let spans = Array::new();
    let range = doc().create_range().ok()?;
    let banner = element("banner");
    let lines = banner.children();
    for i in 0..lines.length() {
        let Some(text) = lines.item(i).and_then(|el| el.first_child()) else {
            continue;
        };
        let mut offset = 0;
        for ch in text.node_value().unwrap_or_default().chars().take(500) {
            range.set_start(&text, offset).ok()?;
            offset += ch.len_utf16() as u32;
            range.set_end(&text, offset).ok()?;
            let r = range.get_bounding_client_rect();
            if r.width() == 0. {
                continue;
            }
            let (x, y) = (r.left() + r.width() / 2., r.top() + r.height() / 2.);
            let (dx, dy) = (r.width() * 0.27, r.height() * 0.24);
            let sample = (2. * light(x, y)
                + light(x - dx, y - dy)
                + light(x + dx, y - dy)
                + light(x - dx, y + dy)
                + light(x + dx, y + dy))
                / 6.;
            if sample > 0.179 {
                spans.push(&range.clone_range());
            }
        }
    }
    let marks = Reflect::construct(&constructor, &spans).ok()?;
    set.call2(&registry, &"catalog-ink".into(), &marks).ok()?;
    let _ = wall.style().set_property(
        "--catalogue-shade",
        &format!(
            "linear-gradient(90deg,{}),linear-gradient(180deg,{})",
            stops(EDGE),
            stops(BANDS)
        ),
    );
    toggle_class(&wall, "letter-ink", true);
    Some(())
}
pub fn install() {
    let callback = Closure::<dyn Fn(Event)>::new(move |e: Event| {
        let Some(img) = e
            .target()
            .and_then(|el| el.dyn_into::<HtmlImageElement>().ok())
        else {
            return;
        };
        if img.id() == "selected-art" && img.is_connected() {
            contrast(&img);
        }
    });
    doc()
        .add_event_listener_with_callback_and_bool("load", callback.as_ref().unchecked_ref(), true)
        .unwrap();
    callback.forget()
}
thread_local! {static TICKET:Cell<u32>=const{Cell::new(0)};}
pub fn clear() {
    TICKET.set(TICKET.get().wrapping_add(1));
    let wall = element("wall");
    toggle_class(&wall, "letter-ink", false);
    if let Some(img) = doc().get_element_by_id("selected-art") {
        img.remove()
    }
}
impl App {
    pub fn backdrop(&self, i: usize) {
        let wall = element("wall");
        if !wall.class_list().contains("title-wall")
            || self.demo()
            || self.me().preferences.high_contrast
            || self
                .family
                .options
                .get(&self.me().id)
                .is_some_and(|o| o.fluid || !o.logos)
        {
            clear();
            return;
        }
        let it = &self.list.items[i];
        let Some(url) = [
            self.correction(i).and_then(|r| r.artwork.as_ref()),
            self.extras.get(&i).map(|d| &d.backdrop),
            Some(&it.logo),
            self.extras.get(&i).map(|d| &d.art),
        ]
        .into_iter()
        .flatten()
        .find(|url| logos::available(url))
        .cloned() else {
            clear();
            return;
        };
        TICKET.set(TICKET.get().wrapping_add(1));
        let ticket = TICKET.get();
        events::defer(
            move || {
                if TICKET.get() != ticket {
                    return;
                }
                if let Some(img) = doc()
                    .get_element_by_id("selected-art")
                    .and_then(|el| el.dyn_into::<HtmlImageElement>().ok())
                {
                    if img.get_attribute("src").as_ref() == Some(&url) {
                        contrast(&img);
                        return;
                    }
                }
                clear();
                let img = append(&wall, "img", "");
                img.set_id("selected-art");
                attr(&img, "alt", "");
                attr(&img, "referrerpolicy", "no-referrer");
                attr(&img, "crossorigin", "anonymous");
                attr(&img, "src", &url)
            },
            170,
        );
    }
}
#[test]
fn text_ink_contrast_matches_legacy_threshold() {
    assert!(luminance(&[255; 3], 0.5, 0.22) > 0.179);
    assert!(luminance(&[255; 3], 0.1, 0.22) < 0.179);
    assert!(luminance(&[255; 3], 0.5, 0.9) < 0.179);
    assert!(luminance(&[0; 3], 0.5, 0.22) < 0.179);
}
