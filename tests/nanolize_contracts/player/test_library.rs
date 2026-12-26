use dock_iptv_sdk::playback::{Bookmark, Library};
use std::collections::{BTreeMap, BTreeSet};

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("record_limits", record_limits),
        ("replace_and_ignore", replace_and_ignore),
        ("resume_cutoffs", resume_cutoffs),
        ("favorite_toggles", favorite_toggles),
    ]
}

fn record_limits() {
    let mut library = Library::default();
    assert!(library.history.is_empty());
    assert_eq!(library.resume("missing"), 0);

    library.record("", 6_000, 30_000, 1);
    library.record("short", 1_000, 1_000, 2);
    library.record("early", 999, 1_001, 3);
    library.record("past", 1_002, 1_001, 4);
    assert!(library.history.is_empty());

    library.record("short", 1_000, 1_001, 0);
    library.record("end", u64::MAX, u64::MAX, u64::MAX);
    assert_eq!(
        library.history,
        BTreeMap::from([
            (
                "short".into(),
                Bookmark {
                    at: 1_000,
                    length: 1_001,
                    seen: 0
                }
            ),
            (
                "end".into(),
                Bookmark {
                    at: u64::MAX,
                    length: u64::MAX,
                    seen: u64::MAX
                }
            ),
        ])
    );
    assert_eq!(library.resume("short"), 0);
    assert_eq!(library.resume("end"), 0);
}

fn replace_and_ignore() {
    let mut library = Library::default();
    library.record("a", 19_723, 54_000, 11);
    library.record("b", 9_000, 30_000, 12);
    assert_eq!(library.resume("a"), 19_723);
    library.record("a", 7_200, 39_001, 10);
    for (at, length) in [(0, 39_001), (999, 10_000), (1_000, 1_000), (10_001, 10_000)] {
        library.record("a", at, length, 99);
        assert_eq!(
            library.history["a"],
            Bookmark {
                at: 7_200,
                length: 39_001,
                seen: 10
            }
        );
        assert_eq!(library.resume("a"), 7_200);
    }

    library.record("a", 39_001, 39_001, 15);
    assert_eq!(library.resume("a"), 0);
    assert_eq!(
        library.history["a"],
        Bookmark {
            at: 39_001,
            length: 39_001,
            seen: 15
        }
    );
    assert_eq!(library.resume("b"), 9_000);
    assert_eq!(library.history.len(), 2);
}

fn resume_cutoffs() {
    let mut library = Library::default();
    for (at, length, expected) in [
        (4_999, 20_000, 0),
        (5_000, 10_001, 5_000),
        (5_000, 10_000, 0),
        (15_001, 20_000, 0),
        (294_048, 300_049, 294_048),
        (294_049, 300_049, 0),
        (294_050, 300_049, 0),
        (u64::MAX / 2, u64::MAX, u64::MAX / 2),
    ] {
        library.record("movie", at, length, 7);
        assert_eq!(
            library.history["movie"],
            Bookmark {
                at,
                length,
                seen: 7
            }
        );
        assert_eq!(library.resume("movie"), expected, "at {at} of {length}");
    }
}

fn favorite_toggles() {
    let mut library = Library::default();
    assert!(library.favorites.is_empty());
    library.record("Été", 8_000, 20_000, 5);
    library.favorite("Été");
    library.favorite("été");
    library.favorite("");
    assert_eq!(
        library.favorites,
        BTreeSet::from(["Été".into(), "été".into(), "".into()])
    );
    library.favorite("Été");
    assert_eq!(library.favorites, BTreeSet::from(["été".into(), "".into()]));
    assert_eq!(library.resume("Été"), 8_000);
    library.favorite("");
    library.favorite("Été");
    library.record("Été", 20_000, 20_000, 6);
    assert_eq!(library.resume("Été"), 0);
    assert_eq!(
        library.favorites,
        BTreeSet::from(["Été".into(), "été".into()])
    );
}
