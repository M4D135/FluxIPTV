//! Per-stream HLS reserve. Only a bounded list of fingerprints and times is
//! kept in this tab, never the addresses (which may contain credentials).
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::collections::VecDeque;

const WINDOW: i64 = 10 * 60 * 1000;
const LIMIT: usize = 256;
type Stream = [u8; 32];

#[derive(Default)]
struct Cuts(VecDeque<(Stream, i64)>);

impl Cuts {
    fn recent(&mut self, stream: Stream, now: i64, add: bool) -> usize {
        self.0
            .retain(|(_, at)| (0..WINDOW).contains(&now.saturating_sub(*at)));
        if add {
            if self.0.len() == LIMIT {
                self.0.pop_front();
            }
            self.0.push_back((stream, now));
        }
        self.0
            .iter()
            .filter(|(id, _)| *id == stream)
            .take(8)
            .count()
    }
}
thread_local! {
    static CUTS: RefCell<Cuts> = RefCell::default();
}

pub(super) fn note(url: &str) {
    CUTS.with_borrow_mut(|cuts| {
        cuts.recent(Sha256::digest(url).into(), super::now(), true);
    });
}

pub(super) fn reserve(url: &str, live: bool, cache: u32) -> (u32, u32) {
    let count =
        CUTS.with_borrow_mut(|cuts| cuts.recent(Sha256::digest(url).into(), super::now(), false));
    policy(live, cache, count)
}

fn policy(live: bool, cache: u32, count: usize) -> (u32, u32) {
    // stream-policy.mjs uses an extra step after each pair of cuts. Apply
    // its growth to the chosen reserve, retaining the user's fast/stable
    // preset and any larger allowance already granted during a reconnect.
    let seconds = if live { [2, 3, 5, 8] } else { [3, 5, 8, 12] };
    let step = seconds[(count / 2).min(3)];
    let extra = (step - seconds[0]) * if live { 4 } else { 2 };
    let sync = if step >= 5 { 4 } else { 3 };
    (cache.saturating_add(extra).clamp(3, 120), sync)
}

#[test]
fn hls_uses_the_selected_reserve_and_increases_after_pairs_of_cuts() {
    assert_eq!(policy(true, 6, 0), (6, 3));
    assert_eq!(policy(true, 18, 1), (18, 3));
    assert_eq!(policy(true, 18, 2), (22, 3));
    assert_eq!(policy(true, 18, 4), (30, 4));
    assert_eq!(policy(true, 18, 6), (42, 4));
    assert_eq!(policy(false, 18, 1).0, 18);
    assert_eq!(policy(false, 18, 2).0, 22);
    assert_eq!(policy(false, 18, 4).0, 28);
    assert_eq!(policy(false, 18, 8).0, 36);
    assert_eq!(policy(false, 110, 99).0, 120);
}

#[test]
fn cuts_are_isolated_bounded_and_forgotten_after_ten_minutes() {
    let mut cuts = Cuts::default();
    for at in 0..400 {
        cuts.recent([1; 32], at, true);
    }
    assert_eq!(cuts.0.len(), LIMIT);
    assert_eq!(cuts.recent([1; 32], 400, false), 8);
    assert_eq!(cuts.recent([2; 32], 400, false), 0);
    assert_eq!(cuts.recent([1; 32], 398 + WINDOW, false), 1);
    assert_eq!(cuts.recent([1; 32], 399 + WINDOW, false), 0);
    cuts.recent([2; 32], 500 + WINDOW, true);
    assert_eq!(cuts.recent([2; 32], WINDOW, false), 0);
}
