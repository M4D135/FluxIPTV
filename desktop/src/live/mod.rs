//! One upstream HTTP response per channel, independent readers over the
//! rolling window. Stop wakes the blocked reader before libVLC joins it.
mod transport;
use std::ffi::c_void;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Condvar, Mutex,
};
use std::time::{Duration, Instant};
use tokio::sync::oneshot;
use transport::{History, Packet, Splitter, N};

#[derive(Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    Off,
    #[default]
    QuarterHour,
    Extended,
}
impl Mode {
    fn accepts(self, url: &str) -> bool {
        self != Self::Off
            && url::Url::parse(url).is_ok_and(|u| {
                matches!(u.scheme(), "https" | "http")
                    && u.path()
                        .rsplit_once('.')
                        .is_some_and(|(_, s)| s.eq_ignore_ascii_case("ts"))
            })
    }
}

struct Queue {
    history: History,
    arrival: Option<Instant>,
    ended: bool,
    joins: usize,
}
struct Shared {
    queue: Mutex<Queue>,
    ready: Condvar,
    /// Names the channel without keeping its address.
    key: u64,
}
impl Shared {
    fn new(mode: Mode) -> Self {
        let history = if mode == Mode::Extended {
            History::new(1 << 21, u64::MAX)
        } else {
            History::new(1 << 20, 900_000)
        };
        Self {
            queue: Mutex::new(Queue {
                history,
                arrival: None,
                ended: false,
                joins: 0,
            }),
            ready: Condvar::new(),
            key: 0,
        }
    }
    fn finish(&self) {
        let mut state = self.queue.lock().unwrap();
        state.ended = true;
        self.ready.notify_all();
    }
}

pub struct Feed {
    shared: Arc<Shared>,
    _cancel: Option<oneshot::Sender<()>>,
    cushion: Duration,
}
impl Feed {
    pub fn open(url: &str, mode: Mode, cache: u32) -> Option<Self> {
        if !mode.accepts(url) {
            return None;
        }
        let shared = Arc::new(Shared {
            key: crate::engine::key(url),
            ..Shared::new(mode)
        });
        let queue = shared.clone();
        let addr = url.to_owned();
        let (tx, rx) = oneshot::channel();
        std::thread::Builder::new()
            .name("dock-live".into())
            .spawn(move || {
                if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    rt.block_on(async move {
                        let mut stream = Box::pin(receive(&queue, &addr));
                        let mut cancel = rx;
                        std::future::poll_fn(|cx| {
                            use std::future::Future;
                            if std::pin::Pin::new(&mut cancel).poll(cx).is_ready() {
                                return std::task::Poll::Ready(());
                            }
                            stream.as_mut().poll(cx)
                        })
                        .await;
                        queue.finish();
                    });
                } else {
                    queue.finish()
                }
            })
            .ok()?;
        Some(Self {
            shared,
            _cancel: Some(tx),
            cushion: Duration::from_millis(cache.min(5000) as u64),
        })
    }
    pub fn window(&self) -> Option<(u64, u64, usize)> {
        let queue = self.shared.queue.lock().ok()?;
        let (a, b) = queue.history.window()?;
        Some((a, b, queue.joins))
    }
    pub fn reader(&self, at: Option<u64>) -> Arc<Reader> {
        self.shared.reader(at, self.cushion)
    }
}
impl Shared {
    fn reader(self: &Arc<Self>, at: Option<u64>, cushion: Duration) -> Arc<Reader> {
        let q = self.queue.lock().unwrap();
        let point = at.and_then(|ms| q.history.start(ms));
        let start = point.as_ref().map_or(0, |p| p.ms);
        let first = Cursor {
            offset: point.as_ref().map_or(q.history.first(), |p| p.packet) * N as u64,
            prefix: point.map_or_else(|| Arc::from([]), |p| p.tables),
            delivered: 0,
            cushion: if at.is_some() {
                Duration::ZERO
            } else {
                cushion
            },
        };
        drop(q);
        Reader::new(self, first, start)
    }
}
#[derive(Clone)]
struct Cursor {
    offset: u64,
    prefix: Arc<[u8]>,
    delivered: usize,
    cushion: Duration,
}
pub struct Reader {
    shared: Arc<Shared>,
    first: Cursor,
    cursor: Mutex<Cursor>,
    stop: AtomicBool,
    pub start: u64,
}
impl Reader {
    fn new(shared: &Arc<Shared>, first: Cursor, start: u64) -> Arc<Self> {
        Arc::new(Self {
            shared: shared.clone(),
            cursor: Mutex::new(first.clone()),
            first,
            stop: AtomicBool::new(false),
            start,
        })
    }
    /// Channel identity, shared by all its readers.
    pub fn key(&self) -> u64 {
        self.shared.key
    }
    /// Independent reader starting over from the same byte.
    pub fn again(&self) -> Arc<Self> {
        Self::new(&self.shared, self.first.clone(), self.start)
    }
    /// Independent reader at the last access point before `ms`.
    pub fn at(&self, ms: u64) -> Arc<Self> {
        self.shared.reader(Some(ms), Duration::ZERO)
    }
    pub fn cancel(&self) {
        let _guard = self.shared.queue.lock().unwrap_or_else(|e| e.into_inner());
        self.stop.store(true, Ordering::Release);
        self.shared.ready.notify_all();
    }
    pub fn read(&self, out: &mut [u8]) -> usize {
        let mut c = self.cursor.lock().unwrap();
        let mut q = self.shared.queue.lock().unwrap();
        loop {
            if self.stop.load(Ordering::Acquire) || out.is_empty() {
                return 0;
            }
            let h = &q.history;
            if c.offset / (N as u64) < h.first() {
                // Restart the decoder at a valid keyframe after a long pause.
                return 0;
            }
            if c.delivered < c.prefix.len() {
                let n = out.len().min(c.prefix.len() - c.delivered);
                out[..n].copy_from_slice(&c.prefix[c.delivered..c.delivered + n]);
                c.delivered += n;
                return n;
            }
            let wait = c
                .cushion
                .saturating_sub(q.arrival.map_or(Duration::ZERO, |a| a.elapsed()));
            if q.ended || wait.is_zero() || h.ms() >= c.cushion.as_millis() as u64 {
                let mut n = 0;
                while n < out.len() {
                    let Some(packet) = h.packet(c.offset / N as u64) else {
                        break;
                    };
                    let from = (c.offset % N as u64) as usize;
                    let size = (N - from).min(out.len() - n);
                    out[n..n + size].copy_from_slice(&packet[from..from + size]);
                    c.offset += size as u64;
                    n += size;
                }
                if n > 0 || q.ended {
                    return n;
                }
            }
            q = self
                .shared
                .ready
                .wait_timeout(q, Duration::from_millis(100))
                .unwrap()
                .0;
        }
    }
}
/// libVLC 3 media callback. The player retains the Arc until synchronous
/// stop and media release. libVLC supplies the output buffer for this call.
pub unsafe extern "C" fn read(opaque: *mut c_void, output: *mut u8, len: usize) -> isize {
    if opaque.is_null() || output.is_null() || len > isize::MAX as usize {
        return -1;
    }
    std::panic::catch_unwind(|| {
        let reader = &*opaque.cast::<Reader>();
        reader.read(std::slice::from_raw_parts_mut(output, len)) as isize
    })
    .unwrap_or(-1)
}

async fn receive(shared: &Shared, url: &str) {
    let Ok(client) = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(8))
        .read_timeout(Duration::from_secs(12))
        .referer(false)
        .no_gzip()
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
    else {
        return;
    };
    let mut retries = 0;
    loop {
        let mut stream = match client.get(url).send().await {
            Ok(r) if r.status().is_success() => r,
            _ => return,
        };
        let mut split = Splitter::default();
        let mut received = 0usize;
        let (before, mut seam) = {
            let q = shared.queue.lock().unwrap();
            (q.history.next, Seam::new(&q.history))
        };
        while let Ok(Some(bytes)) = stream.chunk().await {
            for chunk in bytes.chunks(64 * 1024) {
                received = received.saturating_add(chunk.len());
                let mut q = shared.queue.lock().unwrap();
                split.append(chunk, |p| {
                    if seam.accept(&p) {
                        if before > 0 && q.history.next == before {
                            q.joins += 1;
                        }
                        q.history.push(p);
                        q.arrival.get_or_insert_with(Instant::now);
                    }
                });
                if before == 0 && received > 65536 && q.history.next == 0 {
                    return;
                }
                if seam.expired() {
                    return;
                }
                shared.ready.notify_all();
            }
            tokio::task::yield_now().await;
        }
        // Never concatenate different programmes at an arbitrary byte. If the
        // overlap is absent, session recovery reopens the decoder instead.
        {
            let q = shared.queue.lock().unwrap();
            if q.history.next == before || q.history.window().is_none() {
                return;
            }
            if q.history.next - before > 4096 {
                retries = 0;
            }
        }
        if retries >= 2 {
            return;
        }
        retries += 1;
        tokio::time::sleep(Duration::from_millis(150 * retries)).await;
    }
}

// A connection can start behind the last complete packet. Wait for 16
// consecutive identical packets, including payload, before appending. A
// programme/clock change or no suitable match forces a fresh decoder.
struct Seam {
    old: Vec<Packet>,
    prefix: [usize; 16],
    offset: usize,
    seen: usize,
    joined: bool,
    started: Instant,
}
impl Seam {
    fn new(h: &History) -> Self {
        let old: Vec<_> = (h.next.saturating_sub(16)..h.next)
            .filter_map(|i| h.packet(i).copied())
            .collect();
        let useful = old
            .iter()
            .filter(|p| matches!(transport::pid(p), 0x20..=0x1ffe) && p[3] & 16 != 0)
            .count();
        let old = if old.len() == 16 && useful >= 4 {
            old
        } else {
            vec![]
        };
        // Preserve the longest matching suffix when the prefix repeats.
        let mut prefix = [0; 16];
        for i in 1..old.len() {
            let mut k = prefix[i - 1];
            while k > 0 && old[i] != old[k] {
                k = prefix[k - 1];
            }
            prefix[i] = k + usize::from(old[i] == old[k]);
        }
        Self {
            old,
            prefix,
            offset: 0,
            seen: 0,
            joined: h.next == 0,
            started: Instant::now(),
        }
    }
    fn accept(&mut self, packet: &Packet) -> bool {
        if self.joined {
            return true;
        }
        self.seen += N;
        while self.offset > 0 && self.old[self.offset] != *packet {
            self.offset = self.prefix[self.offset - 1];
        }
        if self.old.get(self.offset) == Some(packet) {
            self.offset += 1;
            self.joined = self.offset == self.old.len();
        }
        false
    }
    fn expired(&self) -> bool {
        !self.joined
            && (self.old.is_empty()
                || self.seen >= 16 * 1024 * 1024
                || self.started.elapsed() >= Duration::from_secs(8))
    }
}

/// Original local, silent H.264 fixtures. No HTTP request and no source stored.
pub fn demonstration() -> Feed {
    let shared = Arc::new(Shared::new(Mode::QuarterHour));
    {
        let mut q = shared.queue.lock().unwrap();
        let mut split = Splitter::default();
        for segment in [
            &include_bytes!("../../tests/data/direct-0.mpegts")[..],
            &include_bytes!("../../tests/data/direct-1.mpegts")[..],
            &include_bytes!("../../tests/data/direct-2.mpegts")[..],
        ] {
            split.append(segment, |p| q.history.push(p))
        }
    }
    shared.finish();
    Feed {
        shared,
        _cancel: None,
        cushion: Duration::ZERO,
    }
}

/// Recorded channel, received at its own pace. Servers often send the last
/// seconds at once, here the first `ahead` milliseconds.
pub fn replay(recording: Vec<u8>, ahead: u64, cache: u32) -> Feed {
    let shared = Arc::new(Shared::new(Mode::QuarterHour));
    let queue = shared.clone();
    std::thread::spawn(move || {
        let start = Instant::now();
        let mut split = Splitter::default();
        for chunk in recording.chunks(7 * N) {
            let mut q = queue.queue.lock().unwrap();
            while q.history.ms() > start.elapsed().as_millis() as u64 + ahead {
                drop(q);
                // Nobody listens any more.
                if Arc::strong_count(&queue) == 1 {
                    return;
                }
                std::thread::sleep(Duration::from_millis(5));
                q = queue.queue.lock().unwrap();
            }
            split.append(chunk, |p| q.history.push(p));
            q.arrival.get_or_insert_with(Instant::now);
            queue.ready.notify_all();
        }
        queue.finish();
    });
    Feed {
        shared,
        _cancel: None,
        cushion: Duration::from_millis(cache.into()),
    }
}

pub fn verify() -> Result<(), String> {
    let ctx = eframe::egui::Context::default();
    let feed = demonstration();
    let mut samples = Vec::new();
    for at in [0, 4000, 2000, 0, u64::MAX] {
        let reader = feed.reader(Some(at));
        let start = reader.start;
        let p = crate::engine::Player::buffered(&ctx, 0, reader)?;
        let time = Instant::now();
        let mut frame = vec![];
        while time.elapsed() < Duration::from_secs(8) {
            if let Some(pic) = p.picture() {
                pic.rgba(&mut frame, false);
                if frame.is_empty() {
                    return Err("Image vide".into());
                }
                println!(
                    "Lecture locale à {start} ms · {} × {} · première image en {} ms · {}",
                    pic.w,
                    pic.h,
                    time.elapsed().as_millis(),
                    p.engine()
                );
                break;
            }
            std::thread::sleep(Duration::from_millis(6));
        }
        if frame.is_empty() {
            return Err(format!("Aucune image à {start} ms"));
        }
        samples.push((start, frame));
    }
    if samples[0].0 != 0
        || samples[1].0 != 4000
        || samples[2].0 != 2000
        || samples[3].0 != 0
        || samples[4].0 != 4000
        || samples[0].1 == samples[1].1
    {
        return Err("Ordre de reprise incohérent".into());
    }
    println!("PASS MPEG-TS · 5 ouvertures locales sans requête réseau");
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/unit/live.rs"]
mod tests;
