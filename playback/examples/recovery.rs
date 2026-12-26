//! Reproduce a video freeze with a healthy audio clock. No server or codec required.
use dock_playback::{Action, Sample, Watch};
fn main() {
    let mut watch = Watch::default();
    for clock in (0..100_000).step_by(500) {
        let action = watch.read(Sample {
            clock,
            position: 60_000 + clock,
            frames: 1800,
            audio: clock / 20,
            lost: 0,
            duration: 7_200_000,
            live: false,
            playing: true,
            seekable: true,
        });
        if action != Action::Hold {
            println!("{clock} ms {action:?}");
        }
        if action == Action::Stop {
            break;
        }
    }
}
