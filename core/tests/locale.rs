use dock_core::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct LiveFixture {
    category: String,
    code: Option<String>,
}
#[test]
fn original_country_parity_corpus() {
    let cases: Vec<LiveFixture> = serde_json::from_str(include_str!("fixtures/pays.json")).unwrap();
    for case in cases {
        let item = Item {
            group: case.category,
            ..Default::default()
        };
        assert_eq!(
            country(&item),
            case.code.unwrap_or_default(),
            "{}",
            item.group
        )
    }
}
#[test]
fn historical_label_semantics() {
    for (group, code) in [
        ("FR - Cinéma", "fr"),
        ("FRANCE SÉRIES 4K", "fr"),
        ("4K-AMZ", "unclassified"),
        ("IN CINEMA", "unclassified"),
        ("NO LIMIT", "unclassified"),
        ("LATINO", "es"),
        ("SKY DE", "de"),
        ("VOSTFR", "vo"),
        ("KOREAN DRAMA", "ko"),
        ("NO - Film", "no"),
        ("SE - Film", "sv"),
        ("Türkiye", "tr"),
        ("ENGLISH SERIES (TR)", "en"),
        ("EN", "en"),
        ("MULTI", "mul"),
        ("AMAZON DOCU-SERIES", "unclassified"),
    ] {
        assert_eq!(
            language(&Item {
                group: group.into(),
                kind: Kind::Movie,
                ..Default::default()
            }),
            code,
            "{group}"
        );
    }
    assert_eq!(language_name("fr"), "Français");
    assert_eq!(country_name("FR"), "France");
    let row = |title: &str| Item {
        title: title.into(),
        kind: Kind::Movie,
        ..Default::default()
    };
    let c = Catalog {
        items: vec![
            row("4K-FR - A"),
            row("It - Chapter Two"),
            row("4K-FR - B"),
            row("4K-FR - C"),
        ],
        ..Default::default()
    };
    assert_eq!(locale_index(&c), ["fr", "unclassified", "fr", "fr"]);
}
