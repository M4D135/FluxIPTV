//! The list reader delivers the three libraries as one catalogue. Keep
//! progress indeterminate during that request. Only show known counts.
use super::*;

pub fn is_list(note: &str) -> bool {
    matches!(
        note,
        "Chargement de la liste…" | "Actualisation de la liste…"
    )
}

impl Tv {
    pub fn loading_panel(&mut self) {
        let c = self.canvas;
        let list = is_list(&self.note);
        let y = if list { 348. } else { 423. };
        let skin = self.window_skin();
        let card = surface::plate(
            c,
            rect(460., y, 1000., if list { 384. } else { 234. }),
            30.,
            skin,
            surface::Surface::Window,
        );
        let ink = if skin.0 == "Phosphore" { 0x7aff8d } else { INK };
        let title = lines(
            card,
            rect(34., 24., 932., 46.),
            &self.note,
            29.,
            0.46,
            ink,
            1,
        );
        center(title);
        shadow(title);
        if list {
            let counts = self.storage.counts;
            for (i, (tag, title)) in [(11, "TV"), (12, "Films"), (13, "Séries"), (19, "Guide")]
                .into_iter()
                .enumerate()
            {
                let x = 148. + i as f64 * 235.;
                let (_, icon, asset_name) = presentation::destination(tag);
                let tint = if tag == 19 {
                    0x5c78fa
                } else {
                    desktop::palette(tag)
                };
                let tile = panel(card, rect(x - 38., 92., 76., 76.), tint, 0.78, 22.);
                let custom = if skin.3.is_empty() || asset_name.is_empty() {
                    NIL
                } else {
                    asset(&format!("DockPacks/{}-{asset_name}.heic", skin.3))
                };
                if custom.is_null() {
                    gradient(
                        tile,
                        rect(0., 0., 76., 76.),
                        &[(INK, 0.16), (0, 0.34)],
                        false,
                    );
                    v!(tile,"setClipsToBounds:",bool=>true);
                    image(tile, rect(17., 17., 42., 42.), symbol(icon, INK), true);
                    stroke(tile, INK, 0.25, 1.);
                } else {
                    image(tile, rect(0., 0., 76., 76.), custom, true);
                }
                center(lines(
                    card,
                    rect(x - 110., 172., 220., 33.),
                    title,
                    23.,
                    0.36,
                    INK,
                    1,
                ));
                let status = if tag == 19 {
                    "À la demande".to_string()
                } else if let Some(totals) = counts {
                    format!("✓ {}", totals[i + 1])
                } else {
                    "En cours…".into()
                };
                center(lines(
                    card,
                    rect(x - 110., 206., 220., 31.),
                    &status,
                    20.,
                    0.18,
                    INK,
                    1,
                ));
            }
        }
        let bar_y = if list { 254. } else { 104. };
        let track = panel(card, rect(34., bar_y, 932., 9.), INK, 0.22, 4.5);
        let tint = if self.storage.counts.is_some() && list {
            desktop::TEAL
        } else {
            skin.2
        };
        let segment = panel(track, rect(0., 0., 220., 9.), tint, 1., 4.5);
        if !unsafe { UIAccessibilityIsReduceMotionEnabled() } {
            let move_bar =
                o!(class("CABasicAnimation"),"animationWithKeyPath:",Obj=>string("position.x"));
            v!(move_bar,"setFromValue:",Obj=>o!(class("NSNumber"),"numberWithDouble:",f64=>110.));
            v!(move_bar,"setToValue:",Obj=>o!(class("NSNumber"),"numberWithDouble:",f64=>822.));
            v!(move_bar,"setAutoreverses:",bool=>true);
            v!(move_bar,"setDuration:",f64=>1.35);
            v!(move_bar,"setRepeatCount:",f32=>f32::INFINITY);
            v!(o!(segment,"layer"),"addAnimation:forKey:",Obj=>move_bar,Obj=>string("progress"));
        } else {
            v!(segment,"setCenter:",Point=>Point{x:466.,y:4.5});
        }
        let cancel = self.hit(rect(925., y + bar_y + 35., 70., 70.), 40, "Annuler");
        paint(cancel, 0xffd5b6, 1., 18.);
        image(
            cancel,
            rect(17., 17., 36., 36.),
            symbol("xmark", 0x211911),
            true,
        );
        v!(c,"setAccessibilityViewIsModal:",bool=>true);
        self.layout.custom = true;
    }
}
