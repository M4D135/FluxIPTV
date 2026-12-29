//! A TS random-access flag may describe a non-IDR picture without parameter
//! sets. Recognise only the initial undecodable span of a continuous AVC 25p
//! programme. Never move a DVR cursor or change the timestamps in the stream.
use super::{pid, Cursor, BLOCK, PACKET};
use crate::pcr::{pts, table, timestamp, tracks, unpack, Packet};

const MASK: u64 = (1 << 33) - 1;
const STEP: u64 = 90_000 / 25;

#[derive(Default, PartialEq)]
enum Picture {
    #[default]
    Empty,
    NonIdr,
    Sps,
    Pps,
    Idr,
}

#[derive(Default)]
pub(super) struct Opening {
    stopped: bool,
    next: u64,
    pat: Vec<u8>,
    pmt: Vec<u8>,
    programme: u16,
    map: Option<u16>,
    video: Option<u16>,
    audio: Option<u16>,
    cc: [Option<u8>; 4],
    origin: Option<(u64, u64, u64)>,
    pictures: u64,
    seen: u64,
    picture: Picture,
    window: u32,
    candidate: Option<Cursor>,
}

impl Opening {
    pub(super) fn checking(&self) -> bool {
        !self.stopped
    }

    pub(super) fn entry(&self) -> Option<&Cursor> {
        self.candidate.as_ref().filter(|_| self.stopped)
    }

    pub(super) fn observe(&mut self, bytes: &[u8], offset: u64, elapsed: f64) {
        if self.stopped {
            return;
        }
        match self.packet(bytes, offset, elapsed) {
            Some(false) => (),
            Some(true) => self.stopped = true,
            None => {
                self.candidate = None;
                self.stopped = true;
            }
        }
    }

    fn packet(&mut self, bytes: &[u8], offset: u64, elapsed: f64) -> Option<bool> {
        self.next += PACKET as u64;
        if self.next > (3 * BLOCK) as u64 || self.next != offset + PACKET as u64 {
            return None;
        }
        let p = unpack(bytes)?;
        if p.clock.is_some() && Some(p.id) != self.video {
            return None;
        }
        let slot = match p.id {
            0 => 0,
            id if Some(id) == self.map => 1,
            id if Some(id) == self.video => 2,
            id if Some(id) == self.audio => 3,
            17 | 8191 => return Some(false),
            _ => return None,
        };
        let cc = bytes[3] & 15;
        if p.body.is_empty()
            || self.cc[slot]
                .replace((cc + 1) & 15)
                .is_some_and(|n| n != cc)
        {
            return None;
        }
        if slot == 2 {
            return self.video(&p, offset, elapsed);
        }
        if slot == 3 {
            return Some(false);
        }
        let saved = if slot == 0 {
            &mut self.pat
        } else {
            &mut self.pmt
        };
        if !saved.is_empty() {
            if saved[4..] != bytes[4..] {
                return None;
            }
        } else if slot == 0 {
            let t = table(&p, 0)?;
            if t.len() != 12 || t[8..10] == [0, 0] {
                return None;
            }
            self.programme = u16::from_be_bytes([t[8], t[9]]);
            let map = pid(&t[10..]);
            self.map = Some((32..8191).contains(&map).then_some(map)?);
        } else {
            let t = table(&p, 2)?;
            if t[3..5] != self.programme.to_be_bytes() {
                return None;
            }
            let (video, audio) = tracks(t, p.id, 0x1b)?;
            self.video = Some(video);
            self.audio = Some(audio);
        }
        saved.clear();
        saved.extend_from_slice(bytes);
        Some(false)
    }

    fn video(&mut self, p: &Packet<'_>, offset: u64, elapsed: f64) -> Option<bool> {
        let mut data = p.body;
        if p.start {
            let (time, payload) = pts(data)?;
            let decode = if data[7] & 64 != 0 {
                timestamp(&data[14..])
            } else {
                time
            };
            if self.pictures == 0 {
                let clock = p.clock?;
                if p.flags & 64 == 0
                    || time.wrapping_sub(clock) & MASK > 90_000
                    || decode.wrapping_sub(clock) & MASK > 90_000
                {
                    return None;
                }
                self.origin = Some((time, decode, clock));
            }
            let (first, dts, clock) = self.origin?;
            let delta = self.pictures * STEP;
            if (decode.wrapping_sub(dts) & MASK) != delta
                || time.wrapping_sub(decode) & MASK > 6 * STEP
                || p.clock
                    .is_some_and(|t| t.wrapping_sub(clock) & MASK != delta)
            {
                return None;
            }
            // Confirm the entire IDR PES, including its continuation packets.
            if self.picture == Picture::Idr {
                return Some(true);
            }
            if delta > 225_000 || self.pictures != 0 && self.picture != Picture::NonIdr {
                return None;
            }
            // B pictures arrive out of display order. Require a complete,
            // non-overlapping set of dates before the new access point.
            let relative = time.wrapping_sub(first) & MASK;
            if !relative.is_multiple_of(STEP) || relative / STEP >= 64 {
                return None;
            }
            let bit = 1u64 << (relative / STEP);
            if self.seen & bit != 0 {
                return None;
            }
            self.candidate = if delta >= 108_000
                && p.flags & 64 != 0
                && p.clock.is_some()
                && relative == delta
                && self.seen == bit - 1
            {
                Some(Cursor {
                    time: elapsed,
                    offset,
                    prefix: [&self.pat[..], &self.pmt].concat(),
                })
            } else {
                None
            };
            self.seen |= bit;
            self.pictures += 1;
            self.picture = Picture::Empty;
            self.window = u32::MAX;
            data = payload;
        } else if self.pictures == 0 || p.clock.is_some() {
            return None;
        }
        // Annex B start codes may span several TS packets. Check every
        // video PES, including unmarked ones, so no earlier IDR is bypassed.
        use Picture::*;
        for &x in data {
            self.window = (self.window << 8) | u32::from(x);
            if self.window >> 8 != 1 {
                continue;
            }
            if x & 128 != 0 {
                return None;
            }
            self.picture = match (&self.picture, x & 31) {
                (_, 6 | 9 | 12) => continue,
                (Empty | NonIdr, 1) => NonIdr,
                (Empty, 7) if self.candidate.is_some() && x & 96 != 0 => Sps,
                (Sps, 8) if x & 96 != 0 => Pps,
                (Pps | Idr, 5) if x & 96 != 0 => Idr,
                _ => return None,
            };
        }
        Some(false)
    }
}
