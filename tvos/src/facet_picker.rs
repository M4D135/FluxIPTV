//! TV counterpart of the desktop country and language popover. Only the
//! controls in this sheet participate in focus while the catalogue stays put.
use super::*;
use dock_core::discovery::fold;

impl Tv {
    pub fn filter_facets(&mut self, query: String) {
        let d = &mut self.desk;
        let needle = fold(query.trim());
        d.facet_query = query;
        d.facet_rows = d
            .facets
            .iter()
            .enumerate()
            .filter(|(_, (code, _))| {
                needle.is_empty()
                    || fold(code).contains(&needle)
                    || fold(facet_name(code, d.tab == 1)).contains(&needle)
            })
            .map(|(i, _)| i)
            .collect();
        if d.screen == Panel::Facets {
            d.extra_page = 0;
        }
    }

    pub fn facet_picker(&mut self) {
        let c = self.canvas;
        let page = self.desk.extra_page;
        let start = page * PAGE;
        let count = self.desk.facet_rows.len();
        let visible = count.saturating_sub(start).min(PAGE);
        let pages = count.div_ceil(PAGE);
        let live = self.desk.tab == 1;
        let edge = self.library.settings.edge % 5;
        let x = if edge == 2 { 208. } else { 58. };
        let h = 264. + (visible.max(1) as f64) * 55.;
        let anchor: f64 = if edge == 1 {
            357.
        } else if live {
            298.
        } else {
            229.
        };
        let y = anchor.min(if edge == 0 { 900. } else { 1026. } - h);
        let width = 498.;
        let left = x + 17.;
        let inner = width - 34.;
        let title = if live {
            "Rechercher un pays"
        } else {
            "Rechercher une langue"
        };
        panel(c, rect(0., 0., 1920., 1080.), 0, 0.12, 0.);
        let sheet = chrome(c, rect(x, y, width, h), 0x09101a, 0.93, 24., !is_hd());
        stroke(sheet, 0xffffff, 0.28, 1.4);
        lines(
            c,
            rect(left + 4., y + 6., inner - 66., 52.),
            title,
            28.,
            0.48,
            INK,
            1,
        );
        self.glyph(
            rect(x + width - 61., y + 10., 43., 43.),
            8,
            "Fermer",
            "xmark",
        );
        self.input(
            0,
            rect(left, y + 66., inner - 68., 51.),
            "Rechercher",
            &self.desk.facet_query.clone(),
            false,
            29,
        );
        v!(self.fields[0],"setFont:",Obj=>font(23.,0.13));
        self.glyph(
            rect(x + width - 69., y + 66., 51., 51.),
            360,
            "Rechercher",
            "magnifyingglass",
        );
        let all = if live {
            "Tous les pays"
        } else {
            "Toutes les langues"
        };
        let total: usize = self.desk.facets.iter().map(|(_, n)| n).sum();
        let mut top = y + 131.;
        for n in 0..=visible {
            let (tag, name, code, amount, selected) = if n == 0 {
                (363, all, "", total, self.desk.selected_facets.is_empty())
            } else {
                let (code, amount) = self.desk.facets[self.desk.facet_rows[start + n - 1]];
                (
                    99 + n as isize,
                    facet_name(code, live),
                    code,
                    amount,
                    self.desk.selected_facets.contains(code),
                )
            };
            let b = self.hit(rect(left, top, inner, 49.), tag, name);
            paint(b, 0xffffff, if selected { 0.17 } else { 0.077 }, 12.);
            lines(
                b,
                rect(15., 0., inner - 164., 49.),
                name,
                22.,
                if selected { 0.45 } else { 0.1 },
                INK,
                1,
            );
            let qty = lines(
                b,
                rect(inner - 146., 0., 92., 49.),
                &amount.to_string(),
                19.,
                0.08,
                MUTE,
                1,
            );
            v!(qty,"setTextAlignment:",isize=>2);
            let icon = if selected {
                "checkmark.circle.fill"
            } else {
                "circle"
            };
            image(
                b,
                rect(inner - 39., 11., 27., 27.),
                symbol(icon, if selected { desktop::TEAL } else { MUTE }),
                true,
            );
            let state = if selected { "Coché" } else { "Non coché" };
            v!(b,"setAccessibilityValue:",Obj=>ui(state));
            if !code.is_empty() {
                v!(b,"setAccessibilityLabel:",Obj=>string(&format!("{name}, {amount}")));
            }
            top += 55.;
        }
        if visible == 0 {
            center(lines(
                c,
                rect(left, top, inner, 48.),
                "Aucun résultat",
                22.,
                0.12,
                MUTE,
                1,
            ));
            top += 55.;
        }
        top += 6.;
        if pages > 1 {
            if page > 0 {
                self.glyph(rect(left, top, 52., 52.), 41, "Précédent", "chevron.left");
            }
            center(lines(
                c,
                rect(left + 58., top, 98., 52.),
                &format!("{} / {pages}", page + 1),
                20.,
                0.25,
                INK,
                1,
            ));
            if page + 1 < pages {
                self.glyph(
                    rect(left + 162., top, 52., 52.),
                    42,
                    "Suivant",
                    "chevron.right",
                );
            }
        }
        let offset = if pages > 1 { 237. } else { 0. };
        let apply = self.hit(
            rect(left + offset, top, inner - offset, 52.),
            364,
            "Appliquer",
        );
        paint(apply, desktop::TEAL, 1., 14.);
        center(lines(
            apply,
            rect(0., 0., inner - offset, 52.),
            "Appliquer",
            23.,
            0.46,
            0x08181a,
            1,
        ));
    }
}
