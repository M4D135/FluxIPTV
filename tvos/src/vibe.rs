//! UIKit sur le fil principal. Le minuteur n'existe que pendant la lecture.
//! Core Image retient la surface vidéo, ou la copie NSData pour le rendu RGBA.
use super::*;
use crate::video_vibe::{self, PictureBuffer};
use std::time::Duration;
use vibe_lib::State;

#[link(name = "CoreImage", kind = "framework")]
extern "C" {
    static kCIFormatRGBA8: i32;
}

pub(super) fn welcome(parent: Obj) {
    let raw = include_bytes!("../../desktop/assets/icon.png");
    let bytes =
        o!(class("NSData"),"dataWithBytes:length:",*const u8=>raw.as_ptr(),usize=>raw.len());
    let icon = image(
        parent,
        rect(19., 38., 41., 41.),
        o!(class("UIImage"),"imageWithData:",Obj=>bytes),
        true,
    );
    // SAFETY: UIKit expose cette requête synchrone sur le fil principal.
    let still = unsafe { UIAccessibilityIsReduceMotionEnabled() };
    if !still {
        pulse(o!(icon, "layer"), "transform.scale", 0.95, 1.055, 1.3);
    }
    for (i, tint) in [0xff8a35, 0xff5564, 0xff128f].into_iter().enumerate() {
        let line = o!(class("CAShapeLayer"), "layer");
        let path = o!(class("UIBezierPath"), "bezierPath");
        let y = 14.;
        v!(path,"moveToPoint:",Point=>Point{x:0.,y});
        for k in 1..=144 {
            let t = k as f64 / 144.;
            let wave = (t * 18.85 + i as f64 * 0.68).sin() * (t * std::f64::consts::PI).sin();
            v!(path,"addLineToPoint:",Point=>Point{x:302.*t,y:y+wave*11.});
        }
        v!(line,"setFrame:",Rect=>rect(945.,45.,302.,28.));
        v!(line,"setPath:",Obj=>o!(path,"CGPath"));
        v!(line,"setStrokeColor:",Obj=>o!(color(tint),"CGColor"));
        v!(line,"setFillColor:",Obj=>NIL);
        v!(line,"setLineWidth:",f64=>1.5);
        v!(line,"setOpacity:",f32=>0.78);
        v!(o!(parent,"layer"),"addSublayer:",Obj=>line);
        if !still {
            pulse(
                line,
                "transform.scale.y",
                0.25,
                1.13,
                0.87 + i as f64 * 0.16,
            );
        }
    }
}
fn pulse(layer: Obj, key: &str, a: f64, b: f64, duration: f64) {
    let anim = o!(class("CABasicAnimation"),"animationWithKeyPath:",Obj=>string(key));
    let value = |x| o!(class("NSNumber"),"numberWithDouble:",f64=>x);
    v!(anim,"setFromValue:",Obj=>value(a));
    v!(anim,"setToValue:",Obj=>value(b));
    v!(anim,"setDuration:",f64=>duration);
    v!(anim,"setAutoreverses:",bool=>true);
    v!(anim,"setRepeatCount:",f32=>f32::MAX);
    v!(layer,"addAnimation:forKey:",Obj=>anim,Obj=>string("vibe"));
}

pub(super) struct Screen {
    id: String,
    engine: vibe_lib::Player,
    frame: PictureBuffer,
    modal: Obj,
    picture: Obj,
    hud: Obj,
    timer: Obj,
    until: Instant,
    update: Instant,
    saved: Instant,
    hold: bool,
    idle: bool,
    ready: bool,
    #[cfg(target_abi = "sim")]
    step: u8,
}

fn app() -> Obj {
    o!(class("UIApplication"), "sharedApplication")
}
// Seule une surface validée par Vibe Lib est empruntée. Le sélecteur
// reçoit un CVPixelBufferRef et Core Image le retient pour le rendu différé.
// En cas de refus, la même image reste disponible pour la conversion RGBA.
fn native_image(picture: &vibe_lib::Picture) -> Obj {
    let Some(buffer) = picture.apple_pixel_buffer() else {
        return NIL;
    };
    let ci = o!(class("CIImage"),"imageWithCVPixelBuffer:",*const std::ffi::c_void=>buffer);
    if ci.is_null() || o!(ci, "pixelBuffer").cast_const() != buffer {
        return NIL;
    }
    ci
}

fn present(frame: &PictureBuffer, view: Obj) -> bool {
    let bytes = bytemuck::cast_slice::<u32, u8>(&frame.pixels);
    let data =
        o!(class("NSData"),"dataWithBytes:length:",*const u8=>bytes.as_ptr(),usize=>bytes.len());
    // SAFETY: constante RGBA8 du framework CoreImage lié. Le tampon RGBA
    // opaque est en mémoire dans l'ordre R, G, B, A sur arm64 little endian.
    let format = unsafe { kCIFormatRGBA8 };
    let size = Point {
        x: frame.width as f64,
        y: frame.height as f64,
    };
    let ci = o!(class("CIImage"),"imageWithBitmapData:bytesPerRow:size:format:colorSpace:",Obj=>data,usize=>frame.width*4,Point=>size,i32=>format,Obj=>NIL);
    present_image(ci, view)
}

fn present_image(ci: Obj, view: Obj) -> bool {
    if ci.is_null() {
        return false;
    }
    let im = o!(class("UIImage"),"imageWithCIImage:",Obj=>ci);
    if im.is_null() {
        return false;
    }
    v!(view,"setImage:",Obj=>im);
    true
}

impl Tv {
    pub(super) fn try_vibe(&mut self, item: &Item, url: &str) -> bool {
        if self.library.engine != 0
            || self.smoke
            || self.player.is_some()
            || self.vibe.is_some()
            || self.replay.is_some()
            || self.desk.trailer.is_some()
            || item.kind != Kind::Movie
            || self.library.data.enhance
            || !o!(self.root, "presentedViewController").is_null()
        {
            return false;
        }
        let source = if url == "demo" {
            let raw: &'static [u8] = include_bytes!("../mire.mp4");
            #[cfg(target_abi = "sim")]
            let raw: &'static [u8] = if arg("--test-vibe-uhd6") {
                include_bytes!("../tests/media/uhd264-6.mkv")
            } else if arg("--test-vibe-uhd8") {
                include_bytes!("../tests/media/uhd265-8.mkv")
            } else if arg("--test-vibe-hevc") {
                include_bytes!("../tests/media/hevc.mp4")
            } else if arg("--test-vibe-avc") {
                include_bytes!("../tests/media/avc.mp4")
            } else {
                raw
            };
            video_vibe::clip(raw)
        } else if let Some(s) = video_vibe::movie(url) {
            s
        } else {
            return false;
        };
        let key = self.playback_key(item, url);
        let (resume, reference) = self
            .cinema
            .timeline
            .as_ref()
            .map_or((self.cinema.resume, None), |t| {
                t.on(&self.library, &key, self.cinema.resume)
            });
        if reference.is_some() {
            return false;
        }
        let settings = vibe_lib::Settings {
            start: (resume * 1000.) as u64,
            delay: self.library.data.delay_ms as i32,
            volume: if cfg!(target_abi = "sim") && arg("--test-vibe") {
                0.
            } else {
                1.
            },
            ..Default::default()
        };
        // Catégorie vidéo avant la négociation du format par AudioQueue.
        let _ = player::prime_audio_at_start();
        let Ok(engine) = vibe_lib::Player::open(source, settings, || {}) else {
            return false;
        };
        self.preview.take();
        let modal = o!(class("DockCinema"), "new");
        let host = o!(modal, "view");
        let bounds = send!(host,"bounds";Rect);
        v!(host,"setBackgroundColor:",Obj=>color(0));
        v!(modal,"setModalPresentationStyle:",isize=>0);
        let picture = image(host, bounds, NIL, true);
        v!(picture,"setAutoresizingMask:",usize=>2|16);
        let area = rect(55., bounds.h - 128., bounds.w - 110., 74.);
        let hud = label(host, area, "Vibe Lib   ·   Ouverture…", 23., 0.46, 0xffffff);
        paint(hud, 0x15121e, 0.88, 16.);
        v!(hud,"setTextAlignment:",isize=>1);
        v!(hud,"setAdjustsFontSizeToFitWidth:",bool=>true);
        v!(hud,"setAutoresizingMask:",usize=>2|8);
        let timer = o!(class("NSTimer"),"scheduledTimerWithTimeInterval:target:selector:userInfo:repeats:",f64=>1./60.,Obj=>self.root,Obj=>sel("vibeTick:\0"),Obj=>NIL,bool=>true);
        let idle = send!(app(),"isIdleTimerDisabled";bool);
        v!(app(),"setIdleTimerDisabled:",bool=>true);
        let now = Instant::now();
        self.vibe = Some(Screen {
            id: key,
            engine,
            frame: Default::default(),
            modal,
            picture,
            hud,
            timer,
            until: now + Duration::from_secs(4),
            update: now,
            saved: now,
            hold: false,
            idle,
            ready: false,
            #[cfg(target_abi = "sim")]
            step: 0,
        });
        v!(self.root,"presentViewController:animated:completion:",Obj=>modal,bool=>false,Obj=>NIL);
        true
    }
    pub(super) fn vibe_press(&mut self, key: isize) {
        let Some(p) = self.vibe.as_mut() else { return };
        let now = Instant::now();
        p.until = now + Duration::from_secs(4);
        p.update = now;
        match key {
            2 | 3 => {
                let at = p.engine.position();
                let end = p.engine.duration().saturating_sub(100);
                if p.engine.seekable() && end > 0 {
                    p.engine.seek(if key == 2 {
                        at.saturating_sub(10_000)
                    } else {
                        at.saturating_add(10_000).min(end)
                    });
                }
            }
            4 | 6 => {
                p.hold = !p.hold;
                p.engine.pause(p.hold);
                v!(app(),"setIdleTimerDisabled:",bool=>p.idle||!p.hold);
            }
            5 => self.finish_vibe(false),
            1 => self.finish_vibe(true),
            _ => {}
        }
    }
    fn save_vibe(&mut self) {
        if let Some(v) = self.vibe.as_mut() {
            v.saved = Instant::now();
            if v.ready && self.library.settings.history && !testing() {
                self.library.record(
                    &v.id,
                    v.engine.position() as f64 / 1000.,
                    v.engine.duration() as f64 / 1000.,
                    now() as u64,
                );
                self.persist();
            }
        }
    }
    pub(super) fn suspend_vibe(&mut self) {
        if let Some(v) = self.vibe.as_mut() {
            v.engine.pause(true);
            v.hold = true;
            v!(app(),"setIdleTimerDisabled:",bool=>v.idle);
            self.save_vibe();
        }
    }
    fn finish_vibe(&mut self, relay: bool) {
        self.save_vibe();
        let Some(v) = self.vibe.take() else { return };
        v!(v.timer, "invalidate");
        v!(app(),"setIdleTimerDisabled:",bool=>v.idle);
        let at = v.engine.position() as f64 / 1000.;
        let stats = v.engine.stats();
        v.engine.stop();
        v!(v.modal,"dismissViewControllerAnimated:completion:",bool=>false,Obj=>NIL);
        v!(v.modal, "release");
        if relay {
            if v.ready {
                self.cinema.resume = at;
                self.cinema.timeline = None;
            }
            self.cinema.resume_paused = v.hold;
            self.cinema.waiting = true;
            self.schedule_resume();
        } else {
            self.note = format!(
                "Vibe Lib   ·   {} images   ·   {} perdues",
                stats.shown, stats.skipped
            );
            self.draw(if self.desk.screen == Panel::Detail {
                50
            } else {
                self.focused_tag
            });
        }
    }
    fn show_vibe(&mut self, timer: Obj) {
        let Some(v) = self.vibe.as_mut().filter(|v| v.timer == timer) else {
            return;
        };
        if self.cinema.timer.tick(now()) {
            return self.finish_vibe(false);
        }
        let state = v.engine.state();
        if state == State::Ended {
            return self.finish_vibe(false);
        }
        let view = v.picture;
        match v
            .frame
            .next_with(&v.engine, |p| present_image(native_image(p), view))
        {
            Err(()) => return self.finish_vibe(true),
            Ok(true) => {
                if !v.frame.pixels.is_empty() && !present(&v.frame, view) {
                    return self.finish_vibe(true);
                }
                v.ready = true;
            }
            Ok(false) => {}
        }
        let clock = Instant::now();
        if !v.ready && v.saved.elapsed() > Duration::from_secs(12) {
            return self.finish_vibe(true);
        }
        if clock >= v.update {
            v.update = clock + Duration::from_millis(200);
            let hidden = v.ready && !v.hold && clock >= v.until;
            v!(v.hud,"setHidden:",bool=>hidden);
            if !hidden {
                let status = if v.hold { "Lecture" } else { "Pause" };
                let text=format!("Vibe Lib   {}   {} / {}      ◀  10 s  ▶      OK   {}      ↓  Autre lecteur      Menu  Retour",v.frame.format(&v.engine),duration(v.engine.position()/1000),duration(v.engine.duration()/1000),status);
                v!(v.hud,"setText:",Obj=>string(&text));
            }
        }
        #[cfg(target_abi = "sim")]
        if arg("--test-vibe") && v.ready {
            if v.step == 0 && v.engine.position() >= 400 {
                assert!(!o!(v.picture, "image").is_null());
                eprintln!(
                    "PASS Vibe Lib image {} × {} position {} blocs {}",
                    v.frame.width,
                    v.frame.height,
                    v.engine.position(),
                    v.engine.stats().blocks
                );
                if arg("--test-vibe-hevc") || arg("--test-vibe-avc") {
                    assert!(v.engine.stats().blocks > 0, "Aucun bloc audio")
                }
                if arg("--test-vibe-uhd6") || arg("--test-vibe-uhd8") {
                    assert_eq!((v.frame.width, v.frame.height), (3840, 2160));
                    assert!(v.engine.stats().blocks > 0);
                    let width = if arg("--test-vibe-uhd6") { 6 } else { 8 };
                    assert_eq!(v.engine.pcm_channels(), width);
                    eprintln!("PASS Vibe Lib UHD {} canaux PCM", width);
                }
                v.step = 1;
                v.engine.pause(true);
            } else if v.step == 1 && state == State::Paused {
                eprintln!("PASS Vibe Lib pause");
                v.step = 2;
                v.engine.seek(1100);
                v.engine.pause(false);
            } else if v.step == 2 && state == State::Playing && v.engine.position() >= 1150 {
                eprintln!("PASS Vibe Lib saut et reprise à {} ms", v.engine.position());
                v.step = 3;
                if arg("--test-vibe-relay") {
                    return self.finish_vibe(true);
                }
            }
        }
        if v.saved.elapsed() >= Duration::from_secs(15) {
            self.save_vibe()
        }
    }
}
pub(super) extern "C" fn tick(_: Obj, _: Obj, timer: Obj) {
    with_tv(|tv| tv.show_vibe(timer));
}
