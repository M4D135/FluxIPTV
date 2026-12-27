//! Offline catalogue. No host names or subscription data enter this fixture.
use super::*;
pub const MOVIES: [&str; 12] = [
    "Au-delà des dunes",
    "La dernière séance",
    "Les lumières du port",
    "Les couleurs",
    "Lumières",
    "Horizon",
    "Contraste",
    "Le mouvement",
    "Le rythme",
    "Saturation",
    "L’instant",
    "Plein cadre",
];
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
pub const SUMMARY:&str="À la veille de la fermeture de son cinéma, une projectionniste retrouve une bobine oubliée. Les images la conduisent vers une petite ville du littoral, où personne ne semble se souvenir du tournage. Avec un jeune musicien et une ancienne comédienne, elle remonte le fil d’une histoire qui relie trois générations. Un voyage entre mémoire, transmission et promesses, porté par les paysages de la côte et les lumières de la dernière séance.";
pub fn items() -> Vec<Item> {
    let mut items: Vec<_> = MOVIES
        .iter()
        .take(if arg("--test-films") { 3 } else { 12 })
        .enumerate()
        .map(|(i, title)| Item {
            title: title.to_string(),
            id: format!("demo{i}"),
            url: "demo".into(),
            kind: Kind::Movie,
            description: if i < 3 {
                SUMMARY
            } else {
                "Mire vidéo locale, sans son. Testez le lecteur et la reprise sans connexion."
            }
            .into(),
            group: if arg("--test-films") {
                "Cinéma · Aventure".into()
            } else if i < 6 {
                "Cinéma".into()
            } else {
                "Mouvement".into()
            },
            ..Default::default()
        })
        .collect();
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
        group: "Série".into(),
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
    for n in 0..18 {
        let series = if n >= 6 {
            format!(" {}", 1 + n / 6)
        } else {
            String::new()
        };
        items.push(Item {
            title: if named {
                format!("{}{series} {}", names[n % 6], labels[n % 6])
            } else {
                format!("{} {}", CHANNELS[n % 6], n + 1)
            },
            kind: Kind::Live,
            guide_id: "studio".into(),
            channel_number: (n % 3 == 1).then_some(101 + n as u32),
            group: if cfg!(target_abi = "sim") && arg("--test-countries") {
                ["FR | Cinéma", "DE | Sport", "IT | TV"][n % 3].into()
            } else if named {
                format!("DIRECT - FR| {}", CATEGORIES[n % 6].to_uppercase())
            } else {
                CATEGORIES[n % 6].into()
            },
            catchup: (n % 4 == 1).then(|| dock_core::Catchup {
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
pub fn color_for(i: &Item) -> u32 {
    if i.kind == Kind::Series {
        return 0x8e60a9;
    }
    let n =
        i.id.trim_start_matches("demo_tv_")
            .trim_start_matches("demo")
            .parse::<usize>()
            .unwrap_or(1);
    [0xce843e, 0x308bb6, 0x299583, 0x8e609f][n % 4]
}
pub fn poster(host: Obj, item: &Item, r: Rect) {
    let live = item.kind == Kind::Live;
    let card = panel(host, r, 0x05080a, 1., 2.);
    v!(card,"setClipsToBounds:",bool=>true);
    let col = color_for(item);
    panel(card, rect(0., 0., r.w, r.h), col, 0.20, 0.);
    let width = r.w * 1.50;
    panel(
        card,
        rect((r.w - width) / 2., r.h * 0.74 - width, width, width),
        col,
        1.,
        width / 2.,
    );
    panel(
        card,
        rect(0., r.h * 0.70, r.w, r.h * 0.30),
        0x080808,
        0.82,
        0.,
    );
    let title = lines(
        card,
        rect(
            2.,
            r.h * if live { 0.715 } else { 0.737 },
            r.w - 4.,
            r.h * 0.145,
        ),
        &item.title.to_uppercase(),
        if live {
            r.h * 0.128
        } else {
            r.w * (34. / 480.)
        },
        0.64,
        0xffffff,
        1,
    );
    center(title);
    let foot = label(
        card,
        rect(2., r.h * 0.865, r.w - 4., r.h * 0.086),
        if live {
            "CHAÎNE LOCALE"
        } else if item.kind == Kind::Series {
            "JAQUETTE LOCALE · 2014"
        } else if arg("--vhs") {
            "JAQUETTE LOCALE · 1995"
        } else {
            "JAQUETTE LOCALE · 2024"
        },
        r.h * if live { 0.03 } else { 0.019 },
        0.25,
        0xffffff,
    );
    center(foot);
}

/// Deterministic two-ridge fixture used by the original TV catalogue tests.
pub fn scenery(host: Obj, index: usize) {
    let (top, horizon, sun, far, near) = [
        (0x1a1442, 0xf5854d, 0xffcc85, 0x523352, 0x170f1c),
        (0x5799eb, 0xfcf0cc, 0xfffae6, 0x7094a8, 0x335747),
        (0x2e669e, 0xd1e6f0, 0xfffff2, 0x426b8a, 0x0d3852),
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
