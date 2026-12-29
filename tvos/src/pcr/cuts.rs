//! An unmarked 50p remux can advance both tracks by 3.2 or 6.4 s.
//! Verify the timed AAC packets and the random-access video date
//! before applying a common translation to the decoder's private copy.
use super::*;

const GAP: u64 = 160 * STEP;
const AAC_STEP: u64 = 3840;
const PRE_ROLL: u64 = LEAD - 2 * STEP;
pub const LOOKAHEAD: usize = 4096 * 188;

pub struct Cuts {
    video: u16,
    audio: u16,
    map: u16,
    pat: Vec<u8>,
    pmt: Vec<u8>,
    dts: Option<u64>,
    last_audio: Option<u64>,
    cadence: u32,
    delta: u64,
    joins: u64,
    advance: u64,
    active: bool,
}

impl Cuts {
    pub(crate) fn new(pat: &[u8], pmt: &[u8]) -> Option<Self> {
        let a = unpack(pat)?;
        let b = unpack(pmt)?;
        let pat = table(&a, 0)?;
        let pmt = table(&b, 2)?;
        valid(
            a.id == 0
                && pat.len() == 12
                && word(&pat[8..]) != 0
                && pat[8..10] == pmt[3..5]
                && (32..8191).contains(&b.id)
                && pid(&pat[10..]) == b.id,
        )?;
        let (video, audio) = tracks(pmt, b.id, 0x24)?;
        Some(Self {
            video,
            audio,
            map: b.id,
            pat: pat.to_vec(),
            pmt: pmt.to_vec(),
            dts: None,
            last_audio: None,
            cadence: 0,
            delta: 0,
            joins: 0,
            advance: 0,
            active: true,
        })
    }

    /// Only advance the reference clock on a verified opening. The initial
    /// short network sample may end before a complete group of pictures.
    pub fn prime(&mut self, prefix: &[u8]) -> bool {
        if self.dts.is_some() || self.last_audio.is_some() || !self.active {
            return false;
        }
        let Opening::Ready(profile) = PcrBias::probe(prefix) else {
            return false;
        };
        if profile.segmented() || self.pat != profile.pat || self.pmt != profile.pmt {
            return false;
        }
        self.advance = profile.shift;
        true
    }

    /// Fast networks may complete the ordinary clock probe before the
    /// buffer fills. Preserve that filter for PTS-only encoders. Select one
    /// filter, never two successive clock shifts on the same packet.
    pub fn explicit_dts(&self, prefix: &[u8]) -> bool {
        let mut count = 0;
        for ts in prefix.chunks_exact(188) {
            let Some(p) = unpack(ts) else {
                return false;
            };
            if p.id == self.video && p.start {
                if pts(p.body).is_none() || epochs::dts(p.body).is_none() {
                    return false;
                }
                count += 1;
                if count == N {
                    return true;
                }
            }
        }
        false
    }

    pub fn count(&self) -> u64 {
        self.joins
    }

    fn same_tables(&self, p: &Packet<'_>) -> Option<()> {
        if p.id == 0 {
            valid(table(p, 0)? == self.pat)
        } else if p.id == self.map {
            valid(table(p, 2)? == self.pmt)
        } else {
            valid(matches!(p.id, 16..=31 | 8191))
        }
    }

    pub fn active(&self) -> bool {
        self.active
    }

    pub fn pictures(&self) -> u32 {
        self.cadence
    }

    fn audio_cut(&self, time: u64, gap: u64) -> bool {
        self.last_audio.is_some_and(|last| {
            let duration = time.wrapping_sub(last) & MASK;
            (1..=12).any(|n| duration.abs_diff(gap + n * AAC_STEP) <= 90)
        })
    }

    // Audio can precede the keyframe or follow it by several pictures.
    // Hold the earlier PES without emitting a partial correction. Limit
    // both lookahead and retained AAC data even on a malformed stream.
    fn boundary(&self, bytes: &[u8], gap: u64) -> Option<bool> {
        let mut audio = Vec::new();
        let mut expected = None;
        let mut length = 0;
        let mut video = false;
        let mut next = (self.dts? + STEP + gap) & MASK;
        for ts in bytes[..bytes.len().min(LOOKAHEAD)].chunks_exact(188) {
            let p = unpack(ts)?;
            if p.id == self.video {
                if p.start {
                    let (shown, _) = pts(p.body)?;
                    let decoded = epochs::dts(p.body)?;
                    valid(decoded == next)?;
                    if !video {
                        valid(
                            p.flags == 80
                                && shown == (decoded + 2 * STEP) & MASK
                                && p.clock == Some(decoded.wrapping_sub(PRE_ROLL) & MASK),
                        )?;
                        video = true;
                    }
                    next = (next + STEP) & MASK;
                } else {
                    valid(video && p.clock.is_none())?;
                }
            } else if p.id == self.audio {
                let cc = ts[3] & 15;
                valid(expected.is_none_or(|n| n == cc))?;
                expected = Some((cc + 1) & 15);
                if p.start {
                    valid(audio.is_empty() && p.flags == 64 && p.body.get(8) == Some(&5))?;
                    let (time, body) = pes(p.body, true)?;
                    valid(self.audio_cut(time, gap))?;
                    length = usize::from(word(&p.body[4..])).checked_sub(8)?;
                    valid((1..=4096).contains(&length))?;
                    audio.extend_from_slice(body);
                } else {
                    audio.extend_from_slice(p.body);
                }
                valid(audio.len() <= length)?;
            } else {
                self.same_tables(&p)?;
            }
            if video && length > 0 && audio.len() == length {
                valid(aac::short_adts(&audio))?;
                return Some(true);
            }
        }
        (bytes.len() < LOOKAHEAD).then_some(false)
    }

    fn packet(&mut self, data: &mut [u8]) -> Option<bool> {
        let p = unpack(&data[..188])?;
        let video = p.id == self.video;
        if !video && p.id != self.audio {
            self.same_tables(&p)?;
            return Some(true);
        }
        if !p.start {
            valid(p.clock.is_none())?;
            return Some(true);
        }
        let (time, _) = pes(p.body, !video)?;
        let decoded = if video { epochs::dts(p.body)? } else { time };
        // The demuxer can miss two adjacent 160-picture intervals.
        // Match a single candidate on BOTH tracks, not one size per PES.
        if self.cadence >= N as u32 {
            let candidate = [GAP, 2 * GAP].into_iter().find(|&gap| {
                if video {
                    self.dts
                        .is_some_and(|old| decoded == (old + STEP + gap) & MASK)
                } else {
                    self.audio_cut(time, gap)
                }
            });
            if let Some(gap) = candidate {
                if !self.boundary(data, gap)? {
                    return Some(false);
                }
                self.delta = (self.delta + gap) & MASK;
                self.joins += 1;
                self.dts = Some((self.dts? + gap) & MASK);
                self.last_audio = Some((self.last_audio? + gap) & MASK);
                self.cadence = 0;
            }
        }
        if video {
            valid(
                p.clock
                    .is_none_or(|c| c == decoded.wrapping_sub(PRE_ROLL) & MASK),
            )?;
            valid(self.dts.is_none_or(|old| decoded == (old + STEP) & MASK))?;
            self.dts = Some(decoded);
            self.cadence = self.cadence.saturating_add(1);
        } else {
            valid(p.body[7] == 128 && p.clock.is_none())?;
            self.last_audio = Some(time);
        }
        if self.delta != 0 || (self.advance != 0 && p.clock.is_some()) {
            let pos = 188 - p.body.len();
            let clock = p.clock;
            let shift = 0u64.wrapping_sub(self.delta) & MASK;
            let ts: &mut [u8; 188] = (&mut data[..188]).try_into().ok()?;
            if let Some(c) = clock {
                set_clock(ts, (c + shift + self.advance) & MASK);
            }
            if self.delta != 0 {
                epochs::shift_timestamp(&mut ts[pos + 9..], shift);
                if video {
                    epochs::shift_timestamp(&mut ts[pos + 14..], shift);
                }
            }
        }
        Some(true)
    }

    pub fn rewrite(&mut self, data: &mut [u8]) -> usize {
        let mut at = 0;
        while self.active && at + 188 <= data.len() {
            match self.packet(&mut data[at..]) {
                Some(true) => at += 188,
                Some(false) => break,
                None => self.active = false,
            }
        }
        if self.active {
            at
        } else {
            data.len()
        }
    }
}
