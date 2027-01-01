//! Local silent programme for testing VLC track discovery and switching.
use super::engine::Player;
use std::time::{Duration, Instant};
pub fn fixture() -> Result<String, String> {
    super::local_media("salle.mkv", include_bytes!("../assets/salle.mkv"))
}
pub fn verify(url: &str) -> Result<(), String> {
    let player = Player::open(url, 500, None, 0)?;
    let start = Instant::now();
    for sub in [false, true] {
        let tracks = loop {
            let tracks = player.tracks(sub);
            if tracks.iter().filter(|(id, _, _)| *id >= 0).count() == 3 {
                break tracks;
            }
            if start.elapsed() > Duration::from_secs(12) {
                return Err("Trois pistes attendues sur la démo locale".into());
            }
            std::thread::sleep(Duration::from_millis(40));
        };
        for (id, name, _) in tracks
            .into_iter()
            .rev()
            .filter(|(id, _, _)| *id >= 0 || sub)
        {
            player.select(sub, id);
            let request = Instant::now();
            while !player
                .tracks(sub)
                .iter()
                .any(|&(n, _, current)| n == id && current)
            {
                if request.elapsed() > Duration::from_secs(4) {
                    return Err(format!("Sélection non confirmée pour {name}"));
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            println!(
                "{} {id} · {name}",
                if sub { "Sous-titres" } else { "Audio" }
            );
        }
    }
    drop(player);
    verify_memory(url)?;
    println!("PASS sélection de 3 pistes audio, 3 de sous-titres et désactivation des sous-titres");
    Ok(())
}

// Reopen the local programme with a different episode identity. Go through
// the production selector and read back VLC's actual selections.
fn verify_memory(url: &str) -> Result<(), String> {
    let ctx = eframe::egui::Context::default();
    let open = |episode| {
        crate::Session::new(
            &ctx,
            crate::Item {
                kind: crate::Kind::Episode,
                id: format!("local:episode:{episode}"),
                url: url.into(),
                ..Default::default()
            },
            &crate::Library::default(),
            0,
            500,
        )
    };
    let mut profile = crate::personal::Person::default();
    let mut first = open(1)?;
    let start = Instant::now();
    let (a, b) = loop {
        let find = |sub, word: &str| {
            first
                .player
                .tracks(sub)
                .into_iter()
                .find(|t| t.1.contains(word))
        };
        if let (Some(a), Some(b)) = (find(false, "Anglais"), find(true, "malentendants")) {
            break (a, b);
        }
        if start.elapsed() > Duration::from_secs(12) {
            return Err("Pistes de la mire incomplètes".into());
        }
        std::thread::sleep(Duration::from_millis(40));
    };
    if !first.choose_track(&mut profile, false, a.0, &a.1, "")
        || !first.choose_track(&mut profile, true, b.0, &b.1, &a.1)
    {
        return Err("Commande VLC refusée".into());
    }
    drop(first);
    let mut next = open(2)?;
    let start = Instant::now();
    let mut stable = None;
    loop {
        next.restore_tracks(&profile);
        let active = |sub, label: &str| next.player.tracks(sub).iter().any(|t| t.2 && t.1 == label);
        if active(false, &a.1) && active(true, &b.1) {
            if stable.get_or_insert_with(Instant::now).elapsed() >= Duration::from_millis(400) {
                break;
            }
        } else {
            stable = None;
        }
        if start.elapsed() > Duration::from_secs(12) {
            return Err("Reprise réelle des pistes non confirmée".into());
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    println!("PASS épisode suivant · son anglais et sous-titres français malentendants confirmés par VLC");
    Ok(())
}
