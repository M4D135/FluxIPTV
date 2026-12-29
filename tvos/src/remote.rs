use super::*;

thread_local! {static POINTER:Cell<[Obj;2]>=const{Cell::new([NIL;2])};}
pub fn pointer(active: bool) {
    POINTER.with(|g| {
        for item in g.get() {
            v!(item,"setEnabled:",bool=>active);
        }
    });
}
pub fn install(root: Obj) -> Obj {
    let host = o!(root, "view");
    let short = gesture(host, root, "playKey:\0", "UITapGestureRecognizer", 6);
    let long = gesture(host, root, "holdPlay:\0", "UILongPressGestureRecognizer", 6);
    v!(short,"requireGestureRecognizerToFail:",Obj=>long);
    let hold = gesture(host, root, "holdOK:\0", "UILongPressGestureRecognizer", 4);
    v!(hold,"setMinimumPressDuration:",f64=>0.7);
    let pan = gesture(host, root, "wander:\0", "UIPanGestureRecognizer", -1);
    let tap = gesture(host, root, "tapPointer:\0", "UITapGestureRecognizer", 4);
    v!(tap,"requireGestureRecognizerToFail:",Obj=>hold);
    POINTER.with(|g| g.set([pan, tap]));
    pointer(false);
    gesture(host, root, "back:\0", "UITapGestureRecognizer", 5)
}
pub extern "C" fn focus(root: Obj, _: Obj, ctx: Obj, _: Obj) {
    let view = o!(ctx, "nextFocusedView");
    if view.is_null() {
        return;
    }
    with_tv(|tv| {
        if tv.player.is_none() && tv.buttons.iter().any(|v| v.1 == view) {
            tv.focus = view;
            tv.focused_tag = send!(view,"tag";isize);
            FOCUS.with(|f| f.set(view));
            // A season, an episode or a settings section may rebuild the
            // entire canvas. UIKit forbids removing the focused view while
            // it is notifying focus environments. The selector retains view
            // only until delivery on the next turn of the main run loop.
            v!(root,"performSelector:withObject:afterDelay:",Obj=>sel("applyNativeFocus:\0"),Obj=>view,f64=>0.);
        }
    });
}
pub extern "C" fn apply_native_focus(root: Obj, _: Obj, view: Obj) {
    with_tv(|tv| {
        if tv.root != root || tv.player.is_some() || tv.focus != view {
            return;
        }
        let system = o!(class("UIFocusSystem"),"focusSystemForEnvironment:",Obj=>root);
        if o!(system, "focusedItem") == view && tv.buttons.iter().any(|v| v.1 == view) {
            tv.on_focus(tv.focused_tag);
        }
    });
}
pub extern "C" fn play(_: Obj, _: Obj, _: Obj) {
    with_tv(|tv| {
        if !tv.can_navigate() || tv.layout.fan.is_some() {
            return;
        }
        if matches!(
            tv.desk.screen,
            Panel::Detail | Panel::Episodes | Panel::Case
        ) {
            if let Some(video) = tv.layout.inline.as_ref() {
                video.toggle_inline()
            } else {
                tv.select(50);
            }
            return;
        }
        let key = [0, 9, 10, 14, 19, 16][tv.library.settings.play_key % 6];
        if key > 0 {
            tv.select(key);
            return;
        }
        tv.next_zone(false);
    })
}
pub extern "C" fn hold_play(_: Obj, _: Obj, g: Obj) {
    if send!(g,"state";isize) != 1 {
        return;
    }
    with_tv(|tv| {
        if tv.can_navigate() && tv.layout.fan.is_none() && tv.library.settings.toggle_mouse {
            tv.library.settings.pointer = !tv.library.settings.pointer;
            tv.persist();
            tv.draw(tv.focused_tag);
        }
    })
}
pub extern "C" fn hold_ok(_: Obj, _: Obj, g: Obj) {
    if send!(g,"state";isize) != 1 {
        return;
    }
    with_tv(|tv| {
        if !tv.can_navigate() || tv.layout.fan.is_some() {
            return;
        }
        let tag = tv.focused_tag;
        if tag == 8 {
            tv.home();
            return;
        }
        if let Some(i) = tv.library.settings.order.iter().position(|t| *t == tag) {
            tv.desk.reorder = i;
            tv.go(Panel::Reorder, 260 + i as isize);
        } else {
            tv.assign_focused(tag)
        }
    })
}
pub extern "C" fn pan(_: Obj, _: Obj, g: Obj) {
    with_tv(|tv| {
        if !tv.can_navigate() || tv.cursor_view.is_null() {
            return;
        }
        let step = send!(g,"translationInView:",Obj=>tv.canvas;Point);
        v!(g,"setTranslation:inView:",Point=>Point::default(),Obj=>tv.canvas);
        let speed = [0.6, 1.3, 2.4][tv.library.settings.pointer_speed % 3];
        let pos = &mut tv.desk.cursor;
        pos.x = (pos.x + speed * step.x).clamp(0., 1919.);
        pos.y = (pos.y + speed * step.y).clamp(0., 1079.);
        v!(tv.cursor_view,"setCenter:",Point=>*pos);
        if let Some(tag) = tv.pointer_target() {
            tv.focus_tag(tag)
        }
    })
}
pub extern "C" fn tap_pointer(_: Obj, _: Obj, _: Obj) {
    with_tv(|tv| {
        if tv.can_navigate() {
            if let Some(t) = tv.pointer_target() {
                if t == 29 {
                    v!(tv.control(t), "becomeFirstResponder");
                } else {
                    tv.select(t)
                }
            }
        }
    })
}
impl Tv {
    pub fn assign_focused(&mut self, tag: isize) {
        // Keep the grid underneath. Opening a detail first loses the user's
        // original focus and starts a metadata request behind the sheet.
        let target = match (self.desk.screen, tag) {
            (Panel::Browse, 100..=139) => self
                .matches
                .get(self.desk.page * self.slots() + (tag - 100) as usize),
            (Panel::Home, 700..=711) => self.layout.list.get((tag - 700) as usize),
            (Panel::Home | Panel::Browse | Panel::Settings, 500..=509) => {
                self.desk.quick.get((tag - 500) as usize)
            }
            (Panel::Detail | Panel::Episodes | Panel::Case, _) => return self.select(23),
            _ => return,
        };
        if let Some(&id) = target {
            if self.prepare_title(id) {
                self.select(23);
            }
        }
    }
    fn can_navigate(&self) -> bool {
        self.pending.is_none()
            && self.player.is_none()
            && !self.catalog.items.is_empty()
            && !matches!(
                self.desk.screen,
                Panel::Connect | Panel::Pin | Panel::Authorize
            )
    }
    fn pointer_target(&self) -> Option<isize> {
        let p = self.desk.cursor;
        self.buttons.iter().rev().find_map(|&(tag, b)| {
            let area = send!(b,"frame";Rect);
            let host = o!(b, "superview");
            let p = if host == self.canvas {
                p
            } else {
                let point = send!(host,"convertPoint:fromView:",Point=>p,Obj=>self.canvas;Point);
                if !send!(host,"pointInside:withEvent:",Point=>point,Obj=>NIL;bool) {
                    return None;
                }
                point
            };
            (p.x >= area.x && p.x <= area.x + area.w && p.y >= area.y && p.y <= area.y + area.h)
                .then_some(tag)
        })
    }
    fn zone_for(&self, tag: isize, button: Obj) -> usize {
        // Several sidebar entries share their action with a dock icon.
        if self.layout.dock.iter().any(|e| e.1 == button) {
            return 1;
        }
        match tag {
            8 | 9 | 29 | 30 | 34 | 41 | 42 | 60 | 361 | 460..=475 | 600..=610 => 3,
            14
            | 15
            | 17
            | 19
            | 21
            | 24
            | 31
            | 33
            | 35
            | 36
            | 66..=68
            | 290
            | 378
            | 400..=459
            | 476..=479 => 2,
            _ => 0,
        }
    }
    pub fn next_zone(&mut self, dock_first: bool) {
        let mut targets = [NIL; 4];
        for &(tag, b) in &self.buttons {
            let z = self.zone_for(tag, b);
            let preferred = match z {
                0 => {
                    tag == self.desk.remembered_tag
                        || (tag == 100 && self.control(self.desk.remembered_tag).is_null())
                }
                1 => tag == self.desk.current,
                2 => tag == 31,
                _ => tag == 29,
            };
            if targets[z].is_null() || preferred {
                targets[z] = b;
            }
        }
        // Swift reading order is top, column, content, dock. Skip absent
        // regions and use the exact UIKit view, even for duplicate actions.
        let order = [3, 2, 0, 1];
        let start = if dock_first {
            2
        } else {
            order.iter().position(|&z| z == self.desk.zone).unwrap_or(0)
        };
        if dock_first && targets[1].is_null() && !targets[0].is_null() {
            return self.focus_view(targets[0]);
        }
        for step in 1..4 {
            let button = targets[order[(start + step) % 4]];
            if !button.is_null() && button != self.focus {
                self.focus_view(button);
                break;
            }
        }
    }
    // Lowest row first, then nearest horizontal centre. A short shelf
    // of favourites must be reachable from either end of the dock.
    fn shelf_target(&self) -> Option<Obj> {
        let x = send!(self.focus,"center";Point).x;
        self.buttons
            .iter()
            .filter(|(t, _)| (700..712).contains(t))
            .min_by_key(|(_, b)| {
                let p = send!(*b,"center";Point);
                (-(p.y.round() as i32), (x - p.x).abs() as i32)
            })
            .map(|e| e.1)
    }
    fn update_shelf_guide(&self) {
        let guide = self.layout.shelf_guide;
        if guide.is_null() {
            return;
        }
        let target = if self.desk.zone == 1 {
            self.shelf_target()
        } else {
            None
        };
        v!(guide,"setPreferredFocusEnvironments:",Obj=>target.map_or_else(||o!(class("NSArray"),"array"),|b|o!(class("NSArray"),"arrayWithObject:",Obj=>b)));
        v!(guide,"setEnabled:",bool=>target.is_some());
    }
    pub fn control(&self, tag: isize) -> Obj {
        self.buttons
            .iter()
            .find(|v| v.0 == tag)
            .map_or(NIL, |v| v.1)
    }
    pub fn focus_tag(&mut self, tag: isize) {
        self.focus_view(self.control(tag));
    }
    fn focus_view(&mut self, button: Obj) {
        if button.is_null() {
            return;
        }
        self.focus = button;
        self.on_focus(send!(button,"tag";isize));
        FOCUS.with(|f| f.set(self.focus));
        v!(self.root, "setNeedsFocusUpdate");
        v!(self.root, "updateFocusIfNeeded");
    }
    pub fn on_focus(&mut self, tag: isize) {
        let button = self.focus;
        if button.is_null() {
            return;
        }
        if self.layout.fan.is_some() {
            self.focused_tag = tag;
            self.highlight_fan();
            return;
        }
        if self.desk.screen == Panel::Connect && !matches!(tag, 293 | 316) {
            self.reveal_password(false);
        }
        if self.desk.screen == Panel::Settings && self.desk.section == 1 {
            self.reveal_appearance(button);
        }
        self.focused_tag = tag;
        if self.desk.screen == Panel::Assign {
            return self.reveal_assignment(button);
        }
        if tag != 950 && self.rotating() {
            self.set_rotation(false);
        }
        self.desk.zone = self.zone_for(tag, button);
        for (zone, part) in self.layout.zone_parts.iter().enumerate() {
            if !part.is_null() {
                v!(*part,"setAlpha:",f64=>if zone == self.desk.zone {0.98} else {0.24});
            }
        }
        if (100..140).contains(&tag) && self.desk.screen == Panel::Browse {
            self.desk.remembered_tag = tag
        }
        let zone = ["Contenu", "Navigation", "Volet", "Recherche"][self.desk.zone];
        v!(self.zone_label,"setText:",Obj=>ui(zone));
        if self.desk.screen == Panel::Home {
            self.update_home(tag);
            self.update_shelf_guide();
        }
        if self.desk.screen == Panel::Studio && !self.desk.studio.advanced {
            self.studio_focus(tag);
        }
        if self.layout.custom {
            self.highlight();
            return;
        }
        let s = &self.library.settings;
        let accent = self.theme().2;
        let dock = self.desk.zone == 1;
        for &(t, control) in &self.buttons {
            let layer = o!(control, "layer");
            let focused = control == button;
            v!(layer,"setBorderWidth:",f64=>if focused{if s.focus.is_multiple_of(3){5.}else{3.}}else{0.});
            if focused {
                v!(layer,"setBorderColor:",Obj=>o!(color(accent),"CGColor"));
            }
            let halo = s.focus % 3 == 1 && focused;
            if halo {
                v!(layer,"setShadowColor:",Obj=>o!(color(accent),"CGColor"));
                v!(layer,"setShadowRadius:",f64=>21.);
            }
            v!(layer,"setShadowOpacity:",f32=>if halo{1.}else{0.});
            v!(layer,"setZPosition:",f64=>if focused{5.}else{0.});
            if DESTINATIONS.contains(&t) || t >= 500 || t == 69 || s.focus % 3 == 2 {
                let zoom = if !focused {
                    0.
                } else if dock {
                    [0., 0.035, 0.07, 0.11, 0.16][s.loupe % 5]
                } else {
                    0.04
                };
                scale(control, 1. + zoom);
            }
        }
        let target = if self.desk.screen == Panel::Browse
            && (100..140).contains(&tag)
            && s.preview_on(is_hd())
        {
            self.matches
                .get(self.desk.page * self.slots() + (tag - 100) as usize)
                .copied()
                .filter(|&id| self.catalog.items[id].kind == Kind::Live)
        } else {
            None
        };
        self.preview = None;
        self.preview_target = target.map(|id| (Instant::now(), id, button));
    }
}

pub extern "C" fn should_focus(root: Obj, _: Obj, ctx: Obj) -> bool {
    let mut approve = true;
    with_tv(|tv| {
        if let Some(open) = &tv.layout.fan {
            let next = o!(ctx, "nextFocusedView");
            approve = tv.buttons.iter().any(|e| e.1 == next);
            let dir = send!(ctx,"focusHeading";usize);
            if !matches!(dir, 1 | 2 | 4 | 8) {
                return;
            }
            let old = o!(ctx, "previouslyFocusedView");
            let Some(i) = tv.buttons.iter().position(|v| v.1 == old) else {
                return;
            };
            let index = open.geometry.next(i, open.rows.len(), dir);
            let view = tv.buttons[index].1;
            approve = view == next;
            if !approve && index != i {
                v!(root,"performSelector:withObject:afterDelay:",Obj=>sel("deferredFocus:\0"),Obj=>view,f64=>0.);
            }
            return;
        }
        if tv.desk.screen == Panel::Case && tv.focused_tag == 950 {
            let dir = send!(ctx,"focusHeading";usize);
            if tv.rotating() && matches!(dir, 4 | 8) {
                approve = false;
                return;
            }
            // The adjacent chevron is a separate "next title" action.
            // Go directly to the actions with Right and reach it via Down.
            let view = match dir {
                8 => tv.control(952),
                2 => tv.control(957),
                _ => NIL,
            };
            if !view.is_null() && view != o!(ctx, "nextFocusedView") {
                v!(root,"performSelector:withObject:afterDelay:",Obj=>sel("deferredFocus:\0"),Obj=>view,f64=>0.);
                approve = false;
            }
            return;
        }
        if !tv.can_navigate() || tv.desk.screen != Panel::Browse {
            return;
        }
        let old = o!(ctx, "previouslyFocusedView");
        if old.is_null() || !tv.buttons.iter().any(|entry| entry.1 == old) {
            return;
        }
        let tag = send!(old,"tag";isize);
        let direction = send!(ctx,"focusHeading";usize);
        let next = o!(ctx, "nextFocusedView");
        if let Some(target) = tv.move_across_edge(tag, direction) {
            let view = tv.control(target);
            if view.is_null() || view == next || view == old {
                return;
            }
            v!(root,"performSelector:withObject:afterDelay:",Obj=>sel("deferredFocus:\0"),Obj=>view,f64=>0.);
            approve = false;
        }
    });
    approve
}
pub extern "C" fn deferred(_: Obj, _: Obj, view: Obj) {
    with_tv(|tv| {
        if tv.buttons.iter().any(|entry| entry.1 == view) {
            tv.focus_view(view)
        }
    })
}
pub extern "C" fn search(_: Obj, _: Obj, f: Obj) {
    with_tv(|tv| {
        if tv.fields[0] == f && tv.pending.is_none() {
            match tv.desk.screen {
                Panel::Browse => tv.select(30),
                Panel::Groups => tv.select(361),
                Panel::Facets => tv.select(360),
                Panel::Guide => tv.select(1001),
                Panel::Assign => {
                    if let Some(action) = tv.desk.assign_create {
                        tv.select(action)
                    }
                }
                _ => {}
            }
        }
    })
}
impl Tv {
    // Leave the actual selection to UIKit, after the timer's borrow of APP
    // ends. focus_tag() would apply the change before didUpdateFocus fires.
    fn test_system_focus(&self, tag: isize) {
        let view = self.control(tag);
        assert!(!view.is_null());
        FOCUS.with(|f| f.set(view));
        v!(self.root, "setNeedsFocusUpdate");
    }

    pub fn test_focus(&mut self) {
        if self.recorded {
            return;
        }
        let system = o!(class("UIFocusSystem"),"focusSystemForEnvironment:",Obj=>self.root);
        let actual = o!(system, "focusedItem");
        let tag = self
            .buttons
            .iter()
            .find(|v| v.1 == actual)
            .map_or(0, |v| v.0);
        let case = arg("--case-focus");
        let zones = arg("--zones");
        let plan: &[isize] = if zones {
            &[9, 14, 701, 14, 11, 100, 103, 11, 29, 31, 103, 466, 11]
        } else if case {
            &[9, 12, 100, 101, 50, 950, 950, 951, 958, 953, 950, 101]
        } else {
            &[
                9, 12, 100, 101, 50, 101, 800, 801, 100, 50, 50, 901, 941, 50, 941,
            ]
        };
        let stage = self.desk.test_step;
        self.desk.test_step += 1;
        if stage == 0 {
            return;
        }
        let stage = stage - 1;
        if tag != plan[stage] {
            eprintln!(
                "ECHEC focus natif étape {stage}, attendu {}, obtenu {tag}",
                plan[stage]
            );
            self.recorded = true;
            return;
        }
        if zones {
            match stage {
                0 => {
                    self.library.data.favorite(&self.index.keys[0]);
                    self.library.data.favorite(&self.index.keys[1]);
                    self.focus_tag(14);
                }
                1 => {
                    assert_eq!(self.layout.list.len(), 2);
                    let guide = self.layout.shelf_guide;
                    assert!(send!(guide,"isEnabled";bool));
                    let target = o!(o!(guide, "preferredFocusEnvironments"), "firstObject");
                    assert_eq!(target, self.control(701));
                    self.focus_view(target)
                }
                2 => {
                    assert!(!send!(self.layout.shelf_guide,"isEnabled";bool));
                    self.select(tag);
                    assert_eq!(self.desk.screen, Panel::Detail);
                    self.back();
                    assert_eq!(self.desk.shelf_tab, 14);
                    assert_eq!(self.layout.list.len(), 2);
                    self.focus_tag(14)
                }
                3 => self.focus_tag(11),
                4 => {
                    assert_eq!(self.layout.list.len(), 12);
                    assert!(send!(self.control(711),"center";Point).x > 1600.);
                    self.select(11)
                }
                5 => self.focus_tag(103),
                6..=9 => self.next_zone(false),
                10 => self.focus_tag(466),
                11 => self.select(466),
                _ => {
                    assert_eq!(self.desk.zone, 1);
                    assert!(send!(self.layout.zone_parts[1],"alpha";f64) > 0.9);
                    self.recorded = true;
                    eprintln!("PASS 2 favoris, guide de focus, fiche, retour, 12 chaînes, zones, Dock et miniature");
                }
            }
            return;
        }
        match stage {
            0 => self.focus_tag(12),
            1 => self.select(12),
            2 => self.focus_tag(101),
            3 => self.select(101),
            4 if case => self.focus_tag(950),
            5 if case => self.select(950),
            6 if case => {
                assert!(!self.rotating());
                self.select(950);
                assert!(self.rotating());
                self.desk.inspector.begin();
                self.desk.inspector.remote_drag(708., 0.);
                self.rotate_box(false);
                assert!(self.desk.inspector.back);
                self.back();
                assert!(!self.rotating() && self.desk.screen == Panel::Case);
                self.focus_tag(951)
            }
            7 if case => self.focus_tag(958),
            8 if case => self.focus_tag(953),
            9 if case => self.select(953),
            10 if case => self.back(),
            11 if case => {
                self.recorded = true;
                eprintln!("PASS focus natif film, boîtier 3D, rotation, commandes, retour à l’affiche et à la sélection");
            }
            4 => self.back(),
            5 => self.switch(16),
            6 => self.test_system_focus(801),
            7 => {
                assert_eq!(self.desk.section, 1);
                self.switch(13);
            }
            8 => self.select(100),
            9 => self.select(50),
            10 => self.test_system_focus(901),
            11 => {
                assert_eq!(self.episode, Some(16));
                self.test_system_focus(941);
            }
            12 => {
                assert_eq!(self.episode, Some(17));
                self.select(941);
            }
            13 => self.back(),
            _ => {
                self.recorded = true;
                eprintln!("PASS focus natif télécommande, accueil, films, fiche, retour, réglages, apparence, saison et épisode");
            }
        }
    }
}
