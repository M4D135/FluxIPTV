use super::*;
use sillage::Feed as _;

#[test]
fn a_muted_track_survives_the_first_vlc_picture_and_volume_changes() {
    assert_eq!(output_volume(65, None, false), 65);
    assert_eq!(output_volume(65, Some(2), true), 0);
    assert_eq!(output_volume(65, Some(-1), true), 0);
    assert_eq!(output_volume(65, Some(-1), false), 0);
    assert_eq!(output_volume(90, Some(-1), false), 0);
    assert_eq!(output_volume(90, Some(2), false), 90);
}

#[test]
fn failed_optional_handover_keeps_the_working_player() {
    // Silent local video. The NUL guarantees that VLC rejects the hand-over
    // before resolving a library, even on a machine without VLC.
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/mire.mp4");
    let player = sillage::Player::open(
        Source::File(Arc::new(LocalFile(path))),
        Settings {
            silent: true,
            hardware: false,
            ..Default::default()
        },
        || {},
    )
    .unwrap();
    let mut inner = Inner {
        running: Running::Sillage(player),
        media: Media::Url {
            url: "file:///invalid\0".into(),
            cache: 500,
        },
        ctx: None,
        volume: 65,
        delay: 0,
        rate: 1.,
        paused: false,
        sound: Some(-1),
        base: (14, 8, 1),
        offset: 0,
        arriving: None,
        resume_at: 0,
        reason: None,
        stopped: false,
    };
    assert!(!inner.relay("Sous-titres".into(), Some(4)));
    assert!(matches!(inner.running, Running::Sillage(_)));
    assert!(inner.arriving.is_none() && inner.reason.is_none());
    assert_eq!(inner.base, (14, 8, 1));
    assert_eq!(inner.sound, Some(-1));
}

#[test]
fn automatic_choice_follows_the_measured_platforms() {
    // Other tests never change the choice, and nothing opens a player here.
    assert_eq!(automatic() == "Sillage", PROVEN);
    #[cfg(all(windows, target_arch = "x86_64"))]
    assert_eq!(automatic(), "Sillage");
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    assert_eq!(automatic(), "VLC");
    #[cfg(all(target_arch = "aarch64", any(target_os = "linux", target_os = "macos")))]
    assert_eq!(automatic(), "Sillage");
    for (choice, first) in [
        (Engine::Sillage, true),
        (Engine::Vlc, false),
        (Engine::Auto, PROVEN),
    ] {
        prefer(choice);
        assert_eq!(sillage_first(), imposed().unwrap_or(first));
    }
    let saved = serde_json::to_string(&Engine::Sillage).unwrap();
    assert_eq!(saved, "\"Sillage\"");
    // Preferences written before this choice existed.
    let home: crate::personal::Home = serde_json::from_str("{}").unwrap();
    assert!(home.engine == Engine::Auto);
}

#[test]
fn refused_media_are_remembered_without_their_address() {
    let address = "http://exemple.invalid/live/compte/secret/1.ts";
    assert_eq!(key(address), key(address));
    assert_ne!(
        key(address),
        key("http://exemple.invalid/live/compte/secret/2.ts")
    );
    let first = key(address);
    assert!(!refused(first));
    refuse(first);
    refuse(first);
    assert!(refused(first));
    for n in 0..511 {
        refuse(n);
    }
    assert!(refused(first));
    refuse(511);
    assert!(!refused(first) && refused(511));
    assert_eq!(REFUSED.lock().unwrap().len(), 512);
}

#[test]
fn only_local_files_are_opened_by_path() {
    for url in [
        "https://exemple.invalid/film.mkv",
        "file://poste/film.mkv",
        "dock-demo://transport",
    ] {
        assert!(local_path(url).is_none(), "{url}");
    }
    let file = std::env::temp_dir().join("Été à Nîmes.mkv");
    let url = url::Url::from_file_path(&file).unwrap();
    assert_eq!(local_path(url.as_str()), Some(file));
}

#[test]
fn a_channel_gives_the_same_bytes_to_every_reader_until_it_closes() {
    let feed = crate::live::demonstration();
    let first = feed.reader(Some(2000));
    let channel = Channel::new(first.clone());
    let read = |mut reader: Box<dyn Read + Send>| {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).unwrap();
        bytes
    };
    let (video, sound) = (channel.reader().unwrap(), channel.reader().unwrap());
    let bytes = read(video);
    assert!(bytes.len() > 188 && bytes.len() % 188 == 0);
    assert!(read(sound) == bytes);
    // The hand-over reads the same programme again, or goes further.
    let mut again = vec![0; 188];
    assert_eq!(first.again().read(&mut again), 188);
    assert_eq!(again, bytes[..188]);
    assert_eq!((first.start, first.at(4100).start), (2000, 4000));
    assert_eq!(first.key(), first.at(0).key());

    let open = channel.reader().unwrap();
    channel.cancel();
    assert!(read(open).is_empty());
    assert!(read(channel.reader().unwrap()).is_empty());
    // The reader kept for VLC is not affected.
    assert_eq!(first.read(&mut again), 188);
}

#[test]
fn the_packages_carry_the_notices_of_the_engine_they_contain() {
    let shipped = include_str!("../../assets/Sillage-licences.txt");
    assert!(
        shipped == sillage_lecteur::LICENCES,
        "copy lecteur/LICENCES.txt again"
    );
    for script in [
        include_str!("../../package.rs"),
        include_str!("../../distribute.rs"),
    ] {
        assert!(script.contains("Sillage-licences.txt"));
    }
}

#[test]
fn the_first_vlc_picture_cannot_reset_the_timeline() {
    let mut resume_at = 12450;
    for sample in [0, 0, 200, 12449] {
        assert_eq!(resumed_position(&mut resume_at, sample), 12450);
    }
    assert_eq!(resumed_position(&mut resume_at, 12512), 12512);
    assert_eq!(resume_at, 0);
    assert_eq!(resumed_position(&mut resume_at, 0), 0);
}
