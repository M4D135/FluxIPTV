//! Additional CatalogUISmoke scenarios. These select real views, never painted fixtures.
use super::*;

impl Dock {
    pub(super) fn preview_scene(&mut self, mode: &str) {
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
        if folder.is_none() && edge.is_none() && !more && !title && mode != "dock-full" {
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
        self.desk.library(&self.lib);
        self.home_selections();
        self.refresh_rail();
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
