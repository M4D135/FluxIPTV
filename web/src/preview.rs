//! Live programme line and a small seek preview built from already decoded frames.
//! No second connection, pixel read-back, persistence or additional media decoder.
use super::*;
use std::collections::VecDeque;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

#[derive(Default)]
pub struct Frames(VecDeque<(f64, HtmlCanvasElement)>);

impl Frames {
    pub fn capture(&mut self, media: &HtmlVideoElement) -> Option<()> {
        let pos = media.current_time();
        if !pos.is_finite()
            || media.seeking()
            || media.paused()
            || media.video_width() == 0
            || media.video_height() == 0
            || media.ready_state() < 3
            || self.0.iter().any(|(t, _)| (pos - t).abs() < 8.)
        {
            return None;
        }
        let canvas: HtmlCanvasElement = doc().create_element("canvas").ok()?.dyn_into().ok()?;
        canvas.set_width(160);
        canvas.set_height(90);
        let surface: CanvasRenderingContext2d = canvas.get_context("2d").ok()??.dyn_into().ok()?;
        let scale = (160. / media.video_width() as f64).min(90. / media.video_height() as f64);
        let w = media.video_width() as f64 * scale;
        let h = media.video_height() as f64 * scale;
        surface
            .draw_image_with_html_video_element_and_dw_and_dh(
                media,
                (160. - w) / 2.,
                (90. - h) / 2.,
                w,
                h,
            )
            .ok()?;
        if self.0.len() >= 64 {
            self.0.pop_front();
        }
        self.0.push_back((pos, canvas));
        Some(())
    }
    pub fn show(&self, pos: f64) {
        let target = element("thumbnail");
        target.set_text_content(None);
        let frame = self
            .0
            .iter()
            .rev()
            .filter(|(t, _)| *t <= pos + 1. && pos - t <= 10.)
            .min_by(|a, b| (pos - a.0).abs().total_cmp(&(pos - b.0).abs()));
        let mut label = elapsed(pos);
        if let Some((at, frame)) = frame {
            attr(
                frame,
                "aria-label",
                &tr("Aperçu à %@").replace("%@", &elapsed(*at)),
            );
            let _ = target.append_child(frame);
        } else {
            label.push_str(" · ");
            label.push_str(&tr("Aperçu indisponible"));
        }
        append(&target, "span", &label);
    }
}
impl App {
    pub fn line_up(&self, live: Option<usize>) {
        let root = element("play-programme");
        let t = now() / 1000;
        let events = live.map(|i| self.programmes(i)).unwrap_or_default();
        let (current, next) = epg::now_next(events, t);
        if current.is_none() && next.is_none() {
            if !root.hidden() || root.has_child_nodes() {
                root.set_hidden(true);
                root.set_text_content(None);
            }
            return;
        }
        let label = current
            .map(|p| {
                format!(
                    "{} – {}",
                    local_time(p.start, false),
                    local_time(p.end, false)
                )
            })
            .unwrap_or_default();
        let after = next
            .map(|p| {
                format!(
                    "{} : {} · {}",
                    tr("À suivre"),
                    p.title,
                    local_time(p.start, false)
                )
            })
            .unwrap_or_default();
        let summary = format!("{}{label}{after}", current.map_or("", |p| p.title.as_str()));
        if !root.hidden() && root.text_content().as_deref() == Some(&summary) {
            return;
        }
        root.set_hidden(false);
        root.set_text_content(None);
        if let Some(p) = current {
            append(&root, "strong", &p.title);
            append(&root, "span", &label);
        }
        if !after.is_empty() {
            append(&root, "small", &after);
        }
    }
}
