mod tests {
    use dock_playback::*;
    fn sample(t: u64) -> Sample {
        Sample {
            clock: t,
            position: t + 60000,
            frames: 40,
            audio: t / 20,
            lost: 0,
            duration: 700000,
            live: false,
            playing: true,
            seekable: true,
        }
    }
    #[test]
    fn recovery_is_bounded_even_when_audio_continues() {
        let mut w = Watch::default();
        let mut acts = vec![];
        for t in (0..100000).step_by(500) {
            let a = w.read(sample(t));
            if a != Action::Hold {
                acts.push(a)
            }
            if a == Action::Stop {
                break;
            }
        }
        assert_eq!(
            acts,
            [Action::Resync, Action::Reopen, Action::Reopen, Action::Stop]
        );
    }
    #[test]
    fn healthy_playback_user_actions_and_network_waits_do_not_seek() {
        for case in 0..6 {
            let mut w = Watch::default();
            for t in (0..10000).step_by(500) {
                let mut s = sample(t);
                match case {
                    0 => s.frames += t / 40,
                    1 => s.playing = false,
                    2 => s.live = true,
                    3 => s.audio = 0,
                    4 => s.duration = s.position + 1000,
                    _ => {
                        if t % 2000 == 0 {
                            w.interrupt(t)
                        }
                    }
                }
                assert_eq!(w.read(s), Action::Hold)
            }
        }
    }
    #[test]
    fn resume_never_loses_position_on_a_spurious_zero_or_replays_the_end() {
        let mut l = Library::default();
        l.record("id", 60000, 120000, 1);
        l.record("id", 0, 120000, 3);
        assert_eq!(l.resume("id"), 60000);
        l.favorite("id");
        assert_eq!(
            serde_json::from_slice::<Library>(&serde_json::to_vec(&l).unwrap()).unwrap(),
            l
        );
        l.record("id", 119000, 120000, 4);
        assert_eq!(l.resume("id"), 0);
    }
}

#[test]
fn live_video_freeze_survives_media_clock_resets_without_seeking() {
    use dock_playback::*;
    for frozen in [false, true] {
        let mut watch = Watch::default();
        for t in (0..=12000).step_by(500) {
            let frame = Sample {
                clock: t,
                position: (t + 8000) % 10000,
                frames: 40 + if frozen { 0 } else { t / 20 },
                audio: t / 20,
                lost: 0,
                duration: 0,
                live: true,
                playing: true,
                seekable: true,
            };
            assert_eq!(
                watch.read(frame),
                if frozen && t == 12000 {
                    Action::Reopen
                } else {
                    Action::Hold
                }
            );
        }
    }
}
