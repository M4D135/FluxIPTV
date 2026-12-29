//! Input mapping independent of JNI. Android supplies nanoseconds for touch
//! events. Physical Back, Escape, D-pad and OK always have a safe route.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub const ACTIONS: [(&str, i32); 16] = [
    ("Haut", 19),
    ("Bas", 20),
    ("Gauche", 21),
    ("Droite", 22),
    ("Valider", 23),
    ("Retour", 4),
    ("Changer de zone", ZONES),
    ("Lecture / pause", 85),
    ("Accueil", HOME),
    ("TV", LIVE),
    ("Films", MOVIES),
    ("Séries", SERIES),
    ("Favoris", FAVORITES),
    ("Recherche", 84),
    ("Réglages", SETTINGS),
    ("Dock", DOCK),
];
pub const PROFILES: [&str; 5] = [
    "Android · touches simples",
    "Télécommande multimédia",
    "Clavier",
    "Siri Remote tactile",
    "Siri Remote clickpad",
];
pub const DOCK: i32 = 1000;
pub const ZONES: i32 = 1001;
pub const HOME: i32 = 1002;
pub const LIVE: i32 = 1003;
pub const MOVIES: i32 = 1004;
pub const SERIES: i32 = 1005;
pub const FAVORITES: i32 = 1006;
pub const SETTINGS: i32 = 1007;
pub fn bindable(k: i32) -> bool {
    matches!(k,7..=16|29..=54|62|69|70|76|81|82|84..=90|92..=93|96..=110|126|127|165..=167|172|183..=186)
}
pub fn handles(k: i32) -> bool {
    bindable(k) || matches!(k, 4 | 19..=23 | 66 | 67 | 111)
}
/// Load printable keys through Android's keyboard layout only while typing.
/// D-pad, media keys and Back keep their ordinary meanings.
pub fn printable(k: i32) -> bool {
    matches!(k, 7..=18 | 29..=56 | 62 | 68..=77 | 81 | 144..=159 | 161..=163)
}
/// Page and media keys follow the order of the filtered list. Channel
/// rockers retain their own Android channel-up / channel-down meaning.
pub fn next_item(key: i32) -> Option<bool> {
    match key {
        20 | 87 | 93 | 166 => Some(true),
        19 | 88 | 92 | 167 => Some(false),
        _ => None,
    }
}
pub fn wheel(dx: f32, dy: f32) -> Option<i32> {
    if !dx.is_finite() || !dy.is_finite() || dx.abs().max(dy.abs()) < 0.01 {
        return None;
    }
    Some(if dx.abs() > dy.abs() {
        if dx > 0. {
            22
        } else {
            21
        }
    } else if dy > 0. {
        19
    } else {
        20
    })
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Remote {
    pub profile: u8,
    // Per profile: physical key -> action. Unknown entries are ignored.
    keys: BTreeMap<u8, BTreeMap<i32, usize>>,
}
impl Remote {
    pub fn name(&self) -> &'static str {
        PROFILES
            .get(self.profile as usize)
            .copied()
            .unwrap_or(PROFILES[0])
    }
    pub fn cycle(&mut self) {
        self.profile = (self.profile.saturating_add(1)) % 5;
    }
    pub fn reset(&mut self) {
        self.keys.remove(&self.profile);
    }
    pub fn bind(&mut self, key: i32, action: usize) -> bool {
        if !bindable(key) || action >= ACTIONS.len() {
            return false;
        }
        let keys = self.keys.entry(self.profile).or_default();
        if keys.get(&key) == Some(&action) {
            keys.remove(&key);
            return true;
        }
        if keys.values().filter(|&&a| a == action).count() >= 6 {
            return false;
        }
        keys.insert(key, action);
        true
    }
    pub fn labels(&self, index: usize) -> String {
        self.keys
            .get(&self.profile)
            .into_iter()
            .flatten()
            .filter_map(|(k, &i)| (i == index && bindable(*k)).then(|| k.to_string()))
            .collect::<Vec<_>>()
            .join(", ")
    }
    pub fn map(&self, key: i32) -> i32 {
        if key == 111 {
            return 4;
        }
        if !bindable(key) {
            return key;
        }
        if let Some((_, action)) = self
            .keys
            .get(&self.profile)
            .and_then(|k| k.get(&key))
            .and_then(|&i| ACTIONS.get(i))
        {
            return *action;
        }
        match key {
            32 => DOCK,
            54 => ZONES,
            36 => HOME,
            48 => LIVE,
            34 => MOVIES,
            47 => SERIES,
            50 => FAVORITES,
            76 => 84,
            46 => SETTINGS,
            62 => 85,
            _ => key,
        }
    }
}
#[derive(Default)]
pub struct Touch(Option<(f32, f32, i64, bool)>);
#[derive(Debug, PartialEq)]
pub enum Gesture {
    Swipe(i32),
    Tap(f32, f32, bool),
}
impl Touch {
    pub fn input(&mut self, action: i32, x: f32, y: f32, nanos: i64) -> Option<Gesture> {
        if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
            self.0 = None;
            return None;
        }
        match action {
            0 => {
                self.0 = Some((x, y, nanos, false));
                None
            }
            1 | 2 => {
                let (sx, sy, t, moved) = self.0.take()?;
                let dx = x - sx;
                let dy = y - sy;
                let gap = nanos.checked_sub(t)?;
                if !(0..=4_000_000_000).contains(&gap) {
                    return None;
                }
                if action == 2 && (dx.abs().max(dy.abs()) < 0.08 || moved && gap < 120_000_000) {
                    self.0 = Some((sx, sy, t, moved));
                    return None;
                }
                if dx.abs().max(dy.abs()) >= 0.08 {
                    if action == 2 {
                        self.0 = Some((x, y, nanos, true));
                    } else if moved && gap < 120_000_000 {
                        return None;
                    }
                    let k = if dx.abs() > dy.abs() {
                        if dx > 0.0 {
                            22
                        } else {
                            21
                        }
                    } else if dy > 0.0 {
                        20
                    } else {
                        19
                    };
                    Some(Gesture::Swipe(k))
                } else if !moved && dx.abs().max(dy.abs()) <= 0.035 {
                    Some(Gesture::Tap(x, y, gap >= 550_000_000))
                } else {
                    None
                }
            }
            _ => {
                self.0 = None;
                None
            }
        }
    }
}
#[cfg(test)]
pub fn edge(side: u8, top: bool, key: i32, n: usize, count: usize, cols: usize) -> bool {
    match side {
        1 => key == 21 && n % cols == 0,
        2 => key == 22 && (n % cols == cols - 1 || n + 1 >= count),
        _ if top => key == 19 && n < cols,
        _ => key == 20 && n + cols >= count,
    }
}
/// Arrow towards content leaves a secondary dock. Along the bar the existing
/// left/right rules apply, including no wrap on held keys.
pub fn in_bar(side: u8, top: bool, key: i32) -> i32 {
    match (side, top, key) {
        (_, _, DOCK | ZONES) | (1, _, 22) | (2, _, 21) | (0, true, 20) | (0, false, 19) => 4,
        (1 | 2, _, 19) => 21,
        (1 | 2, _, 20) => 22,
        (1 | 2, _, 21 | 22) | (0, _, 19 | 20) => 0,
        _ => key,
    }
}
/// The library layout has six columns and two captioned rows. Legacy
/// side/top arrangements still use their original seven-column geometry.
pub fn library_poster_cell(x: f32, y: f32) -> Option<usize> {
    let x = x * 1920.;
    let y = y * 1080.;
    let col = (0..6).find(|n| {
        let l = 469. + *n as f32 * 234.;
        (l..l + 210.).contains(&x)
    })?;
    let row = (0..2).find(|n| {
        let t = 161. + *n as f32 * 389.;
        (t..t + 365.).contains(&y)
    })?;
    Some(row * 6 + col)
}
pub fn poster_cell(x: f32, y: f32) -> Option<usize> {
    let col = (0..7).find(|n| {
        let left = 0.1875 + *n as f32 * 0.1134;
        (left..left + 0.110).contains(&x)
    })?;
    let row = if (0.332..0.625).contains(&y) {
        0
    } else if (0.646..0.942).contains(&y) {
        1
    } else {
        return None;
    };
    Some(7 * row + col)
}
pub fn live_cell(x: f32, y: f32, selected: usize, count: usize) -> Option<usize> {
    let first = selected / 20 * 20;
    (0..20).find_map(|i| {
        let (left, top, w, h) = crate::preview::rectangle(i, 10000, 10000);
        let x = (x * 10000.) as i32;
        let y = (y * 10000.) as i32;
        (first + i < count
            && (left - 50..left + w + 50).contains(&x)
            && (top - 50..top + h + 520).contains(&y))
        .then_some(first + i)
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drag_repeats_without_clicking_on_release_and_wheel_follows_axis() {
        let mut t = Touch::default();
        assert_eq!(t.input(0, 0.1, 0.1, 0), None);
        assert_eq!(t.input(2, 0.12, 0.1, 1), None);
        assert_eq!(t.input(2, 0.2, 0.1, 2), Some(Gesture::Swipe(22)));
        assert_eq!(t.input(2, 0.4, 0.1, 3), None);
        assert_eq!(t.input(2, 0.5, 0.1, 150_000_000), Some(Gesture::Swipe(22)));
        assert_eq!(t.input(1, 0.5, 0.1, 200_000_000), None);
        assert_eq!(wheel(0., 1.), Some(19));
        assert_eq!(wheel(0., -1.), Some(20));
        assert_eq!(wheel(-1., 0.1), Some(21));
        assert_eq!(wheel(1., -0.5), Some(22));
        assert_eq!(wheel(f32::NAN, 1.), None);
        assert!(printable(29) && printable(77) && printable(151));
        assert!(!printable(4) && !printable(23) && !printable(85));
    }
    #[test]
    fn all_twelve_library_posters_and_their_captions_are_reachable() {
        for n in 0..12 {
            for y in [270., 504.] {
                assert_eq!(
                    library_poster_cell(
                        (574. + 234. * (n % 6) as f32) / 1920.,
                        (y + 389. * (n / 6) as f32) / 1080.
                    ),
                    Some(n)
                );
            }
        }
        assert_eq!(library_poster_cell(0.1, 0.5), None);
        assert_eq!(library_poster_cell(0.3, 0.9), None);
    }
    #[test]
    fn all_fourteen_poster_centres_only() {
        for n in 0..14 {
            assert_eq!(
                poster_cell(
                    0.24 + (n % 7) as f32 * 0.1134,
                    0.478 + (n / 7) as f32 * 0.314
                ),
                Some(n)
            );
        }
        assert_eq!(poster_cell(0.23, 0.64), None);
        assert_eq!(poster_cell(0.1, 0.75), None);
    }
    #[test]
    fn persisted_bindings_keep_back_and_separate_profiles() {
        let mut r = Remote::default();
        for k in [3, 4, 19, 23, 24, 25, 26, 66, 111] {
            assert!(!r.bind(k, 0))
        }
        assert_eq!(r.map(111), 4);
        assert!(r.bind(183, 15));
        assert_eq!(r.map(183), DOCK);
        assert!(r.bind(183, 12));
        assert_eq!(r.map(183), FAVORITES);
        for k in 29..34 {
            assert!(r.bind(k, 12))
        }
        assert!(!r.bind(34, 12));
        let mut r: Remote = serde_json::from_slice(&serde_json::to_vec(&r).unwrap()).unwrap();
        assert_eq!(r.map(183), FAVORITES);
        r.cycle();
        assert_eq!(r.map(183), 183);
        for _ in 0..4 {
            r.cycle();
        }
        assert_eq!(r.map(183), FAVORITES);
        r.reset();
        assert_eq!(r.map(183), 183);
        assert_eq!(r.map(32), DOCK);
    }
    #[test]
    fn dock_edge_and_return_are_inverse_for_each_placement() {
        for (side, top, key, back, row) in [
            (0, false, 20, 19, 19),
            (0, true, 19, 20, 2),
            (1, false, 21, 22, 10),
            (2, false, 22, 21, 14),
        ] {
            assert!(edge(side, top, key, row, 20, 5));
            assert_eq!(in_bar(side, top, back), 4);
            assert_eq!(in_bar(side, top, key), 0);
            assert_eq!(in_bar(side, top, DOCK), 4);
        }
        assert!(edge(0, false, 20, 14, 18, 5));
        assert!(!edge(0, false, 20, 12, 18, 5));
        assert_eq!(in_bar(1, false, 20), 22);
    }
    #[test]
    fn one_touch_one_command_and_no_accidental_select_for_cancel_or_multitouch() {
        let mut t = Touch::default();
        for a in [3, 5, 6] {
            t.input(0, 0.2, 0.2, 0);
            t.input(a, 0.2, 0.2, 10);
            assert_eq!(t.input(1, 0.2, 0.2, 100), None);
        }
        t.input(0, 0.2, 0.2, 0);
        assert_eq!(t.input(1, 0.4, 0.2, 10), Some(Gesture::Swipe(22)));
        assert_eq!(t.input(1, 0.4, 0.2, 10), None);
        t.input(0, 0.2, 0.2, 0);
        assert_eq!(
            t.input(1, 0.2, 0.2, 550_000_000),
            Some(Gesture::Tap(0.2, 0.2, true))
        );
        assert_eq!(live_cell(0.22, 0.2, 21, 35), Some(20));
        assert_eq!(live_cell(0.94, 0.8, 21, 35), None);
        assert_eq!(live_cell(0.1, 0.2, 0, 20), None);
        // Right edge of column 1 and left edge of column 2. Captions are
        // clickable without mapping the gutter to the previous programme.
        assert_eq!(live_cell(0.354, 0.28, 0, 20), Some(0));
        assert_eq!(live_cell(0.357, 0.28, 0, 20), None);
        assert_eq!(live_cell(0.36, 0.28, 0, 20), Some(1));
    }
}

#[cfg(test)]
mod playback_keys {
    use super::*;
    #[test]
    fn native_page_and_media_keys_follow_the_list_and_keep_android_volume_keys() {
        let mut remote = Remote::default();
        for (prev, next) in [(19, 20), (88, 87), (92, 93), (167, 166)] {
            assert_eq!(next_item(remote.map(prev)), Some(false));
            assert_eq!(next_item(remote.map(next)), Some(true));
        }
        for key in [40, 41, 43, 69, 70, 81] {
            assert!(handles(key) && printable(key));
            assert!(remote.bind(key, 7));
            assert_eq!(remote.map(key), 85);
        }
        assert!(!handles(24) && !handles(25));
        assert_eq!(next_item(85), None);
    }
}
