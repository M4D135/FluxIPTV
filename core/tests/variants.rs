use dock_core::*;

fn source() -> Source {
    Source::parse("https://tv.invalid/get.php?username=u&password=p").unwrap()
}
fn station(n: u32, title: &str, guide: &str) -> Item {
    Item {
        id: format!("{}:live:{n}", source().id()),
        title: title.into(),
        group: "FR | France".into(),
        guide_id: guide.into(),
        url: format!("https://media.invalid/{n}"),
        ..Default::default()
    }
}

// Shape of the ten distinct replies in the Mac diagnostic, with fake
// identifiers, programme text, stream numbers and host.
fn catalogue() -> Vec<Item> {
    let mut list = vec![];
    for (offset, name, key) in [(0, "TF1", "one"), (5, "France 4", "four")] {
        for (i, suffix) in ["HEVC VIP", "4K", "4K", "UHD", "4K"]
            .into_iter()
            .enumerate()
        {
            list.push(station(
                offset + i as u32,
                &format!("FR | {name} {suffix}"),
                match i {
                    0 => "placeholder",
                    4 => "",
                    _ => key,
                },
            ));
        }
    }
    list
}

#[test]
fn ten_variants_fill_four_empty_schedules_without_changing_playback_or_archive_rights() {
    let list = catalogue();
    for (i, it) in list.iter().enumerate() {
        let mut calls = Vec::new();
        let alternatives = guide_variants(&list, it, |_| true);
        let rows = channel_guide_or_variants_with(&source(), it, &alternatives, |url| {
            assert!(url.contains("player_api.php?"));
            let id = url
                .split("stream_id=")
                .nth(1)
                .unwrap()
                .split('&')
                .next()
                .unwrap()
                .parse::<usize>()
                .unwrap();
            calls.push(id);
            let data = match id {
                1..=3 => r#"[{"title":"Magazine 1","start_timestamp":100,"stop_timestamp":400}]"#,
                6..=8 => r#"[{"title":"Court 4","start_timestamp":100,"stop_timestamp":220}]"#,
                _ => r#"{"epg_listings":[]}"#,
            };
            Ok((url.into(), data.as_bytes().into()))
        })
        .unwrap();
        assert_eq!(calls[0], i);
        assert!(calls.iter().all(|n| n / 5 == i / 5));
        assert_eq!(calls.len(), if matches!(i % 5, 0 | 4) { 3 } else { 1 });
        assert_eq!(rows[0].title, if i < 5 { "Magazine 1" } else { "Court 4" });
        assert_eq!(it.url, format!("https://media.invalid/{i}"));
        assert!(replay_url(&source(), it, &rows[0], 600).is_none());
    }
}

#[test]
fn unique_guide_ids_and_profile_boundaries_win_over_name_matching() {
    let mut items = catalogue();
    let first = &items[0];
    assert!(guide_variants(&items, first, |_| false).is_empty());
    assert!(guide_variants(&items, first, |it| it.id == first.id).is_empty());
    assert!(guide_variants(&items[..4], first, |_| true).is_empty());
    assert_eq!(guide_variants(&items, first, |_| true).len(), 2);
    items[1].guide_id = "conflict".into();
    assert!(guide_variants(&items, &items[0], |_| true).is_empty());
    assert!(guide_variants(&items, &items[4], |_| true).is_empty());
    let mut other = station(11, "France 4 HD", "four");
    other.id = "unrelated:live:11".into();
    let mut wrong_zone = station(12, "France 4 HD", "four");
    wrong_zone.guide_timezone = "Europe/Paris".into();
    let duplicate = items[7].clone();
    let options = guide_variants(
        &[other, wrong_zone, duplicate.clone(), duplicate],
        &items[6],
        |_| true,
    );
    assert_eq!(options.len(), 1);
    assert_eq!(options[0].id, items[7].id);
}

#[test]
fn no_substrings_regional_editions_or_delayed_programmes() {
    for name in [
        "TF1 Séries Films",
        "TF1+1",
        "TF1 ＋1",
        "TF1 Suisse",
        "TF1 Info",
        "TF10",
        "TF1 1h",
        "France 40",
        "France 24",
        "France 4 +2",
        "France 4 Replay",
        "France 4 Belgique",
        "FR| France 4 kids",
    ] {
        assert_eq!(national_station(&station(1, name, "")), None, "{name}");
    }
    let mut it = station(1, "FR | TF 1 FHD", "a");
    assert_eq!(national_station(&it), Some("TF1"));
    for group in [
        "BE | Bruxelles",
        "FR | Suisse",
        "FR | Différé",
        "FR | Europe +1",
        "FR | International",
    ] {
        it.group = group.into();
        assert_eq!(national_station(&it), None, "{group}");
    }
    it.group = "France".into();
    it.kind = Kind::Movie;
    assert_eq!(national_station(&it), None);
}

#[test]
fn refusal_or_failed_guide_does_not_trigger_a_variant_request() {
    let list = catalogue();
    let alternatives = guide_variants(&list, &list[0], |_| true);
    for failure in ["HTTP 401", "HTTP 403", "HTTP 429", "offline"] {
        let mut calls = 0;
        let result = channel_guide_or_variants_with(&source(), &list[0], &alternatives, |url| {
            calls += 1;
            assert!(url.contains("stream_id=0"));
            Err(failure.into())
        });
        assert!(result.is_err());
        assert_eq!(calls, if failure == "offline" { 2 } else { 1 });
    }
    let mut calls = 0;
    let result = channel_guide_or_variants_with(&source(), &list[0], &alternatives, |url| {
        calls += 1;
        if calls == 3 {
            return Err("HTTP 429".into());
        }
        Ok((url.into(), b"[]".to_vec()))
    });
    assert_eq!(result.unwrap_err(), "HTTP 429");
    assert_eq!(calls, 3);
}
