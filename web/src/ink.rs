//! Choose text luminance from the visible backdrop and translucent controls.
//! Opaque browser widgets and media surfaces keep their native protection.
//! An unreadable cross-origin canvas keeps the original dark gradient.
mod palette;
mod surface;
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
fn backdrop(rgb: [f64; 3], x: f64, y: f64) -> [f64; 3] {
    let alpha = 1. - (1. - opacity(EDGE, x)) * (1. - opacity(BANDS, y));
    let target = [18., 23., 32.];
    std::array::from_fn(|i| rgb[i] + (rgb[i].min(target[i]) - rgb[i]) * alpha)
}
struct Frame {
    w: u32,
    h: u32,
    data: Vec<u8>,
}
fn frame(image: &HtmlImageElement) -> Option<Frame> {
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
    Some(Frame { w, h, data })
}
fn contrast(image: &HtmlImageElement) -> Option<()> {
    let wall = element("wall");
    let picture = frame(image)?;
    palette::Marks::new()?;
    surface::selected(Some(picture));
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
    surface::install();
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
    surface::selected(None);
    TICKET.set(TICKET.get().wrapping_add(1));
    let wall = element("wall");
    toggle_class(&wall, "letter-ink", false);
    if let Some(img) = doc().get_element_by_id("selected-art") {
        img.remove()
    }
}
pub use surface::reload;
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
    let luminance = |rgb: &[u8; 3], x, y| surface::light(backdrop(rgb.map(f64::from), x, y));
    assert!(luminance(&[255; 3], 0.5, 0.22) > 0.179);
    assert!(luminance(&[255; 3], 0.1, 0.22) < 0.179);
    assert!(luminance(&[255; 3], 0.5, 0.9) < 0.179);
    assert!(luminance(&[0; 3], 0.5, 0.22) < 0.179);
}
