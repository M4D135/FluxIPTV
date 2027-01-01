use super::*;

thread_local! {
    static POINTER:Cell<[Obj;2]>=const{Cell::new([NIL;2])};
    static DOCK_PAN:Cell<Obj>=const{Cell::new(NIL)};
}
pub fn pointer(active: bool) {
    POINTER.with(|g| {
        for item in g.get() {
            v!(item,"setEnabled:",bool=>active);
        }
    });
}
// A pan recognizer enabled after the long press misses the initial touch.
// Observe from touch-down but yield to normal tvOS navigation outside a drag.
pub extern "C" fn should_begin(_: Obj, _: Obj, recognizer: Obj) -> bool {
    if DOCK_PAN.with(Cell::get) != recognizer {
        return true;
    }
    let mut allow = false;
    with_tv(|tv| allow = tv.desk.dock_move.as_ref().is_some_and(|m| m.holding));
    allow
}
pub fn install(root: Obj, window: Obj) -> Obj {
    let host = o!(root, "view");
    let short = gesture(host, root, "playKey:\0", "UITapGestureRecognizer", 6);
    let long = gesture(host, root, "holdPlay:\0", "UILongPressGestureRecognizer", 6);
    v!(short,"requireGestureRecognizerToFail:",Obj=>long);
    let hold = gesture(host, root, "holdOK:\0", "UILongPressGestureRecognizer", 4);
    v!(hold,"setMinimumPressDuration:",f64=>0.7);
    let arrow = o!(class("DockArrowWatch"), "new");
    let arrows = o!(class("NSMutableArray"), "array");
    for key in 0..4 {
        v!(arrows,"addObject:",Obj=>o!(class("NSNumber"),"numberWithInteger:",isize=>key));
    }
    v!(arrow,"setAllowedPressTypes:",Obj=>arrows);
    v!(arrow,"setAllowedTouchTypes:",Obj=>o!(class("NSArray"),"array"));
    v!(arrow,"setCancelsTouchesInView:",bool=>false);
    v!(arrow,"setDelaysTouchesEnded:",bool=>false);
    v!(window,"addGestureRecognizer:",Obj=>arrow);
    v!(arrow, "release");
    let dock_pan = gesture(host, root, "dragDock:\0", "UIPanGestureRecognizer", -1);
    v!(dock_pan,"setDelegate:",Obj=>root);
    v!(dock_pan,"setCancelsTouchesInView:",bool=>false);
    DOCK_PAN.with(|g| g.set(dock_pan));
    let pan = gesture(host, root, "wander:\0", "UIPanGestureRecognizer", -1);
    let tap = gesture(host, root, "tapPointer:\0", "UITapGestureRecognizer", 4);
    v!(tap,"requireGestureRecognizerToFail:",Obj=>hold);
    POINTER.with(|g| g.set([pan, tap]));
    pointer(false);
    gesture(host, root, "back:\0", "UITapGestureRecognizer", 5)
}
pub extern "C" fn simultaneous(_: Obj, _: Obj, a: Obj, b: Obj) -> bool {
    DOCK_PAN.with(|g| !g.get().is_null() && (a == g.get() || b == g.get()))
}

// Watch the physical arrow on the window. A recognizer on a poster can be
// cancelled when the grid recycles that poster during the native repeat.
pub fn register_arrow_watch() {
    register(
        "UIGestureRecognizer",
        "DockArrowWatch",
        "",
        &[
            ("pressesBegan:withEvent:", arrow_down as *const (), "v@:@@"),
            ("pressesEnded:withEvent:", arrow_up as *const (), "v@:@@"),
            (
                "pressesCancelled:withEvent:",
                arrow_up as *const (),
                "v@:@@",
            ),
            (
                "canBePreventedByGestureRecognizer:",
                never_prevented as *const (),
                "B@:@",
            ),
            ("holdArrow:", hold_arrow as *const (), "v@:@"),
        ],
    );
}
extern "C" fn never_prevented(_: Obj, _: Obj, _: Obj) -> bool {
    false
}
// End an observation without consuming the press (UIGestureRecognizerStateFailed).
const FAILED: isize = 5;
fn cancel_hold(watch: Obj) {
    v!(class("NSObject"),"cancelPreviousPerformRequestsWithTarget:selector:object:",Obj=>watch,Obj=>sel("holdArrow:\0"),Obj=>NIL);
}

extern "C" fn arrow_down(watch: Obj, _: Obj, presses: Obj, _: Obj) {
    // A second direction may arrive before the first one rises.
    cancel_hold(watch);
    let press = o!(presses, "anyObject");
    let key = send!(press,"type";usize);
    let mut observe = false;
    with_tv(|tv| {
        tv.layout.last_arrow = None;
        tv.layout.dock_hold = None;
        if !tv.can_navigate() || tv.layout.fan.is_some() || tv.desk.dock_move.is_some() {
            return;
        }
        if let Some(idx) = tv.browse_slot_index(tv.focused_tag) {
            tv.layout.dock_hold = window::DockHold::begin(
                tv.library.settings.edge % 5,
                key,
                tv.desk.first,
                idx - tv.desk.first,
            );
            observe = tv.layout.dock_hold.is_some();
        }
    });
    if observe {
        v!(watch,"performSelector:withObject:afterDelay:",Obj=>sel("holdArrow:\0"),Obj=>NIL,f64=>0.6);
    } else {
        v!(watch,"setState:",isize=>FAILED);
    }
}
extern "C" fn arrow_up(watch: Obj, _: Obj, _: Obj, _: Obj) {
    cancel_hold(watch);
    with_tv(|tv| tv.layout.dock_hold = None);
    v!(watch,"setState:",isize=>FAILED);
}
extern "C" fn hold_arrow(_: Obj, _: Obj, _: Obj) {
    with_tv(|tv| {
        if let Some(from) = tv.layout.dock_hold {
            tv.open_held_dock(from);
        }
    });
}
pub extern "C" fn drag_dock(_: Obj, _: Obj, g: Obj) {
    with_tv(|tv| {
        let state = send!(g,"state";isize);
        let delta = send!(g,"translationInView:",Obj=>tv.canvas;Point);
        tv.drag_dock_by(state, delta);
    })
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
    let state = send!(g,"state";isize);
    with_tv(|tv| {
        if state == 1 {
            if !tv.can_navigate() || tv.layout.fan.is_some() {
                return;
            }
            let tag = tv.focused_tag;
            if tv
                .layout
                .dock
                .iter()
                .any(|&(t, b, _, _)| b == tv.focus && DESTINATIONS.contains(&t))
            {
                let pan = DOCK_PAN.with(Cell::get);
                if !pan.is_null() {
                    v!(pan,"setTranslation:inView:",Point=>Point::default(),Obj=>tv.canvas);
                }
                tv.begin_dock_move(tag, true);
                return;
            }
            if tv.desk.dock_move.is_some() {
                return;
            }
            if tag == 8 {
                tv.home();
                return;
            }
            tv.assign_focused(tag);
        } else if matches!(state, 3 | 4) {
            tv.release_dock_hold(state == 4);
        }
    })
}
impl Tv {
    pub(crate) fn release_dock_hold(&mut self, cancelled: bool) {
        let Some(mv) = self.desk.dock_move.as_mut().filter(|m| m.holding) else {
            return;
        };
        mv.holding = false;
        // A release may also generate a primary action on the same button.
        // Bound suppression to that release, never to the next arbitrary OK.
        self.desk.dock_release = Some((mv.tag, Instant::now()));
        if mv.dragged || cancelled {
            self.finish_dock_move(!cancelled);
        } else {
            // A small motion leaves the Dock in keyboard/arrow edit mode.
            self.highlight();
        }
    }
    pub(crate) fn dock_release_event(&mut self, tag: isize) -> bool {
        self.desk.dock_move.as_ref().is_some_and(|m| m.holding)
            || self.desk.dock_release.take().is_some_and(|(released, at)| {
                tag == released && at.elapsed() < std::time::Duration::from_millis(100)
            })
    }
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
            (Panel::Browse, 100..=189) => self
                .browse_slot_index(tag)
                .and_then(|i| self.matches.get(i)),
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
    pub(crate) fn zone_for(&self, tag: isize, button: Obj) -> usize {
        // Several sidebar entries share their action with a dock icon.
        if self.layout.dock.iter().any(|e| e.1 == button) {
            return 1;
        }
        if matches!(tag, 8 | 9) && self.desk.screen == Panel::Browse {
            return 2;
        }
        if tag == 33 && self.desk.screen == Panel::Browse && self.library.settings.hide_sidebar {
            return 3;
        }
        match tag {
            8 | 9 | 29 | 30 | 34 | 41 | 42 | 60 | 361 | 464..=468 | 600..=610 => 3,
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
            | 400..=463
            | 470..=479 => 2,
            _ => 0,
        }
    }
    pub(crate) fn open_held_dock(&mut self, from: window::DockHold) {
        if !self.can_navigate()
            || self.desk.screen != Panel::Browse
            || self.layout.fan.is_some()
            || self.desk.dock_move.is_some()
            || from.first + from.slot >= self.matches.len()
        {
            return;
        }
        self.desk.deferred = None;
        let tag = 100 + from.slot as isize;
        if self.desk.first != from.first {
            self.refresh_browse_tiles(from.first, from.slot);
        }
        let origin = self.control(tag);
        if origin.is_null() {
            return;
        }
        self.desk.remembered_tag = tag;
        self.desk.browse_item = self.browse_item_for_tag(tag);
        self.enter_dock(origin);
    }
    fn enter_dock(&mut self, origin: Obj) {
        if self.layout.dock.is_empty() {
            self.show_temp_dock_in_place();
        }
        self.layout.dock_return = origin;
        self.focus_view(self.dock_button(self.desk.current));
    }
    pub fn next_zone(&mut self, dock_first: bool) {
        if self.desk.dock_move.is_some() {
            return;
        }
        let mut targets = [NIL; 4];
        let want_tile = if self.desk.screen == Panel::Browse {
            self.remembered_browse_tile()
        } else {
            self.desk.remembered_tag
        };
        for &(tag, b) in &self.buttons {
            let z = self.zone_for(tag, b);
            let preferred = match z {
                0 => tag == want_tile || (tag == 100 && self.control(want_tile).is_null()),
                1 => tag == self.desk.current,
                2 => matches!(tag, 31 | 460) || (tag == 35 && targets[2].is_null()),
                _ => tag == 29,
            };
            if targets[z].is_null() || preferred {
                targets[z] = b;
            }
        }
        let can_reveal_dock = matches!(self.desk.screen, Panel::Browse | Panel::Settings);
        let available = [
            !targets[0].is_null(),
            !targets[1].is_null() || can_reveal_dock,
            !targets[2].is_null(),
            !targets[3].is_null(),
        ];
        let Some(dest) = next_zone_index(self.desk.zone, dock_first, available) else {
            return;
        };
        if dest == 1 && targets[1].is_null() && can_reveal_dock {
            self.enter_dock(self.control(want_tile));
            return;
        }
        let button = targets[dest];
        if !button.is_null() && button != self.focus {
            self.focus_view(button);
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
    pub(crate) fn focus_view(&mut self, button: Obj) {
        if button.is_null() {
            return;
        }
        let tag = send!(button,"tag";isize);
        // Detaching the currently focused temporary icon lets UIKit pick the
        // poster underneath it. Transfer focus before on_focus removes it.
        let leaving = self.desk.temp_dock && self.zone_for(tag, button) != 1;
        self.focus = button;
        if !leaving {
            self.on_focus(tag);
        }
        FOCUS.with(|f| f.set(self.focus));
        v!(self.root, "setNeedsFocusUpdate");
        v!(self.root, "updateFocusIfNeeded");
        if leaving {
            self.on_focus(tag);
        }
    }
    pub(crate) fn schedule_deferred(&mut self, action: desk::Deferred) {
        let pending = self.desk.deferred.is_some();
        self.desk.deferred = Some((self.focus, action));
        if !pending && !self.root.is_null() {
            v!(
                self.root,
                "performSelector:withObject:afterDelay:",
                Obj => sel("runDeferred:\0"),
                Obj => NIL,
                f64 => 0.
            );
        }
    }
    pub(crate) fn apply_deferred(&mut self) {
        let Some((origin, action)) = self.desk.deferred.take() else {
            return;
        };
        if self.focus != origin || !self.can_navigate() || self.layout.fan.is_some() {
            return;
        }
        match action {
            desk::Deferred::View(view) => {
                if self.buttons.iter().any(|e| e.1 == view) {
                    self.focus_view(view);
                }
            }
            desk::Deferred::Tag(tag) => self.focus_tag(tag),
            desk::Deferred::Scroll(first, slot) => self.refresh_browse_tiles(first, slot),
            desk::Deferred::Sidebar(first, tag) => self.shift_sidebar(first, tag),
            desk::Deferred::RevealDock => self.enter_dock(origin),
            desk::Deferred::CloseTempDock => self.close_temp_dock(),
            desk::Deferred::DockStep(slot) => self.move_dock_to_slot(slot),
        }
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
        if self.desk.screen == Panel::Browse && self.desk.zone != 1 {
            // Use the actual view. A favourite can share a tag with a dock icon.
            self.layout.dock_return = button;
        }
        if self.desk.temp_dock && self.desk.zone != 1 && self.desk.dock_move.is_none() {
            self.hide_temp_dock_in_place();
        }
        for (zone, part) in self.layout.zone_parts.iter().enumerate() {
            if !part.is_null() {
                v!(*part,"setAlpha:",f64=>if zone == self.desk.zone {0.98} else {0.24});
            }
        }
        if (100..desk::BROWSE_TILE_END).contains(&tag) && self.desk.screen == Panel::Browse {
            self.desk.remembered_tag = tag;
            self.desk.browse_item = self.browse_item_for_tag(tag);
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
            && (100..desk::BROWSE_TILE_END).contains(&tag)
            && s.preview_on(is_hd())
        {
            self.browse_item_for_tag(tag)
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
        if let Some(mv) = &tv.desk.dock_move {
            approve = false;
            if !mv.holding {
                let dir = send!(ctx,"focusHeading";usize);
                let home = tv.desk.screen == Panel::Home;
                let edge = if home || tv.desk.temp_dock {
                    0
                } else {
                    tv.library.settings.edge % 5
                };
                let vertical = edge == 2 || edge == 3;
                let max = mv.original.len().saturating_sub(1);
                let step = match (vertical, dir) {
                    (false, 4) | (true, 1) => Some(mv.slot.saturating_sub(1)),
                    (false, 8) | (true, 2) => Some((mv.slot + 1).min(max)),
                    _ => None,
                };
                if let Some(next_slot) = step.filter(|&s| s != mv.slot) {
                    tv.schedule_deferred(desk::Deferred::DockStep(next_slot));
                }
            }
            return;
        }
        let next = o!(ctx, "nextFocusedView");
        if !next.is_null() && send!(next,"tag";isize) <= -900 {
            approve = false;
        }
        if !tv.can_navigate() {
            return;
        }
        let old = o!(ctx, "previouslyFocusedView");
        if old.is_null() || !tv.buttons.iter().any(|entry| entry.1 == old) {
            return;
        }
        let tag = send!(old,"tag";isize);
        let direction = send!(ctx,"focusHeading";usize);
        if tv.desk.screen == Panel::Settings
            && tv.desk.temp_dock
            && tv.zone_for(tag, old) == 1
            && direction == 1
        {
            tv.schedule_deferred(desk::Deferred::CloseTempDock);
            approve = false;
            return;
        }
        if tv.desk.screen != Panel::Browse {
            return;
        }
        // A veto can trigger a second focus query for the same key before
        // runDeferred. Keep the first destination, even when the temporary
        // dock overlaps a focusable row of posters.
        if tv.desk.deferred.is_some_and(|(source, _)| source == old) {
            approve = false;
            return;
        }
        // A single key may repeat before the hold threshold. Let its first
        // move through, then keep the origin mounted until release.
        if tv.layout.dock_hold.is_some_and(|p| {
            p.heading == direction && (tv.desk.first != p.first || tag != 100 + p.slot as isize)
        }) {
            approve = false;
            return;
        }
        if let Some(action) = tv.browse_focus_redirect(old, tag, direction, next) {
            if !matches!(action, desk::Deferred::View(view) if view == old) {
                tv.schedule_deferred(action);
            }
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
pub extern "C" fn run_deferred(_: Obj, _: Obj, _: Obj) {
    with_tv(|tv| tv.apply_deferred());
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
