//! Guide geometry for Android without WebView. The same Grid and Archive
//! drive the native controls, remote, touch, filtering and replay choices.
use super::{
    grid::{cells, Focus, Grid},
    Cache,
};
use crate::{browse::Browser, house::Member, locale};
use dock_core::Kind;

pub const PANEL: u32 = 0xc008101b;
const ACTIVE: u32 = 0xff116da4;
const CARD: u32 = 0xff30445d;
const LIVE: u32 = 0xff22577e;
const DARK: u32 = 0xff172c44;

#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub rect: [f32; 4],
    pub label: String,
    pub bg: u32,
    pub foreground: u32,
    pub focused: bool,
    pub lines: i32,
    pub center: bool,
    pub size: f32,
}
impl Tile {
    fn new(rect: [f32; 4], text: impl AsRef<str>, bg: u32, focused: bool) -> Self {
        Self {
            rect,
            label: text.as_ref().chars().take(360).collect(),
            bg,
            foreground: crate::ink::native(if bg == 0 { PANEL } else { bg }),
            focused,
            lines: 1,
            center: false,
            size: 0.011,
        }
    }
    fn center(mut self) -> Self {
        self.center = true;
        self
    }
    fn dim(mut self) -> Self {
        // Preserve the hierarchy of secondary labels without using grey ink.
        self.size *= 0.95;
        self
    }
    fn lines(mut self, n: i32) -> Self {
        self.lines = n;
        self
    }
    fn size(mut self, n: f32) -> Self {
        self.size = n;
        self
    }
    pub fn pixels(&self, width: i32, height: i32) -> [i32; 4] {
        let [l, t, r, b] = self.rect;
        let edge = |v: f32, max: i32| ((v * max as f32).round() as i32).clamp(0, max);
        let x = edge(l, width).min(width - 1);
        let y = edge(t, height).min(height - 1);
        [
            x,
            y,
            (edge(r, width) - x).max(1),
            (edge(b, height) - y).max(1),
        ]
    }
}

pub struct GuideView<'a> {
    pub grid: &'a Grid,
    pub browser: &'a Browser,
    pub cache: &'a Cache,
    pub member: &'a Member,
    pub now: i64,
    pub label: fn(i64, bool) -> (String, String),
    pub note: &'a str,
}
impl GuideView<'_> {
    fn stamp(&self, t: i64) -> (String, String) {
        (self.label)(t, locale::english(self.member.settings.language))
    }
    fn t<'a>(&self, s: &'a str) -> &'a str {
        locale::label(self.member.settings.language, s)
    }
    pub fn layout(&self, width: f32) -> Vec<Tile> {
        let mut tiles = Vec::with_capacity(56);
        let grid = self.grid;
        if let Some(detail) = &grid.archive {
            tiles.push(Tile::new([0.04, 0.04, 0.96, 0.96], "", DARK, false));
            tiles.push(
                Tile::new(
                    [0.06, 0.067, 0.94, 0.14],
                    format!(
                        "{}     ·     {}",
                        self.t("Guide TV"),
                        self.member.title(&detail.channel)
                    ),
                    0,
                    false,
                )
                .size(0.016),
            );
            if let Some(list) = &detail.list {
                self.archive(&mut tiles, list);
            } else {
                tiles.push(
                    Tile::new([0.06, 0.17, 0.94, 0.84], self.t("Chargement…"), CARD, false)
                        .center(),
                );
            }
            tiles.push(
                Tile::new(
                    [0.06, 0.89, 0.94, 0.94],
                    if self.note.is_empty() {
                        if locale::english(self.member.settings.language) {
                            "↑ ↓ Programmes     ← → Days     ● Now     Back"
                        } else {
                            "↑ ↓ Émissions     ← → Journées     ● Maintenant     Retour"
                        }
                    } else {
                        self.t(self.note)
                    },
                    0,
                    false,
                )
                .center()
                .dim(),
            );
            return tiles;
        }
        let left = Grid::inset(width);
        let right = 1. - left;
        let axis = left + (right - left) * 0.162 / 0.904;
        let focus = |v| grid.focus == v;
        tiles.push(Tile::new(
            [left - 0.017, 0.04, right + 0.017, 0.96],
            "",
            DARK,
            false,
        ));
        tiles.push(
            Tile::new(
                [left + 0.036, 0.068, right - 0.104, 0.119],
                self.t("Guide TV"),
                0,
                false,
            )
            .size(0.016),
        );
        for (i, (x, label)) in [
            (left, "‹"),
            (right - 0.094, "‹"),
            (right - 0.061, "◷"),
            (right - 0.028, "›"),
        ]
        .into_iter()
        .enumerate()
        {
            let tile = Tile::new(
                [x, 0.071, x + 0.028, 0.118],
                label,
                CARD,
                focus(Focus::Header(i)),
            )
            .center()
            .size(0.016);
            tiles.push(if grid.enabled(i) { tile } else { tile.dim() });
        }
        let mut start = left;
        for (i, end) in grid
            .day_edges((width, locale::english(self.member.settings.language)))
            .into_iter()
            .enumerate()
        {
            let day = self.stamp(grid.days[i]).0;
            let name = match i {
                0 => self.t("Aujourd’hui"),
                1 => self.t("Demain"),
                _ => day.split_whitespace().next().unwrap_or(&day),
            };
            tiles.push(
                Tile::new(
                    [start, 0.134, end - 0.005, 0.181],
                    name,
                    if i == grid.day() { ACTIVE } else { CARD },
                    focus(Focus::Day(i)),
                )
                .center()
                .size(0.0105),
            );
            start = end;
        }
        tiles.push(Tile::new([left, 0.193, axis, 0.226], self.t("Chaînes"), 0, false).dim());
        for i in 0..4 {
            let x = axis + (right - axis) * (i as f32) / 4.;
            tiles.push(
                Tile::new(
                    [x, 0.193, x + (right - axis) / 4., 0.226],
                    self.stamp(grid.start + i * 1800).1,
                    0,
                    false,
                )
                .dim(),
            );
        }
        let mut caption = format!(
            "{} – {} / {}",
            grid.first() + 1,
            grid.last(),
            grid.channels.len()
        );
        for slot in grid.first()..grid.last() {
            let Some(ch) = grid.item(self.browser, slot) else {
                continue;
            };
            let y = 0.235 + 0.071 * (slot - grid.first()) as f32;
            let row_focus = |c| slot == grid.slot && focus(Focus::Row(c));
            let selected = grid.channels[slot] == self.browser.selected;
            tiles.push(Tile::new(
                [left, y, axis - 0.005, y + 0.065],
                self.member.title(ch),
                if selected { ACTIVE } else { CARD },
                row_focus(0),
            ));
            let rows = self.cache.rows(ch, self.now, false);
            let mut shown = false;
            // Keep space for full-sized listings and the focused programme,
            // even when a feed supplies hundreds of very short interludes.
            let mut space = 20usize.saturating_sub(
                cells(rows.unwrap_or_default(), grid.start)
                    .filter(|c| c.width >= 5.)
                    .count(),
            );
            for (i, cell) in cells(rows.unwrap_or_default(), grid.start).enumerate() {
                let chosen = row_focus(i + 1);
                // Keep JNI work bounded even for malformed schedules with a
                // programme every second. The focused entry always survives.
                if cell.width < 5. && !chosen {
                    if space == 0 {
                        continue;
                    }
                    space -= 1;
                }
                let x = axis + (right - axis) * (cell.left / 100.) as f32;
                let end = axis + (right - axis) * ((cell.left + cell.width) / 100.) as f32;
                let p = cell.row;
                let time = self.stamp(p.start).1;
                if chosen && cell.width < 12. {
                    caption = format!("{time} – {}  ·  {}", self.stamp(p.end).1, p.title);
                }
                let bg = if p.start <= self.now && self.now < p.end {
                    LIVE
                } else {
                    CARD
                };
                tiles.push(
                    Tile::new(
                        [x, y, end.min(right), y + 0.065],
                        if cell.width < 2.5 {
                            "•".into()
                        } else if cell.width < 5. {
                            p.title.clone()
                        } else {
                            format!("{time}\n{}", p.title)
                        },
                        bg,
                        chosen,
                    )
                    .lines(if cell.width < 5. { 1 } else { 2 }),
                );
                shown = true;
            }
            if !shown {
                let msg = if rows.is_none() && !grid.failed.contains(&slot) {
                    "Chargement…"
                } else {
                    "Programme non communiqué"
                };
                tiles.push(Tile::new([axis, y, right, y + 0.065], self.t(msg), CARD, false).dim());
            }
        }
        tiles.push(
            Tile::new(
                [left, 0.883, left + 0.028, 0.929],
                "‹",
                CARD,
                focus(Focus::Footer(false)),
            )
            .center()
            .size(0.016),
        );
        tiles.push(
            Tile::new(
                [left + 0.04, 0.883, right - 0.04, 0.929],
                if self.note.is_empty() {
                    &caption
                } else {
                    self.t(self.note)
                },
                0,
                false,
            )
            .center(),
        );
        tiles.push(
            Tile::new(
                [right - 0.028, 0.883, right, 0.929],
                "›",
                CARD,
                focus(Focus::Footer(true)),
            )
            .center()
            .size(0.016),
        );
        tiles
    }
    fn archive(&self, tiles: &mut Vec<Tile>, b: &Browser) {
        let Some(item) = b.current() else {
            return;
        };
        let title = |name: &str| {
            name.split_once("  ·  ")
                .map_or_else(|| name.to_owned(), |(_, value)| value.to_owned())
        };
        let Some(&(a, z)) = b.broadcasts.get(b.selected) else {
            return;
        };
        let (day, hour) = self.stamp(a);
        let action = if item.url.is_empty() {
            if z <= self.now {
                "Replay indisponible"
            } else {
                "Programme à venir"
            }
        } else if item.kind == Kind::Live {
            "OK　Regarder le direct"
        } else {
            "OK　Voir le replay"
        };
        tiles.push(
            Tile::new(
                [0.06, 0.155, 0.35, 0.234],
                format!("{day}   {hour} – {}", self.stamp(z).1),
                CARD,
                false,
            )
            .dim(),
        );
        tiles.push(
            Tile::new([0.06, 0.25, 0.35, 0.40], title(&item.title), 0, false)
                .lines(3)
                .size(0.014),
        );
        tiles.push(
            Tile::new([0.06, 0.407, 0.35, 0.76], &item.description, 0, false)
                .lines(10)
                .dim(),
        );
        tiles.push(
            Tile::new(
                [0.06, 0.78, 0.35, 0.872],
                self.t(action),
                if item.url.is_empty() { CARD } else { ACTIVE },
                false,
            )
            .center(),
        );
        let first = b
            .selected
            .saturating_sub(4)
            .min(b.matches.len().saturating_sub(9));
        for (i, &(a, z)) in b.broadcasts.iter().enumerate().skip(first).take(9) {
            let ep = &b.catalog.items[i];
            let y = 0.156 + (i - first) as f32 * 0.719 / 9.;
            let status = if a <= self.now && self.now < z {
                "Direct"
            } else if z <= self.now && ep.url.is_empty() {
                "Terminé"
            } else if ep.url.is_empty() {
                "À venir"
            } else {
                "Replay"
            };
            let (day, hour) = self.stamp(a);
            let name = format!(
                "{day}  {hour} – {}     ·     {}     ·     {}",
                self.stamp(z).1,
                title(&ep.title),
                self.t(status)
            );
            tiles.push(Tile::new(
                [0.37, y, 0.94, y + 0.073],
                name,
                if i == b.selected { ACTIVE } else { CARD },
                i == b.selected,
            ));
        }
    }
}
