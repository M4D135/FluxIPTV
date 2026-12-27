//! Local silent programme for testing VLC track discovery and switching.
use super::vlc::Player;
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
    println!("PASS sélection de 3 pistes audio, 3 de sous-titres et désactivation des sous-titres");
    Ok(())
}
