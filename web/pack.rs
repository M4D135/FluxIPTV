//! Build a single, offline HTML package. JavaScript is limited to generated bindings,
//! their bootstrap and unmodified optional third-party decoders with notices.
use std::{
    env,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::Command,
};

fn encode(path: impl AsRef<Path>) -> io::Result<String> {
    let output = Command::new("base64").stdin(File::open(path)?).output()?;
    if !output.status.success() {
        return Err(io::Error::other("base64"));
    }
    Ok(String::from_utf8(output.stdout)
        .unwrap()
        .replace(['\r', '\n'], ""))
}
fn script(path: impl AsRef<Path>) -> io::Result<String> {
    let code = fs::read_to_string(path)?;
    if code.to_ascii_lowercase().contains("</script") {
        return Err(io::Error::other("Unexpected script tag"));
    }
    Ok(format!("<script>{code}\n</script>"))
}
fn main() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let inputs = PathBuf::from(args.next().expect("wasm-bindgen output directory"));
    let destination = args.next().expect("HTML output path");
    let mut styles = String::new();
    let mut decoder = String::new();
    let mut notices = String::new();
    if let Some(legacy) = args.next() {
        let root = PathBuf::from(legacy);
        let vendor = root.join("vendor");
        for (file, sha) in [
            (
                "hls-1.7.4.min.js",
                "cfc70cc9e9fc63d071919e087670abc760c8fd1bc889b88588026e4d22193bbe",
            ),
            (
                "mpegts-1.8.2.min.js",
                "bda31748736a69cb610c2edf4623e633f1f4f47b5bda83668c8d287e51b0c3a8",
            ),
        ] {
            let path = vendor.join(file);
            let digest = Command::new("shasum")
                .args(["-a", "256"])
                .arg(&path)
                .output()?;
            if !digest.status.success()
                || String::from_utf8_lossy(&digest.stdout)
                    .split_whitespace()
                    .next()
                    != Some(sha)
            {
                return Err(io::Error::other(format!("Version inattendue de {file}")));
            }
            decoder.push_str(&script(path)?);
        }
        for file in [
            "hls-LICENSE.txt",
            "mpegts-1.8.2.NOTICE.txt",
            "mpegts-LICENSE.txt",
        ] {
            let legal = fs::read_to_string(vendor.join(file))?
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            notices.push_str(&format!(
                "<details><summary>{file}</summary><pre>{legal}</pre></details>"
            ));
        }
    }
    for name in (0..12)
        .map(|i| format!("film-{i}"))
        .chain(["series".into()])
    {
        let data = encode(format!("assets/demo/{name}.png"))?;
        styles.push_str(&format!(
            r#"#list .sleeve[data-demo="{name}"]{{background:url(data:image/png;base64,{data}) center/cover}}"#
        ));
    }
    let dock = Path::new("assets/dock");
    for (skin, art) in [
        ("neon90", "neon-90"),
        ("nightGlass", "verre-nocturne"),
        ("artDeco", "art-deco"),
        ("amber", "ambre"),
        ("ceramic", "ceramique"),
    ] {
        let plate = encode(dock.join(format!("plate-{art}.png")))?;
        styles.push_str(&format!(
            ":is(body,.theme-preview)[data-theme={skin}]{{--pack-plate:url(data:image/png;base64,{plate});"
        ));
        for (mode, icon) in [
            ("direct", "live"),
            ("films", "movie"),
            ("series", "series"),
            ("recherche", "search"),
            ("favoris", "favorites"),
            ("reglages", "settings"),
        ] {
            let image = encode(dock.join(format!("{art}-{icon}.png")))?;
            styles.push_str(&format!(
                "--pack-{mode}:url(data:image/png;base64,{image});"
            ));
        }
        styles.push('}');
    }
    // Android also consumes style.css. Keep its fixed timeline intact and
    // package the interactive browser grid here, in the same cascade order.
    let mut css = include_str!("style.css").to_owned();
    let guide = css.find(".desktop-guide[open]").expect("guide styles");
    let end = css
        .find("/* The picture of the player of the device")
        .expect("device styles");
    css.replace_range(guide..end, include_str!("guide.css"));
    let mut assets = fs::read_dir("assets")?
        .filter_map(|p| p.ok().map(|p| p.path()))
        .collect::<Vec<_>>();
    assets.sort();
    let mut walls = String::new();
    for p in assets {
        if p.extension().is_none_or(|v| v != "jpg") {
            continue;
        }
        let id = p.file_stem().unwrap().to_string_lossy();
        let name = format!("wall-{id}");
        for kind in ["walls", "walls-tv"] {
            let path = Path::new("assets").join(kind).join(format!("{id}.jpg"));
            if path.exists() {
                let full = encode(path)?;
                walls.push_str(&format!(
                    r#"<meta id="{kind}-{id}" content="data:image/jpeg;base64,{full}">"#
                ));
            }
        }
        let data = encode(&p)?;
        styles.push_str(&format!(
            ":root{{--{name}:url(data:image/jpeg;base64,{data})}}"
        ));
        css = css.replace(
            &format!("url(./assets/{id}.jpg)"),
            &format!("var(--{name})"),
        );
    }
    if css.contains("url(./assets/") {
        return Err(io::Error::other("Ressource CSS absente"));
    }
    let html = include_str!("index.html")
        .replace("/*HISTORIC*/", &css)
        .replace("/*PORT*/", include_str!("port.css"))
        .replace("/*SAMPLE*/", &encode("../desktop/assets/mire.mp4")?)
        .replace("/*ILLUSTRATIONS*/", &styles)
        .replace("<!--NOTICES-->", &notices)
        .replace("<!--DECODERS-->", &decoder)
        .replace("<!--BINDINGS-->", &script(inputs.join("dock_web.js"))?)
        .replace("/*WASM*/", &encode(inputs.join("dock_web_bg.wasm"))?)
        .replace("<!--WALLS-->", &walls);
    fs::write(destination, html)
}
