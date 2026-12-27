use super::*;
use crate::browse::{local, showroom, showroom_episodes};
fn capture(name: &str, html: &str) {
    if let Some(dir) = std::env::var_os("DOCK_ANDROID_SCREENS") {
        let path = std::path::Path::new(&dir).join(format!("{name}.html"));
        let root = std::path::Path::new("../web").canonicalize().unwrap();
        let html = html.replacen(
            "<head>",
            &format!("<head><base href='file://{}/'>", root.display()),
            1,
        );
        std::fs::write(path, html).unwrap();
    }
}
#[test]
fn same_historical_assets_and_markup_without_a_script_or_stream_url() {
    let p = Member::new("Maison", false);
    let mut b = Browser::new(showroom(), false);
    assert_eq!(b.matches.len(), 37);
    assert_eq!(showroom_episodes().len(), 192);
    assert!(showroom_episodes().iter().all(|i| local(&i.url)));
    let art = Map::new();
    let draw = |b: &Browser, screen| {
        UI {
            bar: &Bar::build(b, &p, "demo"),
            member: &p,
            browser: b,
            scope: "demo",
            note: "",
            art: &art,
            group: "",
            folder: None,
        }
        .render(screen)
    };
    let welcome = draw(&b, Screen::Welcome(None));
    assert_eq!(welcome.matches("class='dock-item ").count(), 6);
    assert!(welcome.contains("assets/walls/favoris-festival.jpg"));
    assert!(welcome.contains("class='welcome'"));
    assert!(welcome.contains("<svg"));
    assert!(!welcome.contains("<script"));
    capture("Bienvenue", &welcome);
    let home = draw(
        &b,
        Screen::Home(
            0,
            "Catalogue local de démonstration",
            "samedi 26 décembre  20:26",
            None,
        ),
    );
    assert!(home.contains("24 chaînes en direct"));
    assert!(home.contains("assets/demo/tv-0.png"));
    capture("Accueil", &home);
    b.filter = 1;
    b.refresh(&p.library);
    assert_eq!(lanes(&b), 5);
    capture("Direct", &draw(&b, Screen::Catalog));
    b.filter = 2;
    b.refresh(&p.library);
    assert_eq!(lanes(&b), 6);
    capture("Films", &draw(&b, Screen::Catalog));
    let it = b.current().unwrap().clone();
    let labels = [
        "Lire",
        "Synopsis et distribution",
        "Ajouter aux favoris",
        "Marquer comme vu",
        "Ranger dans un dossier",
        "Corriger le titre",
    ];
    capture(
        "Fiche",
        &draw(
            &b,
            Screen::Details(
                &it.title,
                "Aventure · Drame    2011     Alexandre Laurent",
                &labels,
                0,
                &it.description,
                None,
            ),
        ),
    );
    let settings = [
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
    ];
    capture(
        "Reglages",
        &draw(
            &b,
            Screen::Preferences("Catalogue local de démonstration", &settings, 0),
        ),
    );
    capture("Sources", &draw(&b, Screen::Source(0, 0)));
    assert!(draw(&b, Screen::Source(2, 0)).contains("Choisir un fichier"));
    let index = b.matches[0];
    b.catalog.items[index].title = "<script>alert(1)</script>".into();
    b.catalog.items[index].url = "https://example.invalid/account".into();
    b.catalog.items[index].logo = "file:///not-an-asset".into();
    let text = draw(&b, Screen::Catalog);
    assert!(!text.contains("<script"));
    assert!(!text.contains("example.invalid"));
    assert!(!text.contains("file:///not-an-asset"));
    assert!(text.contains("&lt;script&gt;"));
    assert!(text.contains("default-src 'none'"));
}
#[test]
fn dock_uses_stable_identity_for_magnification_and_escaped_fan_labels() {
    use crate::house::{Folder, Section};
    let mut p = Member::new("Maison", false);
    let b = Browser::new(showroom(), false);
    p.dock.order = vec![2, 0, 1, 3, 4, 5];
    p.dock.pins = vec!["demo-film-3".into()];
    p.folders.push(Folder {
        section: Section::Dock,
        name: "La soirée".into(),
        ids: vec!["demo-film-0".into(), "demo-film-2".into()],
        parent: None,
    });
    let bar = Bar::build(&b, &p, "demo");
    let art = Map::new();
    let draw = |screen| {
        UI {
            member: &p,
            browser: &b,
            scope: "demo",
            note: "",
            art: &art,
            group: "",
            folder: None,
            bar: &bar,
        }
        .render(screen)
    };
    let source = "Catalogue local de démonstration";
    let time = "samedi 26 décembre  20:26";
    let home = draw(Screen::Home(6, source, time, None));
    assert!(home.find("data-room='series'").unwrap() < home.find("data-room='direct'").unwrap());
    assert!(home.contains("magnified dock-shortcut"));
    assert!(home.contains("L’été suspendu"));
    capture("Raccourcis", &home);
    let rows = [
        "La dernière séance",
        "Les lumières du port",
        "Voir dans Favoris",
    ];
    let fan = draw(Screen::Fan(7, source, time, &rows, 1));
    assert!(fan.contains("dock-fan-item tv-focus"));
    assert!(fan.find("Voir dans Favoris").unwrap() < fan.rfind("La dernière séance").unwrap());
    capture("Dossier", &fan);
    let rows = [
        "Séries",
        "TV",
        "Films",
        "Recherche",
        "Favoris",
        "Réglages",
        "L’été suspendu",
    ];
    let order = draw(Screen::Order(&rows, 2));
    assert!(order.contains("order-label"));
    capture("Ordre", &order);
    let malicious = ["<script>", "Voir dans Favoris"];
    assert!(!draw(Screen::Fan(7, source, time, &malicious, 0)).contains("<script>"));
}
#[test]
fn expanded_dock_and_overflow_never_lose_the_selected_tile() {
    let mut p = Member::new("Maison", false);
    let b = Browser::new(showroom(), false);
    p.settings.dock_recent = 12;
    p.settings.dock_look = 1;
    p.dock.pins = b.catalog.items.iter().map(|i| i.id.clone()).collect();
    let bar = Bar::build(&b, &p, "demo");
    let art = Map::new();
    let ui = UI {
        member: &p,
        browser: &b,
        scope: "demo",
        note: "",
        art: &art,
        group: "",
        folder: None,
        bar: &bar,
    };
    let rows: Vec<_> = bar.extra.iter().map(|t| t.label.as_str()).collect();
    let fan = ui.render(Screen::Fan(
        bar.tiles.len() - 1,
        "Catalogue local de démonstration",
        "samedi 26 décembre  20:26",
        &rows,
        1,
    ));
    assert!(fan.contains("data-focus-look='ring'"));
    assert!(fan.contains("aria-label='Autres'"));
    assert!(fan.contains("class='is-full'"));
    assert_eq!(fan.matches("dock-fan-item tv-focus").count(), 1);
    capture("Autres", &fan);
}
#[test]
fn liquid_glass_is_opt_in_per_profile_and_keeps_magnification_controls() {
    let mut m = Member::new("Maison", false);
    let b = Browser::new(showroom(), false);
    let art = Map::new();
    let draw = |p: &Member| {
        UI {
            member: p,
            browser: &b,
            scope: "demo",
            note: "",
            art: &art,
            group: "",
            folder: None,
            bar: &Bar::build(&b, p, "demo"),
        }
        .render(Screen::Home(
            1,
            "Catalogue local de démonstration",
            "samedi 26 décembre  20:26",
            None,
        ))
    };
    assert!(draw(&m).contains("data-skin='original'"));
    m.settings.dock_liquid = true;
    let mut restored: Member = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
    let active = draw(&restored);
    assert!(active.contains("data-skin='liquid'"));
    assert_eq!(active.matches("--dock-scale:1.5580").count(), 1);
    let scale: Vec<f64> = active
        .split("--dock-scale:")
        .skip(1)
        .map(|s| s.split_once('\'').unwrap().0.parse().unwrap())
        .collect();
    assert!(scale[1] > scale[0] && scale[0] > scale[3] && scale[3] > scale[4]);
    assert_eq!(scale[0], scale[2]);
    capture("Liquid-Glass", &active);
    restored.settings.no_motion = true;
    assert_eq!(draw(&restored).matches("--dock-scale:1.0000").count(), 6);
    assert!(!Member::default().settings.dock_liquid);
}
#[test]
fn secondary_dock_retains_the_catalogue_and_works_on_all_four_sides() {
    let mut m = Member::new("Maison", false);
    let mut b = Browser::new(showroom(), false);
    b.filter = 1;
    b.refresh(&m.library);
    b.selected = 2;
    let art = Map::new();
    m.dock.pins = b
        .catalog
        .items
        .iter()
        .take(6)
        .map(|i| i.id.clone())
        .collect();
    for (side, top, name, file) in [
        (0, false, "bottom", "Dock-secondaire"),
        (0, true, "top", "Dock-haut"),
        (1, false, "leading", "Dock-gauche"),
        (2, false, "trailing", "Dock-droite"),
    ] {
        m.settings.dock_side = side;
        m.settings.dock_top = top;
        m.settings.dock_liquid = side > 0;
        let bar = Bar::build(&b, &m, "demo");
        let ui = UI {
            member: &m,
            browser: &b,
            scope: "demo",
            note: "",
            art: &art,
            group: "",
            folder: None,
            bar: &bar,
        };
        let catalog = ui.render(Screen::Catalog);
        assert!(catalog.contains("data-dock='off'"));
        let quick = ui.render(Screen::Quick(6, None));
        assert!(quick.contains(&format!("data-dock-position='{name}'")));
        assert!(quick.contains("class='workbench catalog'"));
        assert!(quick.contains("magnified dock-shortcut"));
        assert!(quick.contains("data-dock='on'"));
        assert_eq!(quick.matches("aria-selected='true'").count(), 1);
        capture(file, &quick);
        let fan = ui.render(Screen::Quick(6, Some((&["Le port", "La voie"], 1))));
        assert!(fan.contains("dock-fan-item tv-focus"));
        assert_eq!(ui.render(Screen::Catalog), catalog);
    }
}
#[test]
fn film_sheet_has_credits_and_keeps_playback_addresses_out_of_html() {
    let p = Member::new("Maison", false);
    let mut b = Browser::new(showroom(), false);
    b.filter = 2;
    b.refresh(&p.library);
    let i = b.matches[0];
    b.catalog.items[i].id = "fixture-test".into();
    let item = b.current().unwrap();
    let info = dock_core::MovieInfo {
        original_title: "The Last Screening".into(),
        director: "Alexandre Laurent".into(),
        cast: "Camille Morel, Gabriel Martin, Louise Perrin".into(),
        rating: Some(8.2),
        release_date: "2011".into(),
        genre: "Aventure · Drame".into(),
        trailer: Some("https://video.apple.com/fixture.m4v".into()),
        playback_urls: vec!["https://media.invalid/example.mp4".into()],
        ..Default::default()
    };
    let actions = [
        "Lire",
        "Bande-annonce",
        "Synopsis et distribution",
        "Ajouter aux favoris",
        "Marquer comme vu",
        "Ajouter au dock",
        "Ranger dans un dossier",
        "Corriger le titre",
        "Masquer ce titre",
        "Masquer cette catégorie",
        "Filtrer le catalogue",
        "Réglages",
    ];
    let render = |m: &dock_core::MovieInfo| {
        UI {
            member: &p,
            browser: &b,
            scope: "demo",
            note: "",
            art: &Map::new(),
            group: "",
            folder: None,
            bar: &Bar::build(&b, &p, "demo"),
        }
        .render(Screen::Details(
            &item.title,
            &crate::film::tags(m),
            &actions,
            1,
            &item.description,
            Some(m),
        ))
    };
    let html = render(&info);
    assert!(
        html.contains("Titre original")
            && html.contains("Alexandre Laurent")
            && html.contains("Camille Morel")
    );
    assert!(!html.contains("example.mp4") && !html.contains("fixture.m4v"));
    capture("Fiche-film", &html);
    let mut bad = info;
    bad.director = "<script>".into();
    assert!(!render(&bad).contains("<script>"));
}
#[test]
fn historical_episode_scene_focus_and_spoiler_protection() {
    let mut member = Member::new("Maison", false);
    let series = showroom().items.pop().unwrap();
    let mut b = Browser::new(
        dock_core::Catalog {
            items: showroom_episodes(),
            guide_url: None,
        },
        true,
    );
    b.selected = 85;
    let item = b.current().unwrap();
    assert_eq!(lanes(&b), 1);
    let bar = Bar::default();
    let art = Map::new();
    let draw = |p: &Member| {
        UI {
            member: p,
            bar: &bar,
            art: &art,
            browser: &b,
            scope: "demo",
            note: "",
            group: "",
            folder: None,
        }
        .render(Screen::Episodes(&series))
    };
    member.library.record(&item.id, 130000, 600000, 1);
    member.settings.spoilers = false;
    let view = draw(&member);
    assert!(view.contains("Reprendre à 0:02:10"));
    assert!(view.contains(&item.description));
    assert_eq!(view.matches("aria-current='true'").count(), 1);
    assert_eq!(view.matches("aria-pressed='true'").count(), 1);
    assert!(!view.contains(&item.url));
    capture("Episodes", &view);
    member.settings.spoilers = true;
    let discreet = draw(&member);
    assert!(!discreet.contains(&item.title));
    assert!(!discreet.contains(&item.description));
    assert!(discreet.contains("Synopsis masqué"));
    capture("Episodes-sans-divulgation", &discreet);
}
#[test]
fn guide_uses_local_times_indicates_replay_and_skips_days_with_remote() {
    use crate::browse::programmes;
    use dock_core::{Catchup, Programme, Source};
    let mut channel = showroom().items.remove(0);
    channel.url = "https://media.invalid/tv.m3u8".into();
    channel.catchup = Some(Catchup {
        mode: "append".into(),
        days: 5,
        template: "?from={utc}".into(),
        ..Default::default()
    });
    let source = Source::Playlist("https://media.invalid/tv.m3u".into());
    let titles = [
        "Les carnets du large",
        "Le journal",
        "Les marchés du monde",
        "Éclats de nature",
        "Le goût du voyage",
        "Le temps des jardins",
        "Le tour des îles",
        "Lumières d’hiver",
        "Le grand écran",
        "Un été sur la côte",
    ];
    let times=(0..60).map(|i|{
        let start=86400*5+3600*i;
        Programme{start,end:start+3600,title:titles[i as usize%titles.len()].into(),description:"De port en port, les habitants racontent les histoires et les paysages de leur littoral.".into(),..Default::default()}
    }).collect::<Vec<_>>();
    let now = 86400 * 6 + 3600 * 18 + 1500;
    let mut b = programmes(&times, &source, &channel, now);
    assert_eq!(b.selected, 42);
    assert_eq!(lanes(&b), 1);
    let member = Member::new("Maison", false);
    let bar = Bar::default();
    let art = Map::new();
    let draw = |b: &Browser| {
        UI {
            member: &member,
            browser: b,
            scope: "demo",
            note: "",
            group: "",
            folder: None,
            bar: &bar,
            art: &art,
        }
        .render(Screen::Guide(&channel, now, |t| {
            let day = match t / 86400 {
                5 => "Samedi 26/12",
                6 => "Dimanche 27/12",
                _ => "Lundi 28/12",
            };
            (day.into(), format!("{:02}:00", t / 3600 % 24))
        }))
    };
    let html = draw(&b);
    assert!(html.contains("Replay") && html.contains("Direct") && html.contains("À venir"));
    assert!(html.contains("Regarder le direct"));
    assert_eq!(html.matches("aria-current='true'").count(), 1);
    assert!(!html.contains("https://media.invalid"));
    capture("Guide", &html);
    b.step(-2);
    let html = draw(&b);
    assert!(html.contains("Voir le replay"));
    capture("Replay", &html);
    b.jump_day(true, |v| v / 86400);
    assert_eq!(b.selected, 48);
    assert!(draw(&b).contains("Programme à venir"));
    b.jump_day(false, |v| v / 86400);
    assert_eq!(b.selected, 24);
    b.jump_day(false, |v| v / 86400);
    assert_eq!(b.selected, 0);
    b.on_air(now);
    assert_eq!(b.selected, 42);
    b.update_guide(&source, &channel, now + 3600);
    assert_ne!(b.current().unwrap().url, channel.url);
    assert_eq!(b.current().unwrap().kind, Kind::Movie);
    b.on_air(now + 3600);
    assert_eq!(b.selected, 43);
    assert_eq!(b.current().unwrap().url, channel.url);
}
#[test]
fn network_panel_relay_default_is_off_and_selection_is_visible() {
    let p = Member::new("Maison", false);
    assert!(!p.settings.relay);
    let b = Browser::new(showroom(), false);
    let bar = Bar::default();
    let art = Map::new();
    let ui = UI {
        member: &p,
        browser: &b,
        scope: "demo",
        note: "",
        group: "",
        folder: None,
        bar: &bar,
        art: &art,
    };
    let menu = ui.render(Screen::Settings(
        "Réseau",
        "La liste précédente reste accessible lorsque le fournisseur ne répond pas.",
        &[
            "Mémoire tampon VLC    •    1500 ms",
            "Relais VOD par plages • VLC ARM    •    Activé",
            "Affiches et logos du fournisseur    •    Activé",
            "Actualiser la source",
        ],
        1,
        "Retour   Réglages",
    ));
    assert!(menu.contains("Relais VOD par plages"));
    capture("Reseau", &menu);
}
