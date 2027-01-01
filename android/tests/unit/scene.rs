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
        let html = html.replace(
            "url(assets/bibliotheque.png)",
            "url(../core/assets/bibliotheque.png)",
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
            guide: None,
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
    for scene in [&welcome, &home] {
        assert!(scene.contains("class='vibe-mark'"));
        assert!(scene.contains("class='vibe-wave'"));
        assert!(scene.contains("prefers-reduced-motion"));
        assert!(!scene.contains("<script"));
    }
    assert!(home.contains("24 chaînes en direct"));
    assert!(home.contains("assets/demo/tv-0.png"));
    capture("Accueil", &home);
    b.filter = 1;
    b.refresh(&p.library);
    assert_eq!(lanes(&b), 5);
    capture("Direct", &draw(&b, Screen::Catalog));
    b.filter = 2;
    b.refresh(&p.library);
    assert_eq!(lanes(&b), 7);
    capture("Films", &draw(&b, Screen::Catalog));
    let it = b.current().unwrap().clone();
    let labels = [
        "Lire",
        "Ajouter aux favoris",
        "Synopsis et distribution",
        "Options du titre",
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
    b.batch.active = true;
    b.batch.toggle(b.matches[0]);
    b.batch.toggle(b.matches[1]);
    b.toolbar = Some(crate::multiple::Tool::Several);
    let multiple = draw(&b, Screen::Catalog);
    assert_eq!(multiple.matches("aria-pressed='true'").count(), 2);
    assert!(multiple.contains("2 sélectionnés"));
    capture("Selection", &multiple);
    b.toolbar = None;
    b.batch = Default::default();
    capture("Sources", &draw(&b, Screen::Source(0, 0)));
    // Reference captures were taken on the same host. Its original TV client
    // starts in fluid mode and chooses quality before displaying settings.
    #[cfg(not(target_os = "android"))]
    crate::quality::TEST_PRESET.set(0);
    let p = Member::new("Maison", false);
    let draw = |b: &Browser, screen| {
        UI {
            guide: None,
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
    let preferences = draw(
        &b,
        Screen::Preferences("Catalogue local de démonstration", &settings, 0),
    );
    assert!(preferences.contains(crate::PRODUCT_VERSION));
    capture("Reglages", &preferences);
    for (n, title) in [
        (1, "Apparence"),
        (2, "Graphismes"),
        (3, "Dock"),
        (5, "Video"),
        (6, "Reseau"),
        (7, "Audio"),
    ] {
        capture(
            title,
            &draw(
                &b,
                Screen::Preferences("Catalogue local de démonstration", &settings, n),
            ),
        );
    }
    #[cfg(not(target_os = "android"))]
    crate::quality::TEST_PRESET.set(2);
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
            guide: None,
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
    assert!(home.contains(dock_core::media::DEMO_TITLES[3]));
    capture("Raccourcis", &home);
    let rows = [
        dock_core::media::DEMO_TITLES[0],
        dock_core::media::DEMO_TITLES[2],
        "Voir dans Favoris",
    ];
    let fan = draw(Screen::Fan(7, source, time, Fan::new(Some(0), &rows, 1)));
    assert!(fan.contains("dock-fan-item tv-focus"));
    assert!(
        fan.find("Voir dans Favoris").unwrap()
            < fan.rfind(dock_core::media::DEMO_TITLES[0]).unwrap()
    );
    capture("Dossier", &fan);
    let rows = [
        "Séries",
        "TV",
        "Films",
        "Recherche",
        "Favoris",
        "Réglages",
        dock_core::media::DEMO_TITLES[3],
    ];
    let order = draw(Screen::Order(&rows, 2));
    assert!(order.contains("order-label"));
    capture("Ordre", &order);
    let malicious = ["<script>", "Voir dans Favoris"];
    assert!(!draw(Screen::Fan(
        7,
        source,
        time,
        Fan::new(Some(0), &malicious, 0)
    ))
    .contains("<script>"));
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
        guide: None,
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
        Fan::new(None, &rows, 1),
    ));
    assert!(fan.contains("data-focus-look='ring'"));
    assert!(fan.contains("aria-label='Autres'"));
    assert!(fan.contains("class='is-full'"));
    assert_eq!(fan.matches("dock-fan-item tv-focus").count(), 1);
    capture("Autres", &fan);
}
#[test]
fn old_profile_restores_original_dock_and_keeps_magnification_controls() {
    let mut m = Member::new("Maison", false);
    m.settings.preset(0);
    let b = Browser::new(showroom(), false);
    let art = Map::new();
    let draw = |p: &Member| {
        UI {
            guide: None,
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
    let mut legacy = serde_json::to_value(&m).unwrap();
    legacy["settings"]["dock_liquid"] = serde_json::json!(true);
    let mut restored: Member = serde_json::from_value(legacy).unwrap();
    let active = draw(&restored);
    assert_eq!(active, draw(&m));
    assert!(!active.contains("data-skin"));
    assert!(serde_json::to_value(&restored).unwrap()["settings"]
        .get("dock_liquid")
        .is_none());
    assert_eq!(active.matches("--dock-scale:1.5580").count(), 1);
    let scale: Vec<f64> = active
        .split("--dock-scale:")
        .skip(1)
        .map(|s| s.split_once('\'').unwrap().0.parse().unwrap())
        .collect();
    assert!(scale[1] > scale[0] && scale[0] > scale[3] && scale[3] > scale[4]);
    assert_eq!(scale[0], scale[2]);
    capture("Profil-restaure", &active);
    restored.settings.no_motion = true;
    assert_eq!(draw(&restored).matches("--dock-scale:1.0000").count(), 6);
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
        let bar = Bar::build(&b, &m, "demo");
        let ui = UI {
            guide: None,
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
        let fan = ui.render(Screen::Quick(
            6,
            Some(Fan::new(Some(0), &["Le port", "La voie"], 1)),
        ));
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
    let mut extra = dock_core::enrichment::Extra::default();
    extra.backdrop = "https://media.invalid/backdrop.jpg".into();
    extra
        .roles
        .insert("Camille Morel".into(), "L’ouvreuse".into());
    extra.credits.insert(
        "Camille Morel".into(),
        "https://media.invalid/portrait.jpg".into(),
    );
    b.extra = Some(("fixture-test".into(), Box::new(extra)));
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
        "Ajouter aux favoris",
        "Synopsis et distribution",
        "Bande-annonce",
        "Options du titre",
    ];
    let mut child = Member::new("Enfant", true);
    assert!(b.extra_for(item, &child).is_none());
    child.child = false;
    child.settings.private = true;
    assert!(b.extra_for(item, &child).is_none());
    let art = Map::from([
        ("back:fixture-test".into(), "assets/demo/wide-0.png".into()),
        (
            "cast:fixture-test:Camille Morel".into(),
            "https://media.invalid/portrait.jpg".into(),
        ),
    ]);
    let render = |m: &dock_core::MovieInfo| {
        UI {
            guide: None,
            member: &p,
            browser: &b,
            scope: "demo",
            note: "",
            art: &art,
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
    assert!(
        !html.contains("media.invalid")
            && html.contains("L’ouvreuse")
            && html.contains("assets/demo/wide-0.png")
    );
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
            guide: None,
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
    assert_eq!(view.matches("<button aria-current=").count(), 6);
    assert!(view.contains("class='episode-shelf'"));
    assert!(view.contains("assets/demo/wide-"));
    assert_eq!(view.matches("aria-current='true'").count(), 1);
    assert_eq!(view.matches("aria-pressed='true'").count(), 1);
    assert!(!view.contains(&item.url));
    capture("Episodes", &view);
    member.settings.spoilers = true;
    let discreet = draw(&member);
    assert!(!discreet.contains(&item.title));
    assert!(!discreet.contains(&item.description));
    assert!(!discreet.contains("assets/demo/wide-"));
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
            guide: None,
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
        guide: None,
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
    capture("Reseau-detail", &menu);
}
#[test]
fn english_translation_keeps_source_names_and_provider_titles_intact() {
    let mut p = Member::new("Maison", false);
    p.settings.language = 1;
    let mut b = Browser::new(showroom(), false);
    b.filter = 2;
    b.refresh(&p.library);
    b.catalog.items[b.matches[0]].title = "Réglages".into();
    let bar = Bar::build(&b, &p, "demo");
    let art = Map::new();
    let ui = UI {
        guide: None,
        member: &p,
        browser: &b,
        scope: "demo",
        note: "",
        group: "",
        folder: None,
        art: &art,
        bar: &bar,
    };
    let view = ui.render(Screen::Catalog);
    assert!(view.contains("Réglages"));
    let appearance = ui.render(Screen::Focused("Apparence", 0));
    assert!(appearance.contains("Settings") && appearance.contains("Appearance"));
    capture("Langue", &appearance);
    let options = crate::cache::SourceOptions {
        name: "Films <X>".into(),
        volatile: true,
        mpeg: true,
    };
    let form = ui.render(Screen::Options(0, 1, &options));
    assert!(form.contains("Films &lt;X&gt;"));
    assert!(!form.contains("type='checkbox' checked"));
    assert!(form.contains("option selected>MPEG-TS"));
    capture("Options", &form);
    assert_eq!(crate::locale::label(2, "Réglages"), "Réglages");
}

#[test]
fn studio_uses_packaged_assets_and_focused_film_preferences() {
    use studio::Studio;
    let mut p = Member::new("Maison", false);
    let b = Browser::new(showroom(), false);
    let art = Map::new();
    let draw = |p: &Member, screen| {
        UI {
            guide: None,
            bar: &Bar::build(&b, p, "demo"),
            member: p,
            browser: &b,
            scope: "demo",
            note: "",
            art: &art,
            group: "",
            folder: None,
        }
        .render(screen)
    };
    let mut studio = Studio::new(&p.settings, false);
    let walls = draw(&p, Screen::Studio(studio));
    assert!(walls.contains("assets/direct.jpg") && walls.contains("Diaporama"));
    assert!(!walls.contains("<script") && !walls.contains("class='dock-item "));
    capture("Studio-fonds", &walls);
    for key in [22, 22, 23, 22, 22, 23] {
        studio.key(key, &mut p.settings);
    }
    let slides = draw(&p, Screen::Studio(studio));
    assert!(slides.contains("Intervalle") && slides.contains("Transition"));
    capture("Studio-diaporama", &slides);
    for key in [20, 20, 20] {
        studio.key(key, &mut p.settings);
    }
    let end = draw(&p, Screen::Studio(studio));
    assert!(end.contains("assets/store-3.jpg"));
    capture("Studio-fin", &end);
    for key in [20, 22, 22] {
        studio.key(key, &mut p.settings);
    }
    capture("Studio-controles", &draw(&p, Screen::Studio(studio)));
    let themes = draw(&p, Screen::Studio(Studio::new(&p.settings, true)));
    assert_eq!(themes.matches("data-choice=").count(), THEMES.len());
    assert!(themes.contains("assets/dock/ceramique-movie.png"));
    capture("Studio-themes", &themes);
    let mut last = p.clone();
    last.settings.theme = 19;
    let last_themes = draw(&last, Screen::Studio(Studio::new(&last.settings, true)));
    assert_eq!(last_themes.matches(" hidden>").count(), THEMES.len() - 10);
    assert!(last_themes.contains("class='tv-focus' aria-pressed='true'>"));
    let infos = draw(&p, Screen::Focused("Apparence", 4));
    assert!(
        infos.contains("Chercher les bandes-annonces en ligne")
            && infos.contains("Wikidata")
            && infos.contains("Clé TMDB")
    );
    capture("Fiches", &infos);
    p.settings.language = 1;
    capture(
        "Studio-en",
        &draw(&p, Screen::Studio(Studio::new(&p.settings, true))),
    );
}

#[test]
fn same_movie_picker_and_single_playback_recovery_use_personal_dialog() {
    let member = Member::new("Maison", false);
    let mut b = Browser::new(showroom(), false);
    b.filter = 2;
    b.refresh(&member.library);
    let ui = UI {
        member: &member,
        bar: &Bar::build(&b, &member, "demo"),
        browser: &b,
        scope: "demo",
        note: "",
        art: &Map::new(),
        group: "",
        folder: None,
        guide: None,
    };
    let versions = ui.render(Screen::Versions(
        &[
            "Automatique",
            "✓  Les passagers du ciel (2011) HD · mp4",
            "Les passagers du ciel (2011) UHD · mkv",
        ],
        1,
        false,
    ));
    assert!(
        versions.contains("personal-dialog glass tv-versions")
            && versions.contains("Employer cette version")
    );
    assert!(versions.contains("✓  Les passagers du ciel"));
    capture("Versions", &versions);
    let other = ui.render(Screen::Versions(
        &[
            "Les passagers du ciel (2011) HD · mp4 · Reprendre à 0:27:10",
            "Les passagers du ciel (2011) VF · mkv · Lire depuis le début",
        ],
        0,
        true,
    ));
    assert!(other.contains("Ce choix s’applique à cette lecture."));
    assert!(other.contains("Autre version"));
    capture("Autre-version", &other);
    let invalid = ui.render(Screen::Versions(&["<script>bad()</script>"], 0, true));
    assert!(!invalid.contains("<script>bad()"));
}

#[test]
fn graphics_and_dock_match_original_control_order_and_profile_selection() {
    let mut s = crate::house::Settings::default();
    fn card(s: &crate::house::Settings, title: &str, focus: Option<usize>) -> String {
        let mut html = String::new();
        assert!(preferences::cards(&mut html, title, s, focus));
        html
    }
    let dock = card(&s, "Dock", None);
    assert!(dock.contains("aria-pressed='false'>Contour</button><button aria-pressed='true'>Halo"));
    s.dock_look = 1;
    assert!(card(&s, "Dock", None).contains("aria-pressed='true'>Contour"));
    s.preset(1);
    s.cycle_interval();
    s.enable_preview(false);
    let options = card(&s, "Graphismes", Some(4));
    assert!(options.contains("prefs-choice tv-focus'><legend>Délai avant l’aperçu TV"));
    assert!(options.contains("aria-pressed='true'>3 s"));
    assert!(!options.contains("role='switch' checked></label><fieldset"));
    for focus in 0..6 {
        assert_eq!(
            card(&s, "Graphismes", Some(focus))
                .matches("tv-focus")
                .count(),
            1
        );
    }
    s.toggle_glass();
    let manual = card(&s, "Graphismes", None);
    assert!(manual.contains("Personnalisé"));
    assert!(!manual.contains("data-quality-choice='balanced' aria-pressed='true'"));
}

#[test]
fn studio_previews_the_original_for_every_wall_without_changing_the_tv_asset() {
    let mut s = crate::house::Settings::default();
    for (id, name) in WALLS.iter().enumerate().skip(1) {
        s.art = id as u8;
        let wall = format!("assets/walls/{name}.jpg");
        let preview = studio::Studio::new(&s, false).render(&s);
        assert!(preview.contains(&format!("url({wall})")));
        let tv = studio::image_path(id as u8);
        for path in [wall, tv] {
            assert!(
                std::path::Path::new("../web").join(&path).is_file(),
                "{path}"
            );
        }
    }
    s.art = 27;
    assert!(studio::Studio::new(&s, false)
        .render(&s)
        .contains("background-image:none"));
}

#[test]
fn reduced_motion_key_names_do_not_restart_when_a_picture_arrives() {
    use std::time::{Duration, Instant};
    let now = Instant::now();
    let mut hint = KeyHint::default();
    assert_eq!(hint.show(Some(0), now), "key-visible");
    let due = now + Duration::from_millis(2500);
    assert_eq!(
        hint.show(Some(0), due - Duration::from_millis(1)),
        "key-visible"
    );
    assert_eq!(hint.next, Some(due));
    assert_eq!(hint.show(Some(0), due), "key-expired");
    assert!(hint.next.is_none());
    assert_eq!(hint.show(Some(1), due), "key-visible");
    assert_eq!(hint.show(None, due), "");
    assert!(hint.next.is_none());
}

#[test]
fn editable_tv_panels_keep_the_active_profile_and_control_visible() {
    fn extra(name: &str, html: &str) {
        if let Some(dir) = std::env::var_os("DOCK_ANDROID_EXTRA") {
            let path = std::path::Path::new(&dir).join(format!("{name}.html"));
            let root = std::path::Path::new("../web").canonicalize().unwrap();
            std::fs::write(
                path,
                html.replacen(
                    "<head>",
                    &format!("<head><base href='file://{}/'>", root.display()),
                    1,
                ),
            )
            .unwrap();
        }
    }
    let b = Browser::new(showroom(), false);
    let mut p = Member::new("Maison", false);
    p.settings.language = 2;
    p.settings.audio = "fr".into();
    p.settings.sub = "en".into();
    p.settings.sub_mode = "forced".into();
    p.settings.remote.profile = 2;
    p.settings.cache = 4000;
    p.settings.dock_visible = true;
    let art = Map::new();
    let draw = |p: &Member, screen| {
        UI {
            guide: None,
            bar: &Bar::build(&b, p, "demo"),
            member: p,
            browser: &b,
            scope: "demo",
            note: "",
            art: &art,
            group: "",
            folder: None,
        }
        .render(screen)
    };
    for (name, page, start, last, snapshot) in [
        ("Pistes", "Audio et sous-titres", 0, 4, 3),
        ("Telecommande", "Télécommande", 0, 4, 0),
        ("Options-Dock", "Dock", 4, 8, 6),
        ("Cache-reseau", "Réseau", 1, 4, 1),
    ] {
        for selected in start..=last {
            let html = draw(&p, Screen::Focused(page, selected));
            let body = html.split_once("<body").unwrap().1;
            assert_eq!(body.matches("tv-focus").count(), 1, "{page}: {selected}");
            assert!(body.contains("settings-panel glass"));
            if selected == snapshot {
                match name {
                    "Pistes" => assert!(body.contains("aria-pressed='true'>Forcés")),
                    "Telecommande" => assert!(body.contains("<option selected>Clavier")),
                    "Options-Dock" => assert!(body.contains("aria-pressed='true'>3</button>")),
                    _ => assert!(body.contains("aria-pressed='true'>4 000 ms")),
                }
                extra(name, &html);
            }
        }
    }
    // Historical fixture stops at the initial slideshow. Keep this separate
    // from the existing capture that also adds and focuses the second image.
    p.settings.preset(2);
    p.settings.dock_visible = false;
    let mut state = studio::Studio::new(&p.settings, false);
    for key in [22, 22, 23] {
        state.key(key, &mut p.settings);
    }
    let html = draw(&p, Screen::Studio(state));
    assert!(html.contains("data-choice='slides' class='tv-focus' aria-pressed='true'"));
    assert!(html.contains("data-choice='tv-2' class='' aria-pressed='false'"));
    extra("Studio-premiere-image", &html);
}

#[test]
fn dock_surfaces_follow_the_room_and_respect_reduced_effects() {
    let b = Browser::new(showroom(), false);
    let mut p = Member::new("Maison", false);
    let art = Map::new();
    for (name, theme, level, high, glass) in [
        ("Verre", 0, 0, false, true),
        ("Couleurs", 1, 0, false, true),
        ("Sans-fond", 4, 0, false, true),
        ("Verre-equilibre", 0, 1, false, true),
        ("Couleurs-equilibre", 1, 1, false, true),
        ("Sans-fond-equilibre", 4, 1, false, true),
        ("Verre-fluide", 0, 2, false, false),
        ("Couleurs-contraste", 1, 0, true, true),
        ("Verre-desactive", 0, 0, false, false),
    ] {
        p.settings.preset(level);
        p.settings.glass = glass;
        p.settings.contrast = high;
        p.settings.theme = theme;
        let html = UI {
            guide: None,
            bar: &Bar::build(&b, &p, "demo"),
            member: &p,
            browser: &b,
            scope: "demo",
            note: "",
            art: &art,
            group: "",
            folder: None,
        }
        .render(Screen::Home(
            0,
            "Catalogue local de démonstration",
            "samedi 26 décembre  20:26",
            None,
        ));
        let body = html.split_once("<body").unwrap().1;
        assert!(body.contains(&format!("data-theme='{}'", THEMES[theme as usize].0)));
        assert_eq!(body.contains("data-glass='on'"), glass);
        assert_eq!(body.contains("tv-high"), high);
        assert!(body.contains("<nav id='dock'"));
        if let Some(dir) = std::env::var_os("DOCK_ANDROID_GLASS") {
            let path = std::path::Path::new(&dir).join(format!("{name}.html"));
            let root = std::path::Path::new("../web").canonicalize().unwrap();
            std::fs::write(
                path,
                html.replacen(
                    "<head>",
                    &format!("<head><base href='file://{}/'>", root.display()),
                    1,
                ),
            )
            .unwrap();
        }
    }
}

#[test]
fn photo_ink_does_not_replace_focus_or_script_the_webview() {
    let mut member = Member::new("Maison", false);
    let b = Browser::new(showroom(), false);
    let art = Map::new();
    let render = |member: &Member, screen| {
        UI {
            guide: None,
            bar: &Bar::build(&b, member, "demo"),
            member,
            browser: &b,
            scope: "demo",
            note: "",
            art: &art,
            group: "",
            folder: None,
        }
        .render(screen)
    };
    let home = render(&member, Screen::Home(0, "Test", "20:45", None));
    assert!(home.contains("id='tv-ink'"));
    assert!(home.contains(";--tv-photo:url(assets/"));
    assert!(!home.contains("<script"));
    let menu = ["Sources", "Apparence", "Vidéo", "Bibliothèque", "Profils"];
    for (n, name) in menu.iter().enumerate() {
        let html = render(&member, Screen::Preferences("Test", &menu, n));
        let body = html.split_once("<body").unwrap().1;
        assert!(body.contains(&format!("<h1>{name}</h1>")));
        assert_eq!(body.matches("selected tv-focus").count(), 1);
        assert_eq!(body.matches("data-divider='true'").count(), 3);
        assert!(!body.contains("id='tv-ink'"));
    }
    member.settings.contrast = true;
    let high = render(&member, Screen::Home(0, "Test", "20:45", None));
    assert!(high.contains("tv-high"));
    assert!(!high.contains("id='tv-ink'"));
}

#[test]
fn sidebar_follows_new_country_even_if_the_match_count_is_unchanged() {
    let mut profile = Member::new("Maison", false);
    profile.settings.language = 2;
    let mut browser = Browser::new(showroom(), false);
    browser.filter = 1;
    let labels = ["FR | Test", "CA | Test"];
    for (item, group) in browser
        .catalog
        .items
        .iter_mut()
        .filter(|item| item.kind == Kind::Live)
        .zip(labels.into_iter().cycle())
    {
        item.group = group.into();
    }
    let mut filters = crate::house::Selection::default();
    for (code, expected) in [("FR", "France"), ("CA", "Canada"), ("", "Tous les pays")] {
        filters.countries = (!code.is_empty())
            .then(|| code.into())
            .into_iter()
            .collect();
        filters.apply(&mut browser, &profile, "demo");
        assert_eq!(browser.matches.len(), if code.is_empty() { 24 } else { 12 });
        let page = UI {
            guide: None,
            bar: &Bar::default(),
            member: &profile,
            browser: &browser,
            scope: "demo",
            note: "",
            art: &Map::new(),
            group: "",
            folder: None,
        }
        .render(Screen::Catalog);
        assert!(page.contains(&format!("{expected}</button>")));
    }
}

#[test]
fn category_column_shows_visible_rows_moves_and_one_focus_even_beyond_the_first_page() {
    use crate::house::{Folder, Section, Selection};
    let mut p = Member::new("Junior", true);
    let mut b = Browser::new(showroom(), false);
    b.filter = 1;
    for (i, it) in b.catalog.items.iter_mut().enumerate() {
        it.group = format!("FR | Catégorie {i:02}");
        if i != 7 {
            p.allowed.insert(it.id.clone());
        }
    }
    b.catalog.items[7].title = "Titre interdit".into();
    p.edit_categories("demo", 1, |order| {
        order.pin("FR | Catégorie 07");
        order.pin("FR | Catégorie 21");
    });
    Selection::default().apply(&mut b, &p, "demo");
    let art = Map::new();
    let draw = |b: &Browser, p: &Member, group: &str, folder, screen| {
        UI {
            guide: None,
            member: p,
            browser: b,
            scope: "demo",
            note: "",
            art: &art,
            group,
            folder,
            bar: &Bar::build(b, p, "demo"),
        }
        .render(screen)
    };
    let page = draw(&b, &p, "", None, Screen::Catalog);
    assert!(!page.contains("Catégorie 07") && !page.contains("Titre interdit"));
    assert!(page.find("Catégorie 21").unwrap() < page.find("Catégorie 00").unwrap());
    assert!(page.contains("Organiser"));
    let selected = draw(&b, &p, "FR | Catégorie 20", None, Screen::Catalog);
    assert!(selected.contains("FR | Catégorie 20"));
    assert_eq!(
        selected,
        draw(&b, &p, "FR | Catégorie 20", None, Screen::Catalog)
    );
    let rows = [
        "Terminé",
        "Rétablir l’ordre initial",
        "★  Cinéma & culture",
        "★  Direct",
        "☆  Sports <HD>",
        "☆  Informations",
        "☆  Concerts",
        "☆  Découvertes",
        "☆  Séries",
        "☆  Tourisme",
    ];
    let screen = |selected| {
        Screen::Column(Column {
            title: "Organiser",
            rows: &rows,
            selected,
            hint: "OK ★ Épingler ou désépingler    ← Monter    → Descendre",
            editing: true,
        })
    };
    let editor = draw(&b, &p, "", None, screen(4));
    assert!(editor.contains("Sports &lt;HD&gt;"));
    assert!(
        editor.contains("aria-disabled='true'>↑") && editor.contains("aria-disabled='false'>↓")
    );
    assert_eq!(editor.matches("tv-list tv-focus").count(), 1);
    assert!(!editor.contains("aria-selected='true'"));
    capture("Organiser", &editor);
    let mut dock_profile = p.clone();
    dock_profile.settings.dock_visible = true;
    let with_dock = draw(&b, &dock_profile, "", None, screen(4));
    assert!(with_dock.contains("data-dock='on'") && with_dock.contains("id='dock'"));
    capture("Organiser-Dock", &with_dock);
    let mut movies = Browser::new(showroom(), false);
    movies.filter = 2;
    let mut viewer = Member::new("Maison", false);
    viewer.settings.dock_visible = true;
    Selection::default().apply(&mut movies, &viewer, "demo");
    let films = draw(&movies, &viewer, "", None, Screen::Catalog);
    assert!(films.contains("data-dock='on'") && films.contains("id='dock'"));
    assert!(films.contains("--tv-photo:url(assets/demo/wide-"));
    capture("Films-Dock", &films);
    viewer.settings.visuals = false;
    assert!(!draw(&movies, &viewer, "", None, Screen::Catalog).contains("assets/demo/wide-"));
    let last = draw(&b, &p, "", None, screen(9));
    assert!(last.contains("Tourisme") && last.contains(">Terminé<"));
    assert_eq!(
        draw(&b, &p, "", None, screen(0))
            .matches("tv-done tv-focus")
            .count(),
        1
    );
    let regions = crate::house::regions::Draft(vec!["FR".into(), "CA".into()]);
    let names = ["", "DE", "CA", "ES", "US", "FR", "IT"]
        .map(|code| regions.checkbox(crate::house::regions::COUNTRY, code, 2));
    let mut checks = vec!["Appliquer les filtres"];
    checks.extend(names.iter().map(String::as_str));
    let filters=draw(&b,&p,"",None,Screen::Column(Column{
        title:"Pays",rows:&checks,selected:3,
        hint:"OK pour cocher ou décocher. Appliquer les filtres pour enregistrer. Retour pour annuler.",editing:false
    }));
    assert_eq!(filters.matches("aria-checked='true'").count(), 2);
    assert_eq!(filters.matches("aria-checked='false'").count(), 5);
    capture("Filtres", &filters);
    p.folders.push(Folder {
        section: Section::Favorites(Kind::Live),
        name: "Sport & soirées".into(),
        ids: vec![b.catalog.items[1].id.clone(), b.catalog.items[7].id.clone()],
        parent: None,
    });
    p.pin_list(0);
    p.settings.language = 1;
    b.filter = 4;
    p.library.favorites.extend(p.folders[0].ids.iter().cloned());
    Selection::default().apply(&mut b, &p, "demo");
    let favorites = draw(&b, &p, "", None, Screen::Catalog);
    assert!(favorites.contains("My lists") && favorites.contains("Sport &amp; soirées"));
    assert!(!favorites.contains("Titre interdit") && !favorites.contains("Catégorie 07"));
    capture("MesListes", &favorites);
    let list = draw(
        &b,
        &p,
        "",
        None,
        Screen::Column(Column {
            title: "Sport & soirées",
            rows: &[
                "Show titles",
                "Move up",
                "Move down",
                "Pin to Dock",
                "Rename",
                "Delete",
            ],
            selected: 3,
            hint: "TV channels",
            editing: false,
        }),
    );
    assert!(list.contains("Pin to Dock"));
    capture("Liste", &list);
}

#[test]
fn television_visual_matrix_uses_real_catalogue_states_and_all_packaged_themes() {
    let mut p = Member::new("Maison", false);
    p.settings.dock_visible = true;
    let art = Map::new();
    let mut b = Browser::new(showroom(), false);
    let draw = |b: &Browser, member: &Member, screen| {
        UI {
            guide: None,
            bar: &Bar::build(b, member, "demo"),
            member,
            browser: b,
            scope: "demo",
            note: "",
            art: &art,
            group: "",
            folder: None,
        }
        .render(screen)
    };
    let save = |label: &str, body: &str| {
        assert!(!body.contains("<script") && !body.contains("https://"));
        capture(label, body);
    };
    for (i, key) in [(1, "home-films"), (2, "home-series")] {
        save(
            key,
            &draw(
                &b,
                &p,
                Screen::Home(
                    i,
                    "Catalogue local de démonstration",
                    "samedi 26 décembre  20:26",
                    None,
                ),
            ),
        );
    }
    b.filter = 1;
    b.refresh(&p.library);
    for (i, (theme, _)) in THEMES.iter().enumerate() {
        p.settings.theme = i as u8;
        let catalog = draw(&b, &p, Screen::Catalog);
        assert!(catalog.contains(&format!("data-theme='{theme}'")));
        assert!(catalog.contains("id='dock'"));
        save(&format!("dock-theme-{theme}"), &catalog);
        let loading = draw(&b, &p, Screen::Loading("Lecture du catalogue local…"));
        assert!(loading.contains("Lecture du catalogue local…"));
        assert_eq!(loading.matches("class='load-step'").count(), 4);
        assert!(loading.contains("class='cancel-load'"));
        assert!(!loading.contains("id='dock'"));
        assert!(!loading.contains("data-state='ready'"));
        save(&format!("loading-theme-{theme}"), &loading);
        if matches!(i, 10 | 14) {
            let studio = studio::Studio::new(&p.settings, true);
            save(
                if i == 10 {
                    "studio-dock"
                } else {
                    "studio-dock-phosphore"
                },
                &draw(&b, &p, Screen::Studio(studio)),
            );
        }
    }
    p.settings.theme = 0;
    for (name, status) in [
        ("loading-guide", "Ouverture du guide TV et des replays…"),
        ("loading-ondemand", "Chargement de la fiche du film…"),
        ("loading-catalog", "Réception et indexation de la liste…"),
        ("loading", "Recherche des saisons et des épisodes…"),
        ("loading-settings", "Actualisation de la source…"),
        ("loading-form", "Lecture du fichier M3U…"),
    ] {
        save(name, &draw(&b, &p, Screen::Loading(status)));
    }
    b.filter = 2;
    b.refresh(&p.library);
    for (name, side, top) in [
        ("bottom", 0, false),
        ("top", 0, true),
        ("leading", 1, false),
        ("trailing", 2, false),
    ] {
        p.settings.dock_side = side;
        p.settings.dock_top = top;
        let catalog = draw(&b, &p, Screen::Catalog);
        assert!(catalog.contains(&format!("data-dock-position='{name}'")));
        save(&format!("dock-{name}"), &catalog);
    }
    p.settings.dock_side = 0;
    for (section, index, key) in [
        ("Apparence", 0, "settings-appearance"),
        ("Dock", 0, "settings-dock"),
        ("Graphismes", 0, "settings-graphics"),
    ] {
        save(key, &draw(&b, &p, Screen::Focused(section, index)));
    }
    let mut gallery = studio::Studio::new(&p.settings, false);
    for _ in 0..4 {
        gallery.key(22, &mut p.settings);
    }
    save("studio-vitrine", &draw(&b, &p, Screen::Studio(gallery)));
    let series = showroom().items.pop().unwrap();
    let mut episodes = Browser::new(
        dock_core::Catalog {
            items: showroom_episodes(),
            guide_url: None,
        },
        true,
    );
    episodes.selected = 1;
    p.settings.dock_visible = false;
    save(
        "series-seasons",
        &draw(&episodes, &p, Screen::Episodes(&series)),
    );
}

#[test]
fn television_settings_preview_and_every_remote_focus() {
    let b = Browser::new(showroom(), false);
    let mut p = Member::new("Maison", false);
    p.settings.dock_visible = true;
    let art = Map::new();
    let ui = UI {
        guide: None,
        bar: &Bar::build(&b, &p, "demo"),
        member: &p,
        browser: &b,
        scope: "demo",
        note: "",
        art: &art,
        group: "",
        folder: None,
    };
    let names = [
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
    let diagnostic = ui.render(Screen::Preferences(
        "Catalogue local de démonstration",
        &names,
        10,
    ));
    assert!(
        diagnostic.contains("Diagnostic")
            && diagnostic.contains("Afficher les compteurs en lecture")
    );
    capture("settings-diagnostic", &diagnostic);
    capture(
        "settings-keyboard",
        &ui.render(Screen::Focused(names[4], 0)),
    );
    for (section, rows) in [
        (1, 7),
        (2, 6),
        (3, 9),
        (4, 5),
        (5, 5),
        (6, 5),
        (7, 5),
        (10, 3),
    ] {
        for i in 0..rows {
            let html = ui.render(Screen::Focused(names[section], i));
            let main = html.split_once("<main").unwrap().1;
            assert!(main.contains("tv-focus"), "section {section}, index {i}");
            if std::env::var_os("DOCK_ANDROID_FOCUS").is_some() {
                capture(&format!("menu-{section}-{i}"), &html);
            }
        }
    }
}

#[test]
fn television_remote_edges_and_dock_fans_render_selected_states() {
    use crate::house::{Folder, Section};
    use crate::multiple::Tool;
    let art = Map::new();
    let mut member = Member::new("Maison", false);
    let mut b = Browser::new(showroom(), false);
    let render = |name: &str, b: &Browser, m: &Member, screen| {
        let view = UI {
            guide: None,
            bar: &Bar::build(b, m, "demo"),
            member: m,
            browser: b,
            scope: "demo",
            note: "",
            art: &art,
            group: "",
            folder: None,
        };
        let html = view.render(screen);
        let body = html.split_once("<body").unwrap().1;
        assert!(!body.contains("<script") && !body.contains("https://"));
        assert!(
            body.contains("id='dock'") != name.starts_with("dock-hidden"),
            "{name}"
        );
        if name.starts_with("dock-folder") || name == "dock-overflow" {
            assert_eq!(body.matches("dock-fan-item tv-focus").count(), 1, "{name}");
        }
        capture(name, &html);
    };
    let demo = "Catalogue local de démonstration";
    let time = "samedi 26 décembre  20:26";
    member.settings.dock_visible = false;
    render(
        "keys-no-dock-home",
        &b,
        &member,
        Screen::Home(1, demo, time, None),
    );
    b.filter = 1;
    b.refresh(&member.library);
    render("dock-hidden-live", &b, &member, Screen::Catalog);
    member.settings.dock_visible = true;
    b.toolbar = Some(Tool::Axis);
    render("keys-up-axis", &b, &member, Screen::Catalog);
    b.toolbar = Some(Tool::Query);
    render("keys-up-search", &b, &member, Screen::Catalog);
    b.toolbar = None;
    b.selected = 5;
    render("keys-edge-right", &b, &member, Screen::Catalog);
    render("keys-dock", &b, &member, Screen::Quick(0, None));
    member.settings.dock_look = 1;
    render("keys-edge-ring", &b, &member, Screen::Quick(4, None));
    member.settings.dock_look = 0;
    b.filter = 2;
    b.selected = 0;
    b.refresh(&member.library);
    member.settings.dock_visible = false;
    render("dock-hidden", &b, &member, Screen::Catalog);
    member.settings.dock_visible = true;
    for (name, horizontal) in [
        ("keys-axis-horizontal", true),
        ("keys-axis-vertical", false),
    ] {
        member.settings.horizontal = horizontal;
        b.toolbar = Some(Tool::Axis);
        render(name, &b, &member, Screen::Catalog);
    }
    b.toolbar = Some(Tool::Query);
    render("keys-edge-down", &b, &member, Screen::Quick(4, None));
    b.toolbar = None;
    render("keys-edge-top", &b, &member, Screen::Quick(1, None));
    render(
        "keys-settings-appearance-bottom",
        &b,
        &member,
        Screen::Focused("Apparence", 6),
    );
    render(
        "keys-settings-pages",
        &b,
        &member,
        Screen::Focused("Vidéo", 0),
    );
    member.settings.theme = 11;
    render(
        "keys-settings-themes",
        &b,
        &member,
        Screen::Focused("Apparence", 1),
    );
    member.settings.theme = 0;
    member.settings.dock_recent = 12;
    member.dock.pins = (0..4).map(|i| format!("demo-film-{i}")).collect();
    member.folders.push(Folder {
        section: Section::Dock,
        name: "La soirée".into(),
        ids: (0..5).map(|i| format!("demo-film-{i}")).collect(),
        parent: None,
    });
    member
        .library
        .favorites
        .extend(member.folders[0].ids.iter().cloned());
    b.refresh(&member.library);
    let mut rows: Vec<_> = b
        .catalog
        .items
        .iter()
        .filter(|item| member.library.favorites.contains(&item.id))
        .map(|item| item.title.as_str())
        .collect();
    rows.push("Voir dans Favoris");
    let bar = Bar::build(&b, &member, "demo");
    let index = bar.index(Some(&Key::Folder(0)));
    assert!(matches!(bar.tiles[index].key, Key::Folder(0)));
    render("dock-shortcuts", &b, &member, Screen::Quick(1, None));
    render(
        "home-dock-title",
        &b,
        &member,
        Screen::Home(index, demo, time, Some(1)),
    );
    for (name, side, top) in [
        ("dock-folder", 0, false),
        ("dock-folder-top", 0, true),
        ("dock-folder-leading", 1, false),
        ("dock-folder-trailing", 2, false),
    ] {
        member.settings.dock_side = side;
        member.settings.dock_top = top;
        render(
            name,
            &b,
            &member,
            Screen::Quick(index, Some(Fan::new(Some(0), &rows, 1))),
        );
    }
    member.settings.dock_side = 0;
    member.dock.pins = b.catalog.items.iter().map(|it| it.id.clone()).collect();
    let bar = Bar::build(&b, &member, "demo");
    let index = bar.index(Some(&Key::More));
    assert!(matches!(bar.tiles[index].key, Key::More));
    let extra: Vec<_> = bar.extra.iter().map(|tile| tile.label.as_str()).collect();
    render("dock-full", &b, &member, Screen::Quick(0, None));
    render(
        "dock-overflow",
        &b,
        &member,
        Screen::Quick(index, Some(Fan::new(None, &extra, 1))),
    );
}

#[test]
fn home_uses_the_focused_room_or_the_configured_wall() {
    let mut m = Member::new("Maison", false);
    m.dock.order = vec![2, 0, 1, 3, 4, 5];
    let b = Browser::new(showroom(), false);
    let art = Map::new();
    let render = |member: &Member, index| {
        UI {
            guide: None,
            member,
            browser: &b,
            scope: "demo",
            note: "",
            art: &art,
            group: "",
            folder: None,
            bar: &Bar::build(&b, member, "demo"),
        }
        .render(Screen::Home(index, "Test", "", None))
    };
    for (index, wall) in [(0, "series"), (1, "direct"), (2, "cinema")] {
        assert!(render(&m, index).contains(&format!("src='assets/walls-tv/{wall}.jpg'")));
    }
    m.settings.art = 3;
    assert!(render(&m, 2).contains("src='assets/walls-tv/tv-3.jpg'"));
}

#[test]
fn keyboard_summary_follows_the_remapped_controller_profile() {
    let mut member = Member::new("Maison", false);
    let mut cards = String::new();
    assert!(preferences::cards(
        &mut cards,
        "Télécommande",
        &member.settings,
        None
    ));
    assert!(cards.contains("<dt>D</dt><dd>Dock</dd>"));
    let back = crate::remote::ACTIONS
        .iter()
        .position(|(_, code)| *code == 4)
        .unwrap();
    assert!(member.settings.remote.bind(32, back));
    cards.clear();
    assert!(preferences::cards(
        &mut cards,
        "Télécommande",
        &member.settings,
        None
    ));
    assert!(cards.contains("<dt>D</dt><dd>Retour</dd>"));
}

#[test]
fn side_fans_keep_their_anchor_and_show_the_current_folders_art_once_per_page() {
    use crate::house::{Folder, Section};
    let mut member = Member::new("Maison", false);
    member.settings.dock_recent = 12;
    let art = Map::new();
    let mut b = Browser::new(showroom(), false);
    b.filter = 2;
    b.refresh(&member.library);
    for (name, parent, ids) in [("Soirée", None, 0..1), ("Classiques", Some(0), 1..11)] {
        member.folders.push(Folder {
            section: Section::Dock,
            name: name.into(),
            parent,
            ids: ids.map(|i| format!("demo-film-{i}")).collect(),
        });
    }
    let captures = std::env::var_os("DOCK_ANDROID_FANS").is_some();
    for (side, edge) in [(1, "leading"), (2, "trailing")] {
        member.settings.dock_side = side;
        for more in [false, true] {
            member.dock.pins.clear();
            if more {
                member
                    .dock
                    .pins
                    .extend(b.catalog.items.iter().map(|it| it.id.clone()));
            }
            let bar = Bar::build(&b, &member, "demo");
            let index = bar.index(Some(&Key::Folder(0)));
            assert_eq!(
                bar.tiles[index].key,
                if more { Key::More } else { Key::Folder(0) }
            );
            let ui = UI {
                member: &member,
                browser: &b,
                bar: &bar,
                art: &art,
                scope: "demo",
                guide: None,
                note: "",
                group: "",
                folder: None,
            };
            let mut hint = KeyHint::default();
            let mut slides = studio::Slides::default();
            let mut render = |folder, rows: &[&str], selected| {
                ui.document(
                    Screen::Quick(index, Some(Fan::new(folder, rows, selected))),
                    &mut slides,
                    &mut hint,
                )
            };
            if more {
                let rows: Vec<_> = bar.extra.iter().map(|t| t.label.as_str()).collect();
                for selected in [0, PAGE, rows.len() - 1] {
                    let html = render(None, &rows, selected);
                    let body = html.split_once("<body").unwrap().1;
                    assert_eq!(body.contains("fan-enter"), selected == 0);
                    assert_eq!(body.matches("dock-fan-item tv-focus").count(), 1);
                    if captures {
                        capture(&format!("fan-{edge}-more-{selected}"), &html);
                    }
                }
            }
            let parent = [
                b.catalog.items[bar.folders[0][0]].title.as_str(),
                "Classiques",
                "Voir dans Favoris",
            ];
            let html = render(Some(0), &parent, 1);
            let body = html.split_once("<body").unwrap().1;
            assert!(body.contains("fan-enter"));
            assert!(body.contains("<div class='fan-anchor'><a class='dock-item magnified"));
            let fan = body.split_once("<div class='dock-fan'").unwrap().1;
            let placement = if more { "above" } else { "below" };
            assert!(fan.starts_with(&format!(" data-captions='{placement}'")));
            if captures {
                capture(&format!("fan-{edge}-parent-{more}"), &html);
            }
            assert!(fan.find(parent[0]).unwrap() < fan.find(parent[1]).unwrap());
            let mut child: Vec<_> = bar.folders[1]
                .iter()
                .map(|&i| b.catalog.items[i].title.as_str())
                .collect();
            child.push("Voir dans Favoris");
            for selected in [0, 1, PAGE, child.len() - 1] {
                let html = render(Some(1), &child, selected);
                let body = html.split_once("<body").unwrap().1;
                assert_eq!(body.contains("fan-enter"), selected == 0);
                let fan = body.split_once("<div class='dock-fan'").unwrap().1;
                let start = selected / PAGE * PAGE;
                assert_eq!(
                    fan.matches("<button").count(),
                    (child.len() - start).min(PAGE)
                );
                let first = &b.catalog.items[bar.folders[1][start]];
                assert!(fan.contains(&ui.tile_art(first)) && !ui.tile_art(first).is_empty());
                assert_eq!(fan.matches("dock-fan-item tv-focus").count(), 1);
                if captures {
                    capture(&format!("fan-{edge}-nested-{more}-{selected}"), &html);
                }
            }
        }
    }
}

#[test]
fn library_reference_views_use_live_metadata_and_keep_storage_out_of_markup() {
    use crate::house::House;
    use crate::scene::library::{Layout, Sheet};
    use crate::storage::{Class, Location, Origin, Scan, Video};
    let mut h = House::default();
    let b = Browser::new(showroom(), false);
    for it in b
        .catalog
        .items
        .iter()
        .filter(|v| v.kind == Kind::Movie)
        .take(4)
    {
        h.current.record(it, 52000, 210000, 1700000000);
    }
    h.current.name = "Maman <3".into();
    let bar = Bar::build(&b, &h.current, "demo");
    assert!(!bar.resume.is_empty());
    assert!(bar.resume.len() <= 4 && bar.additions.len() <= 8);
    let source = dock_core::Source::Playlist(String::new());
    let export = crate::backup::drive_file(&h, &source, &b.catalog, 1715840000).unwrap();
    let preview = crate::backup::Preview::parse(export.as_bytes()).unwrap();
    let scan = Scan {
        root: Location {
            title: "Cinéma & famille".into(),
            class: Class::Movies,
            recursive: true,
            origin: Origin::Network,
            tree: "content://private/root".into(),
        },
        videos: vec![Video {
            title: "Vidéo".into(),
            uri: "content://private/file".into(),
            nested: true,
        }],
    };
    let art = Map::new();
    let ui = UI {
        guide: None,
        bar: &bar,
        member: &h.current,
        browser: &b,
        scope: "demo",
        note: "",
        art: &art,
        group: "",
        folder: None,
    };
    let mut home = vec!["Maman <3", "Ajouter une source"];
    home.extend(std::iter::repeat_n("Reprendre", bar.resume.len()));
    home.push("Tout voir");
    home.extend(std::iter::repeat_n("Affiche", bar.additions.len()));
    home.extend([
        "Bibliothèque",
        "Films",
        "Séries",
        "Dossiers",
        "TV",
        "Recherche",
        "Favoris",
        "Réglages",
    ]);
    let sources = [
        "Fichier ou dossier",
        "Disque USB",
        "Réseau local",
        "Lien vidéo ou liste M3U",
        "Compte Xtream",
        "Restaurer depuis Google Drive",
        "Sources, profils et démo",
    ];
    let classify = [
        "Changer de dossier",
        "✓ Films",
        "Séries",
        "Vidéos personnelles",
        "✓ Inclure les sous-dossiers",
        "Annuler",
        "Ajouter à la bibliothèque",
    ];
    let backup = [
        "Gérer les profils",
        "Enregistrer dans Drive",
        "Choisir une sauvegarde",
        "Presse-papiers",
    ];
    let restore = ["Annuler", "Ajouter sans rattacher les titres"];
    for (name, layout, rows, selected, expected) in [
        (
            "01-Accueil",
            Layout::Library,
            home.as_slice(),
            2,
            "min restantes",
        ),
        (
            "04-Sources-Android",
            Layout::Sources,
            sources.as_slice(),
            0,
            "Disque USB",
        ),
        (
            "05-Dossier-reseau",
            Layout::Classify,
            classify.as_slice(),
            1,
            "Cinéma &amp; famille",
        ),
        (
            "07-Google-Drive",
            Layout::Backup,
            backup.as_slice(),
            1,
            "Presse-papiers",
        ),
        (
            "08-Restauration",
            Layout::Restore,
            restore.as_slice(),
            0,
            "Maman &lt;3",
        ),
    ] {
        let html = ui.render(Screen::Library(Sheet {
            layout,
            title: "Dossiers",
            subtitle: "Rattacher les titres",
            hint: "Choisissez Google Drive s’il est proposé par Android.",
            time: "lundi 11 mai   18:20",
            rows,
            selected,
            house: &h,
            scan: Some(&scan),
            preview: Some(&preview),
            preview_page: 0,
        }));
        assert!(html.contains(expected), "{name}");
        assert!(
            !html.contains("<script") && !html.contains("content://") && !html.contains("Maman <3")
        );
        assert!(!html.contains("id='dock'"));
        capture(name, &html);
    }
    let mut films = Browser::new(showroom(), false);
    films.filter = 2;
    films.refresh(&h.current.library);
    let film_ui = UI {
        browser: &films,
        ..ui
    };
    let html = film_ui.render(Screen::Catalog);
    assert!(html.contains("data-catalog-lanes='6'"));
    assert_eq!(html.matches("class='dp-demo'").count(), 8);
    assert!(html.contains("url(assets/bibliotheque.png)"));
    assert_eq!(
        html.matches("class='dp-name'").count(),
        films.matches.len().min(12)
    );
    capture("02-Films", &html);
}

#[test]
fn library_focus_and_touch_reach_every_action_without_empty_slots() {
    use crate::scene::library::Layout;
    let mut bar = Bar::default();
    for resumes in 0..=4 {
        for additions in 0..=8 {
            bar.additions = (0..additions).collect();
            bar.resume = (0..resumes).collect();
            let len = 11 + resumes + additions;
            let mut queue = vec![0];
            let mut reached = std::collections::BTreeSet::new();
            while let Some(i) = queue.pop() {
                assert!(i < len);
                if reached.insert(i) {
                    for key in 19..=22 {
                        queue.push(Layout::Library.step(i, len, key, &bar))
                    }
                }
            }
            assert_eq!(reached.len(), len);
            assert_eq!(
                Layout::Library.touch(0.9, 0.13, 1920., 1080., 0, len, &bar),
                Some(1)
            );
            assert_eq!(
                Layout::Library.touch(0.5, 0.01, 1920., 1080., 0, len, &bar),
                None
            );
        }
    }
    assert_eq!(
        Layout::Sources.touch(0.7, 0.24, 1280., 720., 0, 7, &bar),
        Some(0)
    );
    assert_eq!(
        Layout::Directory.touch(0.6, 0.21, 1280., 720., 8, 21, &bar),
        Some(8)
    );
    assert_eq!(Layout::Restore.step(0, 3, 22, &bar), 1);
    assert_eq!(Layout::Backup.step(1, 4, 22, &bar), 2);
}
