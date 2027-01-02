//! Chemin commun aux deux applications TV. Le décodeur ne reçoit que des
//! sources déjà autorisées par le lecteur. Aucune adresse dans les erreurs.
use std::io::{self, Cursor, Read, Seek, SeekFrom};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Mutex, OnceLock,
};
use std::time::Duration;
use vibe_lib::{MediaSource, Origin, Player, Source, State};

pub struct Clip(pub &'static [u8]);
impl Origin for Clip {
    fn open(&self) -> vibe_lib::Result<Box<dyn MediaSource>> {
        Ok(Box::new(Cursor::new(self.0)))
    }
    fn extension(&self) -> Option<&str> {
        Some(if self.0.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
            "mkv"
        } else {
            "mp4"
        })
    }
}

pub fn clip(bytes: &'static [u8]) -> Source {
    Source::File(Arc::new(Clip(bytes)))
}

/// Les commandes avancées restent accessibles via le lecteur de secours.
fn simple_tracks(tracks: &[vibe_lib::TrackInfo]) -> bool {
    use vibe_lib::TrackKind;
    !tracks.iter().any(|t| t.kind == TrackKind::Subtitle)
        && tracks.iter().filter(|t| t.kind == TrackKind::Audio).count() <= 1
}

#[derive(Default)]
pub struct PictureBuffer {
    pub pixels: Vec<u32>,
    pub width: usize,
    pub height: usize,
}
impl PictureBuffer {
    fn storage(&mut self, count: usize) -> Result<(), ()> {
        if self.pixels.len() == count {
            return Ok(());
        }
        // Un changement de définition peut laisser un tampon UHD de 32 Mio
        // pour une chaîne HD. Ne le renouveler que si le gain est important.
        let cap = self.pixels.capacity();
        if cap / 2 >= count && cap - count >= 2 * 1024 * 1024 {
            self.pixels = Vec::new();
        }
        self.pixels
            .try_reserve_exact(count.saturating_sub(self.pixels.len()))
            .map_err(|_| ())?;
        self.pixels.resize(count, 0);
        Ok(())
    }

    pub fn format(&self, player: &Player) -> String {
        let audio = match player.pcm_channels() {
            8 => " · PCM 7.1",
            6 => " · PCM 5.1",
            2 => " · Stéréo",
            _ => "",
        };
        format!("{} × {}{}", self.width, self.height, audio)
    }
    #[cfg(any(not(target_os = "tvos"), test))]
    pub fn next(&mut self, player: &Player) -> Result<bool, ()> {
        self.next_with(player, |_| false)
    }

    /// Essayer la sortie native après les contrôles communs. Si elle
    /// accepte l’image, pixels reste vide. Sinon convertir la même image.
    pub fn next_with(
        &mut self,
        player: &Player,
        present: impl FnOnce(&vibe_lib::Picture) -> bool,
    ) -> Result<bool, ()> {
        if player.state() == State::Failed || player.interrupted() || player.captions() {
            return Err(());
        }
        let Some(p) = player.picture() else {
            return Ok(false);
        };
        // Player::picture() retire la nouvelle image du lecteur. Une fois
        // les pixels écrits, rien ne doit retenir les trois plans source.
        if self.width == 0 && !simple_tracks(&player.tracks()) {
            return Err(());
        }
        let (w, h) = (p.width(), p.height());
        if w == 0 || h == 0 || w.max(h) > 3840 || w.min(h) > 2160 {
            return Err(());
        }
        if present(&p) {
            self.pixels = Vec::new();
        } else {
            self.storage(w * h)?;
            p.write_rgba(&mut self.pixels).map_err(|_| ())?;
        }
        self.width = w;
        self.height = h;
        Ok(true)
    }
}

/// HTTP(S) progressif uniquement. HLS, redirections, liens signés temporaires
/// sans accès par plages et réponses non repositionnables restent au relais.
pub fn movie(address: &str) -> Option<Source> {
    let url = reqwest::Url::parse(address).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || !url.has_host()
    {
        return None;
    }
    let extension = match url.path().rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
        "mp4" | "m4v" => "mp4",
        "mkv" => "mkv",
        _ => return None,
    };
    Some(Source::File(Arc::new(Remote {
        state: Arc::new(Resource {
            url,
            client: OnceLock::new(),
            stamp: Mutex::new(None),
            epoch: AtomicU64::new(0),
        }),
        extension,
    })))
}
struct Remote {
    state: Arc<Resource>,
    extension: &'static str,
}
struct Resource {
    url: reqwest::Url,
    client: OnceLock<reqwest::blocking::Client>,
    stamp: Mutex<Option<(u64, Option<reqwest::header::HeaderValue>)>>,
    epoch: AtomicU64,
}
impl Origin for Remote {
    fn extension(&self) -> Option<&str> {
        Some(self.extension)
    }
    fn cancel(&self) {
        self.state.epoch.fetch_add(1, Ordering::Relaxed);
    }
    fn open(&self) -> vibe_lib::Result<Box<dyn MediaSource>> {
        let res = &self.state;
        if res.client.get().is_none() {
            let c = reqwest::blocking::Client::builder()
                .connect_timeout(Duration::from_secs(3))
                .timeout(Duration::from_secs(6))
                .redirect(reqwest::redirect::Policy::none())
                .no_gzip()
                .build()
                .map_err(|_| io::Error::other("Transport indisponible"))?;
            let _ = res.client.set(c);
        }
        let mut r = Pages {
            state: res.clone(),
            epoch: res.epoch.load(Ordering::Relaxed),
            at: 0,
            size: None,
            start: 0,
            bytes: Vec::new(),
        };
        r.fill()?;
        Ok(Box::new(r))
    }
}
const PAGE: u64 = 512 * 1024;
struct Pages {
    state: Arc<Resource>,
    epoch: u64,
    at: u64,
    size: Option<u64>,
    start: u64,
    bytes: Vec<u8>,
}
fn invalid() -> io::Error {
    io::Error::other("Plage vidéo indisponible")
}
fn range(s: &str, at: u64) -> io::Result<(u64, u64)> {
    let (interval, len) = s
        .strip_prefix("bytes ")
        .and_then(|v| v.split_once('/'))
        .ok_or_else(invalid)?;
    let (a, b) = interval.split_once('-').ok_or_else(invalid)?;
    let num = |n: &str| n.parse::<u64>().map_err(|_| invalid());
    let (start, end, total) = (num(a)?, num(b)?, num(len)?);
    if start != at || end < start || end >= total || end - start >= PAGE || total > i64::MAX as u64
    {
        return Err(invalid());
    }
    Ok((end - start + 1, total))
}
impl Pages {
    fn live(&self) -> io::Result<()> {
        if self.epoch != self.state.epoch.load(Ordering::Relaxed) {
            return Err(invalid());
        }
        Ok(())
    }
    fn fill(&mut self) -> io::Result<()> {
        use reqwest::header::{ACCEPT_ENCODING, CONTENT_RANGE, ETAG, LAST_MODIFIED, RANGE};
        self.live()?;
        let end = self
            .at
            .saturating_add(PAGE - 1)
            .min(self.size.unwrap_or(u64::MAX) - 1);
        let response = self
            .state
            .client
            .get()
            .ok_or_else(invalid)?
            .get(self.state.url.clone())
            .header(RANGE, format!("bytes={}-{}", self.at, end))
            .header(ACCEPT_ENCODING, "identity")
            .send()
            .map_err(|_| invalid())?;
        if response.status() != reqwest::StatusCode::PARTIAL_CONTENT {
            return Err(invalid());
        }
        let headers = response.headers();
        let (n, len) = range(
            headers
                .get(CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .ok_or_else(invalid)?,
            self.at,
        )?;
        let stamp = (
            len,
            headers
                .get(ETAG)
                .or_else(|| headers.get(LAST_MODIFIED))
                .cloned(),
        );
        {
            let mut first = self.state.stamp.lock().map_err(|_| invalid())?;
            if first.get_or_insert_with(|| stamp.clone()) != &stamp {
                return Err(invalid());
            }
        }
        let mut page = std::mem::take(&mut self.bytes);
        page.clear();
        page.reserve(n as usize + 1);
        response
            .take(n + 1)
            .read_to_end(&mut page)
            .map_err(|_| invalid())?;
        self.live()?;
        if page.len() != n as usize {
            return Err(invalid());
        }
        self.start = self.at;
        self.bytes = page;
        self.size = Some(len);
        Ok(())
    }
}
impl Read for Pages {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        self.live()?;
        if out.is_empty() || self.size.is_some_and(|len| self.at >= len) {
            return Ok(0);
        }
        if self.at < self.start || self.at - self.start >= self.bytes.len() as u64 {
            self.fill()?
        }
        let n = (&self.bytes[(self.at - self.start) as usize..]).read(out)?;
        self.at += n as u64;
        Ok(n)
    }
}
impl Seek for Pages {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.live()?;
        self.at = match pos {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::Current(n) => self.at.checked_add_signed(n),
            SeekFrom::End(n) => self.size.and_then(|len| len.checked_add_signed(n)),
        }
        .ok_or_else(invalid)?;
        Ok(self.at)
    }
}
impl MediaSource for Pages {
    fn is_seekable(&self) -> bool {
        true
    }
    fn byte_len(&self) -> Option<u64> {
        self.size
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_film_ranges() {
        assert_eq!(range("bytes 8-11/12", 8).unwrap(), (4, 12));
        for v in [
            "bytes 0-0/0",
            "bytes 0-99/99",
            "bytes 8-10/22",
            "bytes 0-524288/999999",
            "bytes 0-2/*",
            "bad",
        ] {
            assert!(range(v, 0).is_err());
        }
        assert!(movie("https://example.org/a.MP4?v=2").is_some());
        assert!(movie("https://example.org/a.mkv").is_some());
        for v in [
            "file:///tmp/x.mp4",
            "https://example.org/live.m3u8",
            "https://user@example.org/a.mp4",
            "https://example.org/a.ts",
        ] {
            assert!(movie(v).is_none())
        }
    }
    #[test]
    fn tv_storage_reuses_equal_frames_and_releases_excess_on_downshift() {
        let mut frame = PictureBuffer::default();
        frame.storage(3840 * 2160).unwrap();
        let base = frame.pixels.as_ptr();
        frame.pixels[0] = 123;
        frame.storage(3840 * 2160).unwrap();
        assert_eq!(frame.pixels.as_ptr(), base);
        assert_eq!(frame.pixels[0], 123);
        frame.storage(1920 * 1080).unwrap();
        assert_eq!(frame.pixels.len(), 1920 * 1080);
        assert!(frame.pixels.capacity() < 3840 * 2160 / 2);
        frame.storage(3840 * 2160).unwrap();
        assert_eq!(frame.pixels.len(), 3840 * 2160);
    }

    #[test]
    fn native_display_can_return_to_rgba_without_losing_a_frame() {
        let p = Player::open(
            clip(include_bytes!("../tvos/mire.mp4")),
            vibe_lib::Settings {
                silent: true,
                ..Default::default()
            },
            || {},
        )
        .unwrap();
        let mut frame = PictureBuffer::default();
        let start = std::time::Instant::now();
        for accept in [false, true, false] {
            let mut size = None;
            while !frame
                .next_with(&p, |pic| {
                    size = Some((pic.width(), pic.height()));
                    accept
                })
                .unwrap()
            {
                assert!(start.elapsed() < Duration::from_secs(10));
                std::thread::sleep(Duration::from_millis(2));
            }
            assert_eq!(size, Some((frame.width, frame.height)));
            if accept {
                assert_eq!(frame.pixels.capacity(), 0);
            } else {
                assert_eq!(frame.pixels.len(), frame.width * frame.height);
            }
        }
    }

    #[test]
    fn tv_clip_and_picture() {
        use std::{thread::sleep, time::Instant};
        let clips: [&[u8]; 7] = [
            include_bytes!("../tvos/mire.mp4"),
            include_bytes!("../android/res/raw/cinema.mp4"),
            include_bytes!("../android/res/raw/series.mp4"),
            include_bytes!("../tvos/tests/media/avc.mp4"),
            include_bytes!("../tvos/tests/media/hevc.mp4"),
            include_bytes!("../tvos/tests/media/uhd264-6.mkv"),
            include_bytes!("../tvos/tests/media/uhd265-8.mkv"),
        ];
        for raw in clips {
            let p = Player::open(
                clip(raw),
                vibe_lib::Settings {
                    silent: true,
                    ..Default::default()
                },
                || {},
            )
            .unwrap();
            let start = Instant::now();
            let mut frame = PictureBuffer::default();
            loop {
                let result = frame.next(&p);
                assert!(result.is_ok(), "{:?}", p.failure());
                if result.unwrap() {
                    break;
                }
                assert!(
                    start.elapsed() < Duration::from_secs(25),
                    "{:?}",
                    p.failure()
                );
                sleep(Duration::from_millis(5));
            }
            assert!(
                frame.width > 0 && frame.height > 0 && frame.pixels.iter().all(|v| v >> 24 == 255)
            );
            assert_eq!(frame.width * frame.height, frame.pixels.len());
            assert!(!frame.format(&p).is_empty());
            if Clip(raw).extension() == Some("mkv") {
                assert_eq!((frame.width, frame.height), (3840, 2160));
                let edge = frame.pixels.last().unwrap().to_le_bytes();
                assert!(edge[..3].iter().all(|v| *v > 200), "{edge:?}");
                let rgb = frame.pixels[10 * 3840 + 10].to_le_bytes();
                assert!(rgb[2] > rgb[0], "{rgb:?}");
            }
            if Clip(raw).extension() == Some("mkv") {
                for target in [1100, 2100] {
                    p.pause(true);
                    p.seek(target);
                    p.pause(false);
                    let since = Instant::now();
                    loop {
                        assert_ne!(p.state(), State::Failed, "{:?}", p.failure());
                        if p.position() >= target + 40 && p.state() == State::Playing {
                            break;
                        }
                        assert!(
                            since.elapsed() < Duration::from_secs(20),
                            "Saut à {target} ms"
                        );
                        sleep(Duration::from_millis(5));
                    }
                }
            }
            p.pause(true);
            p.seek(500);
            p.pause(false);
            p.stop();
        }
    }
    #[test]
    fn bounded_cache_seek_and_cancel() {
        let remote = Remote {
            state: Arc::new(Resource {
                url: "https://example.org/a.mp4".parse().unwrap(),
                client: OnceLock::new(),
                stamp: Mutex::new(None),
                epoch: AtomicU64::new(0),
            }),
            extension: "mp4",
        };
        let mut s = Pages {
            state: remote.state.clone(),
            epoch: 0,
            at: 0,
            size: Some(5),
            start: 0,
            bytes: b"abcde".to_vec(),
        };
        let mut buf = [0; 8];
        assert_eq!(s.seek(SeekFrom::End(-2)).unwrap(), 3);
        assert_eq!(s.read(&mut buf).unwrap(), 2);
        assert_eq!(&buf[..2], b"de");
        assert_eq!(s.read(&mut buf).unwrap(), 0);
        assert!(s.seek(SeekFrom::Current(-6)).is_err());
        assert_eq!(s.seek(SeekFrom::Start(1)).unwrap(), 1);
        assert_eq!(s.read(&mut buf).unwrap(), 4);
        assert_eq!(&buf[..4], b"bcde");
        remote.cancel();
        assert!(s.seek(SeekFrom::Start(0)).is_err());
        assert!(s.read(&mut buf).is_err());
    }
    #[test]
    fn keep_track_selection_and_captions() {
        use vibe_lib::TrackKind::*;
        let track = |kind| vibe_lib::TrackInfo {
            kind,
            id: 1,
            name: None,
            language: None,
            priority: Some(0),
            designated: true,
            refusal: None,
        };
        assert!(simple_tracks(&[track(Video), track(Audio)]));
        assert!(simple_tracks(&[track(Video)]));
        assert!(!simple_tracks(&[track(Audio), track(Video), track(Audio)]));
        assert!(!simple_tracks(&[track(Video), track(Subtitle)]));
    }
}
