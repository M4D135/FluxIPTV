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

fn shift_timestamp(t: &mut [u8], delta: u64) {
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

#[derive(Default)]
pub(super) struct Timeline {
    video: Counter,
    audio: Counter,
    offset: u64,
    audio_offset: u64,
    next: Option<u64>,
    latest: Option<u64>,
    tables: u8,
    pending_audio: bool,
    last_pcr: Option<u64>,
    pub(super) fill: Option<u64>,
}

impl Timeline {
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
