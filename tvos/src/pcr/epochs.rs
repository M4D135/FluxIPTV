//! Private VLC copy only. Some live remultiplexers concatenate independent
//! TS segments, restarting all clocks and continuity counters at zero.
use super::*;

const START: u64 = 10 * 90_000; // keep the first PCR out of the negative pre-roll
const PRE_ROLL: u64 = LEAD - 2 * STEP;

pub(super) fn opening(bytes: &[u8]) -> bool {
    parse(bytes, true)
        .is_some_and(|p| p.id == 17 && p.start && p.flags == 128 && bytes[3] & 15 == 0)
}

pub(super) fn dts(body: &[u8]) -> Option<u64> {
    // pts() already checked marker bits and both timestamp prefixes.
    valid(body[7] == 192)?;
    Some(timestamp(body.get(14..19)?))
}

fn distance(a: u64, b: u64) -> u64 {
    (a.wrapping_sub(b) & MASK).min(b.wrapping_sub(a) & MASK)
}

pub(super) fn shift_timestamp(t: &mut [u8], delta: u64) {
    let v = timestamp(t).wrapping_add(delta) & MASK;
    t[0] = (t[0] & 0xf1) | ((v >> 29) as u8 & 14);
    t[1] = (v >> 22) as u8;
    t[2] = (v >> 14) as u8 | 1;
    t[3] = (v >> 7) as u8;
    t[4] = (v << 1) as u8 | 1;
}

#[derive(Default)]
struct Counter {
    expected: Option<u8>,
    output: u8,
}

impl Counter {
    fn next(&mut self, cc: u8, restart: bool) -> Option<u8> {
        valid(if restart {
            cc == 0
        } else {
            self.expected == Some(cc)
        })?;
        self.expected = Some((cc + 1) & 15);
        let value = self.output;
        self.output = (value + 1) & 15;
        Some(value)
    }
}

// Keep one complete AAC PES as evidence of its duration. Malformed or
// oversized payloads only disqualify an unmarked, audio-first splice.
#[derive(Default)]
struct AudioPes {
    pts: u64,
    size: usize,
    data: Vec<u8>,
}

impl AudioPes {
    fn push(&mut self, p: &Packet<'_>) -> Option<()> {
        let payload = if p.start {
            let (time, data) = pes(p.body, true)?;
            valid(p.body[7] == 128 && p.body[8] == 5)?;
            self.size = usize::from(word(&p.body[4..])).checked_sub(8)?;
            valid((1..=4096).contains(&self.size))?;
            self.pts = time;
            self.data.clear();
            data
        } else {
            p.body
        };
        valid(!payload.is_empty() && self.data.len() + payload.len() <= self.size)?;
        self.data.extend_from_slice(payload);
        Some(())
    }

    fn frames(&self, channels: &mut Option<u8>) -> Option<u64> {
        valid(self.data.len() == self.size)?;
        Some(aac::adts(&self.data, channels)?.0)
    }
}

enum Splice {
    More,
    Offset(u64),
}

#[derive(Default)]
pub(super) struct Timeline {
    video: Counter,
    audio: Counter,
    last_audio: AudioPes,
    offset: u64,
    audio_offset: u64,
    next: Option<u64>,
    latest: Option<u64>,
    tables: u8,
    pending_audio: bool,
    last_pcr: Option<u64>,
    pub(super) fill: Option<u64>,
    pub(super) realignments: u32,
}

impl Timeline {
    // A remux can cut the final packet mid-payload and begin a new
    // independent segment. Only the private VLC copy may omit that fragment.
    // None asks the caller to retain the suffix until the restart is proven.
    pub(super) fn fragment(&self, data: &[u8], clock: &PcrBias) -> Option<usize> {
        if self.next.is_none()
            || self.pending_audio
            || self.tables != 0
            || data[0] != 0x47
            || data.get(188) == Some(&0x47)
        {
            return Some(0);
        }
        // Look inside just the packet whose successor lost sync. The first
        // four bytes also identify an SDT header split between two reads.
        const SDT: [u8; 4] = [0x47, 0x40, 0x11, 0x30];
        for at in 1..188 {
            if data[at] != 0x47 {
                continue;
            }
            let tail = &data[at..];
            let n = tail.len().min(SDT.len());
            if tail[..n] != SDT[..n] {
                continue;
            }
            if !opening(tail.get(..188)?) {
                continue;
            }
            let head = tail.get(..4 * 188)?;
            // Replay on fresh state. CRC, same PAT/PMT, marked counters,
            // random access and the zero-based PTS/DTS/PCR must all agree.
            let mut probe = Self::default();
            let valid = head.chunks_exact(188).all(|p| {
                let mut packet: [u8; 188] = p.try_into().unwrap();
                probe
                    .apply(
                        &mut packet,
                        clock.video,
                        clock.audio,
                        &clock.pat,
                        &clock.pmt,
                        clock.shift,
                    )
                    .is_some()
            });
            if valid && probe.next.is_some() && probe.pending_audio {
                return Some(at);
            }
        }
        Some(0)
    }

    // Two new AAC PES can precede the first picture at a forward clock
    // change. Inspect the untouched suffix first. Never commit just audio.
    fn audio_first(&self, data: &[u8], video: u16, audio: u16, advance: u64) -> Option<Splice> {
        const LIMIT: usize = 64;
        const FRAME: u64 = 3840; // 1024 samples at 24 kHz, in 90 kHz ticks
        let next = self.next?;
        valid(!self.pending_audio && self.tables == 0 && self.audio_offset == self.offset)?;
        let first = unpack(data.get(..188)?)?;
        let (time, _) = pes(first.body, true)?;
        let ahead = (time + self.offset).wrapping_sub(next) & MASK;
        valid(ahead > 90_000 && ahead <= 900_000)?;
        valid(self.latest == Some((next + STEP) & MASK))?;
        valid(self.last_pcr == Some((next + advance).wrapping_sub(STEP + PRE_ROLL) & MASK))?;
        let mut channels = None;
        valid(self.last_audio.frames(&mut channels)? == 4)?;
        let mut cc = self.audio.expected?;
        let mut pes = AudioPes::default();
        let mut count = 0;
        for ts in data.chunks_exact(188).take(LIMIT) {
            let p = unpack(ts)?;
            if p.id == video {
                valid(count == 2 && pes.frames(&mut channels)? == 8)?;
                valid(p.start && p.flags == 16 && self.video.expected == Some(ts[3] & 15))?;
                let (shown, _) = pts(p.body)?;
                let decoded = dts(p.body)?;
                valid(p.clock == Some(decoded.wrapping_sub(PRE_ROLL) & MASK))?;
                valid(shown == (decoded + 4 * STEP) & MASK)?;
                let jump = (decoded + self.offset).wrapping_sub(next) & MASK;
                valid((90_000..=900_000).contains(&jump))?;
                // Both tracks must independently give the same missing
                // duration within the muxer's millisecond rounding.
                let phase = jump % STEP;
                valid(phase.min(STEP - phase) <= 90)?;
                valid(distance(time, (self.last_audio.pts + 4 * FRAME + jump) & MASK) <= 90)?;
                valid((decoded.wrapping_sub(time) & MASK) <= 90_000)?;
                valid((decoded.wrapping_sub(pes.pts) & MASK) <= 90_000)?;
                return Some(Splice::Offset(next.wrapping_sub(decoded) & MASK));
            }
            valid(p.id == audio && ts[3] & 15 == cc && !p.body.is_empty())?;
            cc = (cc + 1) & 15;
            valid(p.flags == if p.start { 64 } else { 0 })?;
            if p.start {
                valid(count < 2 && (count == 0 || pes.frames(&mut channels)? == 8))?;
                count += 1;
            }
            pes.push(&p)?;
            if p.start && count == 2 {
                valid(distance(pes.pts, (time + 8 * FRAME) & MASK) <= 90)?;
            }
        }
        (data.len() < LIMIT * 188).then_some(Splice::More)
    }

    pub(super) fn hold_audio(&mut self, data: &[u8], video: u16, audio: u16, advance: u64) -> bool {
        match self.audio_first(data, video, audio, advance) {
            Some(Splice::More) => return true,
            Some(Splice::Offset(delta)) => {
                self.offset = delta;
                self.audio_offset = delta;
            }
            None => {}
        }
        false
    }

    fn video(&mut self, p: &Packet<'_>, pts: u64, restart: bool) -> Option<()> {
        let dts = dts(p.body)?;
        let key = p.flags & 64 != 0
            && pts == (dts + 2 * STEP) & MASK
            && p.clock == Some(dts.wrapping_sub(PRE_ROLL) & MASK);
        if let Some(clock) = p.clock {
            valid(distance(clock, dts.wrapping_sub(PRE_ROLL) & MASK) <= 8 * 90)?;
        }
        let next = self.next.unwrap_or(START);
        let jump = distance((dts + self.offset) & MASK, next);
        if restart || jump >= 90_000 {
            // Require a marked group of SDT/PAT/PMT + random access at
            // zero, or a full-second splice corroborated by all 3 dates.
            valid(key && !self.pending_audio)?;
            if restart {
                valid(self.tables == 3 && dts == 0)?;
            } else {
                valid(self.next.is_some() && self.tables == 0)?;
            }
            // The previous GOP may end with a forward reference whose
            // B pictures never arrived. Don't overlap its last PTS.
            let mut target = next;
            if let Some(last) = self.latest {
                let lead = last.wrapping_sub(next + STEP) & MASK;
                if lead <= 4 * STEP {
                    target = (next + lead) & MASK;
                }
            }
            self.offset = target.wrapping_sub(dts) & MASK;
            self.pending_audio = true;
            self.tables = 0;
        } else {
            valid(jump == 0 && self.tables == 0)?;
        }
        let decoded = (dts + self.offset) & MASK;
        let shown = (pts + self.offset) & MASK;
        valid(distance(shown, (decoded + 2 * STEP) & MASK) <= 4 * STEP)?;
        self.next = Some((decoded + STEP) & MASK);
        if self
            .latest
            .is_none_or(|old| (shown.wrapping_sub(old) & MASK) <= (MASK >> 1))
        {
            self.latest = Some(shown);
        }
        Some(())
    }

    fn audio(&mut self, pts: u64, restart: bool) -> Option<()> {
        let current = self.next?;
        if self.pending_audio {
            // An old AAC PES can still follow the first video packet
            // of a forward splice. Keep its original mapping.
            let near = distance((pts + self.offset) & MASK, current) <= 90_000;
            if restart || near {
                valid(near)?;
                self.audio_offset = self.offset;
                self.pending_audio = false;
            }
        } else {
            valid(!restart)?;
        }
        valid(distance((pts + self.audio_offset) & MASK, current) <= 90_000)
    }

    pub(super) fn apply(
        &mut self,
        bytes: &mut [u8; 188],
        video: u16,
        audio: u16,
        pat: &[u8],
        pmt: &[u8],
        advance: u64,
    ) -> Option<()> {
        self.fill = None;
        let p = parse(bytes, true)?;
        let restart = p.flags & 128 != 0;
        let picture = p.id == video;
        valid(picture || p.clock.is_none())?;
        if !picture && p.id != audio {
            let stage = match p.id {
                17 if restart && opening(bytes) => 1,
                0 if table(&p, 0) == Some(pat) => 2,
                id if id == pid(&pat[10..]) && table(&p, 2) == Some(pmt) => 3,
                16..=31 | 8191 if !restart => return Some(()),
                _ => return None,
            };
            if restart {
                valid(stage == self.tables + 1 && bytes[3] & 15 == 0)?;
                self.tables = stage;
            }
            return Some(());
        }
        valid(!p.body.is_empty() && (p.start || (!restart && p.clock.is_none())))?;
        let pos = 188 - p.body.len();
        if p.start {
            let (time, _) = pes(p.body, !picture)?;
            if picture {
                self.video(&p, time, restart)?;
            } else {
                valid(p.body[7] == 128)?;
                self.audio(time, restart)?;
            }
        }
        let (counter, delta) = if picture {
            (&mut self.video, self.offset)
        } else {
            (&mut self.audio, self.audio_offset)
        };
        let cc = counter.next(bytes[3] & 15, restart)?;
        if !picture && self.last_audio.push(&p).is_none() {
            self.last_audio = AudioPes::default();
        }
        let clock = p.clock;
        let start = p.start;
        // No writes before validation. Only the two media PIDs change.
        bytes[3] = (bytes[3] & 0xf0) | cc;
        if restart {
            bytes[5] &= 127;
        }
        if let Some(clock) = clock {
            set_clock(bytes, (clock + delta + advance) & MASK);
        }
        if picture && start {
            let time = self.next.unwrap().wrapping_sub(STEP) & MASK;
            let tick = time.wrapping_sub(PRE_ROLL).wrapping_add(advance) & MASK;
            if let Some(clock) = clock {
                self.last_pcr = Some((clock + delta + advance) & MASK);
            } else if (time.wrapping_sub(delta) & MASK) < PRE_ROLL
                && self
                    .last_pcr
                    .is_some_and(|last| tick.wrapping_sub(last) & MASK == 5 * STEP)
            {
                // In the first 700 ms a remux may omit negative PCRs.
                // Recover a 100 ms anchor from the contiguous 50p DTS.
                self.fill = Some(tick);
                self.last_pcr = Some(tick);
            }
        }
        if start {
            shift_timestamp(&mut bytes[pos + 9..], delta);
            if picture {
                shift_timestamp(&mut bytes[pos + 14..], delta);
            }
        }
        Some(())
    }
}

/// A segmented live response can finish cleanly even though the viewer
/// hasn't stopped. Permit one continuation on the same session. Never
/// concatenate an error page, another programme or the same opening again.
pub struct Continuation {
    pat: Vec<u8>,
    pmt: Vec<u8>,
    first: Vec<u8>,
    checking: Option<Vec<u8>>,
    disabled: bool,
    probe_at: usize,
}

pub enum Part<'a> {
    Pass(&'a [u8]),
    Wait,
    Join(Vec<u8>),
    Reject,
}

impl Continuation {
    const PREFIX: usize = 16 * 188;
    const LIMIT: usize = 8192 * 188;

    pub fn from_opening(clock: &PcrBias, bytes: &[u8]) -> Option<Self> {
        clock.epochs.as_ref()?;
        Some(Self {
            pat: clock.pat.clone(),
            pmt: clock.pmt.clone(),
            first: bytes.get(4 * 188..Self::PREFIX)?.to_vec(),
            checking: None,
            disabled: false,
            probe_at: Self::PREFIX,
        })
    }

    pub fn begin(&mut self, status: isize, received: i64, clean: bool) -> bool {
        if self.disabled
            || self.checking.is_some()
            || !clean
            || status != 200
            || received < Self::LIMIT as i64
            || received % 188 != 0
        {
            return false;
        }
        self.checking = Some(Vec::new());
        true
    }

    /// If the clock becomes unreliable while a second response is
    /// being verified, don't pass its tail as ordinary live input.
    pub fn disable(&mut self) {
        self.disabled = true;
    }

    pub fn checking(&self) -> bool {
        self.checking.is_some()
    }

    /// The delegate serializes chunks. Holding the prefix here keeps bytes
    /// out of both the DVR and the decoder until the two headers agree.
    pub fn receive<'a>(&mut self, data: &'a [u8]) -> Part<'a> {
        let Some(buf) = &mut self.checking else {
            return Part::Pass(data);
        };
        if self.disabled {
            return Part::Reject;
        }
        let n = data.len().min(Self::LIMIT - buf.len());
        buf.extend_from_slice(&data[..n]);
        if buf.first().is_some_and(|sync| *sync != 0x47) {
            return Part::Reject;
        }
        if buf.len() < self.probe_at {
            return Part::Wait;
        }
        match PcrBias::probe(buf) {
            Opening::Incomplete if buf.len() < Self::LIMIT => {
                self.probe_at = (buf.len() * 2).min(Self::LIMIT);
                Part::Wait
            }
            Opening::Ready(next)
                if next.epochs.is_some()
                    && self.pat == next.pat
                    && self.pmt == next.pmt
                    && self.first != buf[4 * 188..Self::PREFIX] =>
            {
                let mut prefix = std::mem::take(buf);
                prefix.extend_from_slice(&data[n..]);
                Part::Join(prefix)
            }
            _ => Part::Reject,
        }
    }
}
