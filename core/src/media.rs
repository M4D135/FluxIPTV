//! Only a user-selected source can create a direct video. Playlist entries
//! still go through the playlist parser and its normal scheme checks.
use super::{remote, stable_id, Catalog, Item, Kind, Source};

pub fn video_name(name: &str) -> bool {
    let Some((_, ext)) = name.rsplit_once('.') else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "mp4"
            | "m4v"
            | "mkv"
            | "webm"
            | "avi"
            | "mov"
            | "mpeg"
            | "mpg"
            | "ts"
            | "m2ts"
            | "mts"
            | "ogv"
            | "3gp"
            | "wmv"
            | "flv"
            | "vob"
    )
}

pub fn video_library(catalog: &Catalog) -> bool {
    !catalog.items.is_empty()
        && catalog
            .items
            .iter()
            .all(|i| i.kind == Kind::Movie && i.id.starts_with("video:"))
}

pub fn video_item(url: String, title: &str) -> Item {
    Item {
        id: format!("video:{}", stable_id(&url)),
        kind: Kind::Movie,
        title: title.to_owned(),
        group: "Vidéos".into(),
        url,
        ..Item::default()
    }
}

/// Do not download a whole movie through the bounded M3U text importer.
/// Keep credentials, signed parameters and opaque server paths out of titles.
pub fn network_video(source: &Source) -> Option<Catalog> {
    let Source::Playlist(raw) = source else {
        return None;
    };
    let url = remote(raw).ok()?;
    video_name(url.path()).then(|| Catalog {
        items: vec![video_item(url.into(), "Vidéo réseau")],
        guide_url: None,
    })
}

/// Precomputed once per import. Unknown dates preserve provider order.
/// Profile restrictions still apply before any artwork is requested.
pub fn recent(catalog: &Catalog) -> Vec<usize> {
    let mut ids: Vec<_> = catalog
        .items
        .iter()
        .enumerate()
        .filter(|(_, i)| matches!(i.kind, Kind::Movie | Kind::Series))
        .map(|(i, _)| i)
        .collect();
    ids.sort_by_key(|&i| std::cmp::Reverse(catalog.items[i].added_on));
    ids
}

/// Atlas order shared by the native demos. The remaining four examples
/// exercise the fallback artwork when no poster was supplied.
pub const DEMO_TITLES: [&str; 12] = [
    "L’été bleu",
    "Altitude",
    "Nocturne",
    "Lucioles",
    "Rivages",
    "Apogée",
    "Désert",
    "Minuit",
    "Un monde à part",
    "Les jours bleus",
    "La mémoire des vagues",
    "Le grand départ",
];
pub fn demo_poster(index: usize) -> Option<usize> {
    [2, 4, 6, 7, 0, 1, 5, 3].get(index).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direct_video_skips_playlist_transport_and_keeps_signed_query_private() {
        let address = "http://nas.local:8080/films/test.MKV?preview=a%2Bb";
        let src = Source::parse(address).unwrap();
        let c = crate::load_with(&src, |_| panic!("video fetched as a playlist")).unwrap();
        assert_eq!(c.items.len(), 1);
        let movie = &c.items[0];
        assert_eq!(movie.kind, Kind::Movie);
        assert_eq!(movie.url, address);
        assert!(!movie.title.contains("test"));
        assert!(!movie.id.contains("preview"));
        assert_eq!(movie.id, network_video(&src).unwrap().items[0].id);
    }

    #[test]
    fn playlists_credentials_and_local_capabilities_are_never_network_videos() {
        for url in [
            "https://example.org/index.m3u8",
            "https://example.org/list.m3u?x=.ts",
            "https://example.org/movie.mp4/other",
            "https://u:p@example.org/x.mov",
            "file:///private/clip.mkv",
            "content://documents/x.mp4",
            "javascript:alert.mp4",
        ] {
            assert!(network_video(&Source::Playlist(url.into())).is_none());
        }
    }
}
