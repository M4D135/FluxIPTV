//! Playback profile and VLC filter budget. Times use milliseconds unless indicated.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Profile {
    pub monitor_hd: bool,
    pub vivid: bool,
    pub audio_delay_us: isize,
}
impl Profile {
    pub fn new(monitor_hd: bool, vivid: bool, delay_ms: i32) -> Self {
        Self {
            monitor_hd,
            vivid,
            audio_delay_us: delay_ms.clamp(-3000, 3000) as isize * 1000,
        }
    }
}

/// Same limits as StreamPolicy.enhancementScale. Keep the output even for
/// 4:2:0 and retain the original aspect ratio to the nearest pixel.
pub fn enhanced_size(width: f64, height: f64, fps: f64, hd: bool) -> Option<(u32, u32)> {
    if !((1.0..=1280.).contains(&width)
        && (1.0..=720.).contains(&height)
        && fps > 0.
        && fps <= 30.1)
    {
        return None;
    }
    let (max_w, max_h) = if hd { (1280., 720.) } else { (1920., 1080.) };
    let ratio = (max_w / width).min(max_h / height).min(2.);
    let even = |value: f64| 2 * (value * ratio / 2.).round() as u32;
    (ratio > 1.).then(|| (even(width), even(height)))
}
pub fn vlc_standard_range(codec: u32, profile: i32) -> bool {
    let code = codec.to_le_bytes().map(|b| b.to_ascii_lowercase());
    matches!(&code, b"h264" | b"mpgv" | b"mp4v") || (&code == b"hevc" && profile == 1)
}

#[derive(Clone, Copy)]
struct Reading {
    clock: u64,
    position: u64,
    shown: u64,
    lost: u64,
}

/// The first three seconds after an interruption are never scored. Require
/// two consecutive two-second windows of sustained drops to disable a filter.
#[derive(Default)]
pub struct FilterGuard {
    previous: Option<Reading>,
    window: Option<Reading>,
    warm_until: u64,
    poor: bool,
}

impl FilterGuard {
    pub fn interrupt(&mut self) {
        *self = Self::default();
    }

    /// Report a transition only once. The caller removes the guard along with
    /// the optional filter and leaves the saved preference intact.
    pub fn should_disable(
        &mut self,
        playing: bool,
        clock: u64,
        position: u64,
        shown: u64,
        lost: u64,
    ) -> bool {
        self.sustained(
            playing,
            Reading {
                clock,
                position,
                shown,
                lost,
            },
            3000,
            2000,
            6,
        )
    }
    /// Repeated hardware decoder losses are distinct from an expensive
    /// optional filter. Count decoded blocks, as vout can repeat pictures.
    pub fn hardware_starved(
        &mut self,
        playing: bool,
        clock: u64,
        position: u64,
        decoded: u64,
        lost: u64,
    ) -> bool {
        self.sustained(
            playing,
            Reading {
                clock,
                position,
                shown: decoded.saturating_sub(lost),
                lost,
            },
            900,
            900,
            3,
        )
    }
    fn sustained(
        &mut self,
        playing: bool,
        current: Reading,
        warmup: u64,
        window: u64,
        min_lost: u64,
    ) -> bool {
        if !playing {
            self.interrupt();
            return false;
        }
        let Reading {
            clock,
            position,
            shown,
            lost,
        } = current;
        let previous = self.previous.replace(current);
        if previous.is_none_or(|p| {
            clock <= p.clock
                || clock - p.clock > 2000
                || position < p.position
                || (position - p.position).abs_diff(clock - p.clock) > 1000
                || shown < p.shown
                || lost < p.lost
        }) {
            self.warm_until = clock.saturating_add(warmup);
            self.window = None;
            self.poor = false;
        }
        if clock < self.warm_until {
            return false;
        }
        let start = *self.window.get_or_insert(current);
        if clock - start.clock < window {
            return false;
        }
        self.window = Some(current);
        let dropped = lost - start.lost;
        let displayed = shown - start.shown;
        // At least 20% lost, with a frame floor to ignore isolated drops.
        let poor = position - start.position >= window * 3 / 5
            && dropped >= min_lost
            && dropped.saturating_mul(4) >= displayed;
        std::mem::replace(&mut self.poor, poor) && poor
    }
}

/// Avoid forcing a high-resolution title into a software decoder on an A8.
pub fn software_candidate(width: f64, height: f64, hd: bool) -> bool {
    let (long, short) = if hd { (1280., 720.) } else { (1920., 1080.) };
    width > 0. && height > 0. && width.max(height) <= long && width.min(height) <= short
}

#[cfg(test)]
#[path = "../tests/unit/quality.rs"]
mod tests;

/// Hardware on Apple TV HD can deliver late pictures continuously while
/// the audio clock advances. Count late frames independently of outright loss.
#[derive(Clone, Copy, Debug, Default)]
pub struct Picture {
    pub ms: u64,
    pub position: u64,
    pub audio: u64,
    pub shown: u64,
    pub late: u64,
    pub dropped: u64,
}
#[derive(Default)]
pub struct PictureWatch {
    samples: std::collections::VecDeque<Picture>,
    mismatches: u8,
    next: u64,
    corrections: u8,
}
impl PictureWatch {
    pub fn interrupt(&mut self) {
        self.samples.clear();
        self.mismatches = 0;
    }
    fn correct(&mut self, now: u64) -> bool {
        self.interrupt();
        if self.corrections >= 2 || now < self.next {
            return false;
        }
        self.corrections += 1;
        self.next = now.saturating_add(60_000);
        true
    }
    pub fn stamp(&mut self, now: u64, clock: f64, displayed: f64) -> bool {
        if self.corrections >= 2
            || now < self.next
            || !clock.is_finite()
            || !displayed.is_finite()
            || (clock - displayed).abs() <= 1.5
        {
            self.mismatches = 0;
            return false;
        }
        self.mismatches += 1;
        self.mismatches >= 3 && self.correct(now)
    }
    pub fn observe(&mut self, p: Picture) -> bool {
        if self.corrections >= 2
            || p.ms < self.next
            || p.position == 0
            || p.audio == 0
            || p.shown == 0
        {
            self.interrupt();
            return false;
        }
        if self.samples.back().is_some_and(|q| {
            p.ms <= q.ms
                || p.ms - q.ms > 1500
                || p.position < q.position
                || p.position - q.position > 2000
                || p.audio < q.audio
                || p.shown < q.shown
                || p.dropped < q.dropped
                || p.late < q.late
        }) {
            self.interrupt();
        }
        self.samples.push_back(p);
        while self.samples.get(1).is_some_and(|q| p.ms - q.ms >= 2000) {
            self.samples.pop_front();
        }
        let first = self.samples[0];
        if p.ms - first.ms < 2000 || p.position - first.position < 2000 || p.audio == first.audio {
            return false;
        }
        let pictures = p.shown - first.shown;
        let late = p.late - first.late;
        let dropped = p.dropped - first.dropped;
        (pictures == 0
            || pictures < 20 && (late >= 6 || dropped >= 6)
            || late >= 20 && late.saturating_mul(2) >= pictures && dropped >= 4)
            && self.correct(p.ms)
    }
}

/// Leave the initial UIKit presentation and video surface setup off the
/// critical path of the first HD pictures. Do not delay zapping or previews.
pub fn defer_vlc_start(hd: bool, live: bool, hardware: bool) -> bool {
    hd && !live && hardware
}

/// Prime AVAudioSession only for a cold, hardware-decoded HD VOD start.
/// 4K, software, live and resume keep their existing audio path.
pub fn prime_audio_at_decoder_start(hd: bool, live: bool, hardware: bool, resume: f64) -> bool {
    defer_vlc_start(hd, live, hardware) && resume == 0.0
}

/// Monitor the existing asynchronous VLC request from the player's UI tick.
/// Unknown terminal statuses fall back to ordinary playback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CadenceRead {
    Pending,
    Cancel,
    Ready,
    Unavailable,
}

impl CadenceRead {
    pub fn from_vlc(status: u32, elapsed: std::time::Duration) -> Self {
        match status {
            0 | 1 if elapsed.as_millis() < 2500 => Self::Pending,
            0 | 1 => Self::Cancel,
            6 => Self::Ready,
            _ => Self::Unavailable,
        }
    }
}

/// Only probe direct VOD files. Leave adaptive manifests and transport
/// streams to the demuxer, which can change cadence during playback.
pub fn inspect_cadence(extension: &str) -> bool {
    matches!(
        extension.to_ascii_lowercase().as_str(),
        "mkv" | "mp4" | "m4v" | "mov"
    )
}

/// Select an integral multiple of the declared rate. Preserve fractional
/// vs integer rates even for Matroska's rounded microsecond durations.
pub fn display_rate(numerator: u32, denominator: u32, screen_hz: isize) -> Option<f32> {
    if denominator == 0 {
        return None;
    }
    let fps = numerator as f64 / denominator as f64;
    let rate = [
        24000. / 1001.,
        24.,
        25.,
        30000. / 1001.,
        30.,
        50.,
        60000. / 1001.,
        60.,
    ]
    .into_iter()
    .find(|r| (fps - r).abs() <= 0.01)?;
    // At 50p VLC can still trigger a mode change on a nominal 50 Hz
    // screen. Preflight it before the first frame. Keep the 25p shortcut.
    if screen_hz == 50 && rate == 25. {
        return None;
    }
    Some(if rate == 25. { 50. } else { rate as f32 })
}

pub const COLD_LAUNCH: std::time::Duration = std::time::Duration::from_millis(1200);

/// Both new 4K TS inputs and muted previews can start filling their own
/// reserve before VLC plays. A promotion or DVR seek keeps the same input.
pub fn prepare_live_transport(hd: bool, hardware: bool) -> bool {
    !hd && hardware
}

/// Avoid contending with cold tvOS launch. Measure from app setup,
/// not from Play, so browsing and subsequent selections incur no extra delay.
pub fn vlc_surface_ready(
    app_age: std::time::Duration,
    attached: bool,
    width: f64,
    height: f64,
) -> bool {
    app_age >= COLD_LAUNCH && video_surface_ready(attached, width, height)
}

/// When the video already matches the display, allow the audio session
/// and UIKit to settle without waiting for the full mode-change budget.
pub fn movie_surface_ready(
    app_age: std::time::Duration,
    attached: bool,
    width: f64,
    height: f64,
) -> bool {
    app_age.as_millis() >= 655 && video_surface_ready(attached, width, height)
}

pub fn video_surface_ready(attached: bool, width: f64, height: f64) -> bool {
    attached && width.is_finite() && height.is_finite() && width >= 32. && height >= 32.
}

/// Compare the rational rate without rounding or overflowing on broken metadata.
pub fn movie_format_50(width: u32, height: u32, numerator: u32, denominator: u32) -> bool {
    width == 1920
        && height == 1080
        && denominator != 0
        && denominator.checked_mul(50) == Some(numerator)
}

pub fn native_movie_50(screen_hz: isize, switching: bool) -> bool {
    screen_hz == 50 && !switching
}

/// VLCTime.value is a signed NSNumber. Reject invalid timestamps before
/// narrowing them to the millisecond range used by the player's seek API.
pub fn vlc_millis(raw: i64, duration_ms: u64) -> Option<u64> {
    let ms = u64::try_from(i32::try_from(raw).ok()?).ok()?;
    // Allow a small mismatch between the duration metadata and the last PTS.
    (duration_ms == 0 || ms <= duration_ms.saturating_add(5_000)).then_some(ms)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decoder {
    Native,
    AvcodecAuto,
    Software,
}
impl Decoder {
    pub fn select(hardware: bool, hd: bool, live: bool) -> Self {
        Self::opening(hardware, hd, live, 0.)
    }
    /// On Apple TV HD, prioritising avcodec for VOD can starve video while
    /// audio continues. Let VLC pick its hardware decoder. Preserve the 4K
    /// workaround when resuming away from a keyframe.
    pub fn opening(hardware: bool, hd: bool, live: bool, resume: f64) -> Self {
        if !hardware {
            Self::Software
        } else if !hd && !live && resume.is_finite() && resume > 0. {
            Self::AvcodecAuto
        } else {
            Self::Native
        }
    }
    pub fn options(self) -> &'static [&'static str] {
        match self {
            Self::Native => &[":avcodec-hw=any"],
            Self::AvcodecAuto => &[":avcodec-hw=any", ":codec=avcodec,all"],
            Self::Software => &[":avcodec-hw=none", ":codec=avcodec,all"],
        }
    }
}

/// VLCKit can replace an interpolated timestamp with an older time point.
/// Only the position used by the UI and bookmarks is debounced. Decoder
/// health checks keep using the original clock and cumulative counters.
#[derive(Default)]
pub struct VlcClock {
    last_good: Option<u64>,
    last_changed_at: u64,
    last_good_shown: u64,
    last_good_audio: u64,
    held_since: Option<u64>,
}

impl VlcClock {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn held(&self) -> bool {
        self.held_since.is_some()
    }

    pub fn position(&self) -> Option<u64> {
        self.last_good
    }

    /// Reject a transient backward correction or an unsupported forward
    /// spike. Use elapsed time since the last distinct position so a
    /// sparse update is not mistaken for a jump. Accept persistent
    /// corrections after one second, even without an explicit seek.
    pub fn observe(
        &mut self,
        raw: Option<u64>,
        shown: u64,
        audio: u64,
        now_ms: u64,
        playing: bool,
    ) -> Option<u64> {
        let Some(raw) = raw else {
            return self.last_good;
        };
        if let Some(last) = self.last_good {
            if !playing {
                return Some(last);
            }
            let stalled = shown == self.last_good_shown && audio == self.last_good_audio;
            let reset = shown < self.last_good_shown || audio < self.last_good_audio;
            let elapsed = now_ms.saturating_sub(self.last_changed_at);
            let spike = stalled && raw.saturating_sub(last) > elapsed.saturating_add(300);
            if !reset && (raw < last || spike) {
                let since = *self.held_since.get_or_insert(now_ms);
                if now_ms.saturating_sub(since) < 1000 {
                    return Some(last);
                }
            }
        }
        if self.last_good != Some(raw) {
            self.last_changed_at = now_ms;
        }
        self.last_good = Some(raw);
        self.last_good_shown = shown;
        self.last_good_audio = audio;
        self.held_since = None;
        Some(raw)
    }
}

/// During startup VLC can briefly publish a host timestamp (hours)
/// before switching to elapsed media time. Never use that value as
/// the origin of a new time-shift reader. Promoted previews may have
/// an arbitrary offset, so stop filtering after the opening window.
pub fn opening_live_time(raw: Option<u64>, elapsed: u64) -> Option<u64> {
    raw.filter(|&ms| elapsed >= 5_000 || ms <= elapsed + 5_000)
}

pub fn vlc_clock_guard(hd: bool, vlc: bool, live: bool, software: bool) -> bool {
    hd && vlc && !live && !software
}

/// Avoid flushing a new or temporarily unstable video output.
pub fn auto_resync_allowed(media_ms: u64, held: bool) -> bool {
    !held && media_ms >= 2000
}

/// A second remote press can arrive while a demuxer still reports the old
/// scene. Fold it into the last requested seek, not the last half-second poll.
#[derive(Default)]
pub struct SeekIntent(Option<(f64, u64)>);
impl SeekIntent {
    pub fn requested(&mut self, at: f64, ms: u64) {
        self.0 = Some((at, ms))
    }
    pub fn observe(&mut self, position: f64, ms: u64) {
        if self.0.is_some_and(|(target, at)| {
            // A playing decoder may already be half a second beyond the
            // target at the first 2 Hz timer sample.
            let elapsed = ms.saturating_sub(at);
            (position - target).abs() <= 0.35 + elapsed as f64 / 1000. || elapsed > 4000
        }) {
            self.0 = None;
        }
    }
    pub fn effective(&self, clock: f64, ms: u64) -> f64 {
        self.0
            .filter(|(_, at)| ms.saturating_sub(*at) <= 4000)
            .map(|(target, _)| target)
            .unwrap_or(clock)
    }
}

/// Keep audio muted and the new surface covered while VLC has moved its
/// reported clock but has not presented a frame from the new input yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResumeDecision {
    Wait,
    Retry,
    Release,
    Fail,
}
pub fn resume_decision(
    distance: f64,
    elapsed: u64,
    vlc: bool,
    new_frame: bool,
    retried: bool,
) -> ResumeDecision {
    if distance.is_finite() && distance.abs() <= 1.5 && (!vlc || new_frame && elapsed >= 160) {
        return ResumeDecision::Release;
    }
    if elapsed >= 2000 && !retried {
        ResumeDecision::Retry
    } else if elapsed >= 5000 {
        ResumeDecision::Fail
    } else {
        ResumeDecision::Wait
    }
}
/// Swift's OnDemandRecovery uses a tenth of one percent, bounded to
/// two–ten seconds. A longer edit must never inherit another edit's scene.
pub fn compatible_duration(original: f64, candidate: f64) -> bool {
    original.is_finite()
        && candidate.is_finite()
        && original > 0.
        && candidate > 0.
        && (original - candidate).abs() <= (original * 0.001).clamp(2., 10.)
}

/// AVPlayer can report a completed seek while its layer is still showing an
/// old frame. A paused decoder may present the right frame only once.
#[derive(Default)]
pub struct OpeningPicture {
    native_stamp: Option<f64>,
    vlc_at_target: Option<u64>,
}

impl OpeningPicture {
    pub fn native(&mut self, target: f64, stamp: Option<f64>) -> bool {
        if let Some(time) = stamp {
            self.native_stamp = Some(time);
        }
        self.native_stamp.is_some_and(|time| {
            time.is_finite() && time >= 0. && (target - 2. ..=target + 8.).contains(&time)
        })
    }

    pub fn vlc(&mut self, landed: bool, shown: u64, before_seek: u64, paused: bool) -> bool {
        if !landed {
            self.vlc_at_target = None;
            return false;
        }
        // While paused VLC displays just one replacement frame. When playing,
        // take a baseline after clock acknowledgement as the original did.
        let prior = self.vlc_at_target.replace(shown);
        shown > before_seek && (paused || prior.is_some_and(|n| shown > n))
    }
}

/// Track the renderer independently of VLC. A replacement layer or a counter
/// reset starts a new interval. Never treat missing data as a zero-loss sample.
#[derive(Default)]
pub struct RenderWatch {
    last: Option<(u64, u64)>,
    previous_drops: u64,
    filter: FilterGuard,
}

impl RenderWatch {
    pub fn dropped(&self) -> Option<u64> {
        self.last
            .map(|(_, drops)| self.previous_drops.saturating_add(drops))
    }

    pub fn interrupt(&mut self) {
        self.filter.interrupt();
    }

    pub fn replace_layer(&mut self) {
        self.previous_drops = self.dropped().unwrap_or(self.previous_drops);
        self.last = None;
        self.interrupt();
    }

    pub fn observe(
        &mut self,
        filtering: bool,
        clock: u64,
        position: u64,
        total: u64,
        drops: u64,
    ) -> bool {
        if total == 0 || drops > total {
            self.interrupt();
            return false;
        }
        if self.last.is_some_and(|(t, d)| total < t || drops < d) {
            self.replace_layer();
        }
        self.last = Some((total, drops));
        self.filter
            .should_disable(filtering, clock, position, total - drops, drops)
    }
}

/// A stopped or invalid VLC position is common under severe decode load.
/// Use wall time and confirm that audio and video both advanced instead.
#[derive(Clone, Copy, Default)]
pub struct DecodeSample {
    pub time: u64,
    pub decoded: u64,
    pub lost: u64,
    pub audio: u64,
}

#[derive(Default)]
pub struct DecodePressure {
    previous: Option<DecodeSample>,
    start: Option<DecodeSample>,
    poor: bool,
}

impl DecodePressure {
    pub fn overloaded(&mut self, playing: bool, sample: DecodeSample) -> bool {
        if !playing {
            *self = Self::default();
            return false;
        }
        if self.previous.replace(sample).is_none_or(|p| {
            sample.time <= p.time
                || sample.time - p.time > 2_000
                || sample.decoded < p.decoded
                || sample.audio < p.audio
                || sample.lost < p.lost
        }) {
            self.start = Some(sample);
            self.poor = false;
        }
        let start = *self.start.get_or_insert(sample);
        if sample.time - start.time < 2_000 {
            return false;
        }
        self.start = Some(sample);
        let decoded = sample.decoded - start.decoded;
        let lost = sample.lost - start.lost;
        let poor = sample.audio > start.audio && decoded >= 40 && lost.saturating_mul(5) >= decoded;
        std::mem::replace(&mut self.poor, poor) && poor
    }
}

/// A submitted picture is not proof of display. Measure three continuous
/// seconds of real audio progress without a usable video output. A pause,
/// buffering, a reset or a long gap in polling starts a new observation.
#[derive(Default)]
pub struct LivePicture {
    previous: Option<(u64, u64, Option<u64>)>,
    missing: u64,
}
impl LivePicture {
    pub fn missing(&mut self, now: u64, audio: u64, frames: Option<u64>, playing: bool) -> bool {
        if !playing {
            *self = Self::default();
            return false;
        }
        let Some((then, sound, video)) = self.previous.replace((now, audio, frames)) else {
            return false;
        };
        let dt = now.saturating_sub(then);
        if dt > 1500 || audio < sound || frames.is_some() && video != frames {
            self.missing = 0;
        } else if audio > sound {
            self.missing += dt;
        }
        self.missing >= 3000
    }
}

/// A live TS input can stop feeding both decoders while the display
/// continues presenting repeats of the last picture. Only consider an
/// established stream and consecutive, active playback samples.
#[derive(Default)]
pub struct LiveInput {
    previous: Option<(u64, u64, u64, u64)>,
    idle: u64,
}
impl LiveInput {
    pub fn waiting(&self) -> bool {
        self.idle >= 1500
    }

    pub fn resample_due(&self) -> bool {
        (400..5000).contains(&self.idle)
    }

    pub fn stalled(
        &mut self,
        now: u64,
        decoded: u64,
        shown: u64,
        audio: u64,
        playing: bool,
    ) -> bool {
        if !playing || decoded == 0 || shown == 0 || audio == 0 {
            *self = Self::default();
            return false;
        }
        let current = (now, decoded, shown, audio);
        if let Some((then, v, s, a)) = self.previous.replace(current) {
            let dt = now.saturating_sub(then);
            if !(1..=1500).contains(&dt) || (v, s, a) != (decoded, shown, audio) {
                self.idle = 0;
            } else {
                self.idle += dt;
            }
        }
        self.idle >= 5000
    }
}

/// AVPlayer may advance the audio clock indefinitely without making its
/// live video layer ready. Do not count startup buffering or a timeline jump.
#[derive(Default)]
pub struct LiveOpening {
    last: Option<(u64, f64)>,
    advancing: u64,
}
impl LiveOpening {
    pub fn no_picture(&mut self, now: u64, position: f64, playing: bool) -> bool {
        if !playing || !position.is_finite() || position < 0. {
            *self = Self::default();
            return false;
        }
        if let Some((then, old)) = self.last.replace((now, position)) {
            let dt = now.saturating_sub(then);
            let progress = (position - old) * 1000.;
            if dt == 0 || dt > 2000 || progress <= 0. || (progress - dt as f64).abs() > 500. {
                self.advancing = 0;
            } else {
                self.advancing += dt;
            }
        }
        self.advancing >= 3000
    }
}

/// One short notice per playback. Do not cover the channel list or controls.
#[derive(Default)]
pub struct LiveWarning {
    since: Option<u64>,
}
impl LiveWarning {
    pub fn visible(&mut self, now: u64, overloaded: bool, unobstructed: bool) -> bool {
        overloaded && unobstructed && now.saturating_sub(*self.since.get_or_insert(now)) < 8000
    }
}

/// A small presentation margin for a 50p live stream at 50 Hz. The renderer
/// reports cumulative counters, not a count for the last sampling window.
#[derive(Default)]
pub struct LiveMargin {
    frames: u64,
    drops: u64,
    margin: u32,
    baseline_pending: bool,
}

impl LiveMargin {
    /// Reserve part of a 50 Hz interval before the first metrics arrive.
    /// On resume the layer may still count drops from the previous session.
    pub fn prime(&mut self) -> Option<u32> {
        if self.margin != 0 {
            return None;
        }
        self.margin = 8;
        self.baseline_pending = true;
        Some(self.margin)
    }

    pub fn observe(&mut self, frames: u64, drops: u64) -> Option<u32> {
        if drops > frames {
            return None;
        }
        if std::mem::take(&mut self.baseline_pending) || frames < self.frames || drops < self.drops
        {
            self.frames = frames;
            self.drops = drops;
            return None;
        }
        if frames - self.frames < 20 || self.margin >= 12 {
            return None;
        }
        let skips = drops - self.drops;
        self.frames = frames;
        self.drops = drops;
        if skips < 2 {
            return None;
        }
        self.margin += 4;
        Some(self.margin)
    }
}

/// A late 50 Hz submit can miss the compositor deadline repeatedly even
/// when VLC has decoded every picture. Give the audio master one short,
/// bounded opportunity to reschedule video, then restore its zero trim.
#[derive(Default)]
pub struct LivePhase {
    last: Option<(u64, u64, u64, u32)>,
    trim_us: Option<isize>,
    baseline: Option<(u64, u64)>,
    restore: Option<u64>,
    tried: bool,
}

impl LivePhase {
    pub const TRIM_US: isize = 8_000;

    pub fn rebase(&mut self) {
        self.baseline = None;
        self.last = None;
    }

    pub fn trim_us(&self) -> isize {
        self.trim_us.unwrap_or(Self::TRIM_US)
    }

    /// Compare only fresh measurements from the same 50 Hz cadence. The
    /// boot clock can jump while VLC hands timing over to audio. Never act
    /// on a single phase estimate, on stale totals or on healthy playback.
    pub fn forecast(&mut self, now: u64, frames: u64, drops: u64, phase_us: u32) -> bool {
        if self.tried
            || !(2150..=5000).contains(&now)
            || frames < 50
            || drops > frames
            || !(6_000..=17_000).contains(&phase_us)
        {
            self.last = None;
            return false;
        }
        let Some((at, before, missed, phase)) = self.last.replace((now, frames, drops, phase_us))
        else {
            return false;
        };
        let span = frames.saturating_sub(before);
        let loss = drops.saturating_sub(missed);
        if !(100..=1200).contains(&now.saturating_sub(at))
            || !(4..=70).contains(&span)
            || !(1..=span).contains(&loss)
            || phase.abs_diff(phase_us) > 800
        {
            return false;
        }
        // Move the deadline across the next refresh boundary once.
        self.trim_us = Some((21_000 - phase_us).clamp(5_000, 13_000) as isize);
        self.tried = true;
        self.restore = Some(now.saturating_add(500));
        true
    }

    pub fn observe(&mut self, now: u64, frames: u64, drops: u64) -> bool {
        if self.tried || frames < 75 || drops > frames {
            return false;
        }
        let current = (frames, drops);
        let (before, skipped) = *self.baseline.get_or_insert(current);
        if frames < before || drops < skipped {
            self.baseline = Some(current);
            return false;
        }
        let span = frames - before;
        if span < 45 {
            return false;
        }
        self.baseline = Some(current);
        // Ignore isolated drops and stale callbacks after a long interruption.
        let lost = drops - skipped;
        if span > 120 || lost < 3 || lost > span || lost * 20 < span {
            return false;
        }
        self.tried = true;
        self.restore = Some(now.saturating_add(500));
        true
    }

    pub fn restore_due(&mut self, now: u64, enabled: bool) -> bool {
        if !enabled {
            self.rebase();
        }
        if self.restore.is_some_and(|end| !enabled || now >= end) {
            self.restore = None;
            return true;
        }
        false
    }
}

/// Only identical references to the retained opening image within one
/// refresh interval on a 50 Hz display. Both clocks must agree.
pub fn opening_redraw(same_buffer: bool, elapsed: f64, pts_delta: f64) -> bool {
    same_buffer && (0.0..0.020).contains(&elapsed) && (0.0..0.020).contains(&pts_delta)
}

pub fn presentation_phase(host_us: i64, media_us: i64) -> u32 {
    let advance_us = i64::from(crate::pcr::LIVE_ADVANCE_MS) * 1000;
    (host_us.rem_euclid(20_000) - media_us.rem_euclid(20_000) - advance_us).rem_euclid(20_000)
        as u32
}

/// Retain just the current image across the initial audio-clock handoff.
/// A rebase may leave VLC repainting it for a few hundred milliseconds.
/// Do not collapse distinct buffers, seeks or a later pause.
pub const MOVIE_HANDOFF: f64 = 3.0;

pub fn movie_redraw(same_buffer: bool, age: f64, pts_delta: f64) -> bool {
    same_buffer && (0.0..MOVIE_HANDOFF).contains(&age) && (-0.002..0.480).contains(&pts_delta)
}

/// A repeated submission of the very same buffer with the same future
/// presentation date (allow for microsecond rounding). Stop once the
/// original has become due or the initial live queue has drained.
pub fn pending_redraw(same_buffer: bool, elapsed: f64, pts_delta: f64, lead: f64) -> bool {
    same_buffer
        && (0.0..1.2).contains(&elapsed)
        && (0.0..0.0001).contains(&pts_delta)
        && (0.001..0.600).contains(&lead)
}

/// Cover both startup and VLC's handoff to the audio clock.
pub const AVC_HANDOFF: f64 = 4.0;

/// A pending presentation date can drift in either direction by a few µs.
/// For immediate redraws compare with the last *forwarded* submission.
pub fn avc_redraw(same: bool, age: f64, elapsed: f64, delta: f64, lead: f64) -> bool {
    if !same || !(0.0..AVC_HANDOFF).contains(&age) || !(0.0..=age).contains(&elapsed) {
        return false;
    }
    // While an opening still is pending, VLC can advance its deadline
    // slightly on each redraw. Compare to the original retained image.
    // Never merge another image, a new scheduled hold or an expired date.
    let refined = elapsed >= 0.020 && (-0.002..=0.).contains(&delta);
    let pending =
        (delta.abs() < 0.0001 || refined) && (0.001..1.).contains(&lead) && lead + delta > 0.001;
    if pending || age >= 1.2 {
        return pending;
    }
    // VLC also refreshes the same still every ~80 ms with the host's
    // current date. Both submissions must be immediate at their own
    // enqueue times. A newly scheduled presentation always passes.
    // The very first enqueue can take most of a refresh on the HD.
    // Accept a stale initial date only when the replacement still tracks
    // the host clock and arrives inside the initial hold.
    let first_hold = age < 0.06
        && elapsed > 0.020
        && (-0.016..-0.010).contains(&(lead + elapsed))
        && (-0.002..=0.).contains(&(lead + delta));
    let immediate = |relative: f64| (-0.010..=0.).contains(&relative);
    first_hold
        || (lead.abs() < 0.05 && opening_redraw(same, elapsed, delta))
        || (elapsed > 0.020 && immediate(lead + elapsed) && immediate(lead + delta))
}

/// A refresh after the demuxer ran out of packets may use a *new* host
/// timestamp every ~80 ms. Only coalesce an immediate redraw after the
/// retained image was already due, or a duplicate with the same deadline.
/// An earlier or later scheduled picture must always reach the renderer.
pub fn live_redraw(same: bool, delta: f64, lead: f64) -> bool {
    if !same || !delta.is_finite() || !lead.is_finite() {
        return false;
    }
    let current = lead + delta;
    let pending = delta.abs() < 0.0001 && (0.001..2.0).contains(&lead) && current > 0.001;
    let immediate = (-0.010..=0.).contains(&current) && (0.020..10.).contains(&delta);
    pending || immediate
}

/// A live clock can acquire a different phase after an underrun. Request
/// another short display-link sample on the first new picture, never on a
/// repeated still or on an ordinary 50 Hz interval.
pub fn hevc_resumed(same: bool, age: f64, delta: f64) -> bool {
    !same && age.is_finite() && age >= 3. && delta.is_finite() && delta >= 0.300
}

/// A short timestamp jump alone may be a picture submitted early. Relock
/// only if the previous deadline is already four 50 Hz refreshes behind
/// the host, and the incoming picture still has a usable display deadline.
pub fn hevc_relock(same: bool, age: f64, delta: f64, lead: f64) -> bool {
    hevc_resumed(same, age, delta)
        || (!same
            && age.is_finite()
            && age >= 3.
            && (0.100..0.300).contains(&delta)
            && (0.001..0.150).contains(&lead)
            && delta - lead >= 0.080)
}

/// Align a scheduled picture to halfway between two refreshes. Only the
/// short-lived startup display link supplies a fresh reference.
pub fn refresh_margin_us(pts: f64, now: f64, refresh: f64) -> Option<i64> {
    if refresh <= 0.0
        || !(0.0..0.080).contains(&(now - refresh))
        || !(0.001..0.150).contains(&(pts - now))
    {
        return None;
    }
    let phase = ((pts - refresh) * 1_000_000.).round() as i64;
    let minimum = 22_000;
    Some(minimum + (10_000 - phase - minimum).rem_euclid(20_000))
}

/// At audio takeover VLC can resubmit the same still more than 100 ms
/// after its earlier date. Re-lock in that gap, before the next distinct
/// picture. This never suppresses a submission or changes an audio date.
pub fn hevc_clock_handoff(same: bool, age: f64, delta: f64, lead: f64) -> bool {
    same && (1.2..3.0).contains(&age)
        && (0.100..0.220).contains(&delta)
        && (0.060..0.150).contains(&lead)
}

/// VLC can rebase its deadlines when audio takes over. Follow the
/// closest refresh without stepping backwards by an entire frame.
/// Ignore sub-0.1 ms jitter and slew by at most 1 ms per new picture.
pub fn follow_refresh_us(previous: i64, target: i64) -> i64 {
    let drift = (target - previous + 10_000).rem_euclid(20_000) - 10_000;
    if drift.abs() < 100 {
        return previous;
    }
    let nearest = previous + drift;
    let goal = if (16_000..=48_000).contains(&nearest) {
        nearest
    } else {
        target
    };
    previous + (goal - previous).clamp(-1_000, 1_000)
}

/// On Apple TV HD the first scheduled AVC picture may already be late
/// at the audio handoff. Keep the extra headroom through that burst,
/// then give back 1 ms per 40 ms of presentation time. Retain one
/// 50 Hz interval for long display submissions on the HD.
pub fn avc_margin_us(age: f64) -> i64 {
    let returning = (age - 1.2).clamp(0., 1.44);
    // The very first enqueue alone took up to 53 ms on a cold A8.
    // Return the extra refresh before handoff, at 1 ms per 25p picture.
    let startup = (0.8 - age).clamp(0., 0.8);
    56_000 + ((startup - returning) * 25_000.).round() as i64
}

/// After a long opening still the first real 25p deadline can coincide
/// with a 50 Hz refresh. Only move deadlines away from that boundary.
/// The change fits in the preceding gap and is released at 1 ms/frame.
pub fn avc_handoff_extra_us(pts: f64, now: f64, refresh: f64, gap: f64) -> i64 {
    if !(0.3..1.5).contains(&gap)
        || !(-0.040..0.1).contains(&(pts - now))
        || refresh <= 0.
        || !(0.0..0.080).contains(&(now - refresh))
    {
        return 0;
    }
    let phase =
        (((pts - refresh) * 1e6).round() as i64 + 56_000 + 10_000).rem_euclid(20_000) - 10_000;
    if phase.abs() < 3_000 {
        10_000 - phase
    } else {
        0
    }
}

pub fn avc_locked_margin_us(age: f64, extra: i64) -> i64 {
    let returning = (age - 2.64).clamp(0., 0.52);
    avc_margin_us(age) + (extra - (returning * 25_000.).round() as i64).max(0)
}

/// On 4K a scheduled AVC picture may arrive a refresh late at audio
/// takeover. Return the entire margin afterwards, without a clock step.
pub fn avc_4k_margin_us(age: f64, extra: i64) -> i64 {
    // A cold callback arrived 35.4 ms late. Reserve two display
    // intervals for that picture before giving the margin back.
    // The 4K margin is exactly one 50 Hz interval above the HD
    // handoff margin. Release both parts on a single 1 ms/frame slope.
    let margin = 76_000 + extra.clamp(0, 13_000);
    (margin - ((age - 1.2).clamp(0., 3.56) * 25_000.).round() as i64).max(0)
}

/// At audio takeover the 4K can deliver three different AVC pictures
/// in 12 ms. Spread those submissions on the serial consumer. Keep two
/// refreshes in hand and never sleep on an anomalous clock jump.
pub fn avc_4k_submit_wait_us(pts: f64, now: f64) -> u64 {
    let lead = ((pts - now) * 1_000_000.).round() as i64;
    if (48_000..=148_000).contains(&lead) {
        (lead - 48_000).min(48_000) as u64
    } else {
        0
    }
}

/// At 50 Hz allow two refreshes plus the HD layer's ~12 ms handoff.
/// Taper the wait instead of introducing a step when VLC changes clocks.
/// Never hold more than one refresh, or wait on a long rebuffer date.
pub fn avc_submit_wait_us(pts: f64, now: f64) -> u64 {
    let lead = ((pts - now) * 1_000_000.).round() as i64;
    if (52_000..=92_000).contains(&lead) {
        (lead - 52_000).min(92_000 - lead) as u64
    } else {
        0
    }
}

/// With 50 Hz presentation timed 10 ms after a refresh, hand over the
/// sample 29 ms early, about 1 ms after the preceding refresh. Never
/// wait on a late picture, or on VLC's long handoff/rebuffer dates.
pub fn hevc_submit_wait_us(pts: f64, now: f64) -> u64 {
    let lead = ((pts - now) * 1_000_000.).round() as i64;
    if (29_000..=65_000).contains(&lead) {
        (lead - 29_000) as u64
    } else {
        0
    }
}

/// Reserve two refreshes through the initial burst. On the HD keep
/// one for midstream jitter after audio takes over. The faster 4K
/// can return both in the same gap and avoid the extra latency.
pub fn movie_margin_us(base: i64, first: bool, resumed: bool, lead: f64, hd: bool) -> i64 {
    if first {
        // A newly attached layer can take a full refresh to become ready.
        // Submit the still immediately, but place its deadline on a safe
        // refresh. Shifting by whole frames preserves its measured phase.
        let room = base as f64 + lead * 1_000_000.;
        if (-51_000.0..29_000.0).contains(&room) {
            let periods = ((29_000. - room) / 20_000.).ceil() as i64;
            return base.saturating_add(periods * 20_000);
        }
        base
    } else {
        let periods = if resumed { i64::from(hd) } else { 2 };
        base.saturating_add(periods * 20_000)
    }
}

/// The audio clock advances in two steps, first after the opening still
/// and again when audio takes over. Re-lock only within a real gap.
pub fn movie_handoff(same: bool, age: f64, delta: f64) -> bool {
    !same && (0.0..MOVIE_HANDOFF).contains(&age) && (0.080..0.480).contains(&delta)
}

/// Even a late picture has a valid phase at 50 Hz. Project deadlines
/// near the audio handoff by whole refreshes for the phase calculation
/// only. This avoids switching from a default margin to an unrelated
/// phase on the third picture in a burst.
pub fn movie_refresh_us(pts: f64, now: f64, refresh: f64) -> Option<i64> {
    let lead = pts - now;
    if !(-0.100..0.300).contains(&lead) {
        return None;
    }
    let aligned = now + 0.040 + lead.rem_euclid(0.020);
    refresh_margin_us(aligned, now, refresh)
}

/// Leave the same 29 ms of headroom as the live queue, including when
/// the movie margin puts a frame more than 65 ms ahead. Never busy-wait.
pub fn movie_submit_wait_us(pts: f64, now: f64) -> u64 {
    let lead = (pts - now) * 1_000_000.;
    if !(0.0..=150_000.).contains(&lead) {
        return 0;
    }
    (lead.round() as i64 - 29_000).clamp(0, 48_000) as u64
}
