use super::*;
use dock_core::Catalog;
use std::time::Instant;

fn movies() -> Browser {
    let items = [
        ("Voyage (2019) HD", "mp4"),
        ("Voyage (2019) UHD", "mkv"),
        ("Voyage (2019) VF", "mp4"),
        ("Voyage (2019) VO", "m3u8"),
        ("Voyage (1977) UHD", "mp4"),
        ("Voyage (2019) IMAX", "mp4"),
        ("Voyage (2019) VOSTFR", "mp4"),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (title, ext))| Item {
        kind: Kind::Movie,
        title: title.into(),
        id: format!("movie:{index}"),
        url: if index == 6 {
            "file:///unavailable.mp4".into()
        } else {
            format!("https://example.invalid/{index}.{ext}?value=hidden")
        },
        ..Default::default()
    })
    .collect();
    Browser::new(
        Catalog {
            items,
            guide_url: None,
        },
        false,
    )
}

#[test]
fn offer_only_unused_permitted_encodes_for_the_current_playback() {
    let browser = movies();
    let mut profile = Member::new("Maison", false);
    assert!(browser.choose_variant(&mut profile, "films", Some(1)));
    let chosen = browser.effective(&profile, "films").unwrap();
    let mut player = Play::new(chosen.clone(), 245_000, Instant::now());
    player.duration = 550_000;
    profile.record(&browser.catalog.items[0], 250_000, 551_000, 1);
    profile.record(&browser.catalog.items[2], 100_000, 551_001, 2);
    let mut recovery = Recovery::default();
    recovery.fail(&player, "films");
    let offers = recovery.choices(&browser, &profile, "films");
    assert_eq!(
        offers.iter().map(|c| c.at).collect::<Vec<_>>(),
        [245_000, 0, 0]
    );
    assert!(offers[0].label(2).contains("mp4 · Reprendre à 0:04:05"));
    assert!(offers[1].label(1).contains("Play from"));
    assert!(!offers[0].label(2).contains("hidden"));
    assert!(recovery.choices(&browser, &profile, "other").is_empty());
    assert_eq!(
        browser.resume(&profile, "films", &browser.catalog.items[0]),
        100_000
    );
    profile.record(&browser.catalog.items[2], 200_000, 560_000, 3);
    assert_eq!(
        browser.resume(&profile, "films", &browser.catalog.items[0]),
        250_000
    );
    profile.hidden.insert("movie:2".into());
    assert_eq!(recovery.choices(&browser, &profile, "films").len(), 2);
    profile.child = true;
    profile
        .allowed
        .extend(["movie:0".to_owned(), "movie:1".to_owned()]);
    assert_eq!(recovery.choices(&browser, &profile, "films").len(), 1);
    let other = Play::new(offers[0].item.clone(), 245_000, Instant::now());
    recovery.fail(&other, "films");
    assert!(recovery.choices(&browser, &profile, "films").is_empty());
    assert_eq!(browser.effective(&profile, "films").unwrap().id, "movie:1");
    assert_eq!(browser.selected, 0);
}

#[test]
fn unknown_durations_start_fresh_and_guide_or_live_failures_offer_no_movie() {
    let mut browser = movies();
    let mut profile = Member::new("Maison", false);
    profile.record(&browser.catalog.items[1], 50_000, 550_000, 1);
    let mut p = Play::new(browser.catalog.items[0].clone(), 0, Instant::now());
    let mut recovery = Recovery::default();
    for (pos, duration, expected) in [
        (0, 550_000, 0),
        (500, 550_000, 0),
        (1000, 550_000, 1000),
        (548_000, 550_000, 0),
        (12_000, 0, 0),
        (12_000, 560_000, 0),
        (12_000, 550_000, 12_000),
    ] {
        p.position = pos;
        p.duration = duration;
        recovery.fail(&p, "scope");
        assert_eq!(
            recovery.choices(&browser, &profile, "scope")[0].at,
            expected
        );
    }
    profile.settings.private = true;
    assert_eq!(recovery.choices(&browser, &profile, "scope")[0].at, 0);
    profile.settings.private = false;
    browser.selected = 4;
    assert!(recovery.choices(&browser, &profile, "scope").is_empty());
    browser.selected = 0;
    for kind in [Kind::Live, Kind::Episode, Kind::Series] {
        p.item.kind = kind;
        recovery.fail(&p, "scope");
        assert!(recovery.choices(&browser, &profile, "scope").is_empty());
    }
}

#[test]
fn version_dialog_taps_detect_the_correct_page_and_reject_margins() {
    for width in [960., 1280., 1600., 1920., 3840.] {
        let view = (width, width * 9. / 16.);
        let em = (0.0112f32 * width).clamp(14., 20.);
        for count in 1..16 {
            for selected in 0..count {
                let first = selected / 6 * 6;
                let visible = (count - first).min(6);
                for row in 0..visible {
                    let center =
                        0.5 + (4.8 - visible as f32 * 1.55 + row as f32 * 3.1) * em / view.1;
                    assert_eq!(touch(count, selected, 0.5, center, view), Some(first + row));
                    assert_eq!(touch(count, selected, 0.02, center, view), None);
                }
                assert_eq!(touch(count, selected, 0.5, 0.01, view), None);
            }
        }
    }
}

#[test]
fn confirmation_survives_reordering_but_rejects_stale_profiles_sources_and_movies() {
    let b = movies();
    let mut m = Member::new("Maison", false);
    let req = Request::new(&b, "source", Some(&b.catalog.items[1]));
    let reset = Request::new(&b, "source", None);
    let mut catalog = b.catalog;
    catalog.items.swap(1, 2);
    let mut b = Browser::new(catalog, false);
    assert!(!req.clone().apply(&b, &mut m, "other"));
    m.hidden.insert("movie:1".into());
    assert!(!req.clone().apply(&b, &mut m, "source"));
    m.hidden.clear();
    assert!(req.apply(&b, &mut m, "source"));
    assert_eq!(b.effective(&m, "source").unwrap().id, "movie:1");
    b.selected = 4;
    assert!(!reset.clone().apply(&b, &mut m, "source"));
    assert!(m.versions.contains("movie:1"));
    b.selected = 0;
    assert!(reset.apply(&b, &mut m, "source"));
    assert!(m.versions.is_empty());
}

#[test]
fn recovery_skips_the_failed_address_and_duplicates_without_leaking_links() {
    let mut b = movies();
    b.catalog.items[1].url = b.catalog.items[0].url.clone();
    b.catalog.items[3].url = b.catalog.items[2].url.clone();
    let m = Member::new("Maison", false);
    let mut r = Recovery::default();
    let play = Play::new(b.catalog.items[0].clone(), 0, Instant::now());
    r.fail(&play, "source");
    let offers = r.choices(&b, &m, "source");
    assert_eq!(offers.len(), 1);
    assert_eq!(offers[0].item.id, "movie:2");
    assert!(!offers[0].label(2).contains("hidden"));
    for (x, y, w, h) in [
        (f32::NAN, 0.6, 1280., 720.),
        (0.5, f32::NAN, 1280., 720.),
        (0.5, 0.6, 0., 720.),
        (0.5, 0.6, 1280., f32::INFINITY),
    ] {
        assert_eq!(touch(3, 0, x, y, (w, h)), None);
    }
}
