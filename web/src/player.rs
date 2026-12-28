//! Browser media clock, decoder ownership and recovery. No provider URLs in the UI or history.
mod recovery;
mod reserve;
use super::*;
use dock_playback::{Action, Sample, Watch};
use js_sys::{Array, Function, Object, Reflect};
use wasm_bindgen_futures::JsFuture;
type J<T> = Result<T, JsValue>;
fn get(obj: &JsValue, key: &str) -> JsValue {
    Reflect::get(obj, &key.into()).unwrap_or_default()
}
fn put(obj: &JsValue, key: &str, val: impl Into<JsValue>) {
    let _ = Reflect::set(obj, &key.into(), &val.into());
}
fn num(obj: &JsValue, key: &str) -> f64 {
    get(obj, key).as_f64().unwrap_or_default()
}
fn string(obj: &JsValue, key: &str) -> String {
    get(obj, key).as_string().unwrap_or_default()
}
pub(super) fn call(obj: &JsValue, key: &str, args: &[&JsValue]) -> J<JsValue> {
    let f = get(obj, key).dyn_into::<Function>()?;
    let a = Array::new();
    for v in args {
        a.push(v);
    }
    f.apply(obj, &a)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Native,
    Hls,
    Ts,
}
impl Engine {
    fn label(self) -> &'static str {
        match self {
            Self::Native => "HTML5",
            Self::Hls => "HLS",
            Self::Ts => "MPEG-TS",
        }
    }
}
pub fn candidates(url: &str, live: bool, engine: &str, native_hls: bool) -> Vec<Engine> {
    use Engine::*;
    if url == "demo:video" {
        return vec![Native];
    }
    if !provider::remote(url) {
        return vec![];
    }
    let Ok(parsed) = url::Url::parse(url) else {
        return vec![];
    };
    let path = parsed.path().to_ascii_lowercase();
    let fmt = parsed
        .query_pairs()
        .find(|(k, _)| k == "output")
        .map(|(_, v)| v.to_ascii_lowercase())
        .unwrap_or_default();
    let hls = path.ends_with(".m3u8") || matches!(fmt.as_str(), "hls" | "m3u8");
    let ts = path.ends_with(".ts") || path.ends_with(".m2ts") || fmt == "ts";
    match engine {
        "native" => vec![Native],
        "hls" => vec![Hls, Native],
        "ts" => vec![Ts, Native],
        _ if hls && native_hls && !live => vec![Native, Hls],
        _ if hls => vec![Hls, Native],
        _ if ts => vec![Ts, Native],
        _ if live => vec![Native, Hls, Ts],
        _ => vec![Native],
    }
}
pub fn reconnect(attempt: usize, live: bool) -> Option<i64> {
    let times = [0, 1500, 3000, 6000, 12000, 20000, 30000];
    (live || attempt < 6).then(|| times[attempt.min(6)])
}
struct EngineHandle {
    status: Rc<Cell<u16>>,
    temporary: Rc<Cell<bool>>,
    obj: JsValue,
    _on_error: Closure<dyn Fn(JsValue, JsValue, JsValue)>,
}
impl Drop for EngineHandle {
    fn drop(&mut self) {
        let _ = call(&self.obj, "destroy", &[]);
    }
}
fn bind(
    media: HtmlVideoElement,
    engine: Engine,
    url: &str,
    live: bool,
    fail: Rc<Cell<bool>>,
    seconds: u32,
    history: u32,
) -> J<Option<EngineHandle>> {
    let config = Object::new();
    put(&config, "enableWorker", false);
    let (obj, error_event) = match engine {
        Engine::Native => {
            if url == "demo:video" {
                media.set_src(
                    &element("sample")
                        .get_attribute("content")
                        .ok_or(JsValue::NULL)?,
                )
            } else {
                media.set_src(url)
            }
            media.load();
            return Ok(None);
        }
        Engine::Hls => {
            let api = get(&window(), "Hls");
            if call(&api, "isSupported", &[])?.as_bool() != Some(true) {
                return Err(JsValue::NULL);
            }
            let (seconds, sync) = reserve::reserve(url, live, seconds);
            put(&config, "maxBufferLength", seconds);
            if !live || history > 0 {
                put(&config, "backBufferLength", if live { history } else { 90 });
            }
            put(&config, "maxMaxBufferLength", seconds.max(60));
            put(&config, "lowLatencyMode", false);
            if live {
                put(&config, "nudgeMaxRetry", 5);
                put(&config, "liveSyncDurationCount", sync);
                put(&config, "liveMaxLatencyDurationCount", 12);
                put(&config, "maxBufferHole", 0.5);
            }
            let obj =
                Reflect::construct(&api.clone().dyn_into::<Function>()?, &Array::of1(&config))?;
            (obj, get(&get(&api, "Events"), "ERROR"))
        }
        Engine::Ts => {
            let api = get(&window(), "mpegts");
            put(&get(&api, "LoggingControl"), "enableAll", false);
            let src = Object::new();
            put(&src, "type", "mpegts");
            put(&src, "url", url);
            put(&src, "isLive", live);
            put(&config, "autoCleanupSourceBuffer", history > 0);
            put(&config, "autoCleanupMaxBackwardDuration", history + 20);
            put(&config, "autoCleanupMinBackwardDuration", history);
            let obj = call(&api, "createPlayer", &[&src, &config])?;
            (obj, get(&get(&api, "Events"), "ERROR"))
        }
    };
    let status = Rc::new(Cell::new(0));
    let err = status.clone();
    let temporary = Rc::new(Cell::new(false));
    let network = temporary.clone();
    let handler = Closure::<dyn Fn(JsValue, JsValue, JsValue)>::new(
        move |event: JsValue, data: JsValue, info: JsValue| {
            // hls.js sends an event and a payload; mpegts.js sends a type,
            // details and an info object. Only terminal errors end this attempt.
            let (response, kind) = match engine {
                Engine::Hls if get(&data, "fatal").as_bool() == Some(true) => {
                    (get(&data, "response"), string(&data, "type"))
                }
                Engine::Ts => (info, event.as_string().unwrap_or_default()),
                _ => return,
            };
            if !response.is_null() && !response.is_undefined() {
                if let Some(code) = ["code", "status"]
                    .iter()
                    .map(|key| num(&response, key) as u16)
                    .find(|v| (400..600).contains(v))
                {
                    err.set(code);
                }
            }
            network.set(kind.eq_ignore_ascii_case("networkerror") || err.get() >= 400);
            fail.set(true)
        },
    );
    let handle = EngineHandle {
        status,
        temporary,
        obj,
        _on_error: handler,
    };
    call(
        &handle.obj,
        "on",
        &[&error_event, handle._on_error.as_ref()],
    )?;
    if engine == Engine::Hls {
        call(&handle.obj, "attachMedia", &[&media])?;
        call(&handle.obj, "loadSource", &[&url.into()])?;
    } else {
        call(&handle.obj, "attachMediaElement", &[&media])?;
        call(&handle.obj, "load", &[])?;
    }
    Ok(Some(handle))
}
#[derive(Clone)]
struct Track {
    code: String,
    label: String,
    forced: bool,
    supplementary: bool,
    selected: bool,
}
fn tracks(obj: &JsValue, key: &str) -> Vec<Track> {
    let list = get(obj, key);
    (0..(num(&list, "length") as usize).min(128))
        .map(|i| {
            let track = get(&list, &i.to_string());
            let code = ["lang", "language"]
                .map(|k| string(&track, k))
                .into_iter()
                .find(|s| !s.is_empty())
                .unwrap_or_default();
            let label = ["name", "label", "language", "lang"]
                .map(|k| string(&track, k))
                .into_iter()
                .find(|s| !s.is_empty())
                .unwrap_or_else(|| format!("{} {}", tr("Piste"), i + 1));
            let signature = fold(&format!(
                "{} {} {}",
                label,
                string(&track, "kind"),
                string(&track, "characteristics")
            ))
            .replace(['-', ' ', '_'], "");
            Track {
                code,
                label,
                selected: get(&track, "enabled").as_bool() == Some(true)
                    || get(&track, "selected").as_bool() == Some(true)
                    || string(&track, "mode") == "showing",
                supplementary: [
                    "commentaire",
                    "commentar",
                    "audiodescr",
                    "descriptions",
                    "describesvideo",
                ]
                .iter()
                .any(|marker| signature.contains(marker))
                    || get(&track, "description").as_bool() == Some(true)
                    || get(&track, "commentary").as_bool() == Some(true),
                forced: get(&track, "forced").as_bool() == Some(true)
                    || string(&track, "kind") == "forced",
            }
        })
        .collect()
}
fn track_signature(t: &Track) -> String {
    use sha2::{Digest, Sha256};
    let text = format!(
        "{}:{}:{}",
        t.code.to_ascii_lowercase(),
        fold(&t.label),
        t.forced
    );
    format!("{:x}", Sha256::digest(text.as_bytes()))
}
// Per-title track selections take priority. The general switch applies
// only to the automatic profile policy, as in the original browser client.
fn subtitle_mode<'a>(mode: &'a str, visibility: &str) -> &'a str {
    match (mode, visibility) {
        ("auto", "off") => "off",
        ("auto", "on") => "always",
        _ => mode,
    }
}
#[test]
fn subtitle_switch_honours_explicit_profile_or_saved_auto_policy() {
    for mode in ["off", "forced", "always"] {
        for visible in ["on", "off", "auto"] {
            assert_eq!(subtitle_mode(mode, visible), mode);
        }
    }
    assert_eq!(subtitle_mode("auto", "auto"), "auto");
    assert_eq!(subtitle_mode("auto", "on"), "always");
    assert_eq!(subtitle_mode("auto", "off"), "off");
}
fn track_index(rows: &[Track], preferred: &str, mode: &str, audio: bool) -> Option<usize> {
    let tag = preferred.split(['-', '_']).next().unwrap_or_default();
    let allowed = |t: &Track| {
        if audio {
            !t.supplementary
        } else {
            mode != "forced" || t.forced
        }
    };
    let matching = rows.iter().position(|t| {
        allowed(t)
            && !matches!(tag, "" | "auto" | "original" | "off")
            && t.code
                .split(['-', '_'])
                .next()
                .is_some_and(|s| s.eq_ignore_ascii_case(tag))
    });
    matching.or_else(|| match mode {
        "forced" if !audio => rows.iter().position(|t| t.forced),
        "always" if !audio => rows
            .iter()
            .position(|t| t.selected)
            .or((!rows.is_empty()).then_some(0)),
        _ => None,
    })
}
#[derive(Clone)]
struct Media {
    index: usize,
    item: Item,
    key: String,
    parent: Option<String>,
    episode: Option<usize>,
    replay: bool,
    urls: Vec<String>,
}
impl Media {
    fn live(&self) -> bool {
        self.item.kind == Kind::Live && !self.replay
    }
}
pub struct Playback {
    network: Connection,
    timeline: broadcast::Timeline,
    learned: bool,
    seen_image: bool,
    first_sound: i64,
    first_audible: Option<usize>,
    audio_only: bool,
    status: u16,
    received: bool,
    bridged: u32,
    last_bridge: i64,
    wait_play: bool,
    held_by_viewer: bool,
    rate: f64,
    media: Media,
    plan: Vec<(usize, Engine)>,
    step: usize,
    attempt: usize,
    at: i64,
    failed: Rc<Cell<bool>>,
    handle: Option<EngineHandle>,
    ready: bool,
    watch: Watch,
    started: i64,
    last_advance: i64,
    stalled: bool,
    last_save: i64,
    position: f64,
    requested: f64,
    measured: f64,
    tried: Vec<usize>,
    transfer: Option<recovery::Cut>,
    stable: i64,
    track_counts: (usize, usize, usize),
    manual_audio: bool,
    manual_sub: bool,
    blocked: Rc<Cell<bool>>,
    stopped: bool,
    drift: u8,
    resynced: u8,
    last_drift: i64,
    last_frames: u64,
    last_lost: u64,
    quality_reduced: bool,
    frame_mark: i64,
    thumbnails: preview::Frames,
}
thread_local! {
 static OBSERVED:Cell<(i64,f64)>=const{Cell::new((0,0.))};
 static FRAME_PENDING:Cell<i64>=const{Cell::new(0)};
 static FRAME:Closure<dyn Fn(f64,JsValue)>=Closure::new(|_,metadata:JsValue|{
 let media_time=num(&metadata,"mediaTime");let clock=video().current_time();
 if media_time.is_finite()&&clock.is_finite(){OBSERVED.set((now(),media_time-clock))}
 FRAME_PENDING.set(0);
 });
}
fn observe_frame() {
    let t = now();
    if FRAME_PENDING.get() != 0 && t - FRAME_PENDING.get() < 5000 {
        return;
    }
    FRAME.with(|f| {
        if call(&video(), "requestVideoFrameCallback", &[f.as_ref()]).is_ok() {
            FRAME_PENDING.set(t)
        }
    })
}
fn quality() -> (u64, u64, u64) {
    let v = video();
    let q = call(&v, "getVideoPlaybackQuality", &[]).unwrap_or_default();
    let (total, lost) = if let Some(total) = get(&q, "totalVideoFrames").as_f64() {
        (total as u64, num(&q, "droppedVideoFrames") as u64)
    } else {
        (
            num(&v, "webkitDecodedFrameCount") as u64,
            num(&v, "webkitDroppedFrameCount") as u64,
        )
    };
    (
        total.saturating_sub(lost),
        lost,
        num(&v, "webkitAudioDecodedByteCount") as u64,
    )
}
fn choose_track(obj: &JsValue, hls: bool, audio: bool, index: i32) {
    if hls {
        put(
            obj,
            if audio { "audioTrack" } else { "subtitleTrack" },
            index,
        );
        if !audio {
            put(obj, "subtitleDisplay", index >= 0)
        }
        return;
    }
    let list = get(obj, if audio { "audioTracks" } else { "textTracks" });
    for n in 0..(num(&list, "length") as i32).min(128) {
        let t = get(&list, &n.to_string());
        if audio {
            put(&t, "enabled", n == index)
        } else {
            put(&t, "mode", if n == index { "showing" } else { "disabled" })
        }
    }
}
impl Playback {
    fn make(
        media: Media,
        pref: &Appearance,
        seeking: f64,
        mut preview: Option<MiniPlayer>,
        local_video: Option<&str>,
    ) -> Option<Self> {
        let native = !video()
            .can_play_type("application/vnd.apple.mpegurl")
            .is_empty();
        let plan = if local_video == Some(media.item.url.as_str())
            && media.urls.first() == Some(&media.item.url)
        {
            vec![(0, Engine::Native)]
        } else if media.live() {
            broadcast::plan(
                &media.urls,
                &pref.engine,
                native,
                pref.routes.preferred(&media.key, &media.item.group),
            )
        } else {
            let mut plan = Vec::new();
            for (i, url) in media.urls.iter().enumerate() {
                for e in candidates(url, false, &pref.engine, native) {
                    plan.push((i, e))
                }
            }
            plan
        };
        if plan.is_empty() {
            return None;
        }
        let mut p = Self {
            network: pref.connection.clone(),
            timeline: Default::default(),
            learned: false,
            seen_image: false,
            first_sound: 0,
            first_audible: None,
            audio_only: false,
            status: 0,
            received: false,
            bridged: 0,
            last_bridge: 0,
            wait_play: pref.wait_play,
            held_by_viewer: false,
            rate: 1.,
            media,
            plan,
            step: 0,
            attempt: 0,
            at: 0,
            failed: Rc::default(),
            handle: None,
            ready: false,
            watch: Watch::default(),
            started: 0,
            last_advance: 0,
            stalled: false,
            last_save: now(),
            position: seeking,
            requested: seeking,
            measured: 0.,
            tried: Vec::new(),
            transfer: None,
            stable: 0,
            track_counts: (usize::MAX, 0, 0),
            manual_audio: false,
            manual_sub: false,
            blocked: Rc::default(),
            stopped: false,
            drift: 0,
            resynced: 0,
            last_drift: 0,
            last_frames: 0,
            last_lost: 0,
            quality_reduced: false,
            frame_mark: now(),
            thumbnails: preview::Frames::default(),
        };
        if let Some(mini) = &mut preview {
            if p.media.live()
                && mini.channel == Some((p.media.index, p.plan[0].1))
                && mini.promote()
            {
                p.handle = mini.engine.take();
                p.failed = mini.failed.clone();
                p.started = mini.started;
                p.last_advance = now();
                p.watch.interrupt(now() as u64);
                p.wait_play = false;
                p.play();
                return Some(p);
            }
        }
        drop(preview);
        p.attach(pref);
        Some(p)
    }
    fn engine(&self) -> Engine {
        self.plan[self.step].1
    }
    fn release(&mut self) {
        let v = video();
        let _ = v.pause();
        self.ready = false;
        self.handle = None;
        let _ = v.remove_attribute("src");
        v.load();
    }
    fn attach(&mut self, pref: &Appearance) {
        self.timeline = Default::default();
        self.learned = false;
        self.first_sound = 0;
        self.started = now();
        self.last_advance = self.started;
        self.stable = 0;
        self.stalled = false;
        self.at = 0;
        self.stopped = false;
        self.ready = false;
        // Native decoders may not expose an HTTP status. Keep the explicit
        // live failure across fallback methods until playback or a new pass.
        if self.step == 0 || !self.media.live() || self.seen_image {
            self.status = 0;
        }
        self.failed = Rc::default();
        self.blocked = Rc::default();
        self.track_counts = (usize::MAX, 0, 0);
        self.drift = 0;
        self.frame_mark = now();
        self.watch.interrupt(now() as u64);
        self.manual_audio = false;
        self.manual_sub = false;
        self.last_frames = 0;
        self.last_lost = 0;
        let (i, e) = self.plan[self.step];
        let buf = (pref.cache.saturating_add((self.attempt.min(4) as u32) * 5)).clamp(3, 120);
        let history = if self.media.live() {
            self.network.live_minutes.min(60) * 60
        } else {
            90
        };
        match bind(
            video(),
            e,
            &self.media.urls[i],
            self.media.live(),
            self.failed.clone(),
            buf,
            history,
        ) {
            Ok(decoder) => {
                self.handle = decoder;
                if self.wait_play || self.held_by_viewer {
                    self.blocked.set(true);
                    self.wait_play = false
                } else {
                    self.play()
                }
                text(
                    "play-state",
                    &format!("{} · {}", tr("Ouverture"), e.label()),
                )
            }
            Err(_) => self.failed.set(true),
        }
    }
    fn play(&self) {
        if self.stopped {
            return;
        }
        let blocked = self.blocked.clone();
        let failed = self.failed.clone();
        blocked.set(false);
        if let Ok(p) = video().play() {
            spawn_local(async move {
                if let Err(e) = JsFuture::from(p).await {
                    match string(&e, "name").as_str() {
                        "AbortError" => (),
                        "NotAllowedError" => blocked.set(true),
                        _ => failed.set(true),
                    }
                }
            })
        }
    }
    fn note_cut(&mut self) {
        if self.ready && self.engine() == Engine::Hls && !self.stalled {
            reserve::note(&self.media.urls[self.plan[self.step].0]);
            self.stalled = true;
        }
    }
    fn retry(&mut self, cycle: bool) {
        if self.at > 0 || self.stopped {
            return;
        }
        if self.ready && !self.media.live() {
            let at = video().current_time();
            self.requested = if at.is_finite() && at > 0. {
                at
            } else {
                self.position
            }
        }
        if let Some(code) = self
            .handle
            .as_ref()
            .map(|h| h.status.get())
            .filter(|n| *n > 0)
        {
            self.status = code
        }
        let vod = !self.media.live();
        let working = self.ready || self.measured > 0.;
        let error = video().error().map(|e| e.code());
        let temporary = if self.failed.get() {
            self.handle.as_ref().is_some_and(|h| h.temporary.get()) || error == Some(2)
        } else {
            // With no decoder error the watchdog has timed out.
            error.is_none_or(|code| code == 2)
        };
        let playing = !self.held_by_viewer && !self.blocked.get() && !video().ended();
        if cycle && temporary && playing && !recovery::refused(self.status) {
            self.note_cut();
        }
        self.release();
        self.timeline = Default::default();
        let mut delay = 0;
        if cycle && (matches!(self.status, 429 | 521) || vod && recovery::refused(self.status)) {
            self.stopped = true;
            text(
                "play-state",
                match self.status {
                    429 => "Le serveur limite les demandes. Réessayez plus tard.",
                    521 if !vod => broadcast::failure(self.status, false, false),
                    _ => "Le serveur refuse cette lecture.",
                },
            );
            return;
        }
        if cycle && vod && (working || self.step + 1 == self.plan.len()) {
            let remaining = if self.measured > 0. {
                self.measured - self.requested
            } else {
                f64::NAN
            };
            let Some(wait) = recovery::vod_delay(
                &self.network,
                self.attempt,
                self.status,
                temporary,
                playing,
                remaining,
            ) else {
                self.stopped = true;
                text(
                    "play-state",
                    "Flux indisponible ou format incompatible. Relancez manuellement.",
                );
                return;
            };
            // Keep the address and decoder that had already started the film.
            if !working {
                self.step = 0
            }
            delay = wait;
            self.attempt += 1;
        } else if cycle {
            self.step += 1;
            if self.step >= self.plan.len() {
                if let Some(n) = self
                    .first_audible
                    .take()
                    .filter(|_| !self.seen_image && !self.audio_only)
                {
                    self.step = n;
                    self.audio_only = true;
                    self.at = now();
                    return;
                }
                self.step = 0;
                if self.media.live() && !self.seen_image && !self.audio_only {
                    self.stopped = true;
                    text(
                        "play-state",
                        broadcast::failure(self.status, !self.received, self.first_sound > 0),
                    );
                    return;
                }
                let Some(wait) = reconnect(self.attempt, self.media.live())
                    .filter(|_| self.network.retry(self.media.live(), self.attempt))
                else {
                    self.stopped = true;
                    text(
                        "play-state",
                        "Flux indisponible ou format incompatible. Relancez manuellement.",
                    );
                    return;
                };
                delay = wait;
                self.attempt += 1;
            }
        }
        self.at = now() + delay;
        text(
            "play-state",
            &format!(
                "{} {:.1} s · {}",
                tr("Nouvelle tentative dans"),
                delay as f64 / 1000.,
                self.engine().label()
            ),
        )
    }
    fn source(&self) -> (JsValue, bool) {
        if self.engine() == Engine::Hls {
            if let Some(h) = &self.handle {
                return (h.obj.clone(), true);
            }
        }
        (video().into(), false)
    }
    fn track_key(&self, field: &str) -> String {
        let item = self.media.parent.as_ref().unwrap_or(&self.media.key);
        format!("{field}:{item}")
    }
    fn track_value(&self, field: &str, value: i32) -> Option<String> {
        if field == "subs" && value == -1 {
            return Some("off".into());
        }
        let (obj, hls) = self.source();
        if value < 0 {
            return None;
        }
        if field == "quality" && hls {
            let level = get(&get(&obj, "levels"), &value.to_string());
            let h = num(&level, "height") as u32;
            let b = num(&level, "bitrate") as u32;
            return (h > 0).then(|| format!("{h}:{b}"));
        }
        let key = if field == "audio" {
            "audioTracks"
        } else if hls {
            "subtitleTracks"
        } else {
            "textTracks"
        };
        tracks(&obj, key).get(value as usize).map(track_signature)
    }
    fn select(&mut self, field: &str, value: i32) {
        let (obj, hls) = self.source();
        match field {
            "audio" if value >= 0 => {
                self.manual_audio = true;
                choose_track(&obj, hls, true, value)
            }
            "subs" if value >= -1 => {
                self.manual_sub = true;
                choose_track(&obj, hls, false, value)
            }
            "quality" if hls => put(&obj, "currentLevel", value),
            _ => {
                self.manual_audio = false;
                self.manual_sub = false;
                self.track_counts = (usize::MAX, 0, 0);
            }
        }
    }
    fn menus(&mut self, languages: &Languages, pref: &Appearance) {
        let (obj, hls) = self.source();
        let key = if hls { "subtitleTracks" } else { "textTracks" };
        let audio = tracks(&obj, "audioTracks");
        let subtitles = tracks(&obj, key);
        let levels = get(&obj, "levels");
        let count = (num(&levels, "length") as usize).min(100);
        let counts = (audio.len(), subtitles.len(), count);
        if counts == self.track_counts {
            return;
        }
        self.track_counts = counts;
        for (id, rows, manual, lang, mode) in [
            (
                "audio",
                audio,
                self.manual_audio,
                &languages.audio_language,
                "auto",
            ),
            (
                "subs",
                subtitles,
                self.manual_sub,
                &languages.subtitle_language,
                subtitle_mode(&languages.subtitle_mode, &pref.subtitles),
            ),
        ] {
            let current = val(id);
            let sound = id == "audio";
            element(id).set_text_content(None);
            add_option(
                id,
                "-2",
                &tr(if sound {
                    "Audio auto"
                } else {
                    "Sous-titres auto"
                }),
            );
            if !sound {
                add_option(id, "-1", &tr("Désactivés"))
            }
            for (i, r) in rows.iter().enumerate() {
                add_option(id, &i.to_string(), &r.label)
            }
            if manual {
                set(id, &current);
                continue;
            }
            let remembered = pref.tracks.get(&self.track_key(id)).and_then(|saved| {
                if !sound && saved == "off" {
                    Some(-1)
                } else {
                    rows.iter()
                        .position(|row| &track_signature(row) == saved)
                        .map(|i| i as i32)
                }
            });
            let pick = if remembered.is_some() {
                remembered
            } else if mode == "off" || lang == "off" {
                Some(-1)
            } else if mode != "auto" || !matches!(lang.as_str(), "auto" | "original") {
                track_index(&rows, lang, mode, sound)
                    .map(|i| i as i32)
                    .or((mode == "forced").then_some(-1))
            } else {
                None
            };
            if let Some(v) = pick {
                choose_track(&obj, hls, sound, v);
                // The inherited visibility applies to the decoder. Keep “Auto”
                // selected until a title or a profile explicitly picks a track.
                let inherited = !sound
                    && remembered.is_none()
                    && languages.subtitle_mode == "auto"
                    && lang == "auto";
                if !inherited {
                    set(id, &v.to_string())
                }
            }
        }
        element("quality").set_text_content(None);
        add_option("quality", "-1", &tr("Qualité auto"));
        let selected = pref.tracks.get(&self.track_key("quality"));
        let cap = pref.quality.parse::<u32>().unwrap_or_default();
        let mut chosen = None;
        for i in 0..count {
            let level = get(&levels, &i.to_string());
            let h = num(&level, "height");
            let kbps = num(&level, "bitrate") / 1000.;
            add_option("quality", &i.to_string(), &format!("{h}p · {kbps:.0} kb/s"));
            if self
                .network
                .accepts_level(h as u32, (kbps * 1000.) as u32, cap)
            {
                chosen = Some(i);
                if hls
                    && selected.is_some_and(|s| {
                        *s == format!("{}:{}", h as u32, num(&level, "bitrate") as u32)
                    })
                {
                    put(&obj, "currentLevel", i as i32);
                    set("quality", &i.to_string());
                }
            }
        }
        if hls && (cap > 0 || self.network.bitrate > 0) && count > 0 {
            put(&obj, "autoLevelCapping", chosen.unwrap_or_default() as i32)
        }
    }
    fn tick(&mut self, pref: &Appearance, languages: &Languages, preview: bool) -> bool {
        if self.stopped {
            return false;
        }
        let t = now();
        if self.at > 0 {
            if t >= self.at {
                self.attach(pref)
            }
            return false;
        }
        let v = video();
        if self.failed.get() || v.error().is_some() {
            self.retry(true);
            return false;
        }
        if self.blocked.get() && !self.held_by_viewer {
            text("play-state", "Appuyez sur Lecture pour démarrer la vidéo.");
            if v.paused() {
                return false;
            }
            self.blocked.set(false)
        }
        if !self.media.live() && v.duration().is_finite() && v.duration() > 0. {
            self.measured = v.duration();
        }
        if !self.ready && v.ready_state() >= 1 {
            if let Some(cut) = self.transfer.take() {
                if cut.compatible(v.duration()) {
                    self.requested = cut.position;
                } else {
                    text("play-state", "La durée a changé. Lecture depuis le début.");
                }
            }
            self.ready = true;
            v.set_playback_rate(self.rate);
            if self.requested > 0. && !self.media.live() {
                let pos = if v.duration().is_finite() {
                    self.requested.min((v.duration() - 1.).max(0.))
                } else {
                    self.requested
                };
                v.set_current_time(pos)
            }
            self.requested = 0.;
            self.last_advance = t;
        }
        let live = self.media.live();
        let last = self.step + 1 >= self.plan.len();
        let elapsed_open = t - self.started;
        let got = v.ready_state() > 0 || v.buffered().length() > 0;
        self.received |= got;
        if !self.ready
            || live
                && v.ready_state() < 2
                && !v.paused()
                && !self.seen_image
                && self.first_sound == 0
        {
            let timeout = if live {
                broadcast::silence(self.network.timeout, self.engine() == Engine::Ts, last, got)
            } else {
                f64::from(self.network.timeout.clamp(5, 90))
            };
            if elapsed_open as f64 > timeout * 1000. {
                self.retry(true)
            } else if live && elapsed_open >= 6000 {
                text(
                    "play-state",
                    if last {
                        "Toujours rien, dernier essai…"
                    } else {
                        "La chaîne met du temps à répondre…"
                    },
                )
            }
            return false;
        }
        let pos = v.current_time();
        let hidden = doc().hidden();
        let active = !v.paused() && !v.seeking() && !v.ended() && !hidden;
        if live && v.ready_state() >= 2 {
            let spans = broadcast::ranges(if self.engine() == Engine::Native {
                v.seekable()
            } else {
                v.buffered()
            });
            self.timeline
                .observe(broadcast::clock(), pos, &spans, self.network.live_minutes);
            if v.video_width() > 0 {
                self.seen_image = true;
                self.first_audible = None;
                self.audio_only = false;
                self.first_sound = 0;
            } else if active && !broadcast::radio(&self.media.urls[self.plan[self.step].0]) {
                if self.first_sound == 0 {
                    self.first_sound = t
                }
                if !self.audio_only && !last && t - self.first_sound >= 4000 {
                    self.first_audible.get_or_insert(self.step);
                    self.retry(true);
                    return false;
                }
                if t - self.first_sound >= 12000 {
                    self.audio_only = true
                }
            }
        }
        if !active || pos != self.position {
            self.last_advance = t;
            if active && v.ready_state() >= 3 {
                self.stalled = false;
            }
        } else if t - self.last_advance > 1500 && v.ready_state() < 3 {
            self.note_cut();
        }
        self.position = pos;
        if active && live && t - self.last_advance > 1200 && t - self.last_bridge > 3500 {
            if let Some(target) = broadcast::bridge(&broadcast::ranges(v.buffered()), pos) {
                v.set_current_time(target);
                self.watch.interrupt(t as u64);
                self.bridged = self.bridged.saturating_add(1);
                self.last_bridge = t;
                self.last_advance = t;
                return false;
            }
        }
        if active && t - self.last_advance > i64::from(self.network.stall.clamp(5, 90)) * 1000 {
            self.retry(true);
            return false;
        }
        if active && t - self.last_advance < 1500 {
            if self.stable == 0 {
                self.stable = t
            }
            if t - self.stable > 30000 {
                self.attempt = 0
            }
        } else {
            self.stable = 0
        }
        let (frames, lost, audio) = quality();
        let seekable = v.seekable().length() > 0;
        let action = self.watch.read(Sample {
            clock: t as u64,
            position: (pos * 1000.) as u64,
            frames,
            lost,
            audio,
            duration: if v.duration().is_finite() {
                (v.duration() * 1000.) as u64
            } else {
                0
            },
            live,
            playing: active,
            seekable,
        });
        let (mark, skew) = OBSERVED.get();
        if active {
            observe_frame();
            if preview
                && device::name(pref) != "fluid"
                && !self.quality_reduced
                && !live
                && t - self.started >= 500
            {
                self.thumbnails.capture(&v);
            }
        }
        if active
            && seekable
            && t - mark < 1800
            && mark > self.frame_mark
            && t - self.started > 4500
            && t - self.last_drift > 6000
        {
            self.frame_mark = mark;
            self.drift = if skew.abs() > 1.25 {
                self.drift.saturating_add(1)
            } else {
                0
            }
        } else if !active {
            self.drift = 0
        }
        if matches!(action, Action::Stop) {
            self.requested = pos;
            self.release();
            self.stopped = true;
            text(
                "play-state",
                "Lecture interrompue après plusieurs blocages.",
            );
            return false;
        }
        if action == Action::Reopen || self.drift >= 3 && self.resynced >= 2 {
            if self.resynced >= 3 {
                self.requested = pos;
                self.release();
                self.stopped = true;
                text(
                    "play-state",
                    "Image instable. Relancez avec une autre version.",
                );
                return false;
            }
            self.resynced += 1;
            self.retry(false);
            return false;
        }
        let correction = action == Action::Resync || self.drift >= 3;
        if correction && seekable {
            let target = if live {
                self.timeline.repair(pos)
            } else {
                pos + 0.04
            };
            v.set_current_time(target.max(0.));
            self.watch.interrupt(t as u64);
            self.resynced += 1;
            self.drift = 0;
            self.last_drift = t;
        }
        let output = frames.saturating_sub(self.last_frames);
        let drops = lost.saturating_sub(self.last_lost);
        if !self.quality_reduced
            && active
            && drops > 8
            && drops > output / 4
            && pref.effect != "normal"
        {
            attr(&doc().body().unwrap(), "data-effect", "normal");
            self.quality_reduced = true;
        }
        self.last_frames = frames;
        self.last_lost = lost;
        let buffered = v.buffered();
        let mut buffer = 0.;
        for n in 0..buffered.length() {
            if buffered.start(n).unwrap_or(f64::MAX) <= pos && buffered.end(n).unwrap_or(0.) >= pos
            {
                buffer = buffered.end(n).unwrap_or(pos) - pos;
                break;
            }
        }
        let delta = if t - mark < 2500 && mark > self.started {
            format!(" · Δ {} {:+.0} ms", tr("image"), skew * 1000.)
        } else {
            String::new()
        };
        let lag = self.timeline.lag(pos);
        let state = if self.audio_only {
            "Cette chaîne n’envoie que du son pour le moment."
        } else if correction {
            "Synchronisation…"
        } else if v.paused() {
            "Pause"
        } else if v.ready_state() < 3 {
            "Mise en mémoire…"
        } else if live {
            if lag > 2. {
                "Différé"
            } else {
                "Direct"
            }
        } else {
            "Lecture"
        };
        // A running or paused film already has its clock, duration and state in
        // the tray. Keep the overlay for the live buffer and actionable notices.
        if !live && matches!(state, "Lecture" | "Pause") {
            text("play-state", "");
        } else {
            let time = if live && lag > 2. {
                format!("−{}", elapsed(lag))
            } else {
                elapsed(pos)
            };
            text("play-state", &format!("{} · {time}", tr(state)));
        }
        text(
            "stats",
            &format!(
                "{} · {}×{} · {} {:.1} s · {} {} {}{} · {} {}{}",
                self.engine().label(),
                v.video_width(),
                v.video_height(),
                if ENGLISH.get() { "buffer" } else { "réserve" },
                buffer,
                lost,
                if ENGLISH.get() {
                    "frames dropped out of"
                } else {
                    "images perdues sur"
                },
                frames + lost,
                delta,
                self.resynced,
                if ENGLISH.get() {
                    "resyncs"
                } else {
                    "recalages"
                },
                if self.quality_reduced {
                    if ENGLISH.get() {
                        " · filter suspended"
                    } else {
                        " · filtre suspendu"
                    }
                } else {
                    ""
                }
            ),
        );
        self.menus(languages, pref);
        if active && t - self.last_save >= 5000 {
            self.last_save = t;
            true
        } else {
            false
        }
    }
}
impl App {
    fn stream_urls(&self, i: usize, item: &Item) -> Vec<String> {
        let mut urls = self
            .details
            .get(&i)
            .map(|d| d.playback_urls.clone())
            .unwrap_or_default();
        if !urls.contains(&item.url) {
            urls.insert(0, item.url.clone())
        }
        if item.kind == Kind::Live
            && self
                .head
                .as_ref()
                .is_some_and(|h| matches!(h.source, Source::Xtream { .. }))
            && item.url.contains("/live/")
        {
            if let Some(prefix) = item.url.strip_suffix(".m3u8") {
                let first = self.head.as_ref().is_some_and(|h| h.ts);
                urls.insert(if first { 0 } else { 1 }, format!("{prefix}.ts"))
            }
        }
        urls
    }
    pub fn play_selected(&mut self, restart: bool) {
        let Some(i) = self.selected.filter(|&i| self.visible(i)) else {
            return;
        };
        let item = self.list.items[i].clone();
        if item.kind == Kind::Series {
            let recent = self.me().entry(&self.ids[i]);
            let n = recent
                .and_then(|h| {
                    self.episodes
                        .iter()
                        .position(|it| reference(self.alias(), it) == h.id)
                        .map(|n| {
                            if h.completed && h.resume() == 0. && n + 1 < self.episodes.len() {
                                n + 1
                            } else {
                                n
                            }
                        })
                })
                .unwrap_or_default();
            self.episode(n, restart);
            return;
        }
        let urls = self.stream_urls(i, &item);
        self.launch(
            Media {
                index: i,
                item,
                key: self.ids[i].clone(),
                parent: None,
                episode: None,
                replay: false,
                urls,
            },
            restart,
        )
    }
    pub fn episode(&mut self, n: usize, restart: bool) {
        let Some(i) = self.selected.filter(|&i| self.visible(i)) else {
            return;
        };
        let Some(item) = self.episodes.get(n).cloned() else {
            return;
        };
        let key = reference(self.alias(), &item);
        let urls = vec![item.url.clone()];
        self.active_episode = n;
        self.season = item.group.clone();
        if let Some(f) = self
            .family
            .me_mut()
            .followed_series
            .iter_mut()
            .find(|f| f.id == self.ids[i])
        {
            f.new.remove(&key);
        }
        self.launch(
            Media {
                index: i,
                item,
                key,
                parent: Some(self.ids[i].clone()),
                episode: Some(n),
                replay: false,
                urls,
            },
            restart,
        );
        self.draw_detail()
    }
    pub fn play_program(&mut self, n: usize) {
        let Some(i) = self.selected else { return };
        let Some(p) = self.programmes(i).get(n) else {
            return;
        };
        let Some(url) = self.replay(i, p) else {
            if p.start <= now() / 1000 && p.end > now() / 1000 {
                self.play_selected(false)
            }
            return;
        };
        let item = Item {
            title: p.title.clone(),
            url: url.clone(),
            kind: Kind::Movie,
            ..Default::default()
        };
        self.launch(
            Media {
                index: i,
                item,
                key: format!("{}-replay-{}", self.ids[i], p.start),
                parent: None,
                episode: None,
                replay: true,
                urls: vec![url],
            },
            false,
        )
    }
    fn launch(&mut self, media: Media, restart: bool) {
        let keep = self.sleep_at;
        let remaining = if self.sleep_parent == media.parent {
            self.sleep_count
        } else {
            0
        };
        let preview = self.preview.borrow_mut().take();
        self.release_player();
        self.sleep_at = keep;
        self.sleep_count = remaining;
        self.sleep_parent = media.parent.clone();
        self.cancel_next = false;
        self.report = Some(Report {
            session: vault::uid(),
            started: now(),
            ..Default::default()
        });
        shut("detail-dialog");
        // Resolve the accessible name and header height before the dialog
        // places initial focus and computes the Return key's tooltip.
        text(
            "playing",
            &media
                .episode
                .map(|n| self.episode_name(n))
                .unwrap_or_else(|| self.title(media.index).to_owned()),
        );
        if media.replay {
            text("playing", &media.item.title)
        }
        popup("play-dialog");
        show("episode-panel", false);
        show("next-episode", false);
        show("player-epg", media.live());
        show("player-next", media.episode.is_some());
        self.controls_at = now();
        let pref = self.pref();
        video().set_muted(pref.muted);
        video().set_playback_rate(1.);
        pressed("mute", pref.muted);
        system_keys(true);
        let pos = if !pref.resume || restart || media.live() {
            0.
        } else {
            self.me().resume(&media.key)
        };
        set("speed", "1");
        text("stats", "");
        attr(&doc().body().unwrap(), "data-effect", &pref.effect);
        self.decoder = Playback::make(media, &pref, pos, preview, self.local_video.as_deref());
        self.sync_tray();
        self.wake_player();
        if device::tv() || pref.remote {
            let _ = element("pause").focus();
        }
        if self.decoder.is_none() {
            text(
                "play-state",
                "Ce flux ne possède pas d’adresse HTTP(S) lisible.",
            )
        }
    }
    pub fn checkpoint(&mut self, ended: bool) {
        let Some(p) = self
            .decoder
            .as_ref()
            .filter(|p| p.ready && !p.stopped && p.at == 0)
        else {
            return;
        };
        let v = video();
        let live = p.media.live();
        let duration = if !live && v.duration().is_finite() {
            v.duration().max(0.)
        } else {
            0.
        };
        let seconds = if live {
            0.
        } else if ended && duration > 0. {
            duration
        } else {
            v.current_time().max(0.)
        };
        if !live && !ended && seconds < 1. {
            return;
        }
        let (season, episode) = episode_numbers(&p.media.item);
        let point = History {
            id: p.media.key.clone(),
            series_id: p.media.parent.clone(),
            seconds: if duration > 0. {
                seconds.min(duration)
            } else {
                seconds
            },
            duration,
            completed: !live && (ended || duration > 0. && seconds / duration >= 0.95),
            updated: stamp(now()),
            season,
            episode,
            ..Default::default()
        };
        self.family.me_mut().record(point);
        self.save();
    }
    pub fn ended(&mut self) {
        if !video().ended() {
            return;
        }
        self.sync_tray();
        self.checkpoint(true);
        if self.sleep_count > 0 && self.playing_episode().is_some() {
            self.sleep_count -= 1;
            if self.sleep_count == 0 {
                self.stop();
                status("Minuterie terminée.");
                return;
            }
        }
        if let Some(p) = &mut self.decoder {
            if p.media.live() && !self_is_demo(&p.media.item) {
                // A finite live playlist or an EOF is a disconnect. Keep the
                // working decoder first and respect the user's retry setting.
                if !p.learned {
                    p.retry(true);
                } else if p.network.retry(true, p.attempt) {
                    p.note_cut();
                    let delay = reconnect(p.attempt, true).unwrap_or_default();
                    p.retry(false);
                    p.attempt = p.attempt.saturating_add(1);
                    p.at += delay;
                    text("play-state", "Reconnexion au direct…");
                } else {
                    p.stopped = true;
                    text("play-state", "Le direct a été interrompu.");
                }
                return;
            }
            let n = p.media.episode;
            let same = self.selected == Some(p.media.index);
            if let Some(k) = n.filter(|n| {
                same && !self.cancel_next && self.pref().auto_next && n + 1 < self.episodes.len()
            }) {
                self.episode(k + 1, false);
                return;
            }
        }
        self.stop();
        self.draw_detail();
        self.render()
    }
    pub fn pause(&mut self) {
        if let Some(p) = &mut self.decoder {
            if p.stopped {
                p.held_by_viewer = false;
                p.attempt = 0;
                p.attach(&self.family.options().clone());
                return;
            }
            if video().paused() {
                p.held_by_viewer = false;
                p.blocked.set(false);
                if p.media.live() {
                    let v = video();
                    let at = v.current_time();
                    if let Some(target) = p.timeline.jump(at, 0.).filter(|t| *t > at + 0.5) {
                        v.set_current_time(target);
                        p.watch.interrupt(now() as u64);
                    }
                }
                p.play()
            } else {
                p.held_by_viewer = true;
                let _ = video().pause();
                self.checkpoint(false)
            }
        }
    }
    pub fn seek(&mut self, by: f64) {
        let v = video();
        let base = self
            .transport
            .pending
            .filter(|pending| pending.pending(now(), v.current_time(), v.seeking()))
            .map_or(v.current_time(), |p| p.time);
        self.seek_to(base + by, true)
    }
    fn seek_to(&mut self, requested: f64, preview: bool) {
        if !requested.is_finite() {
            return;
        }
        let v = video();
        let ms = now();
        let pending = self
            .transport
            .pending
            .filter(|p| p.pending(ms, v.current_time(), v.seeking()));
        let span = self.time_range();
        let Some(p) = &mut self.decoder else { return };
        let live = p.media.live();
        let Some((a, b)) = span
            .or_else(|| pending.map(|s| s.range))
            .filter(|(a, b)| a.is_finite() && b.is_finite() && b > a)
        else {
            return;
        };
        let target = requested.clamp(a, b);
        if (target - v.current_time()).abs() < 0.05 && !v.seeking() {
            return;
        }
        self.transport.pending = Some(transport::Seek {
            time: target,
            range: (a, b),
            expires: ms + 5_000,
        });
        v.set_current_time(target);
        p.watch.interrupt(ms as u64);
        p.frame_mark = ms;
        p.drift = 0;
        p.last_drift = ms;
        Self::write_position((a, b), target, live, true);
        if preview && !live {
            self.last_preview = ms;
            show("thumbnail", true);
            p.thumbnails.show(target);
            events::defer(
                move || {
                    events::if_idle(|a| {
                        if !a.scrubbing && a.last_preview == ms {
                            show("thumbnail", false)
                        }
                    })
                },
                1100,
            );
        }
    }
    pub fn cancel_scrub(&mut self) {
        self.scrubbing = false;
        self.scrub_range = None;
        self.last_preview = 0;
        show("thumbnail", false);
        element("thumbnail").set_text_content(None);
        if let Some(range) = self.time_range() {
            Self::write_position(
                range,
                video().current_time(),
                self.decoder.as_ref().is_some_and(|p| p.media.live()),
                true,
            );
        }
    }
    pub fn exit_theatre(&self) {
        toggle_class(&doc().body().unwrap(), "theatre", false)
    }
    pub fn stop(&mut self) {
        if shown("play-dialog") && doc().fullscreen_element().is_some() {
            transport::full_screen();
        }
        self.release_player()
    }
    fn release_player(&mut self) {
        self.stop_preview();
        self.checkpoint(false);
        self.sync_tray();
        if let Some(mut p) = self.decoder.take() {
            if let Some(r) = &mut self.report {
                if r.state != "failed" {
                    r.state = "ended".into()
                }
            }
            p.release()
        }
        system_keys(false);
        self.reset_transport();
        element("thumbnail").set_text_content(None);
        show("thumbnail", false);
        self.sleep_at = 0;
        self.sleep_count = 0;
        self.sleep_parent = None;
        set("sleep", "0");
        shut("media-dialog");
        shut("play-dialog");
        self.exit_theatre()
    }
    fn zap_rows(&self, live: bool) -> Vec<usize> {
        let kind = if live { Kind::Live } else { Kind::Movie };
        let allowed = |&i: &usize| self.visible(i) && self.list.items[i].kind == kind;
        let mut rows: Vec<_> = self.matches.iter().copied().filter(allowed).collect();
        if self.selected.is_none_or(|s| !rows.contains(&s)) {
            rows = (0..self.list.items.len()).filter(allowed).collect();
        }
        rows
    }
    pub fn channel_page(&self, page: Option<usize>) {
        const SIZE: usize = 48;
        let root = element("channel-rows");
        root.set_text_content(None);
        let query = fold(val("channel-find").trim());
        let target = query.parse::<u32>().ok();
        let mut channels: Vec<_> = self
            .zap_rows(true)
            .into_iter()
            .filter(|&i| {
                query.is_empty()
                    || target.is_some() && self.list.items[i].channel_number == target
                    || fold(&format!(
                        "{} {}",
                        self.title(i),
                        self.group_label(&self.list.items[i].group)
                    ))
                    .contains(&query)
            })
            .collect();
        // An exact provider number wins over digits in another channel's title.
        if target.is_some() {
            channels.sort_by_key(|&i| self.list.items[i].channel_number != target);
        }
        let current = page
            .unwrap_or_else(|| {
                channels
                    .iter()
                    .position(|&i| Some(i) == self.selected)
                    .unwrap_or_default()
                    / SIZE
            })
            .min(channels.len().saturating_sub(1) / SIZE);
        attr(&root, "data-page", &current.to_string());
        if channels.is_empty() {
            append(&root, "p", &tr("Aucune chaîne trouvée."));
            return;
        }
        let nav = row(&root);
        if current > 0 {
            button(&nav, "channel-before", "Précédente");
        }
        append(
            &nav,
            "span",
            &format!(
                "{}–{} / {}",
                current * SIZE + 1,
                ((current + 1) * SIZE).min(channels.len()),
                channels.len()
            ),
        );
        if channels.len() > (current + 1) * SIZE {
            button(&nav, "channel-after", "Suivante");
        }
        for &i in channels.iter().skip(current * SIZE).take(SIZE) {
            let title = self.title(i);
            let label = self.list.items[i]
                .channel_number
                .map_or_else(|| title.to_owned(), |n| format!("{n} · {title}"));
            let b = button(&root, &format!("channel-{i}"), &label);
            pressed(&b.id(), self.selected == Some(i))
        }
    }
    pub fn skip(&mut self, forward: bool) {
        if let Some(n) = self
            .decoder
            .as_ref()
            .filter(|p| Some(p.media.index) == self.selected)
            .and_then(|p| p.media.episode)
        {
            let next = if forward {
                n.checked_add(1)
            } else {
                n.checked_sub(1)
            };
            if let Some(k) = next {
                self.episode(k, false)
            }
            return;
        }
        let live = self.decoder.as_ref().is_some_and(|p| p.media.live());
        let rows = self.zap_rows(live);
        if rows.is_empty() {
            return;
        }
        let pos = self
            .selected
            .and_then(|i| rows.iter().position(|&n| n == i))
            .unwrap_or_default();
        let idx = if forward {
            (pos + 1) % rows.len()
        } else {
            (pos + rows.len() - 1) % rows.len()
        };
        self.open(rows[idx]);
        if self.item().is_some_and(|it| it.kind == Kind::Movie) {
            self.play_selected(false)
        }
    }
    pub fn player_control(&mut self, id: &str) -> bool {
        match id {
            "before" => self.skip(false),
            "after" => self.skip(true),
            "play" => self.play_selected(false),
            "restart" => self.play_selected(true),
            "pause" => self.pause(),
            "backward" => self.seek(-(self.pref().step as f64)),
            "forward" => self.seek(self.pref().step as f64),
            "stop" => {
                self.stop();
                self.render();
                self.draw_detail();
                self.render_dock()
            }
            "expand" => {
                let _ = doc().body().unwrap().class_list().toggle("theatre");
                window().scroll_to_with_x_and_y(0., 0.)
            }
            "fullscreen" => transport::full_screen(),
            "retry" => {
                if let Some(p) = &mut self.decoder {
                    p.attempt = 0;
                    p.stopped = false;
                    p.at = 0;
                    p.retry(false)
                } else {
                    self.play_selected(false)
                }
            }
            "pip" => transport::picture_in_picture(),
            _ => return false,
        }
        true
    }
    fn select_track(&mut self, id: &str, choice: i32) {
        if let Some(p) = &mut self.decoder {
            let key = p.track_key(id);
            let value = p.track_value(id, choice);
            p.select(id, choice);
            let saved = &mut self.family.options().tracks;
            match value {
                Some(v) => {
                    saved.insert(key, v);
                }
                None => {
                    saved.remove(&key);
                }
            }
            while saved.len() > 240 {
                saved.pop_first();
            }
            self.save();
        }
    }
    pub fn media_change(&mut self, id: &str) -> bool {
        match id {
            "scrub" => self.scrub(true),
            "volume" => {
                let volume = val(id).parse::<u8>().unwrap_or(80).min(100);
                video().set_volume(volume as f64 / 100.);
                self.family.options().volume = volume;
                self.save();
            }
            "speed" => {
                let rate = val(id).parse::<f64>().unwrap_or(1.).clamp(0.5, 2.);
                if let Some(p) = &mut self.decoder {
                    p.rate = rate;
                }
                video().set_playback_rate(rate);
            }
            "effects" | "fit" => {
                let o = self.family.options();
                if id == "fit" {
                    o.resolution = val(id)
                } else {
                    o.effect = val(id);
                    if let Some(p) = &mut self.decoder {
                        p.quality_reduced = false
                    }
                }
                self.apply_style();
                self.save();
            }
            "quality" | "audio" | "subs" => self.select_track(id, val(id).parse().unwrap_or(-2)),
            "sleep" => {
                let s = val(id).parse::<i64>().unwrap_or_default();
                self.sleep_at = if s > 0 { now() + s * 60000 } else { 0 }
            }
            _ => return false,
        }
        true
    }
    pub fn tick(&mut self) {
        self.slide_tick();
        self.clip_tick();
        self.check_preview();
        let t = now();
        if self.clock != t / 60000 {
            self.clock = t / 60000;
            self.render_clock();
            self.grid_tick();
            if self.decoder.is_none()
                && !doc().hidden()
                && self.loading.is_none()
                && self.remote_source()
                && self
                    .head
                    .as_ref()
                    .is_some_and(|h| due(Date::now() - h.saved_at, &self.pref().frequency, false))
                && t - self.last_refresh > 600000
            {
                self.refresh()
            }
        }
        if self.sleep_at != 0 && t >= self.sleep_at {
            self.stop();
            status("Minuterie terminée.");
            return;
        }
        if let Some(i) = self
            .decoder
            .as_ref()
            .filter(|p| p.media.live() && p.ready && !p.stopped)
            .map(|p| p.media.index)
        {
            self.watch_guide(i, t);
        }
        if self.decoder.is_some() {
            self.sync_tray();
            if let Some(p) = self.decoder.as_mut().filter(|p| {
                p.media.live()
                    && !p.learned
                    && p.ready
                    && p.at == 0
                    && !p.stopped
                    && video().video_width() > 0
                    && video().ready_state() >= 2
            }) {
                p.learned = true;
                let method = broadcast::technique(&p.media.urls[p.plan[p.step].0], p.engine());
                if self
                    .family
                    .options()
                    .routes
                    .save(&p.media.key, &p.media.item.group, method)
                {
                    self.save();
                }
            }
            toggle_class(
                &element("play-dialog"),
                "quiet",
                t - self.controls_at > 3800
                    && !self.scrubbing
                    && !video().paused()
                    && element("episode-panel").hidden()
                    && element("next-episode").hidden()
                    && (!element("play-actions")
                        .matches(":focus-within")
                        .unwrap_or(false)
                        || device::tv()
                        || self
                            .family
                            .options
                            .get(&self.family.me().id)
                            .is_some_and(|pref| pref.remote)),
            );
            let person = self.family.me();
            let fallback;
            let pref = if let Some(pref) = self.family.options.get(&person.id) {
                pref
            } else {
                fallback = Appearance::default();
                &fallback
            };
            let tracks = &person.portable_state.audio_preferences;
            let preview = !person.preferences.hide_spoilers;
            if self
                .decoder
                .as_mut()
                .is_some_and(|p| p.tick(pref, tracks, preview))
            {
                self.checkpoint(false)
            }
        }
    }
}
fn self_is_demo(item: &Item) -> bool {
    item.url == "demo:video"
}

#[derive(Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    session: String,
    engine: String,
    state: String,
    width: u32,
    height: u32,
    first_frame_ms: Option<i64>,
    buffer_seconds: u32,
    held_seconds: u32,
    delayed_seconds: u32,
    bridged_gaps: u32,
    interruptions: u32,
    reconnections: u32,
    dropped_frames: u64,
    decoded_frames: u64,
    total_frames: u64,
    dropped_percent: f64,
    filter_suspended: bool,
    #[serde(skip)]
    previous: (u64, u64),
    resyncs: u8,
    #[serde(skip)]
    started: i64,
    #[serde(skip)]
    last_attempt: i64,
}
impl Report {
    fn sample_frames(&mut self, shown: u64, dropped: u64) {
        // A decoder may reset its counters when the URL is reattached. A
        // repeated observation of an unchanged counter contributes nothing.
        let reset = shown.saturating_add(dropped) < self.previous.0.saturating_add(self.previous.1)
            || dropped < self.previous.1;
        if reset {
            self.previous = (0, 0)
        }
        self.decoded_frames = self
            .decoded_frames
            .saturating_add(shown.saturating_sub(self.previous.0));
        self.dropped_frames = self
            .dropped_frames
            .saturating_add(dropped.saturating_sub(self.previous.1));
        self.total_frames = self.decoded_frames.saturating_add(self.dropped_frames);
        self.dropped_percent =
            (10000. * self.dropped_frames as f64 / self.total_frames.max(1) as f64).round() / 100.;
        self.previous = (shown, dropped);
    }
}
impl App {
    pub fn playing_episode(&self) -> Option<usize> {
        self.decoder.as_ref()?.media.episode
    }
    pub fn tray(&self) {
        let root = element("play-actions");
        for (id, title, art) in [
            ("channel-menu", "Chaînes", "list"),
            ("episode-menu", "Épisodes", "list"),
            ("before", "Précédente", "◀"),
            ("backward", "−15 s", "back15"),
            ("pause", "Lecture", "▶"),
            ("after", "Suivante", "▶"),
            ("forward", "+15 s", "ahead15"),
            ("live-now", "Revenir au direct", "●"),
            ("player-fav", "Favori", "star"),
            ("languages", "Langues", "list"),
            ("other-version", "Autre version", "list"),
            ("player-epg", "Guide et replay", "clock"),
            ("timer", "Minuterie", "clock"),
            ("player-options", "Réglages", "gear"),
            ("mute", "Son", "audio"),
        ] {
            let b = if art.is_ascii() {
                sign(&root, id, art, title)
            } else {
                let b = button(&root, id, "");
                b.set_class_name("sign-key");
                attr(&b, "aria-label", &tr(title));
                attr(&b, "title", &tr(title));
                append(&b, "b", art);
                b
            };
            if matches!(id, "backward" | "forward") {
                let glyph = b.first_element_child().unwrap();
                styled(&glyph, "small", "skip-seconds", "15");
            }
        }
    }
    fn timer_dialog(&self) {
        let root = dialog("Minuterie");
        append(
            &root,
            "p",
            &tr("La durée continue en pause. L’arrêt par épisodes suit la série en cours."),
        );
        let duration = field(&root, "minutes", "Durée (minutes)", "number", "30");
        attr(&duration, "min", "1");
        attr(&duration, "max", "1440");
        button(&root, "timer-minutes", "Arrêter après cette durée");
        if self.playing_episode().is_some() {
            let count = field(
                &root,
                "episode-count",
                "Nombre d’épisodes",
                "number",
                &self.sleep_count.max(1).to_string(),
            );
            attr(&count, "min", "1");
            attr(&count, "max", "100");
            button(&root, "timer-count", "Arrêter après ces épisodes");
        }
        button(&root, "timer-off", "Annuler la minuterie");
        with_id(&root, "p", "timer-error", "");
    }
    fn assign_timer(&mut self, action: &str) {
        let (minutes, count) = match action {
            "timer-minutes" => (
                val("minutes")
                    .parse::<i64>()
                    .ok()
                    .filter(|n| (1..=1440).contains(n)),
                Some(0usize),
            ),
            "timer-count" => (
                Some(0),
                val("episode-count")
                    .parse::<usize>()
                    .ok()
                    .filter(|n| (1..=100).contains(n)),
            ),
            _ => (Some(0), Some(0)),
        };
        let (Some(minutes), Some(count)) = (minutes, count) else {
            text("timer-error", "Vérifiez la durée ou le nombre d’épisodes.");
            return;
        };
        self.sleep_at = if minutes > 0 {
            now() + 60000 * minutes
        } else {
            0
        };
        self.sleep_count = count;
        self.sleep_parent = if count > 0 {
            self.decoder.as_ref().and_then(|p| p.media.parent.clone())
        } else {
            None
        };
        close();
        self.sync_tray()
    }
    fn time_range(&self) -> Option<(f64, f64)> {
        let v = video();
        let p = self.decoder.as_ref()?;
        if p.media.live() {
            p.timeline.range()
        } else if v.duration().is_finite() && v.duration() > 0. {
            Some((0., v.duration()))
        } else {
            None
        }
    }
    /// Keep the range and its spoken value synchronized during a drag, a
    /// decoder seek and normal playback. The live endpoints show buffer and lag.
    fn write_position((a, b): broadcast::Span, at: f64, live: bool, update_thumb: bool) {
        let span = b - a;
        if span <= 0. {
            return;
        }
        let at = at.clamp(a, b);
        if update_thumb {
            set("scrub", &format!("{:.0}", 1000. * (at - a) / span));
        }
        let length = elapsed(span);
        let label = if live {
            let lag = b - at;
            let direct = tr("Direct");
            let delay = elapsed(lag);
            text("position", &format!("−{length}"));
            text(
                "duration",
                &if lag > 2. {
                    format!("−{delay} · {direct}")
                } else {
                    direct.clone()
                },
            );
            pressed("live-now", lag <= 2.);
            format!("{direct} · −{delay} · {} {length}", tr("Réserve"))
        } else {
            let pos = elapsed(at - a);
            text("position", &pos);
            text("duration", &length);
            format!("{pos} / {length}")
        };
        attr(&element("scrub"), "aria-valuetext", &label);
    }
    pub fn scrub(&mut self, finish: bool) {
        let Some((a, b)) = self.scrub_range.or_else(|| self.time_range()) else {
            self.scrubbing = false;
            return;
        };
        self.scrubbing = !finish;
        self.scrub_range = (!finish).then_some((a, b));
        let pos = a
            + (b - a)
                * val("scrub")
                    .parse::<f64>()
                    .unwrap_or_default()
                    .clamp(0., 1000.)
                / 1000.;
        self.wake_player();
        let live = self.decoder.as_ref().is_some_and(|p| p.media.live());
        Self::write_position((a, b), pos, live, false);
        if finish || live {
            show("thumbnail", false);
            element("thumbnail").set_text_content(None);
            if finish {
                self.seek_to(pos, false)
            }
            return;
        }
        let t = now();
        self.last_preview = t;
        show("thumbnail", true);
        if let Some(p) = &self.decoder {
            p.thumbnails.show(pos)
        }
    }
    fn sync_tray(&mut self) {
        let Some(p) = self.decoder.as_ref() else {
            return;
        };
        let v = video();
        let live = p.media.live();
        let episode = p.media.episode;
        let pending = self
            .transport
            .pending
            .filter(|s| s.pending(now(), v.current_time(), v.seeking()));
        let can_seek = self
            .scrub_range
            .or_else(|| self.time_range())
            .or_else(|| pending.map(|s| s.range));
        let _ = element("scrub").toggle_attribute_with_force("disabled", can_seek.is_none());
        show("timeline", !live || can_seek.is_some());
        show("backward", !live || can_seek.is_some());
        show("forward", !live || can_seek.is_some());
        show("live-now", live && can_seek.is_some());
        show("channel-menu", live);
        show("before", live);
        show("after", live);
        show("episode-menu", episode.is_some());
        show(
            "other-version",
            p.stopped && self.remaining_versions(p).next().is_some(),
        );
        show("player-epg", live || p.media.replay);
        self.line_up(live.then_some(p.media.index));
        pressed("mute", v.muted());
        transport::caption(
            "mute",
            &tr(if v.muted() {
                "Réactiver le son"
            } else {
                "Couper le son"
            }),
        );
        let pref = self.family.options.get(&self.me().id);
        let step = pref.map_or(15, |p| p.step);
        for (k, direction) in [("backward", "−"), ("forward", "+")] {
            transport::caption(k, &format!("{direction}{step} s"));
            if let Some(label) = element(k).query_selector(".skip-seconds").ok().flatten() {
                let digits = step.to_string();
                if label.text_content().as_ref() != Some(&digits) {
                    label.set_text_content(Some(&digits));
                }
            }
        }
        if let Some(range) = can_seek {
            if !self.scrubbing {
                Self::write_position(
                    range,
                    pending.map_or(v.current_time(), |s| s.time),
                    live,
                    true,
                )
            }
        } else {
            let _ = element("scrub").remove_attribute("aria-valuetext");
            text("duration", &tr("Direct"));
            text("position", "0:00")
        }
        let paused = v.paused();
        if let Some(mark) = element("pause").first_element_child() {
            mark.set_text_content(Some(if p.stopped {
                "↻"
            } else if paused {
                "▶"
            } else {
                "Ⅱ"
            }))
        }
        transport::caption(
            "pause",
            &tr(if p.stopped {
                "Réessayer"
            } else if paused {
                "Lecture"
            } else {
                "Pause"
            }),
        );
        pressed("player-fav", self.me().fav(&self.ids[p.media.index]));
        text("play-clock", &local_time(now() / 1000, false));
        let label = if self.sleep_at > 0 {
            format!(
                "{} · {}",
                tr("Minuterie"),
                local_time(self.sleep_at / 1000, false)
            )
        } else if self.sleep_count > 0 {
            format!(
                "{} · {} {}",
                tr("Minuterie"),
                self.sleep_count,
                tr(if self.sleep_count == 1 {
                    "épisode"
                } else {
                    "épisodes"
                })
            )
        } else {
            tr("Minuterie")
        };
        attr(&element("timer"), "aria-label", &label);
        attr(&element("timer"), "title", &label);
        let remaining = v.duration() - v.current_time();
        let next = episode.and_then(|k| self.episodes.get(k + 1));
        let offer = next.is_some()
            && remaining.is_finite()
            && remaining > 0.
            && remaining <= 15.
            && pref.is_none_or(|p| p.auto_next)
            && !self.cancel_next
            && self.sleep_count != 1;
        show("next-episode", offer);
        if offer {
            if let Some(n) = episode {
                text("next-episode-title", &self.episode_name(n + 1));
                text(
                    "next-episode-time",
                    &format!(
                        "{} {} s",
                        tr("Épisode suivant dans"),
                        remaining.ceil() as u32
                    ),
                )
            }
        }
        if !self.scrubbing && now() - self.last_preview > 1800 {
            show("thumbnail", false)
        }
        let playing = !v.paused() && v.ready_state() >= 3;
        if let Some(report) = &mut self.report {
            let (frames, dropped, _) = quality();
            let state = if p.stopped {
                "failed"
            } else if p.at != 0 {
                "reconnecting"
            } else if !p.ready {
                "opening"
            } else if playing {
                "playing"
            } else if v.paused() {
                "paused"
            } else {
                "buffering"
            };
            if state == "buffering" && report.state != "buffering" {
                report.interruptions = report.interruptions.saturating_add(1)
            }
            if report.last_attempt != 0 && p.started != report.last_attempt {
                report.reconnections = report.reconnections.saturating_add(1)
            }
            report.last_attempt = p.started;
            report.state = state.into();
            report.engine = match p.engine() {
                Engine::Native => "native",
                Engine::Hls => "hls",
                Engine::Ts => "ts",
            }
            .into();
            if frames > 0 && report.first_frame_ms.is_none() {
                report.first_frame_ms = Some((now() - report.started).max(0))
            }
            if v.video_width() > 0 {
                report.width = v.video_width();
                report.height = v.video_height()
            }
            report.sample_frames(frames, dropped);
            report.filter_suspended = p.quality_reduced;
            report.resyncs = p.resynced;
            report.held_seconds = p.timeline.held.map_or(0, |(a, b)| (b - a).round() as u32);
            report.delayed_seconds = p.timeline.lag(v.current_time()).round() as u32;
            report.bridged_gaps = p.bridged;
            report.buffer_seconds =
                broadcast::containing(&broadcast::ranges(v.buffered()), v.current_time())
                    .map_or(0, |(_, end)| {
                        (end - v.current_time()).max(0.).round() as u32
                    });
        }
    }
    pub fn diagnostics(&self) {
        let root = dialog("Diagnostic de lecture");
        if self.decoder.is_none() {
            append(
                &root,
                "p",
                &tr("WebAssembly · HTML5 · Media Source Extensions"),
            );
            append(
                &root,
                "p",
                &element("stats").text_content().unwrap_or_default(),
            );
            append(
                &root,
                "p",
                &format!("{} · {}", tr("Version Web"), release::label()),
            );
            button(&root, "licenses", "Licences des décodeurs intégrés");
        }
        let Some(report) = &self.report else {
            append(&root, "p", &tr("Aucune session de lecture."));
            return;
        };
        for (name, val) in [
            ("Moteur", report.engine.clone()),
            (
                "État",
                tr(match report.state.as_str() {
                    "failed" => "Échec",
                    "opening" => "Ouverture",
                    "reconnecting" => "Reconnexion",
                    "paused" => "Pause",
                    "playing" => "Lecture",
                    "ended" => "Terminée",
                    _ => "Mise en mémoire…",
                }),
            ),
            (
                "Première image (ms)",
                report
                    .first_frame_ms
                    .map_or(tr("Indisponible"), |n| n.to_string()),
            ),
            (
                "Résolution",
                format!("{} × {}", report.width, report.height),
            ),
            ("Tampon (s)", report.buffer_seconds.to_string()),
            ("Direct disponible (s)", report.held_seconds.to_string()),
            ("Différé (s)", report.delayed_seconds.to_string()),
            (
                "Coupures courtes franchies",
                report.bridged_gaps.to_string(),
            ),
            ("Interruptions", report.interruptions.to_string()),
            ("Reconnexions", report.reconnections.to_string()),
            ("Images comptées", report.total_frames.to_string()),
            (
                "Images perdues",
                format!(
                    "{} · {:.2} %",
                    report.dropped_frames, report.dropped_percent
                ),
            ),
            (
                "Filtre suspendu",
                tr(if report.filter_suspended {
                    "Oui"
                } else {
                    "Non"
                }),
            ),
            ("Recalages", report.resyncs.to_string()),
        ] {
            append(&root, "p", &format!("{} · {val}", tr(name)));
        }
        button(&root, "export-report", "Exporter le diagnostic");
    }
    /// Holding the star is an idempotent add. Its short press opens all
    /// available lists. A repeated long press must never remove a favorite.
    pub fn quick_favorite(&mut self) {
        let Some(i) = self.decoder.as_ref().map(|p| p.media.index) else {
            return;
        };
        if !self.visible(i) {
            return;
        }
        let key = &self.ids[i];
        let saved = if self.me().fav(key) {
            true
        } else {
            self.family
                .me_mut()
                .favorite(kind(self.list.items[i].kind), key);
            self.save()
        };
        pressed("player-fav", true);
        if let Some(note) = doc().get_element_by_id("quick-favorite-status") {
            note.remove()
        }
        let note = styled(
            &element("play-dialog"),
            "div",
            "favorite-feedback",
            &tr(if saved {
                "Ajouté aux favoris"
            } else {
                "Impossible d’enregistrer sur cet appareil."
            }),
        );
        note.set_id("quick-favorite-status");
        attr(&note, "role", "status");
        events::defer(move || note.remove(), 1500)
    }
    fn track_menu(&self) {
        let Some(p) = &self.decoder else { return };
        let (obj, hls) = p.source();
        let body = dialog("Langues et sous-titres");
        let mut focus = None;
        for (field, title, track_set, active) in [
            ("audio", "Audio", "audioTracks", "audioTrack"),
            (
                "subs",
                "Sous-titres",
                if hls { "subtitleTracks" } else { "textTracks" },
                "subtitleTrack",
            ),
        ] {
            let rows = tracks(&obj, track_set);
            if rows.is_empty() {
                continue;
            }
            styled(&body, "h3", "eyebrow", &tr(title));
            let selected = if hls {
                get(&obj, active).as_f64().map(|n| n as i32)
            } else {
                rows.iter().position(|r| r.selected).map(|n| n as i32)
            }
            .unwrap_or(-1);
            let first = if field == "subs" { -1 } else { 0 };
            for n in first..rows.len() as i32 {
                let key = format!("track-choice-{field}-{n}");
                let (name, signature) = if n < 0 {
                    (tr("Désactivés"), "off".into())
                } else {
                    let row = &rows[n as usize];
                    (row.label.clone(), track_signature(row))
                };
                let b = button(&body, &key, "");
                b.set_class_name("assign-row");
                attr(&b, "data-track", &signature);
                pressed(&key, n == selected);
                if n == selected {
                    icon(&b, "check");
                }
                append(&b, "span", &name);
                if focus.is_none() {
                    focus = Some(b)
                }
            }
        }
        if let Some(el) = focus {
            let _ = el.focus();
        } else {
            append(
                &body,
                "p",
                &tr("Le flux ne fournit pas de pistes supplémentaires."),
            );
        }
    }
    fn track_choice(&mut self, id: &str) {
        let Some((field, n)) = id
            .strip_prefix("track-choice-")
            .and_then(|s| s.split_once('-'))
        else {
            return;
        };
        let Ok(value) = n.parse::<i32>() else { return };
        if !matches!(field, "audio" | "subs") {
            return;
        }
        let Some(p) = self.decoder.as_mut() else {
            close();
            return;
        };
        // Do not select a different track if a playlist changed under the menu.
        if p.track_value(field, value) != element(id).get_attribute("data-track") {
            self.track_menu();
            return;
        }
        self.select_track(field, value);
        set(field, n);
        close();
        self.wake_player();
    }
    pub fn media_action(&mut self, id: &str) -> bool {
        match id {
            "timer" => self.timer_dialog(),
            "timer-minutes" | "timer-count" | "timer-off" => self.assign_timer(id),
            "diagnostic" => self.diagnostics(),
            "export-report" => {
                if let Some(report) = &self.report {
                    if let Ok(raw) = serde_json::to_string(report) {
                        let _ = library::download(&raw, "Dock-IPTV-diagnostic.json");
                    }
                }
            }
            "languages" => self.track_menu(),
            id if id.starts_with("track-choice-") => self.track_choice(id),
            "player-default-favorite" => {
                self.library_action("star");
                self.sync_tray();
                self.library_action("organize");
            }
            "mute" => {
                let v = video();
                let muted = !v.muted();
                v.set_muted(muted);
                pressed("mute", muted);
                self.sound_feedback();
            }
            "player-epg" => {
                if self.decoder.as_ref().is_some_and(|p| p.media.replay) {
                    self.play_selected(false)
                } else {
                    self.draw_detail();
                    popup("detail-dialog")
                }
            }
            "channel-menu" => {
                let root = dialog("Chaînes");
                let field = with_id(&root, "input", "channel-find", "");
                attr(&field, "type", "search");
                attr(&field, "placeholder", &tr("Rechercher une chaîne"));
                attr(&field, "aria-label", &tr("Rechercher une chaîne"));
                with_id(&root, "div", "channel-rows", "").set_class_name("stack");
                self.channel_page(None);
                let _ = field.focus();
            }
            "channel-before" | "channel-after" => {
                let current = element("channel-rows")
                    .get_attribute("data-page")
                    .and_then(|v| v.parse::<usize>().ok())
                    .unwrap_or_default();
                self.channel_page(Some(if id == "channel-after" {
                    current + 1
                } else {
                    current.saturating_sub(1)
                }));
                let _ = element("channel-find").focus();
            }
            "live-now" => {
                if let Some((_, end)) = self.time_range() {
                    self.seek(end - video().current_time() - 0.35);
                    if video().paused() {
                        self.pause()
                    }
                }
            }
            "cancel-next" => {
                self.cancel_next = true;
                show("next-episode", false)
            }
            "next-now" => self.skip(true),
            "other-version" => self.offer_version(),
            id if id.starts_with("fallback-") => self.play_version(&id[9..]),
            "play" => {
                if self.pref().resume
                    && self.selected.is_some_and(|i| {
                        self.me().resume(&self.ids[i]) > 0. && self.list.items[i].kind != Kind::Live
                    })
                {
                    let root = dialog("Reprendre la lecture");
                    let pos = self.me().resume(&self.ids[self.selected.unwrap()]);
                    button(
                        &root,
                        "resume-play",
                        &format!("{} {}", tr("Reprendre à"), elapsed(pos)),
                    )
                    .set_class_name("primary");
                    button(&root, "restart", "Reprendre depuis le début");
                } else {
                    self.play_selected(false)
                }
            }
            "resume-play" => {
                close();
                self.play_selected(false)
            }
            _ => return false,
        }
        true
    }
}

/// A single muted, opt-in preview. The main player never competes for a connection.
pub struct MiniPlayer {
    channel: Option<(usize, Engine)>,
    promoted: bool,
    element: HtmlVideoElement,
    engine: Option<EngineHandle>,
    failed: Rc<Cell<bool>>,
    started: i64,
}
impl MiniPlayer {
    // Keep the HTMLMediaElement and the MediaSource attached to it. Moving a
    // prepared node does not issue a second playlist, segment or stream request.
    fn promote(&mut self) -> bool {
        let old = video();
        let host = element("play-dialog");
        let el = &self.element;
        if !el.is_connected() || el.error().is_some() || el.ended() || self.failed.get() {
            return false;
        }
        if call(&host, "moveBefore", &[el, &old]).is_err()
            && host.insert_before(el, Some(&old)).is_err()
        {
            return false;
        }
        old.remove();
        el.set_id("player");
        el.set_class_name("");
        let _ = el.remove_attribute("aria-hidden");
        let _ = el.remove_attribute("disablepictureinpicture");
        el.set_volume(old.volume());
        el.set_muted(old.muted());
        el.set_playback_rate(1.);
        self.promoted = true;
        true
    }
}
impl Drop for MiniPlayer {
    fn drop(&mut self) {
        if self.promoted {
            return;
        }
        let _ = self.element.pause();
        self.engine.take();
        let _ = self.element.remove_attribute("src");
        self.element.load();
        self.element.remove();
    }
}
impl App {
    pub fn stop_preview(&self) {
        self.preview_ticket
            .set(self.preview_ticket.get().wrapping_add(1));
        self.preview.borrow_mut().take();
    }
    pub fn schedule_preview(&self, i: usize) {
        if self.preview.borrow().as_ref().is_some_and(|v| {
            v.element.is_connected() && v.channel.is_some_and(|(index, _)| index == i)
        }) {
            return;
        }
        self.stop_preview();
        if self.mode != "live" || self.decoder.is_some() || self.list.items[i].kind != Kind::Live {
            return;
        }
        let p = self.pref();
        if p.delay == 0 || p.fluid {
            return;
        }
        let ticket = self.preview_ticket.get();
        events::defer(
            move || {
                APP.with_borrow(|a| {
                    if ticket == a.preview_ticket.get()
                        && a.visible(i)
                        && a.focused == Some(i)
                        && a.decoder.is_none()
                        && !doc().hidden()
                        && doc()
                            .query_selector("dialog[open]")
                            .ok()
                            .flatten()
                            .is_none()
                    {
                        a.start_preview(i);
                    }
                })
            },
            (p.delay.min(10) * 1000) as i32,
        )
    }
    fn start_preview(&self, i: usize) -> Option<()> {
        let target = doc().query_selector(&format!("#row-{i} .sleeve")).ok()??;
        let urls = self.stream_urls(i, self.list.items.get(i)?);
        let pref = self.pref();
        let media: HtmlVideoElement = doc().create_element("video").ok()?.dyn_into().ok()?;
        media.set_muted(true);
        media.set_class_name("mini-preview");
        attr(&media, "playsinline", "");
        attr(&media, "aria-hidden", "true");
        attr(&media, "disablepictureinpicture", "");
        let known = pref
            .routes
            .preferred(&self.ids[i], &self.list.items[i].group);
        let (index, kind) = broadcast::plan(
            &urls,
            &pref.engine,
            !media
                .can_play_type("application/vnd.apple.mpegurl")
                .is_empty(),
            known,
        )
        .into_iter()
        .next()?;
        let url = &urls[index];
        let failed = Rc::new(Cell::new(false));
        let engine = bind(
            media.clone(),
            kind,
            url,
            true,
            failed.clone(),
            pref.cache.clamp(3, 120),
            pref.connection.live_minutes.min(60) * 60,
        )
        .ok()?;
        let mini = MiniPlayer {
            channel: Some((i, kind)),
            promoted: false,
            element: media.clone(),
            engine,
            failed: failed.clone(),
            started: now(),
        };
        target.append_child(&media).ok()?;
        let ready = media.play().ok()?;
        spawn_local(async move {
            if JsFuture::from(ready).await.is_err() {
                failed.set(true)
            }
        });
        *self.preview.borrow_mut() = Some(mini);
        Some(())
    }
    fn check_preview(&self) {
        let invalid = self.preview.borrow().as_ref().is_some_and(|p| {
            if p.failed.get()
                || !p.element.is_connected()
                || p.element.error().is_some()
                || p.element.ended()
                || doc().hidden()
                || self.decoder.is_some()
            {
                return true;
            }
            let r = p.element.get_bounding_client_rect();
            let viewport = element("list").get_bounding_client_rect();
            r.right() <= viewport.left()
                || r.bottom() <= viewport.top()
                || r.left() >= viewport.right()
                || r.top() >= viewport.bottom()
                || p.element.ready_state() < 2 && now() - p.started > 12000
        });
        if invalid {
            self.stop_preview()
        }
    }
}
impl MiniPlayer {
    pub fn trailer(root: &Element, url: &str) -> Option<Self> {
        let media: HtmlVideoElement = doc().create_element("video").ok()?.dyn_into().ok()?;
        media.set_controls(true);
        attr(&media, "playsinline", "");
        media.set_id("clip-player");
        let engine = candidates(
            url,
            false,
            "auto",
            !media
                .can_play_type("application/vnd.apple.mpegurl")
                .is_empty(),
        )
        .into_iter()
        .next()?;
        let failed = Rc::new(Cell::new(false));
        let engine = bind(media.clone(), engine, url, false, failed.clone(), 12, 30).ok()?;
        root.append_child(&media).ok()?;
        let ready = media.play().ok()?;
        spawn_local(async move {
            let _ = JsFuture::from(ready).await;
        });
        Some(Self {
            channel: None,
            promoted: false,
            element: media,
            engine,
            failed,
            started: now(),
        })
    }
    pub fn ended(&self) -> bool {
        self.element.ended()
    }
    pub fn unavailable(&self) -> bool {
        self.failed.get()
            || self.element.error().is_some()
            || self.element.ready_state() < 1 && now() - self.started > 18000
    }
}

// The browser owns transport keys while a media session is active. The handlers
// are retained once, and released from the session when the viewer closes it.
fn system_keys(active: bool) {
    type Handler = (&'static str, Closure<dyn Fn(JsValue)>);
    thread_local! {
        static ACTIONS: Vec<Handler>=["play","pause","stop","nexttrack","previoustrack","seekbackward","seekforward","seekto"].into_iter().map(|name|{
            let handler=Closure::<dyn Fn(JsValue)>::new(move |details:JsValue|{
                APP.with(|app|{
                    let Ok(mut a)=app.try_borrow_mut() else{return};
                    if a.decoder.is_none(){return}
                    let v=video();
                    a.controls_at=now();
                    let offset=num(&details,"seekOffset");
                    let jump=if offset.is_finite()&&offset>0.{offset.min(3600.)}else{f64::from(a.pref().step)};
                    match name {
                        "play" if v.paused()=>a.pause(),
                        "pause" if !v.paused()=>a.pause(),
                        "stop"=>{a.player_control("stop");}
                        "seekbackward"=>a.seek(-jump),
                        "seekforward"=>a.seek(jump),
                        "nexttrack"=>a.skip(true),
                        "previoustrack"=>a.skip(false),
                        "seekto"=>if let Some(target)=get(&details,"seekTime").as_f64().filter(|v|v.is_finite()){a.seek(target-v.current_time());},
                        _=>(),
                    }
                })
            });
            (name,handler)
        }).collect();
    }
    let session = get(&window().navigator(), "mediaSession");
    if session.is_undefined() || session.is_null() {
        return;
    }
    ACTIONS.with(|actions| {
        for (action, handler) in actions {
            let clear = JsValue::NULL;
            let f = if active { handler.as_ref() } else { &clear };
            let _ = call(
                &session,
                "setActionHandler",
                &[&JsValue::from_str(action), f],
            );
        }
    })
}
#[cfg(test)]
mod media_checks {
    use super::*;
    fn row(tag: &str, label: &str, forced: bool, supplementary: bool) -> Track {
        Track {
            code: tag.into(),
            label: label.into(),
            forced,
            supplementary,
            selected: false,
        }
    }
    #[test]
    fn tracks_skip_commentary_and_require_a_forced_flag() {
        let audio = [
            row("fr", "Commentaire", false, true),
            row("fr_FR", "VF", false, false),
        ];
        assert_eq!(track_index(&audio, "fr-CA", "auto", true), Some(1));
        assert_eq!(track_index(&audio, "en", "auto", true), None);
        let subs = [
            row("en", "Forced", false, false),
            row("fr", "SDH", true, false),
        ];
        assert_eq!(track_index(&subs[..1], "en", "forced", false), None);
        assert_eq!(track_index(&subs, "en", "forced", false), Some(1));
        assert_eq!(track_index(&subs, "auto", "always", false), Some(0));
    }
    #[test]
    fn frame_totals_accumulate_through_resets_without_duplicate_samples() {
        let mut r = Report::default();
        for (a, b) in [
            (87, 3),
            (95, 5),
            (95, 5),
            (0, 0),
            (10, 0),
            (104, 1),
            (94, 1),
        ] {
            r.sample_frames(a, b)
        }
        assert_eq!((r.total_frames, r.dropped_frames), (300, 7));
        assert_eq!(r.dropped_percent, 2.33);
    }
}
