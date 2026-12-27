//! Simulator only. Paused samples last long enough for an external simctl
//! screenshot. The clock comes from the real player and the scene number
//! is independently recovered by checks/screens.rs from the video pixels.
use super::*;
fn marker() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("HOME").unwrap())
        .join("tmp")
        .join("docktv-test-paused")
}
impl Tv {
    pub fn scene_check(&mut self) {
        let player = self.player.as_mut().unwrap();
        if !player.presenting() {
            return;
        }
        let pos = player.position;
        let kind = if player.vlc { "VLC" } else { "AVPlayer" };
        let stage = self.cinema.test_step;
        match stage {
            0 if pos > 1.5 => {
                player.skip = 120;
                player.command(3);
                player.command(3);
                let target = player.current_position();
                assert!((target - pos - 240.).abs() < 0.3);
                eprintln!("SAUT moteur={kind} depart={pos:.3} cible={target:.3}");
                self.cinema.test_hold = Some((Instant::now(), target));
                self.cinema.test_step = 1;
            }
            1 | 7
                if self.cinema.test_hold.is_some_and(|(at, target)| {
                    at.elapsed().as_secs_f64() > 1.3 && (player.position - target).abs() < 4.
                }) =>
            {
                player.command(6);
                self.cinema.test_step += 1;
            }
            2 | 4 | 8 if player.paused => {
                let expected = self.cinema.test_hold.unwrap().1;
                assert!((pos - expected).abs() < 4.);
                let checkpoint = match stage {
                    2 => 1,
                    4 => 2,
                    _ => 3,
                };
                if arg("--wait-capture") {
                    vault::isolated_bundle();
                    std::fs::write(marker(), checkpoint.to_string()).unwrap();
                }
                eprintln!("SCENE id={checkpoint} moteur={kind} position={pos:.6} cible={expected:.6} vues={} pertes={}",player.shown,player.lost);
                self.cinema.test_hold = Some((Instant::now(), pos));
                self.cinema.test_step += 1;
            }
            3 | 5 | 9
                if self
                    .cinema
                    .test_hold
                    .is_some_and(|(at, _)| at.elapsed().as_secs_f64() >= 5.0) =>
            {
                let (start, stable) = self.cinema.test_hold.unwrap();
                assert!(player.paused && (pos - stable).abs() < 0.35);
                if arg("--wait-capture") && marker().exists() {
                    assert!(start.elapsed().as_secs() < 90, "Capture non confirmée");
                    return;
                }
                eprintln!(
                    "PASS pause {kind} {:.3} s, derive {:.3} s",
                    start.elapsed().as_secs_f64(),
                    pos - stable
                );
                self.cinema.test_step += 1;
                if stage == 3 {
                    self.cinema.test_hold = Some((Instant::now(), pos));
                    self.switch_engine();
                } else {
                    player.command(6);
                }
            }
            6 if !player.paused && pos > self.cinema.test_hold.unwrap().1 + 2. => {
                player.skip = 120;
                player.command(2);
                let target = player.current_position();
                assert!((pos - target - 120.).abs() < 0.3);
                eprintln!("SAUT moteur={kind} depart={pos:.3} cible={target:.3}");
                self.cinema.test_hold = Some((Instant::now(), target));
                self.cinema.test_step = 7;
            }
            10 if !player.paused && pos > self.cinema.test_hold.unwrap().1 + 1.5 => {
                eprintln!("PASS parcours des scènes, dernier temps {pos:.3} s");
                self.cinema.test_step = 11;
                self.recorded = true;
            }
            _ => {}
        }
    }
}
