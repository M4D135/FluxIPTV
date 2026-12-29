//! Scan only the location chosen by this user. Recursion is opt-in.
use dock_core::folder::{self, Folder};
use dock_core::{
    media::{video_item, video_name},
    Catalog, Item, Source,
};
use std::collections::BTreeMap;
use std::path::Path;
fn file_item(path: &Path) -> Option<Item> {
    let filename = path.file_name()?.to_str()?;
    if !video_name(filename) {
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
    if let Some((folder, dav, path)) = Folder::decode(raw) {
        return (!dav).then(|| scan(Path::new(path), Some(folder)));
    }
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
    scan(path, None)
}

fn scan(path: &Path, choice: Option<Folder>) -> Result<Catalog, String> {
    let root = std::path::absolute(path).map_err(|_| "Chemin invalide.")?;
    let mut items = BTreeMap::new();
    if root.is_dir() {
        let mut pending = vec![(root, 0)];
        let mut visited = 0usize;
        while let Some((path, depth)) = pending.pop() {
            let entries = std::fs::read_dir(&path).map_err(|_| "Dossier inaccessible.")?;
            for e in entries {
                let e = e.map_err(|_| "Impossible de lire ce dossier.")?;
                visited += 1;
                if visited > 200_000 || depth > 32 {
                    return Err("Choisissez un sous-dossier plus petit.".into());
                }
                if e.file_name().to_string_lossy().starts_with('.') {
                    continue;
                }
                let Ok(ty) = e.file_type() else { continue };
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt;
                    if std::fs::symlink_metadata(e.path())
                        .map_or(true, |m| m.file_attributes() & 0x400 != 0)
                    {
                        continue;
                    }
                }
                if ty.is_dir() && choice.is_some_and(|f| f.recursive) {
                    pending.push((e.path(), depth + 1));
                } else if ty.is_file() {
                    if let Some(mut item) = file_item(&e.path()) {
                        if let Some(folder) = choice {
                            folder.classify(
                                &mut item,
                                if depth > 0 {
                                    path.file_name().and_then(|n| n.to_str())
                                } else {
                                    None
                                },
                            );
                        }
                        if let Ok(date) = e.metadata().and_then(|m| m.modified()).and_then(|t| {
                            t.duration_since(std::time::UNIX_EPOCH)
                                .map_err(std::io::Error::other)
                        }) {
                            item.added_on = (date.as_secs() / 86400)
                                .checked_sub(10957)
                                .and_then(|v| u16::try_from(v).ok());
                        }
                        items.insert(item.id.clone(), item);
                    }
                }
            }
        }
    } else if choice.is_none() && root.is_file() {
        if let Some(item) = file_item(&root) {
            items.insert(item.id.clone(), item);
        }
    }
    folder::catalog(items)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folders_remember_classification_and_never_follow_links() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Collection");
        let sub = dir.join("Saison 1");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(tmp.path().join("outside.mp4"), []).unwrap();
        std::fs::write(sub.join("S01E01.MKV"), []).unwrap();
        std::fs::write(dir.join("Intro.mov"), []).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(tmp.path(), dir.join("loop")).unwrap();
        assert_eq!(open(&dir).unwrap().items.len(), 1);
        let folder = Folder {
            category: folder::Category::Series,
            recursive: true,
        };
        let source = folder.source(dir.to_str().unwrap(), false).unwrap();
        let c = selected(&source).unwrap().unwrap();
        assert_eq!(c.items.len(), 2);
        assert!(c
            .items
            .iter()
            .all(|i| i.kind == dock_core::Kind::Series && i.url.starts_with("file:///")));
        assert!(c.items.iter().any(|i| i.group == "Saison 1"));
        assert!(selected(&folder.source("https://nas.local/films", true).unwrap()).is_none());
    }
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
