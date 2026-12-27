//! Input shared by the permanent transport bar and promoted preview videos.
use super::*;
use events::{defer, if_idle};
use wasm_bindgen_futures::JsFuture;
use web_sys::PointerEvent;

const HOLD_MS: i32 = 450;
const REPEAT_MS: i32 = 250;
const FAVORITE_MS: i32 = 650;
const FLASH_MS: i32 = 1200;

#[derive(Clone, Copy)]
enum Input {
    Pointer(i32),
    Key,
}

#[derive(Clone, Copy)]
struct Hold {
    id: &'static str,
    input: Input,
    repeated: bool,
}

#[derive(Default)]
pub struct Transport {
    serial: u32,
    hold: Option<Hold>,
    suppress: Option<&'static str>,
    click: u32,
    feedback: u32,
    pub pending: Option<Seek>,
}

/// Keep a bounded logical position while the decoder switches pictures.
/// A second press must advance from the requested position, even when the
/// browser is temporarily reporting the old one.
#[derive(Clone, Copy)]
pub struct Seek {
    pub time: f64,
    pub range: broadcast::Span,
    pub expires: i64,
}

impl Seek {
    pub fn pending(self, ms: i64, pos: f64, seeking: bool) -> bool {
        ms < self.expires && (seeking || (self.time - pos).abs() > 0.05)
    }
}

fn hold_button(el: &Element) -> Option<&'static str> {
    match el.closest("button").ok()??.id().as_str() {
        "player-fav" => Some("player-fav"),
        "backward" => Some("backward"),
        "forward" => Some("forward"),
        _ => None,
    }
}

fn target(e: &Event) -> Option<Element> {
    e.target()?.dyn_into().ok()
}

fn visible() -> bool {
    shown("play-dialog")
        && !shown("modal")
        && !shown("media-dialog")
        && !shown("detail-dialog")
        && !shown("guide-grid")
        && !shown("clip-dialog")
}

pub fn caption(id: &str, title: &str) {
    let b = element(id);
    if b.title() != title {
        b.set_title(title);
        attr(&b, "aria-label", title);
    }
}

fn full_label() {
    let active = doc().fullscreen_element().is_some();
    caption(
        "fullscreen",
        &tr(if active {
            "Quitter le plein écran"
        } else {
            "Plein écran"
        }),
    );
    pressed("fullscreen", active);
}

fn perform(obj: &JsValue, op: &str, failure: &'static str) {
    let request = player::call(obj, op, &[]);
    spawn_local(async move {
        let ok = match request {
            Ok(reply) => JsFuture::from(js_sys::Promise::resolve(&reply))
                .await
                .is_ok(),
            Err(_) => false,
        };
        if !ok && shown("play-dialog") {
            if_idle(|a| a.flash(&tr(failure)));
        }
    })
}

/// HTML dialogs themselves cannot request fullscreen. Enter it on the
/// document so the player and its modal controls stay together.
pub fn full_screen() {
    if doc().fullscreen_element().is_some() {
        perform(&doc(), "exitFullscreen", "Plein écran indisponible.");
    } else if let Some(root) = doc().document_element() {
        perform(&root, "requestFullscreen", "Plein écran indisponible.");
    }
}

pub fn picture_in_picture() {
    let active = js_sys::Reflect::get(&doc(), &"pictureInPictureElement".into())
        .ok()
        .is_some_and(|v| !v.is_null() && !v.is_undefined());
    if active {
        perform(&doc(), "exitPictureInPicture", "Incrustation indisponible.");
    } else {
        perform(
            &video(),
            "requestPictureInPicture",
            "Incrustation indisponible.",
        );
    }
}

fn repeat(serial: u32, delay: i32) {
    defer(
        move || {
            if_idle(|a| {
                let Some(press) = a
                    .transport
                    .hold
                    .as_mut()
                    .filter(|_| a.transport.serial == serial)
                else {
                    return;
                };
                if !visible() || element(press.id).hidden() || doc().hidden() {
                    a.transport.hold = None;
                    return;
                }
                press.repeated = true;
                let id = press.id;
                a.wake_player();
                if id == "player-fav" {
                    a.quick_favorite();
                } else {
                    a.player_control(id);
                    repeat(serial, REPEAT_MS)
                }
            })
        },
        delay,
    )
}

impl App {
    pub fn wake_player(&mut self) {
        self.controls_at = now();
        toggle_class(&element("play-dialog"), "quiet", false);
    }
    pub fn reset_transport(&mut self) {
        let t = &mut self.transport;
        t.hold = None;
        t.suppress = None;
        t.click = t.click.wrapping_add(1);
        t.pending = None;
        self.cancel_scrub();
        show("play-feedback", false);
        if let Some(note) = doc().get_element_by_id("quick-favorite-status") {
            note.remove()
        }
    }
    fn flash(&mut self, msg: &str) {
        self.transport.feedback = self.transport.feedback.wrapping_add(1);
        let token = self.transport.feedback;
        text("play-feedback", msg);
        show("play-feedback", true);
        defer(
            move || {
                if_idle(|a| {
                    if token == a.transport.feedback {
                        show("play-feedback", false)
                    }
                })
            },
            FLASH_MS,
        );
    }
    pub fn sound_feedback(&mut self) {
        let v = video();
        let msg = if v.muted() {
            tr("Muet")
        } else {
            format!("{} · {:.0} %", tr("Volume"), 100. * v.volume())
        };
        self.flash(&msg);
    }
    pub fn adjust_volume(&mut self, step: i16) {
        let v = video();
        let volume = ((v.volume() * 100.).round() as i16 + step).clamp(0, 100);
        v.set_muted(false);
        set("volume", &volume.to_string());
        self.media_change("volume");
        self.sound_feedback();
    }
    fn start_hold(&mut self, id: &'static str, input: Input) {
        self.wake_player();
        let t = &mut self.transport;
        t.serial = t.serial.wrapping_add(1);
        t.suppress = None;
        t.hold = Some(Hold {
            id,
            input,
            repeated: false,
        });
        repeat(
            t.serial,
            if id == "player-fav" {
                FAVORITE_MS
            } else {
                HOLD_MS
            },
        )
    }
    pub fn held_click(&mut self, id: &str) -> bool {
        self.transport.suppress.take() == Some(id)
    }
    pub fn transport_key(&mut self, event: &KeyboardEvent) -> bool {
        if !visible() || !self.capturing.is_empty() || event.alt_key() || event.is_composing() {
            return false;
        }
        let key = event.key();
        let Some(active) = doc().active_element() else {
            return false;
        };
        if active
            .closest("#episode-panel,#next-episode,input,select,textarea")
            .ok()
            .flatten()
            .is_some()
        {
            return false;
        }
        let control = event.ctrl_key() || event.meta_key();
        if key == "F11" || control && event.shift_key() && key.eq_ignore_ascii_case("f") {
            if !event.repeat() {
                full_screen();
            }
            return true;
        }
        if control {
            return false;
        }
        let remote = device::tv() || self.pref().remote;
        let select = matches!(
            key.as_str(),
            "Enter" | "NumpadEnter" | "Select" | "Accept" | " " | "Spacebar"
        );
        let quiet = element("play-dialog").class_list().contains("quiet");
        self.wake_player();
        if remote && quiet && (select || key.starts_with("Arrow")) {
            let _ = element("pause").focus();
            return true;
        }
        if key == "Escape" && doc().fullscreen_element().is_some() {
            if !event.repeat() {
                full_screen();
            }
            return true;
        }
        if remote::token(&key, event.key_code())
            .is_some_and(|k| remote::custom(&self.pref(), &k).is_some())
        {
            return false;
        }
        if select {
            if let Some(id) = hold_button(&active) {
                if !event.repeat() {
                    self.start_hold(id, Input::Key)
                }
                return true;
            }
        }
        match key.as_str() {
            "+" | "=" => self.adjust_volume(10),
            "-" => self.adjust_volume(-10),
            "o" | "O" => {
                if !event.repeat() {
                    self.click("player-options")
                }
            }
            "L" => {
                if !event.repeat() {
                    popup("media-dialog");
                    let _ = element("audio").focus();
                }
            }
            "M" | "m" => {
                if !event.repeat() {
                    self.media_action("mute");
                }
            }
            "F" | "f" => {
                if !event.repeat() {
                    full_screen();
                }
            }
            " " | "MediaPlayPause" | "k" | "K" => {
                if !event.repeat() {
                    self.pause()
                }
            }
            "PageDown" | "PageUp" | "MediaTrackNext" | "MediaTrackPrevious" if event.repeat() => {}
            _ => return false,
        }
        true
    }
}

pub fn install() {
    let dialog = element("play-dialog");
    attr(
        &element("fullscreen"),
        "aria-keyshortcuts",
        "F F11 Control+Shift+F",
    );
    listen(&doc(), "fullscreenchange", |_| full_label());
    listen(&dialog, "pointerdown", |e| {
        let Some(p) = e
            .dyn_ref::<PointerEvent>()
            .filter(|p| p.is_primary() && p.button() == 0)
        else {
            return;
        };
        let Some(id) = target(&e).and_then(|el| hold_button(&el)) else {
            return;
        };
        if id != "player-fav" {
            let _ = element(id).set_pointer_capture(p.pointer_id());
        }
        if_idle(|a| a.start_hold(id, Input::Pointer(p.pointer_id())));
    });
    listen(&element("player-fav"), "pointerleave", |_| {
        if_idle(|a| {
            if a.transport.hold.is_some_and(|h| {
                h.id == "player-fav" && matches!(h.input, Input::Pointer(_)) && !h.repeated
            }) {
                a.transport.hold = None;
            }
        });
    });
    listen(&element("player-fav"), "contextmenu", |e| {
        e.prevent_default()
    });
    for name in ["pointerup", "pointercancel", "lostpointercapture"] {
        listen(&dialog, name, move |e| {
            let Some(p) = e.dyn_ref::<PointerEvent>() else {
                return;
            };
            if_idle(|a| {
                let t = &mut a.transport;
                let Some(hold) = t
                    .hold
                    .filter(|h| matches!(h.input,Input::Pointer(n) if n==p.pointer_id()))
                else {
                    return;
                };
                t.hold = None;
                if name == "pointerup" && hold.repeated {
                    t.suppress = Some(hold.id);
                    let serial = t.serial;
                    defer(
                        move || {
                            if_idle(|a| {
                                if a.transport.serial == serial {
                                    a.transport.suppress = None
                                }
                            })
                        },
                        0,
                    );
                }
            })
        })
    }
    listen(&doc(), "keyup", |e| {
        let key = e.unchecked_into::<KeyboardEvent>();
        if matches!(
            key.key().as_str(),
            "Enter" | "NumpadEnter" | "Select" | "Accept" | " " | "Spacebar"
        ) {
            if_idle(|a| {
                if let Some(h) = a.transport.hold.filter(|v| matches!(v.input, Input::Key)) {
                    a.transport.hold = None;
                    key.prevent_default();
                    if !h.repeated && visible() {
                        a.click(h.id);
                    }
                }
            })
        }
    });
    listen(&dialog, "focusout", |e| {
        if let Some(id) = target(&e).and_then(|el| hold_button(&el)) {
            if_idle(|a| {
                if a.transport.hold.is_some_and(|h| h.id == id) {
                    a.transport.hold = None
                }
            })
        }
    });
    listen(&dialog, "focusin", |_| if_idle(App::wake_player));
    listen(&window(), "blur", |_| if_idle(App::reset_transport));
    for event in ["pointercancel", "blur"] {
        listen(&element("scrub"), event, |_| if_idle(App::cancel_scrub));
    }
    // A promoted preview replaces the video node. Handle events on the dialog.
    listen(&dialog, "click", |e| {
        if target(&e).is_none_or(|el| el.id() != "player") {
            return;
        }
        let detail = e.dyn_ref::<web_sys::MouseEvent>().map_or(0, |m| m.detail());
        if_idle(|a| {
            a.wake_player();
            if !element("episode-panel").hidden() {
                show("episode-panel", false);
                return;
            }
            a.transport.click = a.transport.click.wrapping_add(1);
            let token = a.transport.click;
            if detail == 2 {
                full_screen();
            } else if detail <= 1 {
                defer(
                    move || {
                        if_idle(|a| {
                            if a.transport.click == token && visible() {
                                a.pause()
                            }
                        })
                    },
                    280,
                );
            }
        })
    });
    for event in ["enterpictureinpicture", "leavepictureinpicture"] {
        let f = Closure::<dyn Fn(Event)>::new(move |e: Event| {
            if target(&e).is_some_and(|v| v.id() == "player") {
                let active = event == "enterpictureinpicture";
                text(
                    "pip",
                    if active {
                        "Quitter l’incrustation"
                    } else {
                        "Incrustation"
                    },
                );
                pressed("pip", active)
            }
        });
        dialog
            .add_event_listener_with_callback_and_bool(event, f.as_ref().unchecked_ref(), true)
            .unwrap();
        f.forget();
    }
}

#[test]
fn pending_seek_has_a_deadline_and_settles_on_picture() {
    let attempt = Seek {
        time: 45.,
        range: (0., 120.),
        expires: 5_000,
    };
    assert!(attempt.pending(0, 15., true));
    assert!(attempt.pending(1_000, 45., true));
    assert!(!attempt.pending(1_000, 45., false));
    assert!(!attempt.pending(5_000, 15., true));
}
