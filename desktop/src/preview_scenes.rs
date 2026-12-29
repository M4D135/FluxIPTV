//! Additional CatalogUISmoke scenarios. These select real views, never painted fixtures.
use super::*;

impl Dock {
    pub(super) fn preview_scene(&mut self, ctx: &Context, mode: &str) {
        let number = |prefix: &str| mode.strip_prefix(prefix)?.parse::<usize>().ok();
        self.desk.folded = matches!(
            mode,
            "navigation-folded" | "tv-folded-both" | "films-folded"
        );
        if mode == "navigation-folded" {
            self.desk.home.edge = 3;
        }
        if mode == "languages-column" {
            self.desk.locale.insert("fr".into());
            self.filter();
        }
        if mode == "keys-settings" {
            self.desk.home.disable_glass = true;
        }
        if mode == "keys-settings-themes" {
            self.desk.home.theme = 11;
        }
        if matches!(mode, "keys-settings-dock" | "keys-settings-appearance-exit") {
            self.desk.person.still = false;
            self.desk.keys = true;
            self.desk.bar = true;
            self.desk.focus = 5;
            self.desk.lens_preview = Some(5.);
        }
        if self.desk.space == 7 {
            self.preview_guide(mode);
        }
        self.preview_navigation(ctx, mode);
        if mode == "loading-colours" {
            for (space, color) in [(1, [223, 131, 56]), (2, [203, 66, 34]), (3, [168, 133, 64])] {
                self.desk.home.accents.insert(space, color);
            }
        }
        let dock_theme = number("dock-theme-");
        if let Some(theme) = dock_theme
            .or_else(|| number("loading-theme-"))
            .filter(|n| *n < desk::THEMES.len())
        {
            self.desk.home.theme = theme;
        }
        if dock_theme.is_some() || mode == "keys-dock" {
            self.desk.home.hide_bar = false;
            self.desk.person.still = false;
            self.desk.keys = mode == "keys-dock";
            self.desk.focus = usize::from(!self.desk.keys);
            self.desk.bar = true;
            self.desk.lens_preview = Some(self.desk.focus as f32);
        }
        let nested = mode.contains("dossier") || mode == "favorites-dock";
        let overflow = mode.starts_with("keys-overflow-folder");
        let stacked =
            nested || overflow || matches!(mode, "keys-folder" | "keys-folder-back" | "lists-dock");
        let folder = number("folder-");
        let edge = number("edge-");
        if let Some(n) = folder.or(edge).filter(|n| *n < 4) {
            self.desk.home.edge = n;
        }
        if matches!(mode, "dock-hidden" | "dock-hidden-live") {
            self.desk.home.hide_bar = true;
        }
        let more = matches!(mode, "home-more" | "dock-overflow");
        let title = matches!(mode, "home-dock-title" | "dock-shortcuts");
        if !stacked && folder.is_none() && edge.is_none() && !more && !title && mode != "dock-full"
        {
            return;
        }
        self.desk.person.pinned = ["demo-live-0", "demo-movie-1", "demo-series", "demo-movie-4"]
            .map(str::to_owned)
            .into();
        if mode == "dock-full" || more {
            self.desk.person.pinned.push("demo-movie-5".into());
        }
        if more {
            self.desk
                .person
                .pinned
                .extend((6..12).map(|i| format!("demo-movie-{i}")));
        }
        let items: Vec<_> = [3, 0, 2, 5, 8].map(|n| format!("demo-movie-{n}")).into();
        self.lib.favorites.extend(items.iter().cloned());
        self.desk.person.shelves.push(personal::Shelf {
            title: "Favoris".into(),
            items,
            dock: true,
            ..Default::default()
        });
        if nested {
            self.desk.person.shelves.extend([
                personal::Shelf {
                    title: "Mes films".into(),
                    items: vec!["demo-movie-3".into()],
                    dock: true,
                    ..Default::default()
                },
                personal::Shelf {
                    title: "À découvrir".into(),
                    parent: "Mes films".into(),
                    items: vec!["demo-movie-7".into()],
                    dock: true,
                    ..Default::default()
                },
            ]);
        }
        if overflow {
            self.desk
                .person
                .shelves
                .extend((1..=18).map(|i| personal::Shelf {
                    title: format!("Dossier {i}"),
                    items: vec!["demo-movie-7".into()],
                    dock: true,
                    ..Default::default()
                }));
        }
        self.desk.library(&self.lib);
        self.home_selections();
        self.refresh_rail();
        if stacked {
            if matches!(mode, "lists-dock" | "dock-dossier-favoris") {
                self.open_shelf(usize::from(nested));
            } else if mode != "favorites-dock" {
                self.desk.keys = mode.starts_with("keys-");
                self.desk.bar = true;
                if let Some(i) = self.desk.rail.preview_stack(mode, nested, overflow) {
                    self.desk.focus = self.desk.home.order.len() + i;
                    self.desk.lens_preview = Some(self.desk.focus as f32);
                }
            }
        }
        if folder.is_some() || more {
            self.desk.rail.preview_folder(more);
        }
        if title {
            self.desk.person.still = false;
            self.desk.focus = 7;
            self.desk.lens_preview = Some(7.);
        }
    }
}

impl Dock {
    fn preview_navigation(&mut self, ctx: &Context, mode: &str) {
        use catalog_keys::Target;
        if !(mode.starts_with("keys-") || mode.starts_with("zones-"))
            || !matches!(self.desk.space, 1..=3)
        {
            return;
        }
        self.desk.keys = true;
        self.desk.home.hide_bar = mode.starts_with("keys-no-dock");
        match mode {
            "keys-loading-ok" | "keys-loading-cancel" => {
                let key = if mode == "keys-loading-ok" {
                    Key::Enter
                } else {
                    Key::Escape
                };
                ctx.input_mut(|i| {
                    i.events.push(egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    })
                });
                self.loading_step(ctx, &loading::Progress::cached());
            }
            "keys-back" | "keys-no-dock-back" | "keys-back-twice" | "keys-no-dock-home"
            | "keys-bar" => {
                self.desk.home.back_mode = 3;
                self.back();
                if mode.ends_with("twice") || mode.ends_with("home") {
                    self.back();
                } else if mode == "keys-bar" {
                    self.catalogue_key(ctx, 1, 0, false);
                }
            }
            "keys-back-held" => self.go(0),
            "keys-home" | "keys-back-leave" => {
                self.desk.home.back_mode = if mode == "keys-home" { 2 } else { 1 };
                self.back();
                if self.desk.map {
                    self.back();
                }
            }
            "keys-top" | "keys-axis-vertical" | "keys-axis-horizontal" | "keys-axis-return" => {
                if mode == "keys-axis-return" {
                    self.desk.cursor = 1;
                }
                self.desk.home.horizontal = mode == "keys-axis-vertical";
                self.target(Target::Axis);
                if mode == "keys-top" {
                    self.catalogue_key(ctx, 1, 0, false);
                } else {
                    self.catalogue_key(ctx, 0, 0, true);
                    if mode == "keys-axis-return" {
                        self.catalogue_key(ctx, 0, 1, false);
                    }
                }
            }
            "keys-edge-top" | "keys-edge-ring" | "keys-edge-ring-back" | "keys-edge-down" => {
                self.catalogue_dock(ctx);
                if mode == "keys-edge-ring" {
                    self.desk.focus = self.desk.home.order.len() - 1;
                }
                if mode == "keys-edge-down" {
                    self.catalogue_key(ctx, 0, 1, false);
                }
            }
            "keys-up-axis" | "keys-up-search" => {
                self.catalogue_key(ctx, 0, -1, false);
                if mode.ends_with("search") {
                    self.catalogue_key(ctx, -1, 0, false);
                }
            }
            "keys-edge-back"
            | "keys-edge-back-down"
            | "keys-edge-run"
            | "keys-guide-cancel"
            | "keys-guide-return" => {
                self.catalogue_key(ctx, -1, 0, false);
                self.catalogue_key(ctx, -1, 0, false);
                match mode {
                    "keys-edge-back" => self.target(Target::Back),
                    "keys-edge-back-down" => {
                        self.target(Target::Back);
                        self.catalogue_key(ctx, 0, 1, false);
                    }
                    "keys-guide-cancel" => {
                        self.catalogue_key(ctx, 1, 0, false);
                    }
                    "keys-guide-return" => {
                        self.catalogue_key(ctx, 0, 0, true);
                        self.back();
                    }
                    _ => {}
                }
            }
            "keys-edge-right" => self.desk.cursor = 5,
            "keys-fold-column" => {
                self.target(Target::Fold);
                self.catalogue_key(ctx, 0, 0, true);
            }
            "zones-top" | "zones-dock" | "zones-tv" => {
                self.set_zone(
                    ctx,
                    match mode {
                        "zones-top" => 3,
                        "zones-dock" => 1,
                        _ => 0,
                    },
                );
                self.desk.map = true;
            }
            _ => {}
        }
        if self.desk.bar {
            self.desk.person.still = false;
            self.desk.lens_preview = Some(self.desk.focus as f32);
        }
    }
}
