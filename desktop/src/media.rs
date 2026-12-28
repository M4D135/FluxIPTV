//! Import one chosen video or the immediate video files of a mounted folder.
//! This path is separate from network playlists and never scans subfolders.
use dock_core::{
    media::{video_item, video_name},
    Catalog, Item, Source,
};
use std::path::Path;
fn item(path: &Path) -> Option<Item> {
    let filename = path.file_name()?.to_str()?;
    if !video_name(filename) || !path.is_file() {
        return None;
    }
    Some(video_item(
        url::Url::from_file_path(path).ok()?.into(),
        path.file_stem()?.to_str()?,
    ))
}
pub(super) fn selected(src: &Source) -> Option<Result<Catalog, String>> {
    let Source::Playlist(raw) = src else {
        return None;
    };
    if raw.contains("://") || raw == "demo" {
        return None;
    }
    let path = Path::new(raw);
    if !path.is_dir() && !video_name(raw) {
        return None;
    }
    Some(open(path))
}
fn open(path: &Path) -> Result<Catalog, String> {
    let path = std::path::absolute(path).map_err(|_| "Chemin invalide.")?;
    let mut items = vec![];
    if path.is_dir() {
        for e in std::fs::read_dir(path)
            .map_err(|_| "Dossier inaccessible.")?
            .flatten()
        {
            if e.file_type().is_ok_and(|t| t.is_file())
                && !e.file_name().to_string_lossy().starts_with('.')
            {
                if let Some(video) = item(&e.path()) {
                    items.push(video);
                }
            }
        }
        items.sort_by_cached_key(|it| it.title.to_lowercase());
    } else if let Some(video) = item(&path) {
        items.push(video);
    }
    if items.is_empty() {
        return Err("Aucune vidéo lisible à cet emplacement.".into());
    }
    Ok(Catalog {
        items,
        guide_url: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mounted_folder_selects_videos_without_reading_or_importing_siblings() {
        let dir = std::env::temp_dir().join(format!("dock-video-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        for name in [
            "Nuit #7.MKV",
            "Écran.mp4",
            "private.txt",
            ".cache.mp4",
            "list.m3u",
        ] {
            std::fs::write(dir.join(name), []).unwrap();
        }
        let c = open(&dir).unwrap();
        assert_eq!(c.items.len(), 2);
        let v = &c.items[0];
        assert_eq!(v.title, "Nuit #7");
        assert!(v.url.starts_with("file:///") && v.url.contains("%20%237"));
        assert_eq!(open(&dir.join("Nuit #7.MKV")).unwrap().items[0].id, v.id);
        assert!(selected(&Source::Playlist("https://server.invalid/file.mkv".into())).is_none());
        assert!(selected(&Source::Playlist(
            dir.join("list.m3u").to_string_lossy().into()
        ))
        .is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
