//! One ephemeral session per live MPEG-TS channel. Changing position
//! replaces only the reader and VLC decoder, never opens a second connection.
use super::*;
use dock_tv::pcr::{Continuation, Opening, Part, PcrBias};
use dock_tv::transport::{Cursor, Reserve};
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Condvar, LazyLock, Mutex, Once, Weak,
};
use std::time::Duration;
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFStreamCreateBoundPair(a: Obj, reader: *mut Obj, writer: *mut Obj, size: isize);
    fn CFReadStreamClose(stream: Obj);
    fn CFWriteStreamOpen(stream: Obj) -> bool;
    fn CFWriteStreamWrite(stream: Obj, bytes: *const u8, size: isize) -> isize;
    fn CFWriteStreamClose(stream: Obj);
    fn CFRelease(obj: Obj);
}
extern "C" {
    fn objc_setAssociatedObject(object: Obj, key: *const u8, value: Obj, policy: usize);
}
struct Shared {
    store: Mutex<Reserve>,
    continuation: Mutex<Option<Continuation>>,
    // The main-thread video callback must not wait for a DVR write or
    // mistake a contended mutex for a non-AVC programme.
    avc: AtomicBool,
    hevc: AtomicBool,
    wake: Condvar,
}
impl Shared {
    // Called on the input worker only. If the network starts after the
    // display is ready, wait for the same first bytes the pump would need.
    // Once data arrives, allow only a short bounded lookahead, and only
    // while no packet has ruled out this transport. Never consume the DVR.
    fn opening_clock(&self, abort: &AtomicBool, sbr: &mut bool) -> Option<PcrBias> {
        // The second AAC PES may start after the first 8192 packets.
        // Look only at bytes already in the DVR. The video probe retains
        // its own 8192-packet cutoff. No wait blocks the UIKit thread.
        let mut prefix = vec![0; 188 * 16_384];
        let mut cursor = Cursor::first();
        let mut size = 0;
        let mut started = None;
        let mut audio_clock = None;
        let mut audio_only = false;
        let mut next_probe = 0;
        while !abort.load(Ordering::Acquire) {
            let store = self.store.lock().unwrap();
            let count = store.read(&mut cursor, &mut prefix[size..]).ok()?;
            size += count;
            let done = store.done || size == prefix.len();
            if size > 0 {
                started.get_or_insert_with(std::time::Instant::now);
            }
            let wait = started.map_or(Duration::from_millis(100), |at| {
                PcrBias::live_probe_budget(&prefix[..size]).saturating_sub(at.elapsed())
            });
            let last = done || wait.is_zero();
            if !last && count == 0 {
                drop(self.wake.wait_timeout(store, wait));
                continue;
            }
            drop(store);
            // Do not repeatedly rescan the entire prefix on tiny reads.
            if !last && size < next_probe {
                continue;
            }
            next_probe = size + 32 * 1024;
            if audio_clock.is_none() && !audio_only {
                match PcrBias::probe(&prefix[..size]) {
                    Opening::Ready(clock) => audio_clock = Some(clock),
                    Opening::Incomplete if !last => continue,
                    _ => audio_only = true,
                }
            }
            if audio_only {
                if !self.hevc.load(Ordering::Acquire) {
                    return None;
                }
                match PcrBias::hevc_audio(&prefix[..size]) {
                    Some(false) if !last => continue,
                    result => *sbr = result == Some(true),
                }
                return None;
            }
            let clock = audio_clock.as_ref()?;
            *sbr = clock.he_aac_48k(&prefix[..size]);
            if !last && !*sbr && clock.needs_more_audio(&prefix[..size]) {
                continue;
            }
            *self.continuation.lock().unwrap() = Continuation::from_opening(clock, &prefix[..size]);
            return audio_clock;
        }
        None
    }
    // start_reader can run before the first network callback. Recheck
    // the initial AVC access point on the worker, only while the original
    // 25p probe can still succeed. Leave every DVR cursor alone.
    fn buffered_entry(&self, abort: &AtomicBool) -> Option<Cursor> {
        let until = std::time::Instant::now() + Duration::from_millis(180);
        let mut store = self.store.lock().unwrap();
        while !abort.load(Ordering::Acquire) && store.checking_avc_entry() {
            let left = until.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                break;
            }
            store = self.wake.wait_timeout(store, left).unwrap().0;
        }
        store.avc_entry()
    }

    fn buffer_head(&self, abort: &AtomicBool, cache_ms: u64, segmented: bool) {
        let began = std::time::Instant::now();
        let mut store = self.store.lock().unwrap();
        while !abort.load(Ordering::Acquire)
            && !store.done
            && store.hevc()
            && store.room_for_opening()
            && {
                let elapsed = began.elapsed().as_millis() as u64;
                let available = store.opening_ms();
                dock_tv::transport::wait_for_live_head(available, elapsed, cache_ms, segmented)
                    || segmented
                        && dock_tv::transport::wait_for_segment(available, elapsed, cache_ms)
            }
        {
            store = self
                .wake
                .wait_timeout(store, Duration::from_millis(80))
                .unwrap()
                .0;
        }
    }

    fn append(&self, data: &[u8]) {
        let mut store = self.store.lock().unwrap();
        if !store.done {
            store.append(data);
            self.avc.store(store.avc(), Ordering::Release);
            self.hevc.store(store.hevc(), Ordering::Release);
            self.wake.notify_all();
        }
    }
    fn end(&self) {
        self.store.lock().unwrap().done = true;
        self.wake.notify_all();
    }
}
static SESSIONS: LazyLock<Mutex<HashMap<usize, Weak<Shared>>>> = LazyLock::new(Default::default);
fn session(key: Obj) -> Option<Arc<Shared>> {
    SESSIONS
        .lock()
        .unwrap()
        .get(&(key as usize))
        .and_then(Weak::upgrade)
}
fn http_status(task: Obj) -> isize {
    let reply = o!(task, "response");
    if send!(reply,"isKindOfClass:",Obj=>class("NSHTTPURLResponse");bool) {
        send!(reply,"statusCode";isize)
    } else {
        0
    }
}

extern "C" fn chunk(observer: Obj, _: Obj, _: Obj, task: Obj, data: Obj) {
    if let Some(state) = session(observer) {
        let n = send!(data,"length";usize);
        let bytes = send!(data,"bytes";*const u8);
        if !bytes.is_null() && n > 0 {
            let data = unsafe { std::slice::from_raw_parts(bytes, n) };
            let part = {
                let mut slot = state.continuation.lock().unwrap();
                let part = slot.as_mut().map_or(Part::Pass(data), |guard| {
                    if guard.checking() && http_status(task) != 200 {
                        Part::Reject
                    } else {
                        guard.receive(data)
                    }
                });
                if matches!(part, Part::Join(_) | Part::Reject) {
                    *slot = None;
                }
                part
            };
            match part {
                Part::Wait => (),
                Part::Pass(data) => state.append(data),
                Part::Join(bytes) => state.append(&bytes),
                Part::Reject => {
                    state.end();
                    v!(task, "cancel");
                }
            }
        }
    }
}
extern "C" fn complete(observer: Obj, _: Obj, network: Obj, task: Obj, error: Obj) {
    let Some(state) = session(observer) else {
        return;
    };
    let status = http_status(task);
    let count = send!(task,"countOfBytesReceived";i64);
    let request = o!(task, "originalRequest");
    let retry = !request.is_null()
        && state
            .continuation
            .lock()
            .unwrap()
            .as_mut()
            .is_some_and(|guard| guard.begin(status, count, error.is_null()));
    if retry {
        // Drop removes the observer under this same lock before invalidating
        // the session. Never create a task on an invalidated NSURLSession.
        let sessions = SESSIONS.lock().unwrap();
        if sessions.contains_key(&(observer as usize)) {
            let next = o!(network,"dataTaskWithRequest:",Obj=>request);
            if !next.is_null() {
                v!(next, "resume");
                return;
            }
        }
    }
    state.end();
}
fn spool() -> (Option<std::fs::File>, u64) {
    use std::os::unix::fs::OpenOptionsExt;
    let tmp = std::env::temp_dir();
    let fm = o!(class("NSFileManager"), "defaultManager");
    let fs =
        o!(fm,"attributesOfFileSystemForPath:error:",Obj=>string(&tmp.to_string_lossy()),Obj=>NIL);
    let bytes = send!(o!(fs,"objectForKey:",Obj=>string("NSFileSystemFreeSize")),"unsignedLongLongValue";u64);
    let cap = (bytes >> 20).saturating_sub(512).min(1024);
    if cap < 16 {
        return (None, 0);
    }
    // The unlink happens before writing any provider data.
    let path = tmp.join(format!("dock-tv-{}.part", std::process::id()));
    let file = std::fs::OpenOptions::new()
        .create_new(true)
        .mode(0o600)
        .read(true)
        .write(true)
        .open(&path)
        .ok()
        .filter(|_| std::fs::remove_file(path).is_ok());
    (file, cap)
}
struct Input {
    aligned: Arc<AtomicBool>,
    start: Option<std::sync::mpsc::Sender<Option<Cursor>>>,
    audio: Option<std::sync::mpsc::Receiver<(bool, f64)>>,
    // Only the verified segmented worker can extend the preparation budget.
    segmented: Arc<AtomicBool>,
    preparing: Option<std::time::Instant>,
    pending_media: Obj,
    reader: Obj,
    stopped: Arc<AtomicBool>,
}
impl Input {
    fn open(owner: Arc<Shared>, mut cursor: Cursor, cold: bool, cache_ms: u64) -> Option<Self> {
        let mut reader = NIL;
        let mut writer = NIL;
        unsafe {
            CFStreamCreateBoundPair(NIL, &mut reader, &mut writer, 128 * 1024);
        }
        if reader.is_null() || writer.is_null() {
            return None;
        }
        let stopped = Arc::new(AtomicBool::new(false));
        let aligned = Arc::new(AtomicBool::new(false));
        let active = aligned.clone();
        let segmented_stream = Arc::new(AtomicBool::new(false));
        let marked = segmented_stream.clone();
        let abort = stopped.clone();
        let writer = writer as usize;
        let probe = cold && !crate::is_hd();
        let (start, ready) = std::sync::mpsc::channel();
        let (hint, audio) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            let pool = objc_autoreleasePoolPush();
            let stream = writer as Obj;
            let mut sbr = false;
            let mut bias = None;
            if cold {
                match ready.recv() {
                    Ok(Some(entry)) => cursor = entry,
                    Ok(None) if probe => {
                        bias = owner.opening_clock(&abort, &mut sbr);
                        if bias.is_none() && !owner.hevc.load(Ordering::Acquire) {
                            if let Some(entry) = owner.buffered_entry(&abort) {
                                cursor = entry;
                            }
                        }
                    }
                    _ => {}
                }
            }
            let trace = probe && crate::arg("--trace-live");
            let mut cuts = None;
            if probe {
                let segmented = bias.as_ref().is_some_and(PcrBias::segmented);
                marked.store(segmented, Ordering::Release);
                owner.buffer_head(&abort, cache_ms, segmented);
                // The first probe can time out before 16 pictures arrive.
                // Recheck the cold HEVC prefix after buffering, even if marked
                // tables rule out the unmarked-cut filter. Keep the same strict
                // validation, never seek or wait for more bytes here.
                let mut prime = false;
                if (!segmented || !sbr) && owner.hevc.load(Ordering::Acquire) {
                    // A second timed AAC PES can fall outside the clock probe,
                    // especially on high-bitrate random-access pictures.
                    let mut prefix = vec![0; 188 * if sbr { 8192 } else { 16_384 }];
                    let read = {
                        let store = owner.store.lock().unwrap();
                        if !segmented {
                            cuts = store.hevc_cuts();
                        }
                        store.copy_opening(&mut prefix)
                    };
                    if let Ok(n) = read {
                        let head = &prefix[..n.min(188 * 8192)];
                        if !sbr {
                            let detected = PcrBias::buffered_audio(&prefix[..n]);
                            if trace {
                                eprintln!(
                                    "DP PROBE audio_bytes={n} proof={}",
                                    detected.map_or(2, u8::from)
                                );
                            }
                            sbr = detected == Some(true);
                        }
                        if bias.is_none() {
                            if let Some(clock) = PcrBias::buffered_segment(head) {
                                *owner.continuation.lock().unwrap() =
                                    Continuation::from_opening(&clock, head);
                                marked.store(true, Ordering::Release);
                                bias = Some(clock);
                                if trace {
                                    eprintln!("DP PROBE recovered_clock=1 prefix={n}");
                                }
                            }
                        }
                        if let Some(filter) = cuts
                            .as_mut()
                            .filter(|_| !bias.as_ref().is_some_and(PcrBias::segmented))
                        {
                            prime = filter.prime(head);
                            if prime && filter.explicit_dts(head) {
                                bias = None;
                            }
                        }
                    }
                }
                if bias.is_some() {
                    cuts = None;
                    prime = false;
                }
                // Both paths can now advance PCR. The renderer must
                // resample the 50 Hz phase after a network interruption.
                active.store(bias.is_some() || prime, Ordering::Release);
                if trace {
                    eprintln!(
                        "DP PROBE cuts={} prime={}",
                        cuts.is_some() as u8,
                        prime as u8
                    );
                }
                let _ = hint.send((sbr, cursor.time));
            }
            let mut chunk = vec![0; 188 * 348];
            let mut held = 0;
            let mut scratch = Vec::new();
            if CFWriteStreamOpen(stream) {
                'pump: while !abort.load(Ordering::Acquire) {
                    if held + 188 > chunk.len() && cuts.is_some() {
                        chunk.resize(dock_tv::pcr::LOOKAHEAD + 188, 0);
                    }
                    let to = (held + 188 * 348).min(chunk.len());
                    let store = owner.store.lock().unwrap();
                    let Ok(count) = store.read(&mut cursor, &mut chunk[held..to]) else {
                        break;
                    };
                    if count == 0 && !store.done {
                        drop(owner.wake.wait_timeout(store, Duration::from_millis(100)));
                        continue;
                    }
                    let end = store.done && count == 0;
                    drop(store);
                    let available = held + count;
                    let (consumed, output) = if let Some(clock) = bias.as_mut().filter(|_| !end) {
                        let previous = clock.realignments();
                        let batch = clock.rewrite(&mut chunk[..available], &mut scratch);
                        if trace && clock.realignments() != previous {
                            eprintln!("DP PROBE realigned={}", clock.realignments());
                        }
                        if !clock.active() {
                            if let Some(guard) = owner.continuation.lock().unwrap().as_mut() {
                                guard.disable();
                            }
                            active.store(false, Ordering::Release);
                            bias = None;
                        }
                        batch
                    } else if let Some(cuts) = cuts.as_mut().filter(|_| !end) {
                        let previous = cuts.count();
                        let running = cuts.active();
                        let n = cuts.rewrite(&mut chunk[..available]);
                        if running && !cuts.active() {
                            active.store(false, Ordering::Release);
                        }
                        if trace && running && !cuts.active() {
                            eprintln!(
                                "DP PROBE stopped={} joined={}",
                                cuts.pictures(),
                                cuts.count()
                            );
                        }
                        if trace && cuts.count() != previous {
                            eprintln!("DP PROBE joined={}", cuts.count());
                        }
                        (n, &chunk[..n])
                    } else {
                        (available, &chunk[..available])
                    };
                    let mut pos = 0;
                    while pos < output.len() && !abort.load(Ordering::Acquire) {
                        let n = CFWriteStreamWrite(
                            stream,
                            output[pos..].as_ptr(),
                            (output.len() - pos).min(188 * 348) as isize,
                        );
                        if n <= 0 {
                            break 'pump;
                        }
                        pos += n as usize;
                    }
                    if end {
                        break;
                    }
                    held = available - consumed;
                    if held > 0 {
                        chunk.copy_within(consumed..available, 0);
                    }
                }
            }
            CFWriteStreamClose(stream);
            CFRelease(stream);
            objc_autoreleasePoolPop(pool);
        });
        Some(Self {
            reader,
            aligned,
            stopped,
            start: cold.then_some(start),
            audio: probe.then_some(audio),
            segmented: segmented_stream,
            preparing: None,
            pending_media: NIL,
        })
    }
}
impl Drop for Input {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
        v!(self.pending_media, "release");
        // The VLC input may still be inside a blocking read. Never wait
        // for its callback on the UIKit thread while retiring the decoder.
        let reader = self.reader as usize;
        std::thread::spawn(move || unsafe {
            let pool = objc_autoreleasePoolPush();
            CFReadStreamClose(reader as Obj);
            CFRelease(reader as Obj);
            objc_autoreleasePoolPop(pool);
        });
    }
}
pub struct Transport {
    shared: Arc<Shared>,
    session: Obj,
    observer: Obj,
    input: Option<Input>,
    start: f64,
    epoch: Option<f64>,
    pub options: Options,
    pub pause_when_ready: bool,
    pub url: String,
}
impl Transport {
    pub fn start(raw: &str, url: Obj, s: &Options) -> Option<Self> {
        let local = cfg!(target_abi = "sim") && arg("--test-transport");
        if !local
            && !raw
                .split(['?', '#'])
                .next()?
                .to_ascii_lowercase()
                .ends_with(".ts")
        {
            return None;
        }
        static INSTALL: Once = Once::new();
        INSTALL.call_once(|| {
            register(
                "NSObject",
                "DockTransport",
                "NSURLSessionDataDelegate",
                &[
                    (
                        "URLSession:dataTask:didReceiveData:",
                        chunk as *const (),
                        "v@:@@@",
                    ),
                    (
                        "URLSession:task:didCompleteWithError:",
                        complete as *const (),
                        "v@:@@@",
                    ),
                ],
            );
        });
        let (file, cap) = spool();
        let mut reserve = Reserve::new(file, cap, s.unlimited_live);
        if arg("--trace-live") {
            reserve.trace_dates();
        }
        let shared = Arc::new(Shared {
            store: Mutex::new(reserve),
            continuation: Mutex::new(None),
            avc: AtomicBool::new(false),
            hevc: AtomicBool::new(false),
            wake: Condvar::new(),
        });
        let mut observer = NIL;
        let mut network = NIL;
        if local {
            let path = rust_string(o!(resource("test", "ts"), "path"));
            let bytes = std::fs::read(path).ok()?;
            let weak = Arc::downgrade(&shared);
            std::thread::spawn(move || {
                let mut start = 0;
                for i in (188..bytes.len()).step_by(188) {
                    if bytes[i] == 0x47 && bytes[i + 1] & 0x1f == 0 && bytes[i + 2] == 17 {
                        if let Some(state) = weak.upgrade() {
                            state.append(&bytes[start..i]);
                        } else {
                            return;
                        }
                        start = i;
                        std::thread::sleep(Duration::from_secs(2));
                    }
                }
                if let Some(state) = weak.upgrade() {
                    state.append(&bytes[start..]);
                    state.end();
                }
            });
        } else {
            observer = o!(class("DockTransport"), "new");
            SESSIONS
                .lock()
                .unwrap()
                .insert(observer as usize, Arc::downgrade(&shared));
            let config = o!(
                class("NSURLSessionConfiguration"),
                "ephemeralSessionConfiguration"
            );
            v!(config,"setTimeoutIntervalForRequest:",f64=>f64::from(dock_tv::transport::network_idle_secs(s.stall)));
            v!(config,"setURLCache:",Obj=>NIL);
            v!(config,"setHTTPShouldSetCookies:",bool=>false);
            network = o!(
                o!(class("NSURLSession"),"sessionWithConfiguration:delegate:delegateQueue:",Obj=>config,Obj=>observer,Obj=>NIL),
                "retain"
            );
            v!(o!(network,"dataTaskWithURL:",Obj=>url), "resume");
        }
        Some(Self {
            shared,
            session: network,
            observer,
            input: None,
            start: 0.,
            epoch: None,
            options: s.clone(),
            pause_when_ready: false,
            url: raw.to_owned(),
        })
    }
    pub fn hevc(&self) -> bool {
        self.shared.hevc.load(Ordering::Acquire)
    }

    pub fn avc(&self) -> bool {
        self.shared.avc.load(Ordering::Acquire)
    }

    // Only read aggregate counters on explicit diagnostic launches.
    // Avoid waiting for the network writer or revealing the media URL.
    pub fn diagnostics(&self) -> (u64, u8, u8, u8) {
        let (rx, done) = self
            .shared
            .store
            .try_lock()
            .map(|s| (s.received(), s.done as u8))
            .unwrap_or((0, 2));
        (rx, done, self.aligned() as u8, self.avc() as u8)
    }

    pub fn segmented(&self) -> bool {
        self.input
            .as_ref()
            .is_some_and(|i| i.segmented.load(Ordering::Acquire))
    }

    pub fn aligned(&self) -> bool {
        self.input
            .as_ref()
            .is_some_and(|i| i.aligned.load(Ordering::Acquire))
    }

    pub fn start_reader(&mut self) {
        if let Some(start) = self.input.as_mut().and_then(|i| i.start.take()) {
            // A random-access flag alone is insufficient for AVC. Only
            // use an independently decodable entry already in the DVR.
            // Contention or an ambiguous prefix keeps byte zero. Audio
            // and video share the same cursor and retain their TS dates.
            let entry = self
                .shared
                .store
                .try_lock()
                .ok()
                .and_then(|s| s.avc_entry());
            if let Some(point) = &entry {
                self.start = point.time;
            }
            let _ = start.send(entry);
        }
    }

    // Reuse the PCR worker's prefix, without taking the store lock on
    // UIKit. A missing probe, slow network or unrecognised format leaves
    // the decoder defaults intact. A new prepared reader gets one receiver.
    pub fn prepare_reader(&mut self, decoder: Obj) -> bool {
        self.start_reader();
        let Some(input) = self.input.as_mut() else {
            return true;
        };
        let Some(audio) = &input.audio else {
            return true;
        };
        let waited = input
            .preparing
            .get_or_insert_with(std::time::Instant::now)
            .elapsed();
        let marked = input.segmented.load(Ordering::Acquire);
        let budget = Duration::from_secs(if marked { 20 } else { 8 });
        let hint = audio.try_recv();
        match hint {
            Err(std::sync::mpsc::TryRecvError::Empty) if waited < budget => {
                return false;
            }
            Ok((true, _)) => {
                // Implicit SBR doubles the 24 kHz core rate. Initialising
                // avcodec at 48 kHz preserves the first decoded PCM date.
                v!(input.pending_media,"addOption:",Obj=>string(":avcodec-options={ar=48000}"));
            }
            _ => {}
        }
        if let Ok((_, start)) = hint {
            self.start = start;
        }
        let hevc = self.shared.hevc.load(Ordering::Acquire);
        if crate::arg("--trace-live") {
            if let Ok(store) = self.shared.store.try_lock() {
                eprintln!(
                    "DP PROBE head={} rx={} wait={} segmented={}",
                    store.opening_ms(),
                    store.received(),
                    waited.as_millis(),
                    marked as u8
                );
            }
            eprintln!(
                "DP PROBE sbr={} hevc={} cursor={} timedout={}",
                matches!(hint, Ok((true, _))) as u8,
                hevc as u8,
                (self.start * 1000.) as u64,
                hint.is_err() as u8
            );
        }
        // VLC receives the local stream reader instead of an HTTP URL.
        // Apply the chosen live buffer to that input, too.
        if hevc {
            for kind in ["file", "live"] {
                let option = format!(":{kind}-caching={}", self.options.cache);
                v!(input.pending_media,"addOption:",Obj=>string(&option));
            }
        }
        input.audio = None;
        let media = std::mem::replace(&mut input.pending_media, NIL);
        crate::player::configure(decoder, None, media, &self.options, false, true, 0.);
        v!(media, "release");
        true
    }

    pub fn media(&mut self, decoder: Obj, target: Option<f64>, cold: bool) -> Option<Obj> {
        let cursor = match target {
            Some(time) => self.shared.store.lock().unwrap().cursor(time)?,
            None => Cursor::first(),
        };
        let start = cursor.time;
        let mut input = Input::open(
            self.shared.clone(),
            cursor,
            cold && target.is_none(),
            u64::from(self.options.cache),
        )?;
        let media = o!(
            o!(o!(class("VLCMedia"),"alloc"),"initWithStream:",Obj=>input.reader),
            "autorelease"
        );
        if media.is_null() {
            return None;
        }
        static RETAIN_READER: u8 = 0;
        unsafe {
            objc_setAssociatedObject(decoder, &RETAIN_READER, input.reader, 1);
        }
        v!(media,"addOption:",Obj=>string(":demux=ts"));
        v!(media,"addOption:",Obj=>string(":no-sub-autodetect-file"));
        self.start = start;
        self.epoch = None;
        if input.audio.is_some() {
            input.pending_media = o!(media, "retain");
        }
        self.input = Some(input);

        Some(media)
    }
    pub fn update(&mut self, current: f64, playing: bool, window: &mut live::Window) -> f64 {
        if let Ok(store) = self.shared.store.try_lock() {
            window.range = store.extent().unwrap_or_default();
        }
        if playing && self.epoch.is_none() {
            self.epoch = Some(current);
        }
        self.start + (current - self.epoch.unwrap_or(current)).max(0.)
    }
}
impl Drop for Transport {
    fn drop(&mut self) {
        SESSIONS.lock().unwrap().remove(&(self.observer as usize));
        v!(self.session, "invalidateAndCancel");
        v!(self.session, "release");
        v!(self.observer, "release");
        self.shared.end();
        self.input = None;
    }
}
