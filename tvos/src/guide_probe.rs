//! Offline tvOS simulator fixture. Parse actual API formats and exercise the
//! guide actions with native focus. Playback always uses the local test MOV.
use super::*;
use dock_core::{channel_guide_with, load_with, parse_xmltv};
use serde_json::json;

const SHOWS: [[&str; 4]; 7] = [
    [
        "Édition spéciale",
        "Fenêtre sur le littoral",
        "Traversée nocturne",
        "Carnet des îles",
    ],
    [
        "Le refuge",
        "Voyages en altitude",
        "La route des cols",
        "Dans le massif",
    ],
    ["Les halles", "À table", "Le fournil", "Côté jardin"],
    [
        "Au fil de l’eau",
        "Le grand large",
        "Les marins",
        "L’archipel",
    ],
    [
        "Sur le terrain",
        "La finale",
        "Résumé du match",
        "Dans les vestiaires",
    ],
    [
        "Nuit étoilée",
        "Cartes du ciel",
        "Autour de Saturne",
        "La nuit des étoiles",
    ],
    [
        "Galerie",
        "L’atelier",
        "Lignes et couleurs",
        "La salle des portraits",
    ],
];
const CHANNELS: [&str; 7] = [
    "Horizon",
    "Atlas",
    "Saveurs",
    "Rivages",
    "Stade",
    "Observatoire",
    "Culture",
];
const DESCRIPTION: &str = "Les gardiens du phare observent la marée.";
fn xml(instant: i64) -> String {
    use chrono::{DateTime, FixedOffset};
    DateTime::from_timestamp(instant, 0)
        .unwrap()
        .with_timezone(&FixedOffset::east_opt(3600).unwrap())
        .format("%Y%m%d%H%M%S %z")
        .to_string()
}

// Two minutes occupy less than 24 points on the full two-hour guide.
// Use a title longer than a single preview line and a neighbouring title
// that is also a localized menu label.
const SHORT: &str = "Les dernières nouvelles de la côte et des îles de l’Atlantique — les gardiens du phare, les équipes de sauvetage et les pêcheurs racontent la tempête de cette nuit et les opérations prévues avant le retour de la marée haute";
pub fn check_short(host: Obj, short: bool) {
    let label = o!(host,"viewWithTag:",isize=>-7211);
    assert!(!label.is_null());
    let name = if short { SHORT } else { "Réglages" };
    assert_eq!(rust_string(o!(label, "text")), name);
    assert_eq!(rust_string(o!(label, "accessibilityLabel")), name);
    let bounds = send!(label,"bounds";Rect);
    let count = send!(label,"numberOfLines";isize);
    assert_eq!(count, if short { 2 } else { 1 });
    v!(label,"setNumberOfLines:",isize=>0);
    let need = send!(label,"sizeThatFits:",Point=>Point{x:bounds.w,y:2048.};Point);
    v!(label,"setNumberOfLines:",isize=>count);
    assert!(need.y <= bounds.h && need.x <= bounds.w);
    if short {
        assert!(need.y > 27., "le titre doit réellement occuper deux lignes");
        eprintln!("PASS titre intégral de deux minutes, {} caractères, {count} lignes, hauteur {:.1} sur {:.1}",name.chars().count(),need.y,bounds.h);
    }
}

impl Tv {
    pub fn short_slot(&mut self) {
        let t = now();
        let start = t - 30;
        let shows = [
            (start - 1800, start, "Édition spéciale"),
            (start, start + 120, SHORT),
            (start + 120, start + 3720, "Réglages"),
        ]
        .into_iter()
        .map(|(start, end, title)| Programme {
            start,
            end,
            title: title.into(),
            category: "Journal".into(),
            description: DESCRIPTION.into(),
        })
        .collect();
        self.guide.install_channel(self.selection, shows, t);
    }

    pub fn exercise_guide(&mut self) {
        assert!(arg("--test-theatre"));
        self.library.settings.preview = 2;
        self.library.engine = 1;
        let t = now();
        let xtream = arg("--xtream");
        let s = if xtream {
            Source::parse("https://tv.invalid/player_api.php?username=demo&password=demo").unwrap()
        } else {
            Source::Playlist("https://tv.invalid/list.m3u".into())
        };
        let channels = CHANNELS
            .iter()
            .enumerate()
            .map(|(n, name)| {
                json!({
                    "stream_id":101+n,"name":name,"num":101+n,"tv_archive":1,"tv_archive_duration":2
                })
            })
            .collect::<Vec<_>>();
        let mut catalog = if xtream {
            load_with(&s, |url| {
                let v = if !url.contains("&action=") {
                    json!({"user_info":{"auth":1},"server_info":{"timezone":"Europe/Paris"}})
                } else if url.ends_with("action=get_live_streams") {
                    json!(channels)
                } else {
                    json!([])
                };
                Ok((url.into(), serde_json::to_vec(&v).unwrap()))
            })
            .unwrap()
        } else {
            Catalog {
                items: CHANNELS
                    .iter()
                    .enumerate()
                    .map(|(n, name)| Item {
                        id: format!("demo_tv_{n}"),
                        url: "demo".into(),
                        title: name.to_string(),
                        guide_id: format!("guide.{n}"),
                        channel_number: Some(101 + n as u32),
                        ..Default::default()
                    })
                    .collect(),
                guide_url: None,
            }
        };
        if xtream {
            let mut probe = catalog.items[..3].to_vec();
            for (item, title) in probe
                .iter_mut()
                .zip(["FR: TF1 4K", "FR: TF1 HD", "FR: TF1 +1"])
            {
                item.title = title.into();
                item.group = "FR | TNT".into();
            }
            let original = &probe[0];
            let allowed =
                self.library
                    .schedule_access()
                    .schedule_variants(&s.id(), &probe, original);
            assert_eq!(allowed.len(), 1);
            let mut calls = 0;
            let response=dock_core::channel_guide_or_variants_with(&s,original,&allowed,|url|{
                calls+=1;
                let data=if url.contains("stream_id=101"){
                    json!({"epg_listings":[]})
                } else {
                    assert!(url.contains("stream_id=102"));
                    json!({"epg_listings":[{"title":"Émission HD","start_timestamp":t-600,"stop_timestamp":t+600}]})
                };
                Ok((url.into(),serde_json::to_vec(&data).unwrap()))
            }).unwrap();
            assert_eq!(calls, 3);
            assert_eq!(response.len(), 1);
            assert_eq!(response[0].title, "Émission HD");
            assert_eq!(original.url, catalog.items[0].url);
            assert_eq!(original.id, catalog.items[0].id);
            eprintln!(
                "PASS guide absent sur la variante 4K, grille HD, identifiant et flux 4K inchangés"
            );
        }
        let mut schedules = epg::Schedules::default();
        let mut guide = String::from("<tv>");
        for (i, item) in catalog.items.iter_mut().enumerate() {
            let mut list = vec![];
            let first = t - 600 - i as i64 * 90;
            let times = [
                first - 2100,
                first,
                t + 1200 + i as i64 * 300,
                t + 3000 + i as i64 * 240,
                t + 7800,
            ];
            for (j, &title) in SHOWS[i].iter().enumerate() {
                let (a, b) = (times[j], times[j + 1]);
                if xtream {
                    list.push(json!({"title":title,"description":DESCRIPTION,"category":"Documentaire","start_timestamp":a,"stop_timestamp":b}));
                } else {
                    guide.push_str(&format!(r#"<programme channel="guide.{i}" start="{}" stop="{}"><title>{title}</title><desc>{DESCRIPTION}</desc><category>Documentaire</category></programme>"#,xml(a),xml(b)));
                }
            }
            if xtream {
                let mut count = 0;
                let rows = channel_guide_with(&s, item, |url| {
                    count += 1;
                    let reply = if count == 1 {
                        assert!(url.contains("action=get_simple_data_table"));
                        json!({"epg_listings":[]})
                    } else {
                        assert!(url.contains("action=get_short_epg"));
                        assert!(url.contains("limit=24"));
                        json!({"epg_listings":list})
                    };
                    Ok((url.into(), serde_json::to_vec(&reply).unwrap()))
                })
                .unwrap();
                assert_eq!(count, 2);
                if i == 0 {
                    let mut attempts = 0;
                    let result = channel_guide_with(&s, item, |url| {
                        assert!(url.contains("action=get_simple_data_table"));
                        attempts += 1;
                        Err("HTTP 429".into())
                    });
                    assert!(result.as_ref().is_err_and(|error| epg::asks_to_wait(error)));
                    assert_eq!(attempts, 1);
                    schedules.refused(t);
                    assert!(schedules.resting(t + 19) && !schedules.resting(t + 20));
                    eprintln!(
                        "PASS HTTP 429, une seule requête, reprise autorisée après 20 secondes"
                    );
                }
                schedules.install_channel(i, rows, t);
            }
        }
        if !xtream {
            guide.push_str("</tv>");
            let parsed = parse_xmltv(guide.as_bytes()).unwrap();
            assert_eq!(parsed.schedules.len(), 7);
            schedules.install_xml(parsed, t);
        }
        self.source_id = s.id();
        self.source_name = if xtream {
            "Fournisseur Xtream de démonstration"
        } else {
            "Guide XMLTV de démonstration"
        }
        .into();
        self.source = Some(s);
        let index = Index::from_catalog(&catalog, &self.source_id);
        self.install(catalog, index);
        self.guide = schedules;
        self.switch(11);
        if arg("--test-short-programme") {
            self.short_slot();
            self.select(19);
            assert_eq!(self.desk.screen, Panel::Guide);
            let short = self.focused_tag;
            assert!(short >= 1100);
            let button = self.control(short);
            assert!(send!(button,"bounds";Rect).w < 36.);
            assert!(rust_string(o!(button, "accessibilityLabel")).contains(SHORT));
            check_short(self.canvas, true);
            self.focus_tag(short + 1);
            check_short(self.canvas, false);
            self.focus_tag(short);
            check_short(self.canvas, true);
            eprintln!("PASS créneau court dans le catalogue et retour du focus");
            return;
        }
        self.select(19);
        assert_eq!(self.desk.screen, Panel::Guide);
        assert_eq!(
            self.schedule()[self.program].title,
            "Fenêtre sur le littoral"
        );
        assert_eq!(self.schedule()[self.program].start, t - 600);
        self.select(1005);
        self.select(1003);
        v!(self.fields[0],"setText:",Obj=>string("horizon traversee"));
        self.select(1001);
        assert!(!self.control(1100).is_null());
        self.select(1100);
        assert_eq!(self.schedule()[self.program].title, "Traversée nocturne");
        assert!(self.replay_item(self.program).is_none());
        self.back();
        assert_eq!(self.desk.screen, Panel::Guide);
        if !arg("--search") {
            self.select(1002);
            self.select(1004);
        }
        if xtream {
            let url = self.replay_item(0).expect("replay").url;
            assert!(
                url.contains("/timeshift/") && url.contains("/35/") && url.ends_with("/101.ts")
            );
            self.select(1006);
            // First visible programme of the previous time window.
            self.select(1100);
            assert_eq!(self.desk.screen, Panel::Programme);
            assert_eq!(self.schedule()[self.program].title, "Édition spéciale");
            assert!(!self.control(356).is_null());
            eprintln!("PASS Xtream guide complet vide, guide court, replay 35 min, programme futur interdit");
            if arg("--play-replay") {
                self.select(356);
                assert_eq!(self.item().title, "Édition spéciale");
                self.recorded = false;
            }
        } else {
            if !arg("--search") {
                self.open_guide();
                let [_, title, summary] = self.layout.guide_preview.expect("aperçu du guide");
                assert_eq!(rust_string(o!(title, "text")), "Fenêtre sur le littoral");
                assert_eq!(rust_string(o!(summary, "text")), DESCRIPTION);
                eprintln!("PASS aperçu du programme en cours et du résumé");
            }
            eprintln!("PASS XMLTV horodatage +0100, sept chaînes, recherche sans accents, navigation jour et retour");
        }
    }
}
