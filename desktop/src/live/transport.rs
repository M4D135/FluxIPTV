//! Programme tables, clock and random access index for 188-byte MPEG-TS.
//! Packets, including audio and subtitles, stay in the original order.
use std::{collections::VecDeque, sync::Arc};
pub const N: usize = 188;
pub type Packet = [u8; N];
const WRAP: u64 = 1 << 33;
const MAX_TICKS: u64 = 900_000;
pub fn pid(p: &Packet) -> u16 {
    u16::from_be_bytes([p[1] & 31, p[2]])
}
fn length(p: &[u8]) -> usize {
    usize::from(u16::from_be_bytes([p[0] & 15, p[1]]))
}

// Some remuxers omit random_access_indicator. Accept an explicit intra
// access unit in the first clear video PES packet. A parameter set alone
// cannot establish a seek point. Never scan audio or the PES header.
fn intra(codec: u8, pes: &[u8]) -> bool {
    if pes.len() < 9 || pes[..3] != [0, 0, 1] || !matches!(pes[3], 0xe0..=0xef) {
        return false;
    }
    let Some(es) = pes.get(9 + usize::from(pes[8])..) else {
        return false;
    };
    for (offset, code) in es.windows(4).enumerate() {
        if code[..3] != [0, 0, 1] {
            continue;
        }
        let unit = code[3];
        match codec {
            0x1b if unit & 0x80 == 0 && (1..=5).contains(&(unit & 31)) => return unit & 31 == 5,
            0x24 if unit & 0x80 == 0 && (unit >> 1) < 32 => {
                return (16..=21).contains(&(unit >> 1))
            }
            1 | 2 if unit == 0 => return es.get(offset + 5).is_some_and(|b| b & 0x38 == 8),
            _ => {}
        }
    }
    false
}
#[derive(Default)]
struct Programme {
    pmt: Option<u16>,
    clock: Option<u16>,
    video: Option<u16>,
    codec: u8,
    pat: Vec<u8>,
    section: Vec<u8>,
    packets: Vec<u8>,
    prefix: Arc<[u8]>,
    counter: u8,
}
impl Programme {
    // False if the decoder's previous programme no longer applies.
    fn consume(&mut self, p: &Packet, id: u16, mut data: &[u8], start: bool) -> bool {
        if id != 0 && Some(id) != self.pmt {
            return true;
        }
        if start {
            if id != 0 {
                self.section.clear();
                self.packets.clear();
            }
            let Some(first) = data.first().and_then(|v| data.get(1 + *v as usize..)) else {
                return true;
            };
            data = first;
        }
        if id == 0 {
            if !start || data.len() < 16 || data[0] != 0 {
                return true;
            }
            let len = 3 + length(&data[1..]);
            if len < 16 || len > data.len() {
                return true;
            }
            for program in data[8..len - 4].chunks_exact(4) {
                if program[0..2] == [0, 0] {
                    continue;
                }
                let next = Some(u16::from_be_bytes([program[2] & 31, program[3]]));
                let same = next == self.pmt;
                if !same {
                    *self = Self {
                        pmt: next,
                        ..Self::default()
                    };
                }
                self.pat.clear();
                self.pat.extend(p);
                return same;
            }
            return true;
        }
        let cc = p[3] & 15;
        if !start && (self.section.is_empty() || cc != (self.counter + 1) & 15) {
            self.section.clear();
            self.packets.clear();
            return true;
        }
        self.counter = cc;
        if self.packets.len() >= N * 32 {
            self.section.clear();
            self.packets.clear();
            return true;
        }
        self.section.extend(data);
        self.packets.extend(p);
        if self.section.len() < 3 {
            return true;
        }
        let len = 3 + length(&self.section[1..]);
        if self.section.len() < len {
            return true;
        }
        let t = &self.section;
        if t[0] != 2 || len < 16 {
            self.section.clear();
            return true;
        }
        let clock = Some(u16::from_be_bytes([t[8] & 31, t[9]]));
        let mut i = 12 + length(&t[10..]);
        let mut video = None;
        let mut codec = 0;
        while i + 5 <= len - 4 {
            if matches!(t[i], 1 | 2 | 0x10 | 0x1b | 0x24 | 0x42) {
                codec = t[i];
                video = Some(u16::from_be_bytes([t[i + 1] & 31, t[i + 2]]));
                break;
            }
            i += 5 + length(&t[i + 3..]);
        }
        let same = clock == self.clock && video == self.video && self.codec == codec;
        self.codec = codec;
        self.clock = clock;
        self.video = video;
        self.prefix = Arc::from([self.pat.as_slice(), self.packets.as_slice()].concat());
        self.section.clear();
        self.packets.clear();
        same
    }
}
#[derive(Clone)]
pub struct Start {
    pub ms: u64,
    pub packet: u64,
    pub tables: Arc<[u8]>,
}
pub struct History {
    packets: VecDeque<Packet>,
    capacity: usize,
    retention: u64,
    pub next: u64,
    programme: Programme,
    previous: Option<u64>,
    ticks: u64,
    index: VecDeque<Start>,
}
impl History {
    pub fn new(capacity: usize, retention: u64) -> Self {
        Self {
            packets: VecDeque::new(),
            capacity: capacity.max(8),
            retention,
            next: 0,
            programme: Programme::default(),
            previous: None,
            ticks: 0,
            index: VecDeque::new(),
        }
    }
    pub fn ms(&self) -> u64 {
        self.ticks / 90
    }
    pub fn first(&self) -> u64 {
        self.next - self.packets.len() as u64
    }
    pub fn packet(&self, n: u64) -> Option<&Packet> {
        self.packets.get(n.checked_sub(self.first())? as usize)
    }
    pub fn window(&self) -> Option<(u64, u64)> {
        let first = self.index.front()?.ms;
        (first < self.ms()).then_some((first, self.ms()))
    }
    pub fn start(&self, ms: u64) -> Option<Start> {
        let i = self.index.partition_point(|p| p.ms <= ms);
        self.index.get(i.saturating_sub(1)).cloned()
    }
    fn set_clock(&mut self, time: u64) {
        if let Some(old) = self.previous {
            let delta = (time + WRAP - old) % WRAP;
            if delta < MAX_TICKS {
                self.ticks = self.ticks.saturating_add(delta);
            } else if delta < WRAP - MAX_TICKS {
                self.index.clear();
            } else {
                return;
            }
        }
        self.previous = Some(time);
    }
    pub fn push(&mut self, p: Packet) {
        if p[0] != 0x47 || p[1] & 0x80 != 0 || p[3] & 0x30 == 0 {
            return;
        }
        let id = pid(&p);
        let start = p[1] & 64 != 0;
        let size = if p[3] & 32 != 0 { 1 + p[4] as usize } else { 0 };
        if size > N - 4 {
            return;
        }
        let flags = if size > 1 { p[5] } else { 0 };
        if flags & 128 != 0
            && (Some(id) == self.programme.clock || Some(id) == self.programme.video)
        {
            self.index.clear();
            self.previous = None;
        }
        if Some(id) == self.programme.clock && size >= 8 && flags & 16 != 0 {
            let time =
                (u32::from_be_bytes([p[6], p[7], p[8], p[9]]) as u64) << 1 | u64::from(p[10] >> 7);
            self.set_clock(time);
        }
        if p[3] & 16 != 0 && 4 + size < N {
            if !self.programme.consume(&p, id, &p[4 + size..], start) {
                self.index.clear();
                self.previous = None;
            }
            if start
                && Some(id) == self.programme.video
                && p[3] & 0xc0 == 0
                && (flags & 64 != 0 || intra(self.programme.codec, &p[4 + size..]))
                && self.previous.is_some()
                && self
                    .index
                    .back()
                    .is_none_or(|point| self.ms().saturating_sub(point.ms) >= 250)
            {
                self.index.push_back(Start {
                    ms: self.ms(),
                    packet: self.next,
                    tables: self.programme.prefix.clone(),
                });
            }
        }
        if self.packets.len() == self.capacity {
            self.packets.pop_front();
        }
        self.packets.push_back(p);
        self.next += 1;
        let earliest = self.ms().saturating_sub(self.retention);
        while self
            .index
            .front()
            .is_some_and(|point| point.packet < self.first() || point.ms < earliest)
        {
            self.index.pop_front();
        }
        if earliest > 0 {
            if let Some(point) = self.index.front() {
                self.packets.drain(..(point.packet - self.first()) as usize);
            }
        }
    }
}

// Input boundaries are independent of TS packet boundaries.
#[derive(Default)]
pub struct Splitter {
    tail: Vec<u8>,
    aligned: bool,
}
impl Splitter {
    pub fn append(&mut self, chunk: &[u8], mut sink: impl FnMut(Packet)) {
        self.tail.extend_from_slice(chunk);
        let mut at = 0;
        while at + N <= self.tail.len() {
            let bytes = &self.tail[at..];
            if bytes[0] != 0x47 {
                self.aligned = false;
                at += 1;
                continue;
            }
            if !self.aligned {
                if bytes.len() <= N {
                    break;
                }
                if bytes[N] != 0x47 {
                    at += 1;
                    continue;
                }
                self.aligned = true;
            }
            sink(bytes[..N].try_into().unwrap());
            at += N;
        }
        self.tail.drain(..at);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/transport.rs"]
mod tests;
