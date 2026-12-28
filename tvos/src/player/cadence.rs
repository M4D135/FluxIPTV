//! Prepare the HD display before VLC starts its media clock. All state belongs
//! to one modal. Never hold a second player or persist a service URL.
use super::CFRelease;
use crate::apple::*;
use dock_tv::quality::{display_rate, inspect_cadence, CadenceRead};
use std::time::{Duration, Instant};

#[link(name = "CoreMedia", kind = "framework")]
extern "C" {
    fn CMVideoFormatDescriptionCreate(
        allocator: Obj,
        codec: u32,
        width: i32,
        height: i32,
        extensions: Obj,
        format: *mut Obj,
    ) -> i32;
}

const PARSE: i32 = 1; // VLCMediaParse, without artwork or network metadata fetchers
const SWITCH_LIMIT: Duration = Duration::from_millis(4000);

pub(super) struct Cadence {
    manager: Obj,
    screen_hz: isize,
    media: Obj,
    criteria: Obj,
    since: Instant,
    match_movie: bool,
    matched: bool,
}

impl Cadence {
    pub(super) fn begin(root: Obj, decoder: Obj, url: Obj, match_movie: bool) -> Option<Self> {
        if !inspect_cadence(&rust_string(o!(url, "pathExtension"))) {
            return None;
        }
        let window = o!(o!(root, "view"), "window");
        let manager = o!(window, "avDisplayManager");
        if manager.is_null()
            || (!match_movie && !send!(manager,"isDisplayCriteriaMatchingEnabled";bool))
            || !o!(manager, "preferredDisplayCriteria").is_null()
        {
            return None;
        }
        let parser = o!(class("VLCMediaParser"), "sharedParser");
        let media = o!(decoder, "media");
        if parser.is_null()
            || media.is_null()
            || send!(parser,"queueMedia:options:",Obj=>media,i32=>PARSE;i32) != 0
        {
            return None;
        }
        Some(Self {
            manager: o!(manager, "retain"),
            screen_hz: send!(o!(window,"screen"),"maximumFramesPerSecond";isize),
            media: o!(media, "retain"),
            criteria: NIL,
            since: Instant::now(),
            match_movie,
            matched: false,
        })
    }

    fn finish_read(&mut self, cancel: bool) {
        let media = std::mem::replace(&mut self.media, NIL);
        if cancel && !media.is_null() {
            v!(o!(class("VLCMediaParser"),"sharedParser"),"cancelParsingForMedia:",Obj=>media);
        }
        v!(media, "release");
    }

    // Poll on the regular UI tick. A failed parse, an unknown rate or a slow
    // mode change must never prevent playback via VLC's normal negotiation.
    pub(super) fn waiting(&mut self) -> bool {
        if !self.media.is_null() {
            let status = send!(self.media,"parsedStatus";u32);
            let read = CadenceRead::from_vlc(status, self.since.elapsed());
            if read == CadenceRead::Pending {
                return true;
            }
            if read == CadenceRead::Ready && o!(self.manager, "preferredDisplayCriteria").is_null()
            {
                let track = o!(o!(o!(self.media, "videoTracks"), "firstObject"), "video");
                // VLC can still request an HDMI switch on a 50 Hz display.
                // Keep the existing mode only for the verified single-track
                // AVC movie. Unknown formats follow normal negotiation.
                self.matched = self.match_movie
                    && super::movie_track_50(self.media)
                    && dock_tv::quality::native_movie_50(
                        self.screen_hz,
                        send!(self.manager,"isDisplayModeSwitchInProgress";bool),
                    );
                if !self.matched && send!(self.manager,"isDisplayCriteriaMatchingEnabled";bool) {
                    if let Some(rate) = display_rate(
                        send!(track,"frameRate";u32),
                        send!(track,"frameRateDenominator";u32),
                        self.screen_hz,
                    ) {
                        self.request(rate);
                    }
                }
            }
            self.finish_read(read == CadenceRead::Cancel);
            // The change notification may arrive one run-loop turn later.
            return !self.criteria.is_null();
        }
        !self.criteria.is_null()
            && self.since.elapsed() < SWITCH_LIMIT
            && send!(self.manager,"isDisplayModeSwitchInProgress";bool)
    }

    pub(super) fn matched_movie(&self) -> bool {
        self.matched
            && o!(self.manager, "preferredDisplayCriteria").is_null()
            && !send!(self.manager,"isDisplayModeSwitchInProgress";bool)
    }

    fn request(&mut self, rate: f32) {
        // SDR output descriptor of the Apple TV HD, as in the original player.
        let mut format = NIL;
        if unsafe {
            CMVideoFormatDescriptionCreate(
                NIL,
                u32::from_be_bytes(*b"avc1"),
                1920,
                1080,
                NIL,
                &mut format,
            )
        } != 0
            || format.is_null()
        {
            return;
        }
        let request = o!(o!(class("AVDisplayCriteria"),"alloc"),
            "initWithRefreshRate:formatDescription:",f32=>rate,Obj=>format);
        unsafe { CFRelease(format) };
        if !request.is_null() {
            v!(self.manager,"setPreferredDisplayCriteria:",Obj=>request);
            self.criteria = o!(o!(self.manager, "preferredDisplayCriteria"), "retain");
            v!(request, "release");
            self.since = Instant::now();
        }
    }
}

impl Drop for Cadence {
    fn drop(&mut self) {
        self.finish_read(true);
        // Leave any subsequent owner (including VLC) in charge of its criteria.
        if !self.criteria.is_null() && o!(self.manager, "preferredDisplayCriteria") == self.criteria
        {
            v!(self.manager,"setPreferredDisplayCriteria:",Obj=>NIL);
        }
        v!(self.criteria, "release");
        v!(self.manager, "release");
    }
}
