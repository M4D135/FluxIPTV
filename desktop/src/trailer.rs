//! Playing the preview never updates a movie's bookmark or playback history.
use super::*;
use dock_core::discovery::{Film, Route};
use std::io::Read;

#[derive(Default)]
pub struct Trailer {
    pub lookup: Pending<String>,
    pub message: String,
    pub stream: Option<String>,
    pub session: Option<Session>,
}
fn search(film: Film, english: bool) -> Result<String, String> {
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "Recherche indisponible")?;
    let terms = film.store_terms();
    if terms.is_empty() {
        return Err("Titre non reconnu.".into());
    }
    let mut answered = false;
    for country in if english {
        ["US", "GB", "FR"]
    } else {
        ["FR", "CA", "US"]
    } {
        for term in terms.iter().take(2) {
            let address = dock_core::discovery::url(
                "https://itunes.apple.com/search",
                &[
                    ("term", term),
                    ("country", country),
                    ("media", "movie"),
                    ("entity", "movie"),
                    ("limit", "12"),
                ],
            );
            let Ok(resp) = client
                .get(address)
                .send()
                .and_then(|r| r.error_for_status())
            else {
                continue;
            };
            let Ok(data) = serde_json::from_reader::<_, serde_json::Value>(resp.take(1024 * 1024))
            else {
                continue;
            };
            answered = true;
            if let Some(Route::Stream(s)) = film.match_store(&data) {
                return Ok(s);
            }
        }
    }
    Err(if answered {
        "Aucune bande-annonce certaine pour ce film."
    } else {
        "La recherche de bande-annonce a échoué."
    }
    .into())
}
impl Trailer {
    pub fn start_search(
        &mut self,
        ctx: &Context,
        item: &Item,
        metadata: Option<&MovieInfo>,
        english: bool,
    ) {
        let mut film = Film::default();
        film.add(&item.title);
        if let Some(m) = metadata {
            film.add(&m.original_title);
            film.year = film.year.or_else(|| m.release_date.get(..4)?.parse().ok());
        }
        self.message.clear();
        self.lookup = Some(task(ctx, move || search(film, english)));
    }
    pub fn poll(&mut self, ctx: &Context, library: &Library) {
        if let Some(result) = finished(&mut self.lookup) {
            match result {
                Ok(url) => self.stream = Some(url),
                Err(e) => self.message = e,
            }
        }
        if let Some(s) = self.session.as_mut() {
            let ended = s.update(ctx, library);
            if s.error {
                self.message = "Impossible de lire la bande-annonce.".into();
            }
            if ended || s.error {
                self.session = None;
            }
        }
    }
    pub fn start(&mut self, ctx: &Context, item: &Item, url: String, lib: &Library, cache: u32) {
        self.message.clear();
        let clip = Item {
            id: format!("trailer-{}", item.id),
            title: format!("Bande-annonce · {}", item.title),
            url,
            kind: Kind::Movie,
            ..Default::default()
        };
        match Session::new(ctx, clip, lib, 0, cache) {
            Ok(session) => self.session = Some(session),
            Err(e) => self.message = e,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delayed_answer_cannot_attach_to_next_movie() {
        let mut app = Dock::default();
        let (tx, rx) = channel();
        app.trailer.lookup = Some(rx);
        app.dismiss_details();
        assert!(tx.send(Ok("ignored".into())).is_err());
    }
    #[test]
    fn trailer_must_match_movie_year_and_origin() {
        let mut f = Film::default();
        f.add("Soleil (2021)");
        let result = |year: u32, host: &str| serde_json::json!({"results":[{"kind":"feature-movie","trackName":"Soleil","releaseDate":format!("{year}-01-01"),"previewUrl":format!("https://{host}/a.mp4")}]});
        assert!(f.match_store(&result(2021, "video.apple.com")).is_some());
        assert!(f.match_store(&result(1980, "video.apple.com")).is_none());
        assert!(f
            .match_store(&result(2021, "video.apple.com.invalid"))
            .is_none());
    }
}
