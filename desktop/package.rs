//! Run from the workspace root after cargo build --release -p dock-iptv.
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
};

fn run(c: &mut Command) -> io::Result<()> {
    if c.status()?.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("Échec de {:?}", c.get_program())))
    }
}
fn main() -> io::Result<()> {
    let output = env::args_os()
        .nth(1)
        .ok_or_else(|| io::Error::other("Indiquer le nom du ZIP"))?;
    let vlc = env::var_os("VLCKIT_FRAMEWORK")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            "/Applications/FluxIPTV.app/Contents/Frameworks/VLCKit.framework".into()
        });
    let app = Path::new("build/macos/Dock Player.app");
    let contents = app.join("Contents");
    let exe = contents.join("MacOS/dock-iptv");
    let framework = contents.join("Frameworks/VLCKit.framework");
    for folder in ["Resources", "MacOS", "Frameworks"] {
        fs::create_dir_all(contents.join(folder))?;
    }
    fs::copy("desktop/Info.plist", contents.join("Info.plist"))?;
    for name in [
        "AppIcon.icns",
        "VLCKit-LGPL-2.1.txt",
        "Sillage-licences.txt",
    ] {
        fs::copy(
            Path::new("desktop/assets").join(name),
            contents.join("Resources").join(name),
        )?;
    }
    fs::copy("build/cargo/release/dock-iptv", &exe)?;
    run(Command::new("ditto").arg(vlc).arg(&framework))?;
    for object in [framework.as_path(), app] {
        run(Command::new("codesign")
            .args(["--force", "--timestamp=none", "--sign", "-"])
            .arg(object))?;
    }
    run(Command::new("codesign")
        .args(["--verify", "--strict", "--deep"])
        .arg(app))?;
    run(Command::new(&exe).arg("--verify-playback"))?;
    run(Command::new("ditto")
        .args(["-c", "-k", "--keepParent"])
        .arg(app)
        .arg(output))
}
