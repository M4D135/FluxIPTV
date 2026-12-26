//! Package only the shared declarative artwork and CSS. Avoid the desktop
//! 4K artwork when the original has a TV-sized alternative.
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
            if dir == "walls" && root.join("assets/walls-tv").join(&file).exists() {
                continue;
            }
            fs::copy(item.path(), output.join(file))?;
        }
    }
    Ok(dest)
}
