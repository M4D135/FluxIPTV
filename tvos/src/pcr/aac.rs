//! Narrow hint for the 50p transport. ADTS alone cannot distinguish
//! AAC-LC at 24 kHz from a 24 kHz core with implicit SBR.
use super::*;

impl PcrBias {
    /// A marked segment may trickle in before the first full video and
    /// audio PES arrive. Use a single absolute deadline from byte zero.
    pub fn live_probe_budget(prefix: &[u8]) -> std::time::Duration {
        if prefix.get(..188).is_some_and(epochs::opening) {
            std::time::Duration::from_millis(640)
        } else {
            Self::probe_budget(prefix.len())
        }
    }

    /// A different video cadence or lead does not rule out the same
    /// audio profile. Require matching single-program tables and the
    /// complete independent AAC proof, without creating a clock filter.
    pub fn hevc_audio(prefix: &[u8]) -> Option<bool> {
        let mut pat = None;
        for ts in prefix.chunks_exact(188) {
            let p = parse(ts, true)?;
            if p.id == 0 {
                let t = table(&p, 0)?;
                valid(t.len() == 12 && word(&t[8..]) != 0 && pat.is_none_or(|old| old == t))?;
                pat = Some(t);
            } else if let Some(programme) = pat {
                if pid(&programme[10..]) == p.id {
                    let pmt = table(&p, 2)?;
                    valid(pmt[3..5] == programme[8..10] && (32..8191).contains(&p.id))?;
                    let (_, audio) = tracks(pmt, p.id, 0x24)?;
                    return check_audio(programme, pmt, audio, true, prefix);
                }
            }
        }
        Some(false)
    }

    /// Keep a short positive or invalid verdict. Only incomplete evidence
    /// warrants a longer, already buffered sample. Do not re-bias the clock.
    pub fn buffered_audio(prefix: &[u8]) -> Option<bool> {
        const SHORT: usize = 188 * 8192;
        let result = Self::hevc_audio(&prefix[..prefix.len().min(SHORT)]);
        if result == Some(false) && prefix.len() > SHORT {
            Self::hevc_audio(&prefix[..prefix.len().min(2 * SHORT)])
        } else {
            result
        }
    }

    /// Missing bytes can be retried. Invalid evidence is always final.
    pub fn needs_more_audio(&self, prefix: &[u8]) -> bool {
        self.epochs.is_some() && probe(self, prefix) == Some(false)
    }

    /// Only the initial, already validated transport snapshot may prime
    /// libavcodec. Never infer an output rate from ADTS alone.
    pub fn he_aac_48k(&self, prefix: &[u8]) -> bool {
        probe(self, prefix) == Some(true)
    }
}

fn probe(profile: &PcrBias, bytes: &[u8]) -> Option<bool> {
    check_audio(
        &profile.pat,
        &profile.pmt,
        profile.audio,
        profile.epochs.is_some(),
        bytes,
    )
}

fn check_audio(
    pat: &[u8],
    pmt: &[u8],
    audio_pid: u16,
    segmented: bool,
    bytes: &[u8],
) -> Option<bool> {
    let mut pts = None;
    let mut expected = None;
    let mut payload = Vec::new();
    let mut length = 0;
    let mut extensions = 0;
    let mut channels = None;
    for ts in bytes.chunks_exact(188) {
        let p = parse(ts, segmented)?;
        if p.id == 0 {
            valid(table(&p, 0)? == pat)?;
        } else if p.id == pid(&pat[10..]) {
            valid(table(&p, 2)? == pmt)?;
        } else if p.id == audio_pid && extensions < 6 {
            let cc = ts[3] & 15;
            valid(expected.is_none_or(|next| cc == next) && !p.body.is_empty())?;
            expected = Some((cc + 1) & 15);
            let audio = if p.start {
                let (time, data) = pes(p.body, true)?;
                valid(p.body[7] == 128 && p.body[8] == 5)?;
                if let Some(start) = pts {
                    valid(length == payload.len())?;
                    let (frames, found) = adts(&payload, &mut channels)?;
                    let ticks = time.wrapping_sub(start) & MASK;
                    valid(ticks.abs_diff(frames * 3840) <= 90)?;
                    extensions += found;
                    if extensions >= 6 {
                        continue;
                    }
                    payload.clear();
                }
                pts = Some(time);
                length = usize::from(word(&p.body[4..])).checked_sub(8)?;
                valid((1..=4096).contains(&length))?;
                data
            } else {
                p.body
            };
            valid(payload.len() + audio.len() <= length)?;
            payload.extend_from_slice(audio);
        }
    }
    Some(extensions >= 6)
}

pub(super) fn adts(bytes: &[u8], channels: &mut Option<u8>) -> Option<(u64, usize)> {
    raw_adts(bytes, channels).filter(|(count, _)| (4..=12).contains(count))
}

pub(super) fn short_adts(bytes: &[u8]) -> bool {
    matches!(raw_adts(bytes, &mut None), Some((1..=12, _)))
}

fn raw_adts(mut bytes: &[u8], channels: &mut Option<u8>) -> Option<(u64, usize)> {
    let mut count = 0;
    let mut extensions = 0;
    while !bytes.is_empty() {
        let h = bytes.get(..7)?;
        // MPEG-4, layer 0, no CRC, LC core, 24 kHz, one raw_data_block.
        valid(h[..2] == [0xff, 0xf1] && h[2] & 0xfd == 0x58 && h[6] & 3 == 0)?;
        let ch = h[3] >> 6;
        valid((1..=2).contains(&ch) && *channels.get_or_insert(ch) == ch)?;
        let len = (usize::from(h[3] & 3) << 11) | usize::from(word(&h[4..]) >> 5);
        let raw = bytes.get(7..len)?;
        valid(!raw.is_empty())?;
        extensions += usize::from(sbr_tail(raw));
        bytes = &bytes[len..];
        count += 1;
    }
    // Padding or another extension can hide the final SBR marker on
    // individual frames. Combine only complete PES with matching timing.
    Some((count, extensions))
}

// Recognize only a final FIL carrying EXT_SBR_DATA or EXT_SBR_DATA_CRC,
// immediately followed by ID_END and zero padding. Validate the FIL length
// against the frame boundary on every frame, including escaped counts.
// A structural hint, not a replacement for the AAC syntax decoder.
fn sbr_tail(raw: &[u8]) -> bool {
    if raw.len() < 5 || raw[raw.len() - 1] == 0 {
        return false;
    }
    let bits = |at: usize, n: usize| {
        (at..at + n).fold(0usize, |v, i| {
            (v << 1) | usize::from(raw[i / 8] >> (7 - i % 8) & 1)
        })
    };
    let end = raw.len() * 8 - raw[raw.len() - 1].trailing_zeros() as usize - 3;
    if bits(end, 3) != 7 {
        return false;
    }
    (1..=269.min((end - 15) / 8)).any(|len| {
        let pos = end - len * 8;
        matches!(bits(pos, 4), 13 | 14)
            && if len < 15 {
                bits(pos - 7, 7) == 0x60 + len
            } else {
                bits(pos - 15, 15) == 0x6f00 + len - 14
            }
    })
}
