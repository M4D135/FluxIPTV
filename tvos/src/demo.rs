//! Offline catalogue. No host names or subscription data enter this fixture.
use super::*;
pub use dock_core::media::DEMO_TITLES as MOVIES;
const CHANNELS: [&str; 6] = [
    "Horizon",
    "Panorama",
    "Grand écran",
    "Découverte",
    "Évasion",
    "Scène",
];
const CATEGORIES: [&str; 6] = [
    "Généralistes",
    "Cinéma",
    "Documentaires",
    "Jeunesse",
    "Musique",
    "Sports",
];
pub const SUMMARY: &str = "Une équipe rejoint un observatoire isolé pour une dernière nuit sous les étoiles. Les souvenirs des voyageurs se croisent et font naître une nouvelle aventure. Le synopsis reste lisible à distance dans cette fiche plein écran.";
pub fn items() -> Vec<Item> {
    let mut items: Vec<_> = MOVIES
        .iter()
        .enumerate()
        .map(|(i, title)| Item {
            title: title.to_string(),
            id: format!("demo{i}"),
            url: "demo".into(),
            kind: Kind::Movie,
            description: SUMMARY.into(),
            year: Some(if i % 4 == 1 { 1994 } else { 2011 }),
            runtime: Some("01:48:00".into()),
            genre: Some("Aventure · Drame".into()),
            group: if cfg!(target_abi = "sim") && arg("--test-languages") {
                ["FR | Drame", "EN | Drama", "DE | Kino"][i % 3].into()
            } else if i.is_multiple_of(2) {
                "Cinéma · Aventure".into()
            } else {
                "Cinéma · Classiques".into()
            },
            ..Default::default()
        })
        .collect();
    #[cfg(target_abi = "sim")]
    if arg("--swift-fixture") {
        swift_movies(&mut items);
    }
    #[cfg(target_abi = "sim")]
    if arg("--test-versions") {
        items[1].title.push_str(" (2024)");
        let mut other = items[1].clone();
        other.title.push_str(" 4K");
        other.id = "variant-4k".into();
        other.url = "https://example.invalid/4k.mp4".into();
        items.push(other);
    }
    items.push(Item {
        title: "Les saisons".into(),
        kind: Kind::Series,
        id: "demo_series".into(),
        group: "Séries · Drame".into(),
        year: Some(2014),
        genre: Some("Drame".into()),
        ..Default::default()
    });
    let named = arg("--test-zapping-list") || arg("--test-live") || arg("--test-zap");
    let names = [
        "FR: HORIZON INFO",
        "PRISME: GRAND ÉCRAN FESTIVAL",
        "FR| DÉCOUVERTE NATURE & VOYAGES",
        "PRISME: PANORAMA JEUNESSE",
        "ÉVASION MUSIQUE HITS",
        "FR: SCÈNE SPORT 360",
    ];
    let labels = ["ᴴᴰ", "ᴿᴬᵂ", "ᶠᴴᴰ", "⁴ᴷ", "ᴴᴰ", "ᴿᴬᵂ"];
    let swift = cfg!(target_abi = "sim") && arg("--swift-fixture");
    let channels = if swift { 60 } else { 18 };
    for n in 0..channels {
        let series = if n >= 6 {
            format!(" {}", 1 + n / 6)
        } else {
            String::new()
        };
        items.push(Item {
            title: if swift && n >= 24 {
                format!("Chaîne {}", n + 1)
            } else if named {
                format!("{}{series} {}", names[n % 6], labels[n % 6])
            } else {
                format!("{} {}", CHANNELS[n % 6], n + 1)
            },
            kind: Kind::Live,
            guide_id: "studio".into(),
            channel_number: (!swift && n % 3 == 1).then_some(101 + n as u32),
            group: if swift {
                [
                    "Actualités",
                    "Cinéma",
                    "Culture et découverte",
                    "Jeunesse",
                    "Musique",
                    "Sports",
                ][n % 6]
                    .into()
            } else if cfg!(target_abi = "sim") && arg("--test-countries") {
                ["FR | Cinéma", "DE | Sport", "IT | TV"][n % 3].into()
            } else if named {
                format!("DIRECT - FR| {}", CATEGORIES[n % 6].to_uppercase())
            } else {
                CATEGORIES[n % 6].into()
            },
            catchup: (!swift && n % 4 == 1).then(|| dock_core::Catchup {
                days: 7,
                ..Default::default()
            }),
            url: "demo".into(),
            id: format!("demo_tv_{n}"),
            ..Default::default()
        })
    }
    items
}
// CatalogUISmoke.swift uses six fixed colours, offset by two for films.
// Render the original 1.3-width circle and text on the actual tile, including
// the small copies used in live lists and the programme guide.
pub fn color_for(i: &Item) -> u32 {
    let n = match i.kind {
        Kind::Series | Kind::Episode => 7,
        Kind::Live => {
            i.id.trim_start_matches("demo_tv_")
                .parse::<usize>()
                .unwrap_or(0)
        }
        Kind::Movie => {
            2 + i
                .id
                .trim_start_matches("demo")
                .parse::<usize>()
                .unwrap_or(0)
        }
    };
    [0x308dbc, 0xcf5737, 0x4f8e63, 0x9062ac, 0xb88d28, 0x259696][n % 6]
}
pub fn poster(host: Obj, item: &Item, r: Rect) {
    let live = item.kind == Kind::Live;
    let card = panel(host, r, 0x000000, 1., 2.);
    v!(card,"setClipsToBounds:",bool=>true);
    if let Some(slot) = item
        .id
        .strip_prefix("demo")
        .and_then(|n| n.parse().ok())
        .filter(|_| !(cfg!(target_abi = "sim") && arg("--swift-fixture")))
        .and_then(dock_core::media::demo_poster)
    {
        let poster = asset("bibliotheque.png");
        if !poster.is_null() {
            let w = r.w.max(r.h / 1.5);
            let h = w * 1.5;
            image(
                card,
                rect(
                    (r.w - w) / 2. - (slot % 4) as f64 * w,
                    (r.h - h) / 2. - (slot / 4) as f64 * h,
                    4. * w,
                    2. * h,
                ),
                poster,
                false,
            );
            return;
        }
    }
    let col = color_for(item);
    panel(card, rect(0., 0., r.w, r.h), col, 0.20, 0.);
    let width = r.w * 1.30;
    panel(
        card,
        rect(-r.w * 0.18, r.h * 0.73 - width, width, width),
        col,
        1.,
        width / 2.,
    );
    panel(card, rect(0., r.h * 0.68, r.w, r.h * 0.32), 0, 0.45, 0.);
    let title = if live {
        let n = item
            .id
            .trim_start_matches("demo_tv_")
            .parse::<usize>()
            .unwrap_or(0);
        format!("TV {}", n + 1)
    } else {
        item.title.to_uppercase()
    };
    let words: Vec<_> = title.split_whitespace().collect();
    let split = if words.len() > 3 {
        words.len() / 2
    } else {
        words.len()
    };
    for (n, part) in [&words[..split], &words[split..]].into_iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        let text = part.join(" ");
        let size = (r.w * 0.075).min(r.w * 1.35 / text.chars().count() as f64);
        center(literal_lines(
            card,
            rect(0., r.h * (0.774 + n as f64 * 0.047), r.w, size * 1.17),
            &text,
            size,
            0.55,
            0xffffff,
            1,
        ));
    }
    let subtitle = if live {
        "DÉMO LOCALE".to_owned()
    } else {
        format!(
            "JAQUETTE LOCALE · {}",
            if arg("--vhs") {
                1995
            } else {
                item.year.unwrap_or(2011)
            }
        )
    };
    let foot = literal_lines(
        card,
        rect(0., r.h * 0.918, r.w, r.w * 0.035),
        &subtitle,
        r.w * 0.027,
        0.48,
        0xffffff,
        1,
    );
    center(foot);
}

/// Two-ridge landscape shared by the Swift catalogues.
pub fn scenery(host: Obj, index: usize) {
    let (top, horizon, sun, far, near) = [
        (0x221e54, 0xf9985e, 0xffd596, 0x654564, 0x1e1425),
        (0x68abef, 0xfdf2d5, 0xfffbea, 0x82a5b7, 0x41695a),
        (0x3a7bae, 0xd9ebf3, 0xfffff5, 0x537f9c, 0x0a4965),
    ][index % 3];
    let canvas = panel(host, rect(0., 0., 1920., 1080.), horizon, 1., 0.);
    v!(canvas,"setClipsToBounds:",bool=>true);
    gradient(
        canvas,
        rect(0., 0., 1920., 692.),
        &[(top, 1.), (horizon, 1.)],
        false,
    );
    let glow = o!(class("CAGradientLayer"), "layer");
    let colors = o!(class("NSMutableArray"), "array");
    for alpha in [0.95, 0.] {
        v!(colors,"addObject:",Obj=>o!(opacity(sun,alpha),"CGColor"));
    }
    v!(glow,"setColors:",Obj=>colors);
    let radii = o!(class("NSMutableArray"), "array");
    for ratio in [0.05 / 0.55, 1.] {
        v!(radii,"addObject:",Obj=>o!(class("NSNumber"),"numberWithDouble:",f64=>ratio));
    }
    v!(glow,"setLocations:",Obj=>radii);
    v!(glow,"setType:",Obj=>kCAGradientLayerRadial);
    v!(glow,"setStartPoint:",Point=>Point{x:0.5,y:0.5});
    v!(glow,"setEndPoint:",Point=>Point{x:1.,y:1.});
    v!(glow,"setFrame:",Rect=>rect(673.,-54.,1188.,1188.));
    v!(o!(canvas,"layer"),"addSublayer:",Obj=>glow);
    panel(canvas, rect(1202., 475., 130., 130.), sun, 1., 65.);
    for (base, amp, wave, phase, shade) in [(0.4, 0.06, 3., 0.6, far), (0.24, 0.08, 2., 2.1, near)]
    {
        let path = o!(class("UIBezierPath"), "bezierPath");
        v!(path,"moveToPoint:",Point=>Point{x:0.,y:1080.});
        for n in 0..=48 {
            let u = n as f64 / 48.;
            v!(path,"addLineToPoint:",Point=>Point{x:u*1920.,y:1080.*(1.-base-amp*(u*std::f64::consts::PI*wave+phase).sin())});
        }
        v!(path,"addLineToPoint:",Point=>Point{x:1920.,y:1080.});
        v!(path, "closePath");
        let layer = o!(class("CAShapeLayer"), "layer");
        v!(layer,"setPath:",Obj=>o!(path,"CGPath"));
        v!(layer,"setFillColor:",Obj=>o!(color(shade),"CGColor"));
        v!(o!(canvas,"layer"),"addSublayer:",Obj=>layer);
    }
}

// Match the original CatalogUISmoke.swift data independently of the bundled artwork.
#[cfg(target_abi = "sim")]
fn swift_movies(items: &mut Vec<Item>) {
    const TITLES: [&str; 12] = [
        "La dernière séance",
        "Au-delà des dunes",
        "Les lumières du port",
        "L’été suspendu",
        "Les passagers du ciel",
        "La ville endormie",
        "Sur la route du nord",
        "Le jardin des possibles",
        "Un monde à part",
        "Les jours bleus",
        "La mémoire des vagues",
        "Le grand départ",
    ];
    for (item, title) in items.iter_mut().zip(TITLES) {
        item.title = title.into();
    }
    if arg("--many-films") {
        let groups = [
            "FR - LES DERNIERS AJOUTS",
            "FR - HORREUR",
            "FR - DRAME",
            "FR - ACTION",
            "FR - COMÉDIE",
            "FR - THRILLER",
            "EN - ACTION",
            "EN - DRAMA",
            "EN - HORROR",
            "ES - ACCIÓN",
            "ES - DRAMA",
            "IT - AZIONE",
        ];
        items.extend((TITLES.len()..58_093).map(|i| {
            let group = groups[i % groups.len()];
            let year = 1990 + (i % 37) as u16;
            Item {
                title: format!(
                    "{} - {} {} ({year})",
                    &group[..2],
                    TITLES[i % TITLES.len()],
                    i / TITLES.len() + 1
                ),
                id: format!("demo{i}"),
                group: group.into(),
                kind: Kind::Movie,
                year: Some(year),
                description: "Un film local de démonstration, sans adresse de flux.".into(),
                ..Default::default()
            }
        }));
    }
}
