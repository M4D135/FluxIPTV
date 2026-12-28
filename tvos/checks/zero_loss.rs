//! Offline check of a full-length Apple TV AB trace. No video or account access.
//! An end marker confirms playback only. Treat missing counters as unknown.
use std::{env, fs, process::ExitCode};

fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split_ascii_whitespace()
        .filter_map(|s| s.split_once('='))
        .find(|p| p.0 == key)
        .map(|p| p.1)
}

#[derive(Default)]
struct Check {
    start_vlc: Option<u64>,
    start_tv: Option<u64>,
    lost: u64,
    skipped: u64,
    damaged: u64,
    audio: u64,
    duration: f64,
    end_stage: u64,
    shown: u64,
    frames: u64,
}

impl Check {
    fn read(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let first = lines.next()?;
        if !first.starts_with("AB event=begin ") || field(first, "mode")? != "vlc" {
            return None;
        }
        let seconds = match field(first, "source")? {
            "mire" => 22,
            "vod" => 35,
            _ => return None,
        };
        let mut r = Self::default();
        let mut ended = false;
        let mut opening = false;
        let mut audio_blocks = 0;
        let mut initial_counts = None;
        for line in lines {
            if ended || !line.starts_with("AB event=") {
                return None;
            }
            let n = |key: &str| field(line, key)?.parse::<u64>().ok();
            match field(line, "event")? {
                "begin" => return None,
                "sample" => {
                    let pos: f64 = field(line, "pos")?.parse().ok()?;
                    if !pos.is_finite() {
                        return None;
                    }
                    if field(line, "shown") == Some("-1") && r.shown == 0 && pos <= 0. {
                        continue;
                    }
                    let blocks = n("audio")?;
                    if blocks < audio_blocks {
                        return None;
                    }
                    audio_blocks = blocks;
                    let (shown, lost, audio) = (n("shown")?, n("lost")?, n("lostaudio")?);
                    if shown < r.shown || lost < r.lost || audio < r.audio {
                        return None;
                    }
                    (r.shown, r.lost, r.audio, r.duration) = (shown, lost, audio, pos);
                    opening |= (0.0..1.0).contains(&pos);
                    if (1.0..2.0).contains(&pos) && shown > 0 && opening {
                        r.start_vlc.get_or_insert(lost);
                    }
                }
                "video" if field(line, "skipped").is_some() => {
                    let (stage, frames, skipped, damaged) =
                        (n("stage")?, n("frames")?, n("skipped")?, n("damaged")?);
                    if stage <= r.end_stage
                        || frames < r.frames
                        || skipped < r.skipped
                        || damaged < r.damaged
                    {
                        return None;
                    }
                    if n("layer")? != 1 {
                        return None;
                    }
                    if stage == 2 && frames > 0 {
                        initial_counts = Some((frames, r.shown, audio_blocks));
                        r.start_tv = Some(skipped);
                    }
                    (r.frames, r.skipped, r.damaged, r.end_stage) =
                        (frames, skipped, damaged, stage);
                }
                "end" => ended = n("success")? == 1,
                _ => {}
            }
        }
        r.start_vlc?;
        r.start_tv?;
        let (frames, shown, blocks) = initial_counts?;
        (ended
            && r.duration >= seconds as f64
            && r.end_stage == seconds + 1
            && r.frames > frames
            && r.shown > shown
            && audio_blocks > blocks)
            .then_some(r)
    }
    fn clean(&self) -> bool {
        self.lost == 0 && self.skipped == 0 && self.damaged == 0 && self.audio == 0
    }
}

fn main() -> ExitCode {
    let mut paths = env::args_os().skip(1).peekable();
    if paths.peek().is_none() {
        eprintln!("usage: zero_loss TRACE...");
        return ExitCode::from(2);
    }
    let mut code = 0;
    for (i, p) in paths.enumerate() {
        match fs::read_to_string(p).ok().and_then(|s| Check::read(&s)) {
            None => {
                println!("{} INCOMPLET", i + 1);
                code = 2
            }
            Some(c) => {
                if !c.clean() {
                    code = code.max(1)
                }
                println!(
                    "{} {} VLC_1s={} tvOS_1s={} VLC_fin={} tvOS_fin={} endommagées={} audio={}",
                    i + 1,
                    if c.clean() { "ZÉRO" } else { "PERTE" },
                    c.start_vlc.unwrap(),
                    c.start_tv.unwrap(),
                    c.lost,
                    c.skipped,
                    c.damaged,
                    c.audio
                );
            }
        }
    }
    ExitCode::from(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    const GOOD: &str = "AB event=begin mode=vlc source=mire
AB event=sample pos=0.0 audio=0 shown=0 lost=0 lostaudio=0
AB event=sample pos=1.02 audio=50 shown=50 lost=0 lostaudio=0
AB event=video layer=1 stage=2 frames=49 skipped=0 damaged=0
AB event=sample pos=22.0 audio=1000 shown=1100 lost=0 lostaudio=0
AB event=video layer=1 stage=23 frames=1098 skipped=0 damaged=0
AB event=end success=1";
    #[test]
    fn complete() {
        assert!(Check::read(GOOD).unwrap().clean())
    }
    #[test]
    fn playback_is_not_lossless() {
        for k in ["lost", "skipped", "lostaudio", "damaged"] {
            assert!(
                !Check::read(&GOOD.replace(&format!("{k}=0"), &format!("{k}=1")))
                    .unwrap()
                    .clean()
            );
        }
    }
    #[test]
    fn late_losses_still_fail() {
        let text = GOOD.replace("frames=1098 skipped=0", "frames=1098 skipped=1");
        let check = Check::read(&text).unwrap();
        assert_eq!(check.start_tv, Some(0));
        assert!(!check.clean());
    }
    #[test]
    fn rejects_resets_and_missing_samples() {
        for s in [
            GOOD.replacen("lost=0", "lost=1", 1),
            GOOD.replacen("skipped=0", "skipped=4", 1),
            GOOD.replace("stage=2 ", "stage=1 "),
            GOOD.replace("stage=23", "stage=22"),
            GOOD.replace("pos=22.0", "pos=8"),
            GOOD.replace("audio=1000", "audio=50"),
            GOOD.replace("frames=1098", "frames=49"),
            GOOD.replace("pos=0.0", "pos=1.0"),
            GOOD.replace("layer=1", "layer=0"),
            GOOD.replace("pos=1.02", "pos=2.3"),
            GOOD.replace("success=1", "success=0"),
            GOOD.replace("source=mire", "source=vod"),
        ] {
            assert!(Check::read(&s).is_none());
        }
    }
}
