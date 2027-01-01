//! All coordinates are in the same 1920 × 1080 reference space. D-pad,
//! native taps and the local renderer use the same menu indices.
use super::*;
use crate::{backup::Preview, house::House, storage::Scan};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Library,
    Sources,
    Files,
    Locations,
    Directory,
    Classify,
    Backup,
    Restore,
}
pub struct Sheet<'a> {
    pub layout: Layout,
    pub title: &'a str,
    pub subtitle: &'a str,
    pub hint: &'a str,
    pub time: &'a str,
    pub rows: &'a [&'a str],
    pub selected: usize,
    pub house: &'a House,
    pub scan: Option<&'a Scan>,
    pub preview: Option<&'a Preview>,
    pub preview_page: usize,
}
#[derive(Clone, Copy)]
struct Rect(usize, usize, usize, usize);
impl Rect {
    fn style(self) -> String {
        let Self(x, y, w, h) = self;
        format!("left:calc({x} * var(--u));top:calc({y} * var(--u));width:calc({w} * var(--u));height:calc({h} * var(--u))")
    }
}
impl Layout {
    fn rect(self, index: usize, focus: usize, len: usize, bar: &Bar) -> Option<Rect> {
        use Layout::*;
        if index >= len {
            return None;
        }
        Some(match self {
            Library => match index {
                0 => Rect(311, 31, 608, 55),
                1 => Rect(1514, 113, 333, 70),
                i if i < 2 + bar.resume.len() => Rect(72 + (i - 2) * 451, 269, 424, 230),
                i if i == 2 + bar.resume.len() => Rect(1650, 511, 192, 60),
                i if i < len.saturating_sub(8) => {
                    Rect(72 + (i - 3 - bar.resume.len()) * 224, 588, 201, 293)
                }
                i => Rect(379 + (i + 8 - len) * 147, 923, 137, 129),
            },
            Sources => match index {
                0..=2 => Rect(864, 208 + index * 130, 874, 112),
                3..=4 => Rect(864, 696 + (index - 3) * 130, 874, 112),
                5 => Rect(124, 727, 542, 73),
                _ => Rect(124, 822, 542, 65),
            },
            Files | Locations | Directory => {
                if index / 8 != focus / 8 {
                    return None;
                }
                Rect(585, 198 + (index % 8) * 94, 1210, 78)
            }
            Classify => match index {
                0 => Rect(1450, 61, 385, 68),
                1..=3 => Rect(609 + (index - 1) * 394, 459, 371, 171),
                4 => Rect(608, 657, 719, 70),
                5 => Rect(1151, 803, 216, 72),
                _ => Rect(1395, 803, 400, 72),
            },
            Backup => match index {
                0 => Rect(1393, 244, 381, 74),
                1 => Rect(550, 807, 564, 76),
                2 => Rect(1148, 807, 626, 76),
                _ => Rect(1390, 926, 391, 56),
            },
            Restore => match index {
                0 => Rect(510, 815, 228, 76),
                i if i == focus.max(1) => Rect(760, 815, 651, 76),
                _ => return None,
            },
        })
    }
    pub fn touch(
        self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        focus: usize,
        len: usize,
        bar: &Bar,
    ) -> Option<usize> {
        let scale = (width / 1920.).min(height / 1080.);
        let x = (x - 0.5) * width / scale + 960.;
        let y = (y - 0.5) * height / scale + 540.;
        (0..len).find(|&i| {
            self.rect(i, focus, len, bar)
                .is_some_and(|Rect(l, t, w, h)| {
                    x >= l as f32 && x < (l + w) as f32 && y >= t as f32 && y < (t + h) as f32
                })
        })
    }
    pub fn step(self, focus: usize, len: usize, key: i32, bar: &Bar) -> usize {
        if len == 0 {
            return 0;
        }
        let delta = match key {
            19 | 21 => -1,
            20 | 22 => 1,
            92 | 166 => -8,
            93 | 167 => 8,
            _ => 0,
        };
        let sequential = focus.saturating_add_signed(delta).min(len - 1);
        match self {
            Self::Library if matches!(key, 19..=22) => {
                let k = 2 + bar.resume.len();
                let dock = len.saturating_sub(8);
                let mut spans = vec![(0, 2), (2, k), (k, k + 1), (k + 1, dock), (dock, len)];
                spans.retain(|(a, b)| a < b);
                let Some(row) = spans.iter().position(|&(a, b)| (a..b).contains(&focus)) else {
                    return focus;
                };
                let (a, b) = spans[row];
                if matches!(key, 21 | 22) {
                    return sequential.clamp(a, b - 1);
                }
                let (na, nb) = spans[row.saturating_add_signed(delta).min(spans.len() - 1)];
                na + ((2 * (focus - a) + 1) * (nb - na) / (2 * (b - a))).min(nb - na - 1)
            }
            Self::Sources => match (key, focus) {
                (21, 0..=4) => 5,
                (22, 5 | 6) => 3,
                _ => sequential,
            },
            Self::Backup => match (key, focus) {
                (19, 1 | 2) => 0,
                (20, 1 | 2) => 3,
                (19, 3) => 2,
                _ => sequential,
            },
            Self::Classify => match (key, focus) {
                (19, 1..=3) => 0,
                (20, 1..=3) => 4,
                (19, 5 | 6) => 4,
                _ => sequential,
            },
            _ => sequential,
        }
    }
}
fn panel(out: &mut String, rect: Rect, class: &str, html: &str) {
    let _ = write!(
        out,
        "<div class='dp-box {class}' style='{}'>{html}</div>",
        rect.style()
    );
}
fn text(out: &mut String, rect: Rect, style: &str, label: &str) {
    panel(out, rect, style, &format!("<span>{}</span>", escape(label)))
}
const DOCK: [(&str, &str); 8] = [
    ("stack", "#09b9df"),
    ("movie", "#ff793b"),
    ("series", "#8f54da"),
    ("folder", "#398eee"),
    ("live", "#4a73ad"),
    ("search", "#17aa8a"),
    ("star", "#ecaa2e"),
    ("gear", "#697789"),
];

impl UI<'_> {
    pub(super) fn library(&self, s: Sheet) -> String {
        use Layout::*;
        let mut out = format!(
            "<style>{}</style><section id='dp-frame'><div id='dp-stage'>",
            include_str!("library.css")
        );
        let len = s.rows.len();
        if matches!(s.layout, Library | Sources) {
            out.push_str(VIBE);
            if s.layout == Library { out.push_str(WAVE); }
            text(&mut out, Rect(72, 34, 224, 45), "brand", "VIBE PLAYER");
            if s.layout == Sources {
                text(&mut out, Rect(320, 35, 800, 48), "name", &self.member.name)
            }
            text(&mut out, Rect(995, 34, 851, 46), "time", s.time);
        }
        match s.layout {
            Library => {
                text(
                    &mut out,
                    Rect(72, 101, 1358, 90),
                    "headline",
                    "Bibliothèque",
                );
                if self.bar.resume.is_empty() {
                    panel(
                        &mut out,
                        Rect(72, 239, 1770, 232),
                        "panel empty",
                        &format!(
                            "{}<div><b>À reprendre</b><small>{}</small></div>",
                            icon("playbox"),
                            if self.member.settings.private {
                                "Lecture privée activée"
                            } else {
                                "Reprenez ici la lecture d’un film commencé."
                            }
                        ),
                    );
                } else {
                    text(&mut out, Rect(72, 201, 1040, 54), "sub", "À reprendre")
                }
                let label = if self.bar.additions.iter().any(|&i| {
                    self.browser
                        .catalog
                        .items
                        .get(i)
                        .is_some_and(|it| it.added_on.is_some())
                }) {
                    "Ajouts récents"
                } else {
                    "À découvrir"
                };
                text(&mut out, Rect(72, 515, 1040, 54), "sub", label);
                if self.bar.additions.is_empty() {
                    let message = if self.member.locations.is_empty() {
                        "Ouvrez la télévision ou ajoutez une source de films et de séries."
                            .to_string()
                    } else {
                        format!(
                            "{} dossiers disponibles dans Dossiers",
                            self.member.locations.len()
                        )
                    };
                    text(&mut out, Rect(72, 603, 1710, 110), "body", &message);
                }
                panel(&mut out, Rect(351, 914, 1218, 148), "panel", "")
            }
            Sources => {
                panel(
                    &mut out,
                    Rect(126, 268, 114, 106),
                    "big-icon",
                    &icon("folder"),
                );
                text(
                    &mut out,
                    Rect(126, 398, 680, 90),
                    "headline",
                    "Ajouter une source",
                );
                panel(
                    &mut out,
                    Rect(126, 510, 623, 151),
                    "body",
                    "<span>Retrouvez vos films, vos séries et vos vidéos, où qu’ils soient.</span>",
                );
                panel(&mut out, Rect(823, 111, 956, 877), "panel", "");
                text(&mut out, Rect(865, 145, 780, 48), "eyebrow", "BIBLIOTHÈQUE");
                text(
                    &mut out,
                    Rect(865, 629, 780, 48),
                    "eyebrow",
                    "AUTRES SOURCES",
                );
            }
            Files | Locations | Directory | Classify => {
                panel(&mut out, Rect(47, 32, 461, 923), "panel", "");
                panel(
                    &mut out,
                    Rect(83, 65, 387, 61),
                    "side",
                    &format!("{}<b>DOSSIERS</b>", icon("folder")),
                );
                let (title, subtitle) = if let Some(scan) =
                    s.scan.filter(|_| matches!(s.layout, Directory | Classify))
                {
                    (scan.root.title.as_str(), scan.root.origin.label())
                } else {
                    (s.title, "Bibliothèque")
                };
                text(
                    &mut out,
                    Rect(560, 46, if s.layout == Classify { 845 } else { 1242 }, 82),
                    "headline",
                    title,
                );
                text(&mut out, Rect(562, 133, 1264, 50), "body", subtitle);
                panel(&mut out, Rect(554, 202, 1280, 723), "panel", "");
                text(&mut out, Rect(87, 149, 386, 59), "eyebrow", "EMPLACEMENTS");
                text(&mut out, Rect(86, 222, 381, 85), "sub", subtitle);
                text(
                    &mut out,
                    Rect(87, 330, 375, 144),
                    "body",
                    if s.layout == Directory {
                        s.subtitle
                    } else {
                        s.hint
                    },
                );
                if let Some(scan) = s.scan.filter(|_| s.layout == Classify) {
                    text(
                        &mut out,
                        Rect(610, 245, 1010, 67),
                        "sub",
                        "Classer ce dossier",
                    );
                    text(
                        &mut out,
                        Rect(611, 312, 1150, 60),
                        "body",
                        &format!("{} vidéos trouvées", scan.visible().count()),
                    );
                    text(
                        &mut out,
                        Rect(611, 389, 1150, 57),
                        "eyebrow",
                        "TYPE DE CONTENU",
                    );
                    text(&mut out, Rect(611, 722, 1160, 65), "body", s.hint);
                } else if len > 8 {
                    text(
                        &mut out,
                        Rect(588, 976, 1089, 54),
                        "body",
                        &format!("{} / {}     ·     Page + / −", s.selected + 1, len),
                    );
                }
            }
            Backup => {
                panel(&mut out, Rect(47, 41, 401, 957), "panel", "");
                text(&mut out, Rect(83, 78, 330, 48), "side", "RÉGLAGES");
                for (i, key) in [
                    "Sources",
                    "Apparence",
                    "Graphismes",
                    "Dock",
                    "Télécommande",
                    "Vidéo",
                    "Réseau",
                    "Audio et sous-titres",
                    "Bibliothèque",
                    "Profils",
                    "Diagnostic",
                ]
                .iter()
                .enumerate()
                {
                    text(
                        &mut out,
                        Rect(68, 166 + i * 69, 357, 62),
                        if i == 8 { "rail active" } else { "rail" },
                        key,
                    );
                }
                text(
                    &mut out,
                    Rect(500, 49, 1330, 97),
                    "headline",
                    "Profils et sauvegarde",
                );
                panel(&mut out, Rect(500, 181, 1330, 192), "panel", "");
                text(
                    &mut out,
                    Rect(542, 202, 716, 43),
                    "eyebrow",
                    "PROFILS SUR CET APPAREIL",
                );
                let count = s.house.others.len() + 1;
                let mut names = std::iter::once(self.member)
                    .chain(&s.house.others)
                    .take(4)
                    .map(|p| p.name.as_str())
                    .collect::<Vec<_>>()
                    .join("     ·     ");
                if count > 4 {
                    names.push_str(&format!("     + {}", count - 4))
                }
                text(&mut out, Rect(548, 257, 800, 72), "sub", &names);
                panel(&mut out, Rect(500, 407, 1330, 515), "panel", "");
                panel(
                    &mut out,
                    Rect(550, 441, 1200, 81),
                    "cloud",
                    &format!("{}<b>Google Drive</b>", icon("server")),
                );
                text(&mut out, Rect(551, 527, 1227, 76), "body", s.hint);
                text(
                    &mut out,
                    Rect(551, 615, 1088, 46),
                    "eyebrow",
                    "CONTENU DE LA SAUVEGARDE",
                );
                text(
                    &mut out,
                    Rect(551, 664, 1246, 57),
                    "body",
                    "Profils et réglages     ·     Favoris et listes     ·     Reprises de lecture",
                );
                text(&mut out,Rect(551,719,1246,62),"fine","Les identifiants, les autorisations de dossiers et le code parental restent ici.");
            }
            Restore => {
                panel(&mut out, Rect(448, 119, 1024, 840), "panel", "");
                text(
                    &mut out,
                    Rect(511, 169, 905, 75),
                    "headline",
                    "Restaurer les profils",
                );
                if let Some(data) = s.preview {
                    let summaries = data.summaries();
                    let date = data.library["exportedAt"]
                        .as_str()
                        .unwrap_or("")
                        .split('T')
                        .next()
                        .unwrap_or("");
                    text(
                        &mut out,
                        Rect(510, 251, 920, 52),
                        "body",
                        &format!(
                            "{} profils     ·     {}     ·     Page {}/{}",
                            summaries.len(),
                            date,
                            s.preview_page + 1,
                            summaries.len().div_ceil(3)
                        ),
                    );
                    for (n, (name, f, l, r)) in summaries
                        .iter()
                        .skip(3 * s.preview_page)
                        .take(3)
                        .enumerate()
                    {
                        panel(
                            &mut out,
                            Rect(508, 333 + n * 103, 904, 90),
                            "summary",
                            &format!(
                                "<b>{}</b><small>{f} favoris · {l} listes · {r} reprises</small>",
                                escape(name)
                            ),
                        );
                    }
                    text(&mut out, Rect(509, 652, 926, 53), "fine", s.hint);
                    text(&mut out, Rect(509, 704, 926, 80), "body", s.subtitle);
                    if summaries.len() > 3 || len > 2 {
                        text(
                            &mut out,
                            Rect(504, 903, 925, 41),
                            "fine",
                            "Page ±    Profils      ·      ← →    Choisir le rattachement",
                        );
                    }
                }
            }
        }
        for (i, label) in s.rows.iter().enumerate() {
            let Some(rect) = s.layout.rect(i, s.selected, len, self.bar) else {
                continue;
            };
            let mut style = "control";
            let mut html = format!("<span>{}</span>", escape(label));
            match s.layout {
                Library => {
                    let k = 2 + self.bar.resume.len();
                    if i >= len.saturating_sub(8) {
                        let slot = i + 8 - len;
                        style = "dock-icon";
                        let (glyph, tint) = DOCK[slot];
                        html = format!(
                            "<div style='--tint:{tint}'>{}</div><span>{}</span>",
                            icon(glyph),
                            escape(label)
                        )
                    } else if i == 0 {
                        style = "profile";
                        html = format!("{}<span>{}</span>", icon("home"), escape(label))
                    } else if i == 1 {
                        html = format!("{}<span>{}</span>", icon("plus"), escape(label))
                    } else if i != k {
                        let resume = i < k;
                        let idx = if resume {
                            self.bar.resume[i - 2]
                        } else {
                            self.bar.additions[i - k - 1]
                        };
                        if let Some(item) = self.browser.catalog.items.get(idx) {
                            style = "poster";
                            html = self.tile_art(item);
                            let name = self.title(item);
                            if resume {
                                if let Some(mark) = self.member.library.history.get(&item.id) {
                                    let percent = mark
                                        .at
                                        .saturating_mul(100)
                                        .checked_div(mark.length)
                                        .unwrap_or_default()
                                        .min(100);
                                    let left = mark.length.saturating_sub(mark.at).div_ceil(60000);
                                    let _=write!(html,"<div class='fade'></div><div class='caption'><b>{name}</b><small>{left} min restantes</small></div><div class='progress-bar' style='width:{percent}%'></div>");
                                }
                                if i == s.selected {
                                    let _ = write!(
                                        html,
                                        "<div class='play-disc'>{}</div>",
                                        icon("play")
                                    );
                                }
                            } else if html.is_empty() {
                                html = format!("<b>{name}</b>")
                            }
                        }
                    }
                }
                Sources if i < 5 => {
                    let (glyph, hint) = [
                        ("folder", "Vidéos et dossiers sur cet appareil"),
                        ("file", "Disque externe ou clé USB"),
                        ("server", "Dossiers partagés proposés par Android"),
                        ("link", "Adresse vidéo ou liste de lecture"),
                        ("live", "Serveur, identifiant et mot de passe"),
                    ][i];
                    style = "source-control";
                    html = format!(
                        "{}<div><b>{}</b><small>{hint}</small></div>{}",
                        icon(glyph),
                        escape(label),
                        icon("next")
                    );
                }
                Classify if (1..=3).contains(&i) => {
                    style = "class-control";
                    html = format!(
                        "{}<span>{}</span>",
                        icon(["movie", "series", "playbox"][i - 1]),
                        escape(label)
                    );
                }
                Restore if i > 0 => {
                    html = format!("<span>{}</span>", escape(label));
                }
                Files | Locations | Directory => style = "list-control",
                _ => {}
            }
            let class = format!("{style} {}", if i == s.selected { "focus" } else { "" });
            panel(&mut out, rect, &class, &html)
        }
        out.push_str("</div></section>");
        out
    }
}
