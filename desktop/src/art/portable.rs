//! Electron's original 24-unit drawings, rasterized locally in the same
//! colour as the AppKit mask. No system symbol is copied to another OS.
use super::*;
use resvg::{tiny_skia, usvg};
use std::sync::LazyLock;

static WEB: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../web/assets/icons.json"))
        .expect("Icônes Vibe Player")
});

fn drawing(name: &str) -> Option<String> {
    let source = match name {
        "house.fill" => "home",
        "tv.fill" | "tv" => "live",
        "film.fill" | "film" => "movie",
        "square.stack.3d.up.fill" | "film.stack" => "series",
        "magnifyingglass" => "search",
        "star.fill" => "star",
        "gearshape.fill" | "gearshape" => "gear",
        "chevron.left" => "back",
        "arrow.clockwise" => "refresh",
        "list.bullet" => "list",
        "chevron.right" => "next",
        "play.fill" => "play",
        "pause.fill" => "pause",
        "speaker.wave.2.fill" | "speaker.wave.2" => "audio",
        "speaker.slash.fill" => "mute",
        "sidebar.left" | "rectangle.split.2x1" => "layout",
        "globe" | "globe.europe.africa.fill" => "globe",
        "rectangle.stack" | "square.stack" => "stack",
        "square.grid.2x2" => "grid",
        "gauge.with.dots.needle.67percent" => "dial",
        "play.rectangle" => "playbox",
        "gobackward.15" => "back15",
        "goforward.15" => "ahead15",
        "arrow.up.left.and.arrow.down.right" => "expand",
        "arrow.down.right.and.arrow.up.left" => "contract",
        "folder.fill" => "folder",
        "calendar" | "calendar.day.timeline.left" => "guide",
        "xmark" => "close",
        "text.alignleft" => "text",
        "checkmark.circle" => "checked",
        "checkmark.circle.fill" => "checkedfull",
        "checkmark" => "check",
        "photo.on.rectangle.angled" => "image",
        "paintbrush" => "wand",
        "arrow.uturn.backward" => "restart",
        "arrowtriangle.up.fill" => "up",
        "sparkles" => "sparkle",
        "bolt.fill" => "bolt",
        _ => name,
    };
    if let Some(svg) = WEB.get(source) {
        return Some(svg.replacen("<svg ", r#"<svg xmlns="http://www.w3.org/2000/svg" "#, 1));
    }
    // Controls and folder artwork unique to the native client.
    let path = match name {
        "person.crop.circle" => "M12 2a10 10 0 1 1 0 20a10 10 0 1 1 0-20M12 6a3 3 0 1 1 0 6a3 3 0 1 1 0-6M5 19q7-10 14 0",
        "star" => "M12 2l3 6 7 1-5 5 1 7-6-3-6 3 1-7-5-5 7-1Z",
        "paintpalette"|"paintpalette.fill" => "M14 22a10 10 0 1 1 8-11q0 4-6 4t-2 5Z M6 11h.5M9 7h.5M14 6h.5M18 10h.5",
        "dock.rectangle"|"rectangle.bottomthird.inset.filled" => "M2 4h20v16H2ZM6 16h12v1H6Z",
        "wifi" => "M2 8q10-9 20 0M5 12q7-6 14 0M8 16q4-4 8 0M12 20h.1",
        "books.vertical" => "M3 4h4v16H3ZM10 3v17M14 5l4-1 4 15-4 1Z",
        "waveform.path.ecg" => "M1 12h5l3-9 4 18 4-13 2 4h4",
        "captions.bubble"|"captions.bubble.fill"|"character.bubble" => "M2 4h20v14H12l-5 4v-4H2ZM6 9h12M6 13h4M14 13h4",
        "forward.end.fill" => "M4 4l13 8-13 8ZM20 4v16",
        "backward.end.fill" => "M20 4L7 12l13 8ZM4 4v16",
        "clock.arrow.circlepath" => "M3 10a9 9 0 1 1 1 7M1 5l2 5 5-2M12 7v5l4 2",
        "pip.enter"|"rectangle.on.rectangle" => "M21 10V4H2v16h8M12 12h10v9H12ZM6 8l4 4M6 12h4V8",
        "pip.exit" => "M21 10V4H2v16h8M12 12h10v9H12ZM6 8l4 4M6 12V8h4",
        "equal.circle" => "M12 2a10 10 0 1 1 0 20a10 10 0 1 1 0-20M7 10h10M7 14h10",
        "timer" => "M12 5a8.5 8.5 0 1 1 0 17a8.5 8.5 0 1 1 0-17M12 13l4-4M10 2h4M12 2v3M19 7l2-2",
        "list.number" => "M9 6h12M9 12h12M9 18h12M3 5l2-1v4M3 11h2l-2 3h2M3 17h2v3H3",
        "shuffle" => "M2 6h4q4 0 7 8t9 4M19 15l3 3-3 3M2 18q5 0 7-4M14 9q2-4 8-3M19 3l3 3-3 3",
        "circle.lefthalf.filled" => "M12 2a10 10 0 1 1 0 20a10 10 0 1 1 0-20V22M9 3v18M6 5v14M4 8v8",
        "arrow.up.arrow.down" => "M6 21V3L2 7M6 3l4 4M18 3v18l-4-4M18 21l4-4",
        "arrow.left.arrow.right" => "M21 6H3l4-4M3 6l4 4M3 18h18l-4-4M21 18l-4 4",
        "chevron.up.chevron.down" => "M6 9l6-6 6 6M6 15l6 6 6-6",
        "list.bullet.rectangle" => "M2 4h20v16H2ZM6 9h.2M6 15h.2M10 9h8M10 15h8",
        "arrow.right" => "M2 12h20l-7-7M22 12l-7 7",
        "arrow.left" => "M22 12H2l7-7M2 12l7 7",
        "heart.fill" => "M12 21L3 12C-2 5 7 0 12 7c5-7 14-2 9 5Z",
        "popcorn.fill" => "M4 9h16l-3 12H7ZM9 10l1 11M15 10l-1 11M5 9Q1 3 8 5q4-7 8 0 7-2 3 4",
        "theatermasks.fill" => "M2 3l13 3Q10 22 2 12ZM6 8h.2M10 9h.2M5 11l3 1M15 11l7-2q0 14-6 13l-5-4M15 17l3-1",
        "flame.fill" => "M12 22Q-2 20 8 8q0 6 3 5Q17 8 11 2q20 16 1 20Z",
        "moon.stars.fill" => "M9 3A10 10 0 1 0 21 15A10 10 0 0 1 9 3M18 3v6M15 6h6",
        "sun.max.fill" => "M12 6a6 6 0 1 1 0 12a6 6 0 1 1 0-12M12 1v2M12 21v2M1 12h2M21 12h2M4 4l2 2M18 18l2 2M4 20l2-2M18 6l2-2",
        "face.smiling.fill" => "M12 2a10 10 0 1 1 0 20a10 10 0 1 1 0-20M8 9v1M16 9v1M7 14q5 7 10 0",
        "figure.and.child.holdinghands" => "M7 2a2 2 0 1 1 0 4a2 2 0 1 1 0-4M2 14l3-6h4l4 6 3-2h3l3 4M7 8v6l-3 7M7 14l3 7M17 7a1 1 0 1 1 0 2a1 1 0 1 1 0-2M17 12v5l-2 4M17 17l2 4",
        "gamecontroller.fill" => "M5 6h14q7 18-2 10H7Q-2 24 5 6ZM6 11h4M8 9v4M15 12h.2M18 10h.2",
        "music.note" => "M9 18V5l12-3v13M9 18a3 3 0 1 1-6 0a3 3 0 1 1 6 0M21 15a3 3 0 1 1-6 0a3 3 0 1 1 6 0M9 9l12-3",
        "sportscourt.fill" => "M2 5h20v14H2ZM12 5v14M12 9a3 3 0 1 1 0 6a3 3 0 1 1 0-6M2 9h3v6H2M22 9h-3v6h3",
        "trophy.fill" => "M6 3h12q0 12-6 12T6 3M6 6H2q0 6 6 6M18 6h4q0 6-6 6M12 15v6M7 21h10",
        "newspaper.fill" => "M2 3h16v16l2 2H4l-2-2ZM20 21l2-2V7h-4M6 7h8M6 11h3v5H6ZM13 11h1M13 16h1",
        "leaf.fill" => "M5 18Q0 6 21 3q0 18-16 15ZM2 22l13-12",
        "pawprint.fill" => "M5 18q7-13 14 0q1 5-7 2-8 3-7-2M4 9v2M9 4v3M15 4v3M20 9v2",
        "car.fill" => "M3 10l3-6h12l3 6v8H3ZM3 10h18M6 14h2M16 14h2M5 18v2M19 18v2",
        "airplane" => "M11 3h2l1 6 8 5v2l-8-2-1 5 3 2-4-1-4 1 3-2-1-5-8 2v-2l8-5Z",
        "book.fill" => "M12 6Q8 3 2 4v15q6-1 10 2 4-3 10-2V4q-6-1-10 2ZV21",
        "crown.fill" => "M2 5l5 5 5-7 5 7 5-5-3 13H5ZM6 21h12",
        _ => return None,
    };
    Some(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{path}" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#
    ))
}

pub(super) fn icon(name: &str) -> Option<ColorImage> {
    let svg = drawing(name)?;
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).ok()?;
    let mut surface = tiny_skia::Pixmap::new(120, 120)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(5., 5.),
        &mut surface.as_mut(),
    );
    let mut image = ColorImage::new([120, 120], Color::TRANSPARENT);
    for (out, pixel) in image.pixels.iter_mut().zip(surface.pixels()) {
        *out = Color::from_white_alpha(pixel.alpha());
    }
    Some(image)
}
