//! Align a known, stable HEVC 50p transport lead to the video output wake-up window.
//! Probe a snapshot from Cursor::first() with a private cursor. Never wait for
//! bytes. Apply to each copied 188-byte packet once, retaining partial reads.
//! A DVR/reopen gets no filter. Do not start/stop a bias on a timer.
mod aac;
mod cuts;
pub use cuts::{Cuts, LOOKAHEAD};
mod epochs;
pub use epochs::{Continuation, Part};

const MASK: u64 = (1 << 33) - 1;
const STEP: u64 = 1800; // 90 kHz / 50
const LEAD: u64 = 740 * 90;
const N: usize = 16;
/// Keep the second picture inside the video output’s wake-up window.
pub const LIVE_ADVANCE_MS: i32 = 50;

fn word(b: &[u8]) -> u16 {
    u16::from_be_bytes([b[0], b[1]])
}
fn pid(b: &[u8]) -> u16 {
    word(b) & 8191
}
fn valid(b: bool) -> Option<()> {
    b.then_some(())
}

pub(crate) struct Packet<'a> {
    pub(crate) id: u16,
    pub(crate) body: &'a [u8],
    pub(crate) start: bool,
    pub(crate) clock: Option<u64>,
    pub(crate) flags: u8,
}
pub(crate) fn unpack(p: &[u8]) -> Option<Packet<'_>> {
    parse(p, false)
}
fn parse(p: &[u8], segmented: bool) -> Option<Packet<'_>> {
    valid(p.len() == 188 && p[0] == 0x47 && p[1] & 128 == 0 && p[3] & 192 == 0 && p[3] & 48 != 0)?;
    let len = if p[3] & 32 != 0 { 1 + p[4] as usize } else { 0 };
    let body = p.get(4 + len..)?;
    valid(body.is_empty() == (p[3] & 16 == 0))?;
    let flags = if len > 1 { p[5] } else { 0 };
    valid(flags & 0x0f == 0 && (segmented || flags & 128 == 0))?;
    let clock = if flags & 16 != 0 {
        valid(len >= 8 && p[10] & 126 == 126 && word(&p[10..]) & 511 < 300)?;
        Some((u32::from_be_bytes(p[6..10].try_into().ok()?) as u64) * 2 + (p[10] >> 7) as u64)
    } else {
        None
    };
    Some(Packet {
        id: pid(&p[1..]),
        body,
        start: p[1] & 64 != 0,
        clock,
        flags,
    })
}

// Only a complete single-packet, single-section table. No guesses for
// fragmented PSI, conditional access, extra tracks or changing versions.
pub(crate) fn table<'a>(p: &Packet<'a>, kind: u8) -> Option<&'a [u8]> {
    valid(p.start && p.body.first() == Some(&0))?;
    let b = &p.body[1..];
    valid(
        b.len() >= 12 && b[0] == kind && b[1] & 0xf0 == 0xb0 && b[5] & 1 == 1 && b[6..8] == [0, 0],
    )?;
    let end = 3 + usize::from(word(&b[1..]) & 4095);
    valid(end >= 12 && b.get(end..)?.iter().all(|&x| x == 255))?;
    let mut crc = !0u32;
    for &byte in &b[..end] {
        crc ^= u32::from(byte) << 24;
        for _ in 0..8 {
            crc = (crc << 1) ^ if crc >> 31 != 0 { 0x04c11db7 } else { 0 };
        }
    }
    valid(crc == 0)?;
    Some(&b[..end - 4])
}
fn descriptors(b: &[u8]) -> Option<&[u8]> {
    let len = usize::from(word(b.get(..2)?) & 4095);
    let mut d = b.get(2..2 + len)?;
    while !d.is_empty() {
        valid(d[0] != 9)?;
        d = d.get(2 + *d.get(1)? as usize..)?;
    }
    b.get(2 + len..)
}
pub(crate) fn tracks(t: &[u8], pmt: u16, codec: u8) -> Option<(u16, u16)> {
    let clock = pid(t.get(8..10)?);
    let mut b = descriptors(&t[10..])?;
    let (mut video, mut audio) = (None, None);
    while !b.is_empty() {
        let id = pid(b.get(1..3)?);
        valid((32..8191).contains(&id) && id != pmt)?;
        match b[0] {
            kind if kind == codec && video.is_none() => video = Some(id),
            0x0f if audio.is_none() => audio = Some(id),
            _ => return None,
        }
        b = descriptors(&b[3..])?;
    }
    valid(video? == clock && video != audio)?;
    Some((clock, audio?))
}

// The PMT and cadence alone cannot distinguish fields from frames.
// Require general_progressive_source_flag=1 and interlaced_source_flag=0
// in the first SPS profile_tier_level. Ignore emulation prevention bytes.
fn progressive(b: &[u8]) -> bool {
    for (i, w) in b.windows(5).enumerate() {
        if w != [0, 0, 1, 0x42, 1] {
            continue;
        }
        let mut zeros = 0;
        let mut n = 0;
        for &x in &b[i + 5..] {
            if zeros == 2 && x == 3 {
                zeros = 0;
                continue;
            }
            if zeros == 2 && x < 3 {
                return false;
            }
            if n == 6 {
                return x & 0xc0 == 0x80;
            }
            zeros = if x == 0 { zeros + 1 } else { 0 };
            n += 1;
        }
        return false;
    }
    false
}
pub(crate) fn pts(b: &[u8]) -> Option<(u64, &[u8])> {
    pes(b, false)
}
fn pes(b: &[u8], audio: bool) -> Option<(u64, &[u8])> {
    valid(
        b.len() >= 14
            && b[..3] == [0, 0, 1]
            && (if audio {
                b[3] & 224 == 192
            } else {
                b[3] & 240 == 224
            })
            && b[6] & 240 == 128
            && b[7] & 128 != 0,
    )?;
    let length = word(&b[4..]);
    valid(length == 0 || length >= 3 + u16::from(b[8]))?;
    let both = b[7] & 64 != 0;
    valid(b[8] >= if both { 10 } else { 5 })?;
    let t = &b[9..];
    valid(t[0] >> 4 == if both { 3 } else { 2 } && t[0] & t[2] & t[4] & 1 == 1)?;
    if both {
        let d = t.get(5..10)?;
        valid(d[0] >> 4 == 1 && d[0] & d[2] & d[4] & 1 == 1)?;
    }
    Some((timestamp(t), b.get(9 + b[8] as usize..)?))
}

pub(crate) fn timestamp(t: &[u8]) -> u64 {
    (u64::from(t[0] & 14) << 29)
        | (u64::from(word(&t[1..]) >> 1) << 15)
        | u64::from(word(&t[3..]) >> 1)
}

fn set_clock(bytes: &mut [u8; 188], t: u64) {
    bytes[6..10].copy_from_slice(&((t >> 1) as u32).to_be_bytes());
    bytes[10] = (bytes[10] & 127) | ((t as u8) << 7);
}

pub struct PcrBias {
    video: u16,
    audio: u16,
    pat: Vec<u8>,
    pmt: Vec<u8>,
    shift: u64,
    active: bool,
    next_cc: Option<u8>,
    epochs: Option<epochs::Timeline>,
}
pub enum Opening {
    Incomplete,
    Rejected,
    Ready(PcrBias),
}

impl PcrBias {
    pub fn segmented(&self) -> bool {
        self.epochs.is_some()
    }

    /// Pass only a prefix at offset 0. No probing on seeks.
    pub fn opening(prefix: &[u8], initial_live: bool, bias_ms: i32) -> Option<Self> {
        Self::scan(prefix, initial_live, bias_ms, &mut false, false)
    }

    /// Absolute deadline from the first byte. A plausible stream arriving
    /// in short bursts may need more than one 80 ms window for 16 pictures.
    pub fn probe_budget(bytes: usize) -> std::time::Duration {
        std::time::Duration::from_millis(if bytes >= 64 * 1024 { 240 } else { 80 })
    }

    /// Only exhaustion of a still-plausible prefix allows another attempt.
    pub fn probe(prefix: &[u8]) -> Opening {
        let mut more = false;
        let segmented = prefix.get(..188).is_some_and(epochs::opening);
        match Self::scan(prefix, true, LIVE_ADVANCE_MS, &mut more, segmented) {
            Some(clock) => Opening::Ready(clock),
            None if more => Opening::Incomplete,
            None => Opening::Rejected,
        }
    }

    /// A second snapshot may complete a previously short segmented opening.
    /// Never change the clock policy for an ordinary continuous transport.
    pub fn buffered_segment(prefix: &[u8]) -> Option<Self> {
        if !prefix.get(..188).is_some_and(epochs::opening) {
            return None;
        }
        match Self::probe(prefix) {
            Opening::Ready(clock) if clock.segmented() => Some(clock),
            _ => None,
        }
    }

    fn scan(
        prefix: &[u8],
        initial_live: bool,
        bias_ms: i32,
        more: &mut bool,
        segmented: bool,
    ) -> Option<Self> {
        valid(initial_live && (1..=64).contains(&bias_ms.unsigned_abs()))?;
        let (mut pat, mut pmt) = (None, None);
        let (mut table_id, mut video, mut audio) = (None, None, None);
        let (mut cc, mut origin, mut seen, mut i, mut last_anchor) = (None, None, 0u32, 0u64, 0);
        let mut first = Vec::new();
        for bytes in prefix.chunks_exact(188).take(8192) {
            let p = if segmented {
                parse(bytes, true)?
            } else {
                unpack(bytes)?
            };
            if segmented {
                // A restart is a different profile. Require matching marked
                // tables and an independently decodable, zero-based epoch.
                if (p.id == 0 && pat.is_none()) || (Some(p.id) == table_id && pmt.is_none()) {
                    valid(p.flags == 128 && bytes[3] & 15 == 0)?;
                }
                if Some(p.id) == video {
                    valid(if i == 0 {
                        p.start && p.flags == 208 && bytes[3] & 15 == 0
                    } else {
                        p.flags & 128 == 0
                    })?;
                }
            }
            if p.clock.is_some() && Some(p.id) != video {
                return None;
            }
            if p.id == 0 {
                let t = table(&p, 0)?;
                valid(t.len() == 12 && word(&t[8..]) != 0 && pat.is_none_or(|old| old == t))?;
                let id = pid(&t[10..]);
                valid((32..8191).contains(&id))?;
                table_id = Some(id);
                pat = Some(t);
            } else if Some(p.id) == table_id {
                let t = table(&p, 2)?;
                valid(t[3..5] == pat?[8..10] && pmt.is_none_or(|old| old == t))?;
                let ids = tracks(t, p.id, 0x24)?;
                video = Some(ids.0);
                audio = Some(ids.1);
                pmt = Some(t);
            } else if Some(p.id) == video {
                valid(!p.body.is_empty())?;
                let current = bytes[3] & 15;
                if let Some(last) = cc {
                    valid(current == (last + 1u8) & 15)?
                }
                cc = Some(current);
                if p.start {
                    let (time, payload) = pts(p.body)?;
                    if segmented {
                        valid(epochs::dts(p.body)? == i * STEP && (i != 0 || time == 2 * STEP))?;
                    }
                    if i == 0 {
                        p.clock?;
                        first.extend_from_slice(payload)
                    }
                    if i == 1 {
                        valid(progressive(&first))?
                    }
                    let base = *origin.get_or_insert(time);
                    let relative = time.wrapping_sub(base) & MASK;
                    let slot = relative / STEP;
                    valid(
                        relative.is_multiple_of(STEP)
                            && slot.abs_diff(i) <= 4
                            && slot < 32
                            && seen & (1 << slot) == 0,
                    )?;
                    seen |= 1 << slot;
                    if let Some(clock) = p.clock {
                        let lead = (base + i * STEP).wrapping_sub(clock) & MASK;
                        valid(lead.abs_diff(LEAD) <= 8 * 90)?;
                        last_anchor = i;
                    }
                    // In zero-based segments the encoder suppresses negative
                    // PCRs until the first non-negative one at frame 35.
                    valid(i - last_anchor < 5 || (segmented && last_anchor == 0 && i < 35))?;
                    i += 1;
                    if i >= N as u64 && seen & 0xffff == 0xffff {
                        return Some(Self {
                            video: video?,
                            audio: audio?,
                            pat: pat?.to_owned(),
                            pmt: pmt?.to_owned(),
                            shift: (i64::from(bias_ms) * 90) as u64,
                            active: true,
                            next_cc: None,
                            epochs: segmented.then(epochs::Timeline::default),
                        });
                    }
                    if i >= 20 {
                        return None;
                    }
                } else {
                    valid(i != 0 && p.clock.is_none())?;
                    if i == 1 && first.len() < 1024 {
                        first.extend_from_slice(p.body)
                    }
                }
            } else {
                valid(Some(p.id) == audio || matches!(p.id, 16..=31 | 8191))?;
            }
        }
        *more = prefix.len() < 188 * 8192;
        None
    }
    pub fn active(&self) -> bool {
        self.active
    }

    pub fn realignments(&self) -> u32 {
        self.epochs.as_ref().map_or(0, |e| e.realignments)
    }

    /// Return the complete prefix to write. The caller retains any partial
    /// packet or unconfirmed audio-first splice (under 64 packets) and
    /// passes it through unchanged at EOF.
    pub fn rewrite<'a>(
        &mut self,
        data: &'a mut [u8],
        scratch: &'a mut Vec<u8>,
    ) -> (usize, &'a [u8]) {
        scratch.clear();
        let mut copied = 0;
        let mut pos = 0;
        while pos + 188 <= data.len() && self.active {
            if let Some(timeline) = &self.epochs {
                let Some(fragment) = timeline.fragment(&data[pos..], self) else {
                    break;
                };
                if fragment != 0 {
                    scratch.extend_from_slice(&data[copied..pos]);
                    pos += fragment;
                    copied = pos;
                    let epoch = self.epochs.as_mut().unwrap();
                    epoch.realignments = epoch.realignments.saturating_add(1);
                }
            }
            if data[pos + 1] & 64 != 0
                && pid(&data[pos + 1..]) == self.audio
                && self.epochs.as_mut().is_some_and(|timeline| {
                    timeline.hold_audio(&data[pos..], self.video, self.audio, self.shift)
                })
            {
                break;
            }
            self.packet((&mut data[pos..pos + 188]).try_into().unwrap());
            if let Some(tick) = self.epochs.as_mut().and_then(|e| e.fill.take()) {
                // Adaptation only. CC repeats the previous payload packet.
                let mut anchor = [255; 188];
                let cc = data[pos + 3].wrapping_sub(1) & 15;
                anchor[..6].copy_from_slice(&[
                    0x47,
                    (self.video >> 8) as u8,
                    self.video as u8,
                    0x20 | cc,
                    183,
                    16,
                ]);
                anchor[10] = 126;
                anchor[11] = 0;
                set_clock(&mut anchor, tick);
                scratch.extend_from_slice(&data[copied..pos]);
                scratch.extend_from_slice(&anchor);
                copied = pos;
            }
            pos += 188;
        }
        let consumed = if self.active { pos } else { data.len() };
        if scratch.is_empty() {
            (consumed, &data[copied..consumed])
        } else {
            scratch.extend_from_slice(&data[copied..consumed]);
            (consumed, scratch)
        }
    }

    /// Mutate only a private copy destined for VLC. Latch off on doubt.
    pub fn packet(&mut self, bytes: &mut [u8; 188]) {
        if !self.active {
            return;
        }
        self.active = false;
        if let Some(timeline) = &mut self.epochs {
            self.active = timeline
                .apply(
                    bytes, self.video, self.audio, &self.pat, &self.pmt, self.shift,
                )
                .is_some();
            return;
        }
        let Some(p) = unpack(bytes) else { return };
        if p.id != self.video {
            if p.clock.is_some() {
                return;
            }
            self.active = match p.id {
                0 => table(&p, 0) == Some(&self.pat[..]),
                id if id == pid(&self.pat[10..]) => table(&p, 2) == Some(&self.pmt[..]),
                id => id == self.audio || matches!(id, 16..=31 | 8191),
            };
            return;
        }
        let cc = bytes[3] & 15;
        if p.body.is_empty()
            || self.next_cc.is_some_and(|expected| cc != expected)
            || (p.start && pts(p.body).is_none())
            || (!p.start && p.clock.is_some())
        {
            return;
        }
        self.next_cc = Some((cc + 1) & 15);
        if let Some(clock) = p.clock {
            let t = clock.wrapping_add(self.shift) & MASK;
            set_clock(bytes, t);
        }
        self.active = true;
    }
}
#[cfg(test)]
#[path = "../tests/unit/pcr.rs"]
mod tests;
