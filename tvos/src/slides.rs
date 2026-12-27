//! AppearanceStudio uses Apple's reference epoch. A turn is identified by
//! absolute time, so returning from playback never restarts the slideshow.
use crate::Options;
use serde::{Deserialize, Serialize};

pub const ALL: usize = 7;
pub const INTERVALS: [(i64, &str); 5] = [
    (15, "15 s"),
    (30, "30 s"),
    (60, "1 min"),
    (300, "5 min"),
    (900, "15 min"),
];
const APPLE_EPOCH: i64 = 978307200;

pub const ART: [(&str, &str, usize); 26] = [
    ("tv-1", "Salon néon 90", 1),
    ("tv-2", "Loft panoramique", 1),
    ("tv-3", "Régie de diffusion", 1),
    ("films-1", "Grande salle", 2),
    ("films-2", "Drive-in au crépuscule", 2),
    ("series-2", "Coin binge-watching", 3),
    ("series-3", "Bibliothèque des séries", 3),
    ("recherche-1", "Observatoire", 0),
    ("recherche-2", "Archives infinies", 0),
    ("recherche-3", "Phare dans la nuit", 0),
    ("reglages-1", "Cabine de projection", 5),
    ("reglages-2", "Salle des machines", 5),
    ("reglages-3", "Studio aux boutons", 5),
    ("direct-stade", "Soir de match à Marseille", 1),
    ("direct-regie", "Car de régie", 1),
    ("direct-studio", "En studio", 1),
    ("films-nocturne", "Tokyo sous la pluie", 2),
    ("series-enquete", "Le bureau de l’enquêteur", 3),
    ("series-cosmos", "Escale orbitale", 3),
    ("favoris-vinyles", "Bandes originales", 4),
    ("favoris-festival", "Palmarès", 6),
    ("favoris-bibliotheque", "Bibliothèque du cinéphile", 4),
    ("reglages-patch", "Console analogique", 5),
    ("store-1", "Boutique néon", 7),
    ("store-2", "Galerie de verre", 7),
    ("store-3", "Comptoir Art déco", 7),
];

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Automatic,
    Plain,
    Pictures,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Plan {
    pub mode: Mode,
    pub pictures: Vec<String>,
    pub interval: i64,
    pub shuffle: bool,
    pub cut: bool,
}
impl Default for Plan {
    fn default() -> Self {
        Self {
            mode: Mode::Automatic,
            pictures: vec![],
            interval: 60,
            shuffle: false,
            cut: false,
        }
    }
}

impl Options {
    pub fn plan(&self, space: usize) -> Option<&Plan> {
        self.slides.get(&space).or_else(|| self.slides.get(&ALL))
    }
    pub fn edit_plan(&mut self, space: usize) -> &mut Plan {
        let inherited = self.slides.get(&ALL).cloned().unwrap_or_default();
        self.slides.entry(space).or_insert(inherited)
    }
}

impl Plan {
    pub fn toggle(&mut self, name: &str) {
        if !ART.iter().any(|e| e.0 == name) {
            return;
        }
        if self.mode != Mode::Pictures {
            self.pictures.clear();
        }
        if let Some(position) = self.pictures.iter().position(|p| p == name) {
            self.pictures.remove(position);
        } else {
            self.pictures.push(name.to_owned());
        }
        self.mode = if self.pictures.is_empty() {
            Mode::Automatic
        } else {
            Mode::Pictures
        };
    }
    pub fn move_picture(&mut self, from: usize, to: usize) {
        if from < self.pictures.len() && to < self.pictures.len() {
            let name = self.pictures.remove(from);
            self.pictures.insert(to, name);
        }
    }
    pub fn picture(&self, space: usize, seconds: i64) -> Option<&'static str> {
        if self.mode == Mode::Plain {
            return None;
        }
        let mut frames = Vec::new();
        if self.mode == Mode::Pictures {
            for id in &self.pictures {
                if let Some(&(name, _, _)) = ART.iter().find(|e| e.0 == id) {
                    if !frames.contains(&name) {
                        frames.push(name);
                    }
                }
            }
        }
        if frames.is_empty() {
            frames.extend(ART.iter().filter(|e| e.2 == space).map(|e| e.0));
        }
        let count = frames.len() as i64;
        if count <= 1 {
            return frames.first().copied();
        }
        let step = if INTERVALS.iter().any(|p| p.0 == self.interval) {
            self.interval
        } else {
            60
        };
        let turn = seconds.saturating_sub(APPLE_EPOCH).div_euclid(step);
        let pos = turn.rem_euclid(count) as usize;
        if !self.shuffle || count <= 2 {
            return Some(frames[pos]);
        }
        let round = turn.div_euclid(count);
        let mut order = draw(round, frames.len());
        if order.first() == draw(round - 1, frames.len()).last() {
            order.swap(0, 1);
        }
        Some(frames[order[pos]])
    }
}

// Same deterministic shuffle as FluxBackdropPlan, including negative rounds.
fn draw(round: i64, count: usize) -> Vec<usize> {
    const STEP: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut order: Vec<_> = (0..count).collect();
    let mut state = (round as u64).wrapping_add(STEP);
    for i in (1..count).rev() {
        state = state.wrapping_add(STEP);
        let mut value = state;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^= value >> 31;
        order.swap(i, (value % (i as u64 + 1)) as usize);
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn screen_plan_inherits_then_detaches_and_survives_reload() {
        let mut options = Options::default();
        options.edit_plan(ALL).toggle("films-1");
        assert_eq!(options.plan(0).unwrap().picture(0, 0), Some("films-1"));
        let live = options.edit_plan(1);
        live.toggle("tv-2");
        live.move_picture(1, 0);
        live.interval = 15;
        let saved = serde_json::to_string(&options).unwrap();
        let mut options: Options = serde_json::from_str(&saved).unwrap();
        assert_eq!(
            options.plan(1).unwrap().picture(1, APPLE_EPOCH + 14),
            Some("tv-2")
        );
        assert_eq!(
            options.plan(1).unwrap().picture(1, APPLE_EPOCH + 15),
            Some("films-1")
        );
        assert_eq!(
            options.plan(2).unwrap().picture(2, APPLE_EPOCH),
            Some("films-1")
        );
        options.slides.remove(&1);
        assert_eq!(
            options.plan(1).unwrap().picture(1, APPLE_EPOCH),
            Some("films-1")
        );
    }
    #[test]
    fn unknown_pictures_and_invalid_intervals_fall_back_to_the_screen_art() {
        let mut plan = Plan {
            mode: Mode::Pictures,
            pictures: vec!["absent".into()],
            interval: 0,
            ..Plan::default()
        };
        assert_eq!(plan.picture(2, APPLE_EPOCH - 1), Some("films-nocturne"));
        assert_eq!(plan.picture(2, APPLE_EPOCH), Some("films-1"));
        assert_eq!(plan.picture(2, APPLE_EPOCH + 60), Some("films-2"));
        for space in 0..ALL {
            assert!(plan.picture(space, 0).is_some());
        }
        plan.mode = Mode::Plain;
        assert!(plan.picture(6, 0).is_none());
        plan.toggle("tv-3");
        plan.toggle("tv-3");
        assert!(plan.mode == Mode::Automatic);
    }
    #[test]
    fn shuffled_rounds_visit_each_picture_once_and_never_repeat_at_boundaries() {
        let plan = Plan {
            shuffle: true,
            ..Plan::default()
        };
        let mut last = None;
        for round in -20..20 {
            let mut seen = std::collections::BTreeSet::new();
            for n in 0..6 {
                let time = APPLE_EPOCH + (round * 6 + n) * 60;
                let frame = plan.picture(1, time);
                assert_ne!(frame, last);
                assert!(seen.insert(frame.unwrap()));
                assert_eq!(frame, plan.picture(1, time + 59));
                last = frame;
            }
        }
    }
}
