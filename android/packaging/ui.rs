//! Package the shared declarative artwork and CSS. The Studio uses the full
//! wallpaper for the preview. Other views choose a TV or fluid derivative.
use std::{
    fs, io,
    path::{Path, PathBuf},
};
pub fn stage(pkg: &Path) -> io::Result<PathBuf> {
    let root = Path::new("../web");
    let dest = pkg.join("ui");
    fs::create_dir_all(&dest)?;
    fs::copy(root.join("style.css"), dest.join("style.css"))?;
    fs::copy("tv-compat.css", dest.join("tv-compat.css"))?;
    // The Studio grid and the fluid preset use the small originals.
    let assets = dest.join("assets");
    fs::create_dir_all(&assets)?;
    fs::copy(
        "../core/assets/bibliotheque.png",
        assets.join("bibliotheque.png"),
    )?;
    for item in fs::read_dir(root.join("assets"))? {
        let path = item?.path();
        if path.extension().is_some_and(|e| e == "jpg") {
            fs::copy(&path, assets.join(path.file_name().unwrap()))?;
        }
    }
    for dir in ["demo", "dock", "walls", "walls-tv"] {
        let source = root.join("assets").join(dir);
        let output = dest.join("assets").join(dir);
        fs::create_dir_all(&output)?;
        for item in fs::read_dir(source)? {
            let item = item?;
            let file = item.file_name();
            if !matches!(
                item.path().extension().and_then(|s| s.to_str()),
                Some("jpg" | "png")
            ) {
                continue;
            }
            fs::copy(item.path(), output.join(file))?;
        }
    }
    Ok(dest)
}
