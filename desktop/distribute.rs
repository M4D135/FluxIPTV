//! Package the linked x86-64 programs on macOS, with no install on the build host.
//! rustc --edition 2021 desktop/distribute.rs -o build/dist && build/dist OUTPUT
use std::{
    env,
    fs::{self, File},
    io::{self, Write},
    path::Path,
    process::Command,
};

fn tool(cmd: &mut Command) -> io::Result<()> {
    let result = cmd.output()?;
    if result.status.success() {
        Ok(())
    } else {
        Err(io::Error::other(String::from_utf8_lossy(&result.stderr)))
    }
}
fn tar(root: &Path, path: &Path, entries: &[&str]) -> io::Result<()> {
    tool(
        Command::new("tar")
            .env("COPYFILE_DISABLE", "1")
            .args([
                "--format", "ustar", "--uid", "0", "--gid", "0", "--uname", "root", "--gname",
                "root", "-czf",
            ])
            .arg(path)
            .arg("-C")
            .arg(root)
            .args(entries),
    )
}
fn member(file: &mut File, name: &str, bytes: &[u8]) -> io::Result<()> {
    // Debian 2.0 uses the common, short-name ar format, padded on even bytes.
    assert!(name.len() <= 15);
    let head = format!(
        "{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
        format!("{name}/"),
        0,
        0,
        0,
        100644,
        bytes.len()
    );
    assert_eq!(head.len(), 60);
    file.write_all(head.as_bytes())?;
    file.write_all(bytes)?;
    if bytes.len() % 2 == 1 {
        file.write_all(b"\n")?
    }
    Ok(())
}
fn main() -> io::Result<()> {
    let out = fs::canonicalize(
        env::args_os()
            .nth(1)
            .ok_or_else(|| io::Error::other("Dossier de sortie requis"))?,
    )?;
    let build = Path::new("build/desktop-dist");
    let app = build.join("data/opt/dock-iptv-rust");
    let control = build.join("control");
    let entry = build.join("data/usr/share/applications");
    let win = build.join("windows");
    for dir in [&app, &control, &entry, &win] {
        fs::create_dir_all(dir)?
    }
    let linux = "Dock-IPTV-Linux-x64";
    let windows = "Dock-IPTV-Windows-x64.exe";
    let elf = fs::read(out.join(linux))?;
    let pe = fs::read(out.join(windows))?;
    if elf.get(..5) != Some(b"\x7fELF\x02")
        || elf.get(18..20) != Some(&[62, 0])
        || pe.get(..2) != Some(b"MZ")
    {
        return Err(io::Error::other("Format binaire inattendu"));
    }
    fs::copy(out.join(linux), app.join("dock-iptv"))?;
    fs::copy("desktop/assets/icon.png", app.join("icon.png"))?;
    fs::copy(out.join(windows), win.join(windows))?;
    // The historical PC frontend was the Web client. Keep its self-contained
    // Wasm build available alongside the native VLC and system-keychain client.
    let web = "Dock-IPTV-Web.html";
    let include_web = out.join(web).is_file();
    for dest in [&app, &win] {
        let target = dest.join(web);
        if include_web {
            fs::copy(out.join(web), target)?;
        } else if target.exists() {
            fs::remove_file(target)?;
        }
        fs::copy("README.md", dest.join("README.md"))?;
    }
    fs::write(entry.join("dock-iptv-rust.desktop"),"[Desktop Entry]\nType=Application\nName=Dock IPTV Rust\nComment=Lire vos listes et vidéos\nExec=/opt/dock-iptv-rust/dock-iptv\nIcon=/opt/dock-iptv-rust/icon.png\nTerminal=false\nCategories=AudioVideo;Player;Video;\n")?;
    if include_web {
        use std::fs::OpenOptions;
        let mut menu = OpenOptions::new()
            .append(true)
            .open(entry.join("dock-iptv-rust.desktop"))?;
        writeln!(menu, "Actions=Web;\n\n[Desktop Action Web]\nName=Interface Web de Dock IPTV\nExec=xdg-open /opt/dock-iptv-rust/{web}")?;
    }
    let version = include_str!("Cargo.toml")
        .lines()
        .find_map(|s| s.strip_prefix("version = "))
        .unwrap()
        .trim_matches('"');
    fs::write(control.join("control"),format!("Package: dock-iptv-rust\nVersion: {version}-2\nArchitecture: amd64\nSection: video\nPriority: optional\nMaintainer: Dock IPTV <local@localhost>\nDepends: libc6, libgl1, libx11-6, libxkbcommon0, libxkbcommon-x11-0, libx11-xcb1, libxi6, libxcursor1, libxrandr2, libvlc5, vlc-plugin-base, libsecret-tools\nRecommends: vlc, libegl1, libwayland-client0\nDescription: Lecteur Dock IPTV Rust pour essais locaux\n Client avec catalogue, guide TV, profils et lecture de sources personnelles.\n"))?;
    tar(&control, &build.join("control.tar.gz"), &["./control"])?;
    tar(
        &build.join("data"),
        &build.join("data.tar.gz"),
        &["./opt", "./usr"],
    )?;
    let mut deb = File::create(out.join("Dock-IPTV-Linux-amd64.deb"))?;
    deb.write_all(b"!<arch>\n")?;
    member(&mut deb, "debian-binary", b"2.0\n")?;
    for path in ["control.tar.gz", "data.tar.gz"] {
        member(&mut deb, path, &fs::read(build.join(path))?)?
    }
    for (name, dir, mut entries) in [
        ("Windows", &win, vec![windows, "README.md"]),
        ("Linux", &app, vec!["dock-iptv", "icon.png", "README.md"]),
    ] {
        if include_web {
            entries.push(web);
        }
        let archive = out.join(format!("Dock-IPTV-{name}-x64.zip"));
        let temp = build.join(format!("{name}.zip"));
        if temp.exists() {
            fs::remove_file(&temp)?
        }
        tool(
            Command::new("zip")
                .current_dir(dir)
                .args(["-Xq", "-9"])
                .arg(env::current_dir()?.join(&temp))
                .args(&entries),
        )?;
        tool(Command::new("unzip").arg("-tq").arg(&temp))?;
        fs::rename(temp, archive)?;
    }
    Ok(())
}
