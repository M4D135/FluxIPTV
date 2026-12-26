//! Trailer player with independent lifetime. A trailer never changes the
//! playback history, resume time, timer or next episode of the main feature.
use super::*;
use discovery::{Clip, Route};
pub struct Trailer {
    routes: Vec<Clip>,
    current: usize,
    media: Option<player::MiniPlayer>,
}
impl App {
    pub fn trailers(&self, i: usize) -> Vec<Clip> {
        let provider = self
            .details
            .get(&i)
            .and_then(|d| d.trailer.as_deref())
            .and_then(discovery::route);
        let extra = self.extras.get(&i);
        discovery::ranked(
            extra.map(|e| e.clips.clone()).unwrap_or_default(),
            provider,
            self.language(),
            extra.map_or("", |x| x.original_language.as_str()),
        )
    }
    pub fn clip_button(&self, parent: &Element, i: usize, series: bool) {
        let found = self.trailers(i);
        if series && found.is_empty() {
            return;
        }
        let preview = styled(parent, "div", "preview-actions", "");
        let btn = sign(&preview, "trailer", "playbox", "Bande-annonce");
        toggle_class(&btn, "trailer-key", true);
        if found.is_empty() {
            attr(&btn, "disabled", "");
            styled(
                &preview,
                "span",
                "preview-note",
                &tr(if self.lookup_task.is_some() {
                    "Recherche…"
                } else {
                    "Pas de bande-annonce"
                }),
            );
        } else if found.len() > 1 {
            styled(
                &preview,
                "span",
                "preview-note",
                &format!("{} {}", found.len(), tr("versions")),
            );
        }
    }
    pub fn close_clip(&mut self) {
        if self.trailer.take().is_none() {
            return;
        }
        element("clip-stage").set_text_content(None);
        shut("clip-dialog");
        if shown("detail-dialog") {
            self.draw_detail();
            if let Some(b) = doc().get_element_by_id("trailer") {
                let _ = b.unchecked_into::<HtmlElement>().focus();
            }
        }
    }
    pub fn clip_action(&mut self, id: &str) -> bool {
        match id {
            "trailer" => {
                if let Some(i) = self.selected.filter(|i| self.visible(*i)) {
                    let routes = self.trailers(i);
                    if routes.is_empty() {
                        return true;
                    }
                    self.trailer = Some(Trailer {
                        routes,
                        current: 0,
                        media: None,
                    });
                    popup("clip-dialog");
                    self.play_clip(0)
                }
            }
            "clip-close" => self.close_clip(),
            "clip-next" => {
                if let Some(t) = &self.trailer {
                    self.play_clip((t.current + 1) % t.routes.len())
                }
            }
            "clip-prev" => {
                if let Some(t) = &self.trailer {
                    self.play_clip((t.current + t.routes.len() - 1) % t.routes.len())
                }
            }
            _ => return false,
        }
        true
    }
    fn play_clip(&mut self, n: usize) {
        let Some(t) = &mut self.trailer else { return };
        let Some(clip) = t.routes.get(n) else { return };
        t.media.take();
        t.current = n;
        let count = t.routes.len();
        text(
            "clip-name",
            &format!(
                "{} · {} / {} · {}",
                tr("Bande-annonce"),
                n + 1,
                count,
                tr(clip.source)
            ),
        );
        show("clip-prev", count > 1);
        show("clip-next", count > 1);
        let root = element("clip-stage");
        root.set_text_content(None);
        match &clip.route {
            Route::Youtube(id) => {
                let frame = append(&root, "iframe", "");
                attr(&frame, "title", &tr("Bande-annonce"));
                attr(
                    &frame,
                    "allow",
                    "autoplay; encrypted-media; picture-in-picture; fullscreen",
                );
                attr(&frame, "referrerpolicy", "strict-origin");
                attr(
                    &frame,
                    "src",
                    &format!("https://www.youtube-nocookie.com/embed/{id}?autoplay=1&rel=0"),
                );
                let link = append(&root, "a", &tr("Ouvrir sur YouTube"));
                attr(
                    &link,
                    "href",
                    &format!("https://www.youtube.com/watch?v={id}"),
                );
                attr(&link, "target", "_blank");
                attr(&link, "rel", "noopener noreferrer");
            }
            Route::Stream(url) => {
                t.media = player::MiniPlayer::trailer(&root, url);
                if t.media.is_none() {
                    append(&root, "p", &tr("Cette bande-annonce est indisponible."));
                }
            }
        }
        let _ = element("clip-close").focus();
    }
    pub fn clip_tick(&mut self) {
        let Some(t) = self.trailer.as_ref() else {
            return;
        };
        let Some(m) = &t.media else { return };
        if m.ended() {
            self.close_clip();
            return;
        }
        if !m.unavailable() {
            return;
        }
        if t.current + 1 < t.routes.len() {
            self.play_clip(t.current + 1)
        } else {
            if let Some(t) = &mut self.trailer {
                t.media.take();
            }
            element("clip-stage")
                .set_text_content(Some(&tr("Cette bande-annonce est indisponible.")))
        }
    }
}
