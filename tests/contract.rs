#![allow(clippy::type_complexity)] // Preserve Nanolize’s original scenario signatures.
//! Reviewed Nanolize tests and the scenario outputs of c4f134a.
//! Fingerprints keep synthetic provider URLs out of the comparison diagnostics.
fn compare(suite: &str, name: &str, output: String) {
    use sha2::{Digest, Sha256};
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("nanolize_contracts/baseline.json")).unwrap();
    let key = format!("{suite}/{name}");
    assert_eq!(
        format!("{:x}", Sha256::digest(output)),
        expected[&key],
        "{key}"
    );
}
#[path = "nanolize_contracts/catalog/scenario_playlists.rs"]
mod scenario_playlists;
#[test]
fn verify_scenario_playlists() {
    for (name, f) in scenario_playlists::scenarios() {
        compare("scenario_playlists", name, f());
    }
}
#[path = "nanolize_contracts/catalog/scenario_provider.rs"]
mod scenario_provider;
#[test]
fn verify_scenario_provider() {
    for (name, f) in scenario_provider::scenarios() {
        compare("scenario_provider", name, f());
    }
}
#[path = "nanolize_contracts/catalog/test_guide.rs"]
mod test_guide;
#[test]
fn verify_guide() {
    for (name, f) in test_guide::tests() {
        eprintln!("{name}");
        f();
    }
}
#[path = "nanolize_contracts/catalog/test_m3u.rs"]
mod test_m3u;
#[test]
fn verify_m3u() {
    for (name, f) in test_m3u::tests() {
        eprintln!("{name}");
        f();
    }
}
#[path = "nanolize_contracts/catalog/test_on_demand.rs"]
mod test_on_demand;
#[test]
fn verify_on_demand() {
    for (name, f) in test_on_demand::tests() {
        eprintln!("{name}");
        f();
    }
}
#[path = "nanolize_contracts/catalog/test_replay.rs"]
mod test_replay;
#[test]
fn verify_replay() {
    for (name, f) in test_replay::tests() {
        eprintln!("{name}");
        f();
    }
}
#[path = "nanolize_contracts/catalog/test_sources.rs"]
mod test_sources;
#[test]
fn verify_sources() {
    for (name, f) in test_sources::tests() {
        eprintln!("{name}");
        f();
    }
}
#[path = "nanolize_contracts/catalog/test_xtream.rs"]
mod test_xtream;
#[test]
fn verify_xtream() {
    for (name, f) in test_xtream::tests() {
        eprintln!("{name}");
        f();
    }
}
#[path = "nanolize_contracts/family/scenario_profile_changes.rs"]
mod scenario_profile_changes;
#[test]
fn verify_scenario_profile_changes() {
    for (name, f) in scenario_profile_changes::scenarios() {
        compare("scenario_profile_changes", name, f());
    }
}
#[path = "nanolize_contracts/family/test_profile_backups.rs"]
mod test_profile_backups;
#[test]
fn verify_profile_backups() {
    for (name, f) in test_profile_backups::tests() {
        eprintln!("{name}");
        f();
    }
}
#[path = "nanolize_contracts/family/test_profile_selection.rs"]
mod test_profile_selection;
#[test]
fn verify_profile_selection() {
    for (name, f) in test_profile_selection::tests() {
        eprintln!("{name}");
        f();
    }
}
#[path = "nanolize_contracts/player/scenario_library.rs"]
mod scenario_library;
#[test]
fn verify_scenario_library() {
    for (name, f) in scenario_library::scenarios() {
        compare("scenario_library", name, f());
    }
}
#[path = "nanolize_contracts/player/scenario_watch.rs"]
mod scenario_watch;
#[test]
fn verify_scenario_watch() {
    for (name, f) in scenario_watch::scenarios() {
        compare("scenario_watch", name, f());
    }
}
#[path = "nanolize_contracts/player/test_decoder.rs"]
mod test_decoder;
#[test]
fn verify_decoder() {
    for (name, f) in test_decoder::tests() {
        eprintln!("{name}");
        f();
    }
}
#[path = "nanolize_contracts/player/test_interruptions.rs"]
mod test_interruptions;
#[test]
fn verify_interruptions() {
    for (name, f) in test_interruptions::tests() {
        eprintln!("{name}");
        f();
    }
}
#[path = "nanolize_contracts/player/test_library.rs"]
mod test_library;
#[test]
fn verify_library() {
    for (name, f) in test_library::tests() {
        eprintln!("{name}");
        f();
    }
}
#[path = "nanolize_contracts/player/test_recovery.rs"]
mod test_recovery;
#[test]
fn verify_recovery() {
    for (name, f) in test_recovery::tests() {
        eprintln!("{name}");
        f();
    }
}
#[path = "nanolize_contracts/player/test_saved_playback.rs"]
mod test_saved_playback;
#[test]
fn verify_saved_playback() {
    for (name, f) in test_saved_playback::tests() {
        eprintln!("{name}");
        f();
    }
}
