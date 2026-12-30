//! Byte reserve for MPEG-TS live TV. Keep a small hot tail in memory. Move
//! complete older blocks into an unlinked, capacity-limited temporary file.
//! Index only complete PAT/PMT pairs and flagged video random access points.
use crate::live::Range;
use std::{collections::VecDeque, fs::File, os::unix::fs::FileExt};

mod avc;

/// A live server can deliver more than 20 seconds in a single burst.
/// The network idle deadline must outlast the buffered interval. The
/// player's startup and frozen-picture watchdogs keep their own budgets.
pub fn network_idle_secs(stall: u32) -> u32 {
    (stall.clamp(5, 90) + 30).min(90)
}

/// Wait for media, not a fixed wall-clock delay. The request starts
/// before the decoder, and the same reserve backs subsequent seeks.
pub fn wait_for_live_head(buffer_ms: u64, elapsed_ms: u64, cache_ms: u64, segmented: bool) -> bool {
    let target = cache_ms.min(3000);
    let goal = if segmented { target * 3 } else { target };
    elapsed_ms < target && buffer_ms < goal
}

/// An independently clocked segment is commonly 9–11 s. Do not start
/// the decoder on its first few pictures if the DVR can hold two bursts.
/// Only extend the ordinary probe once a progressing, marked 50p stream
/// has been identified. No extra delay for other streams or a disabled cache.
pub fn wait_for_segment(buffer_ms: u64, elapsed_ms: u64, cache_ms: u64) -> bool {
    let target = cache_ms.min(3000);
    buffer_ms > 0 && buffer_ms < 5 * target && elapsed_ms < 4 * target
}

const PACKET: usize = 188;
const BLOCK: usize = 1 << 20;
const HOT: usize = 8 * BLOCK;
// A malicious or very long low-bitrate channel can deliver thousands of
// programme tables before the byte ring wraps. Bound the seek index too.
const INDEX_LIMIT: usize = 6 * BLOCK;
#[derive(Clone)]
pub struct Cursor {
    pub time: f64,
    offset: u64,
    prefix: Vec<u8>,
}
impl Cursor {
    pub fn first() -> Self {
        Self {
            time: 0.,
            offset: 0,
            prefix: Vec::new(),
        }
    }
}

#[derive(Default)]
struct Index {
    trace: Option<DateTrace>,
    pat: Vec<u8>,
    pmt: Vec<u8>,
    fragments: Vec<u8>,
    packets: Vec<u8>,
    counter: u8,
    table: Option<u16>,
    video: Option<u16>,
    avc: bool,
    hevc: bool,
    clock: Option<u16>,
    last_clock: Option<u64>,
    elapsed: f64,
    points: VecDeque<Cursor>,
    index_size: usize,
    opening: avc::Opening,
}
fn pid(bytes: &[u8]) -> u16 {
    u16::from_be_bytes([bytes[0] & 31, bytes[1]])
}
impl Index {
    // Scan packets starting before 'limit'. The remaining bytes may finish
    // a split packet and supply the sync byte of its successor.
    fn scan(&mut self, data: &[u8], limit: usize, offset: u64) -> usize {
        let mut i = 0;
        while i < limit && i + PACKET <= data.len() {
            let bytes = &data[i..];
            if bytes[0] == 0x47 && (bytes.len() == PACKET || bytes[PACKET] == 0x47) {
                let at = offset + i as u64;
                let packet = &bytes[..PACKET];
                self.packet(packet, at);
                self.opening.observe(packet, at, self.elapsed);
                i += PACKET;
            } else {
                i += 1;
            }
        }
        i
    }

    fn reset_points(&mut self) {
        // An entry verified before a programme/PCR change is stale.
        if self.opening.entry().is_some() {
            self.opening = avc::Opening::default();
        }
        self.points.clear();
        self.index_size = 0;
        self.last_clock = None;
    }
    fn discard(&mut self) {
        if let Some(point) = self.points.pop_front() {
            self.index_size -= point.prefix.capacity() + std::mem::size_of::<Cursor>();
        }
    }
    fn psi(&mut self, packet: &[u8], id: u16, body: &[u8]) {
        let starts = packet[1] & 0x40 != 0;
        let section = if starts {
            let Some(first) = body.first().and_then(|n| body.get(1 + *n as usize..)) else {
                return;
            };
            first
        } else {
            body
        };
        let section = if id == 0 {
            if !starts {
                return;
            }
            section
        } else {
            let counter = packet[3] & 15;
            if starts || counter != (self.counter + 1) & 15 || self.packets.len() >= 32 * PACKET {
                self.fragments.clear();
                self.packets.clear();
            }
            if !starts && self.fragments.is_empty() {
                return;
            }
            self.counter = counter;
            self.fragments.extend_from_slice(section);
            self.packets.extend_from_slice(packet);
            &self.fragments[..]
        };
        if section.len() < 12 {
            return;
        }
        let total = 3 + usize::from(u16::from_be_bytes([section[1] & 15, section[2]]));
        if total > section.len() || total < 12 || section[5] & 1 == 0 {
            return;
        }
        let end = total - 4;
        if id == 0 && section[0] == 0 {
            let Some(entry) = section[8..end]
                .chunks_exact(4)
                .find(|e| e[0] != 0 || e[1] != 0)
            else {
                return;
            };
            let pmt = Some(pid(&entry[2..]));
            if self.table != pmt {
                self.reset_points();
                self.pmt.clear();
                self.fragments.clear();
                self.packets.clear();
                self.video = None;
                self.avc = false;
                self.hevc = false;
                self.clock = None;
                self.table = pmt;
            }
            self.pat.clear();
            self.pat.extend_from_slice(packet);
        } else if Some(id) == self.table && section[0] == 2 && end >= 12 {
            let clock = Some(pid(&section[8..]));
            let mut cursor = 12 + usize::from(u16::from_be_bytes([section[10] & 15, section[11]]));
            let mut video = None;
            self.avc = false;
            self.hevc = false;
            while cursor + 5 <= end {
                let stream = &section[cursor..];
                if matches!(stream[0], 1 | 2 | 0x10 | 0x1b | 0x24 | 0x33 | 0x42 | 0xea) {
                    video = Some(pid(&stream[1..]));
                    self.avc = stream[0] == 0x1b;
                    self.hevc = stream[0] == 0x24;
                    break;
                }
                cursor += 5 + usize::from(u16::from_be_bytes([stream[3] & 15, stream[4]]));
            }
            if self.video != video || self.clock != clock {
                self.reset_points();
                self.video = video;
                self.clock = clock;
            }
            self.pmt.clear();
            self.pmt.extend_from_slice(&self.packets);
            self.fragments.clear();
            self.packets.clear();
        }
    }
    fn packet(&mut self, bytes: &[u8], offset: u64) {
        if bytes[0] != 0x47 || bytes[1] & 0x80 != 0 {
            return;
        }
        let id = pid(&bytes[1..]);
        let adaptation = bytes[3] & 0x20 != 0;
        let length = if adaptation { bytes[4] as usize + 1 } else { 0 };
        if length > 184 {
            return;
        }
        let flags = if length >= 2 { bytes[5] } else { 0 };
        if Some(id) == self.clock && flags & 0x80 != 0 {
            self.reset_points();
        }
        if Some(id) == self.clock && flags & 0x10 != 0 && length >= 8 {
            let ticks = u64::from(u32::from_be_bytes(bytes[6..10].try_into().unwrap())) * 2
                + u64::from(bytes[10] >> 7);
            if let Some(last) = self.last_clock {
                let wrap = 1u64 << 33;
                let delta = (ticks + wrap - last) % wrap;
                if delta < 900_000 {
                    self.elapsed += delta as f64 / 90000.;
                } else if delta < wrap - 9000 {
                    self.reset_points();
                } else {
                    // Duplicate or out-of-order PCR within 100 ms. Do not
                    // inflate the next interval by resetting its starting PCR.
                    return;
                }
            }
            self.last_clock = Some(ticks);
        }
        if bytes[3] & 0x10 == 0 {
            return;
        }
        if let Some(trace) = &mut self.trace {
            if bytes[1] & 0x40 != 0 && self.hevc {
                trace.observe(
                    &bytes[4 + length..],
                    Some(id) == self.video,
                    self.last_clock,
                    flags,
                );
            }
        }
        if id == 0 || Some(id) == self.table {
            self.psi(bytes, id, &bytes[4 + length..]);
        }
        if Some(id) == self.video
            && bytes[1] & 0x40 != 0
            && flags & 0x40 != 0
            && self.last_clock.is_some()
            && !self.pat.is_empty()
            && !self.pmt.is_empty()
            && self
                .points
                .back()
                .is_none_or(|p| self.elapsed - p.time >= 0.25)
        {
            let mut prefix = Vec::with_capacity(self.pat.len() + self.pmt.len());
            prefix.extend_from_slice(&self.pat);
            prefix.extend_from_slice(&self.pmt);
            self.index_size += prefix.capacity() + std::mem::size_of::<Cursor>();
            self.points.push_back(Cursor {
                time: self.elapsed,
                offset,
                prefix,
            });
            while self.index_size > INDEX_LIMIT {
                self.discard();
            }
        }
    }
}

// Aggregate intervals only. Neither provider metadata nor source dates
// are written to the development trace.
#[derive(Default)]
struct DateTrace {
    frames: u64,
    audio: u64,
    logs: u64,
    dts: Option<u64>,
    pts: Option<u64>,
}
impl DateTrace {
    fn observe(&mut self, data: &[u8], video: bool, clock: Option<u64>, flags: u8) {
        if self.logs >= 80 || data.len() < 14 || data[..3] != [0, 0, 1] || data[7] & 128 == 0 {
            return;
        }
        const MASK: u64 = (1 << 33) - 1;
        let pts = crate::pcr::timestamp(&data[9..]);
        if video {
            let dts = if data[7] & 64 != 0 && data.len() >= 19 {
                crate::pcr::timestamp(&data[14..])
            } else {
                pts
            };
            let delta = dts.wrapping_sub(self.dts.replace(dts).unwrap_or(dts)) & MASK;
            if self.frames < 4 || self.frames.is_multiple_of(250) || delta != 1800 {
                eprintln!(
                    "DP PROBE frame={} step={} lead={} offset={} flags={}",
                    self.frames,
                    delta,
                    clock.map(|v| dts.wrapping_sub(v) & MASK).unwrap_or(0),
                    pts.wrapping_sub(dts) & MASK,
                    flags
                );
                self.logs += 1;
            }
            self.frames += 1;
        } else if data[3] & 224 == 192 {
            let delta = pts.wrapping_sub(self.pts.replace(pts).unwrap_or(pts)) & MASK;
            if self.audio < 4 || !(14000..=46000).contains(&delta) {
                let body = data.get(9 + data[8] as usize..).unwrap_or_default();
                let rate = if body.len() >= 7 && body[0] == 255 && body[1] & 240 == 240 {
                    (body[2] >> 2) & 15
                } else {
                    255
                };
                eprintln!(
                    "DP PROBE pes={} step={} adts={} flags={}",
                    self.audio, delta, rate, flags
                );
                self.logs += 1;
            }
            self.audio += 1;
        }
    }
}

pub struct Reserve {
    index: Index,
    tail: VecDeque<u8>,
    remainder: Vec<u8>,
    start: u64,
    floor: u64,
    file: Option<File>,
    capacity: u64,
    hot_limit: usize,
    unlimited: bool,
    pub done: bool,
}
impl Reserve {
    pub fn hevc_cuts(&self) -> Option<crate::pcr::Cuts> {
        crate::pcr::Cuts::new(&self.index.pat, &self.index.pmt)
    }

    pub fn trace_dates(&mut self) {
        self.index.trace = Some(DateTrace::default());
    }

    pub fn hevc(&self) -> bool {
        self.index.hevc
    }

    pub fn avc(&self) -> bool {
        self.index.avc
    }

    /// Can an incomplete cold start still yield an AVC entry?
    pub fn checking_avc_entry(&self) -> bool {
        !self.done && self.floor == 0 && !self.hevc() && self.index.opening.checking()
    }

    /// A separate cold-start cursor. Never substitute a nearby DVR point.
    pub fn avc_entry(&self) -> Option<Cursor> {
        self.index
            .opening
            .entry()
            .filter(|c| self.avc() && self.floor == 0 && c.time <= self.index.elapsed)
            .cloned()
    }

    pub fn new(file: Option<File>, capacity_mib: u64, unlimited: bool) -> Self {
        Self {
            index: Index::default(),
            tail: VecDeque::new(),
            remainder: Vec::new(),
            start: 0,
            floor: 0,
            file,
            capacity: capacity_mib.clamp(1, 4096) * BLOCK as u64,
            hot_limit: HOT,
            unlimited,
            done: false,
        }
    }
    /// Accumulated programme time at the head of the original stream.
    /// No seeking or conversion from bitrate. PCR resets add no duration.
    pub fn opening_ms(&self) -> u64 {
        (self.index.elapsed * 1000.) as u64
    }

    /// Leave space for the pending read. If spilling to disk is unavailable
    /// start playing before the head falls out of the hot ring.
    pub fn room_for_opening(&self) -> bool {
        let disk = if self.file.is_some() {
            self.capacity
        } else {
            0
        };
        self.floor == 0
            && self.received().saturating_add(BLOCK as u64) < disk + self.hot_limit as u64
    }

    pub fn received(&self) -> u64 {
        self.start + (self.tail.len() + self.remainder.len()) as u64
    }

    pub fn extent(&self) -> Option<Range> {
        Some(Range {
            start: self.index.points.front()?.time,
            end: self.index.elapsed,
        })
    }
    pub fn cursor(&self, seconds: f64) -> Option<Cursor> {
        self.index
            .points
            .iter()
            .rev()
            .find(|p| p.time <= seconds)
            .or_else(|| self.index.points.front())
            .cloned()
    }
    pub fn append(&mut self, incoming: &[u8]) {
        let offset = self.start + self.tail.len() as u64;
        let held = self.remainder.len();
        let mut used = 0;
        if held != 0 {
            // Even after byte-wise resync, a packet starting in the last
            // held byte needs at most 187 new bytes plus one sync byte.
            self.remainder
                .extend_from_slice(&incoming[..incoming.len().min(PACKET)]);
            used = self.index.scan(&self.remainder, held, offset);
        }
        if used < held {
            // All new bytes are already in the incomplete suffix.
            self.tail.extend(&self.remainder[..used]);
            self.remainder.drain(..used);
        } else {
            let start = used - held;
            let direct = &incoming[start..];
            let end = start + self.index.scan(direct, direct.len(), offset + used as u64);
            self.tail.extend(&self.remainder[..held]);
            self.tail.extend(&incoming[..end]);
            self.remainder.clear();
            self.remainder.extend_from_slice(&incoming[end..]);
        }
        while self.tail.len() >= self.hot_limit + BLOCK {
            // Evict directly from the ring while the reader is locked out.
            // Both the file and the write position are block aligned.
            if let Some(file) = &self.file {
                let (front, back) = self.tail.as_slices();
                let n = front.len().min(BLOCK);
                let at = self.start % self.capacity;
                let result = file
                    .write_all_at(&front[..n], at)
                    .and_then(|_| file.write_all_at(&back[..BLOCK - n], at + n as u64));
                if result.is_err() {
                    self.file = None;
                }
            }
            self.tail.drain(..BLOCK);
            self.start += BLOCK as u64;
            self.floor = self.floor.max(if self.file.is_some() {
                self.start.saturating_sub(self.capacity)
            } else {
                self.start
            });
        }
        while self.index.points.front().is_some_and(|p| {
            p.offset < self.floor || !self.unlimited && p.time + 900. < self.index.elapsed
        }) {
            self.index.discard();
        }
        if !self.unlimited && self.index.elapsed > 900. {
            if let Some(first) = self.index.points.front() {
                self.floor = self.floor.max(first.offset);
            }
        }
    }
    /// Snapshot from byte zero for the cold reader only. Unlike a DVR seek,
    /// an expired prefix must not advance to the next random access point.
    /// A short read can also mean the head straddles the file and hot tail.
    pub fn copy_opening(&self, output: &mut [u8]) -> std::io::Result<usize> {
        if self.floor != 0 {
            return Ok(0);
        }
        let mut cursor = Cursor::first();
        let mut copied = 0;
        while copied < output.len() {
            let count = self.read(&mut cursor, &mut output[copied..])?;
            if count == 0 {
                break;
            }
            copied += count;
        }
        Ok(copied)
    }

    pub fn read(&self, cursor: &mut Cursor, output: &mut [u8]) -> std::io::Result<usize> {
        if cursor.offset < self.floor {
            *cursor = self
                .index
                .points
                .front()
                .cloned()
                .ok_or_else(|| std::io::Error::other("Réserve expirée."))?;
        }
        if !cursor.prefix.is_empty() {
            let n = output.len().min(cursor.prefix.len());
            output[..n].copy_from_slice(&cursor.prefix[..n]);
            cursor.prefix.drain(..n);
            return Ok(n);
        }
        let count = if cursor.offset < self.start {
            let at = cursor.offset % self.capacity;
            let n = output
                .len()
                .min((self.start - cursor.offset) as usize)
                .min((self.capacity - at) as usize);
            let f = self
                .file
                .as_ref()
                .ok_or_else(|| std::io::Error::other("Réserve purgée."))?;
            f.read_at(&mut output[..n], at)?
        } else {
            let offset = (cursor.offset - self.start) as usize;
            if offset >= self.tail.len() {
                return Ok(0);
            }
            let n = output.len().min(self.tail.len() - offset);
            let (left, right) = self.tail.as_slices();
            let a = left.len().saturating_sub(offset).min(n);
            if a > 0 {
                output[..a].copy_from_slice(&left[offset..offset + a]);
            }
            let b = offset.saturating_sub(left.len());
            if n > a {
                output[a..n].copy_from_slice(&right[b..b + n - a]);
            }
            n
        };
        cursor.offset += count as u64;
        Ok(count)
    }
}
#[cfg(test)]
#[path = "../tests/unit/transport.rs"]
mod tests;
