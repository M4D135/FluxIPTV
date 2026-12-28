//! A single WebKit child view attached to the eframe window. The remote
//! frame is isolated from credentials, storage and native IPC.
use super::*;
use objc2::{class, msg_send, msg_send_id, rc::Retained, runtime::AnyObject};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

#[link(name = "WebKit", kind = "framework")]
extern "C" {}

const ORIGIN: &str = "https://fr.estrasse.flux.mac.rust";
fn player_page(id: &str) -> Option<String> {
    dock_core::discovery::video_id(id).then(|| format!(r#"<!doctype html>
<meta name="referrer" content="strict-origin">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; frame-src https://www.youtube-nocookie.com; style-src 'unsafe-inline'">
<style>body,iframe{{background:black;margin:0;border:0;width:100%;height:100%;position:absolute}}</style>
<iframe sandbox="allow-scripts allow-same-origin allow-presentation" allow="autoplay; encrypted-media; picture-in-picture; fullscreen" src="https://www.youtube-nocookie.com/embed/{id}?playsinline=1&amp;autoplay=1&amp;origin={ORIGIN}"></iframe>"#))
}
pub(super) struct Surface(Retained<AnyObject>);
impl Surface {
    fn present(frame: &eframe::Frame, html: &str) -> Option<Self> {
        let RawWindowHandle::AppKit(raw) = frame.window_handle().ok()?.as_raw() else {
            return None;
        };
        // Called only by eframe on the main AppKit thread. The raw view
        // belongs to this live frame and is never retained by Rust.
        unsafe {
            let parent = raw.ns_view.cast::<AnyObject>().as_ref();
            let config: Retained<AnyObject> = msg_send_id![class!(WKWebViewConfiguration), new];
            let store: Retained<AnyObject> =
                msg_send_id![class!(WKWebsiteDataStore), nonPersistentDataStore];
            let _: () = msg_send![&*config,setWebsiteDataStore:&*store];
            let _: () = msg_send![&*config,setMediaTypesRequiringUserActionForPlayback:0usize];
            let bounds: NSRect = msg_send![parent, bounds];
            let view: Retained<AnyObject> = msg_send_id![msg_send_id![class!(WKWebView),alloc],initWithFrame:bounds,configuration:&*config];
            let base: Retained<AnyObject> =
                msg_send_id![class!(NSURL),URLWithString:&*NSString::from_str(ORIGIN)];
            let _: () = msg_send![parent,addSubview:&*view];
            let _: *mut AnyObject =
                msg_send![&*view,loadHTMLString:&*NSString::from_str(html),baseURL:&*base];
            Some(Self(view))
        }
    }
    fn layout(&self, ctx: &Context) {
        unsafe {
            let parent: *mut AnyObject = msg_send![&*self.0, superview];
            if parent.is_null() {
                return;
            }
            let bounds: NSRect = msg_send![parent, bounds];
            let h = bounds.size.height;
            let w = bounds.size.width;
            let scale = h / f64::from(ctx.screen_rect().height().max(1.));
            // Leave room above and below for AppKit's two coordinate orientations.
            let side = (w - 20.).max(1.).min((h - 120. * scale).max(1.) * 16. / 9.);
            let height = side * 9. / 16.;
            let rect = NSRect::new(
                NSPoint::new((w - side) * 0.5, (h - height) * 0.5),
                NSSize::new(side, height),
            );
            let _: () = msg_send![&*self.0,setFrame:rect];
        }
    }
    fn ready(&self) -> bool {
        unsafe {
            let title: Option<Retained<NSString>> = msg_send_id![&*self.0, title];
            title.is_some_and(|s| s.to_string() == "Dock Player Embedded")
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        // No media or navigation may outlive this sheet or its profile.
        unsafe {
            let _: () = msg_send![&*self.0,pauseAllMediaPlaybackWithCompletionHandler:std::ptr::null::<AnyObject>()];
            let _: () = msg_send![&*self.0, stopLoading];
            let _: () = msg_send![&*self.0, removeFromSuperview];
        }
    }
}

impl Trailer {
    pub fn embedded(
        &mut self,
        ctx: &Context,
        frame: &eframe::Frame,
        verify: bool,
        english: bool,
    ) -> bool {
        if self.surface.is_none() {
            let html = if verify {
                "<!doctype html><title>Dock Player Embedded</title>".into()
            } else if let Some(page) = self.requested.take().and_then(|id| player_page(&id)) {
                page
            } else {
                return false;
            };
            self.session = None;
            self.surface = Surface::present(frame, &html);
            self.opened = Some(Instant::now());
        }
        let Some(surface) = &self.surface else {
            self.message = "Lecteur intégré indisponible.".into();
            if verify {
                std::process::exit(1)
            }
            return false;
        };
        surface.layout(ctx);
        let mut close = ctx.input(|i| i.key_pressed(Key::Escape));
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color::BLACK))
            .show(ctx, |ui| {
                ui.add_space(12.);
                ui.horizontal(|ui| {
                    ui.add_space(18.);
                    close |= ui
                        .button(if english {
                            "‹  Back to cover"
                        } else {
                            "‹  Revoir la jaquette"
                        })
                        .clicked();
                });
            });
        if verify {
            if surface.ready() {
                self.surface = None;
                println!("PASS WebKit · page locale chargée et lecteur retiré");
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else if self
                .opened
                .is_some_and(|at| at.elapsed() > Duration::from_secs(12))
            {
                std::process::exit(1)
            }
            ctx.request_repaint_after(Duration::from_millis(50));
        } else if close {
            self.surface = None;
            ctx.request_repaint();
        }
        true
    }
}

#[test]
fn the_only_remote_resource_is_a_validated_embedded_player() {
    assert!(player_page("../bad?id=a").is_none());
    let html = player_page("abc123DEF_0").unwrap();
    assert!(html.contains("youtube-nocookie.com/embed/abc123DEF_0?"));
    assert!(!html.contains("allow-popups") && !html.contains("allow-top-navigation"));
    assert!(
        include_str!("../../Info.plist").contains(&format!("<string>{}</string>", &ORIGIN[8..]))
    );
}
