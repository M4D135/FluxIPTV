//! Generate JNI declarations only. Both native callbacks live in src/vlc.rs.
//! The LGPL-only VLC build expects these symbols at load time even though
//! Dock IPTV never requests renderer discovery.
use super::{path, run};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

fn word(bytes: &mut Vec<u8>, n: u16) {
    bytes.extend(n.to_be_bytes())
}
fn declaration(name: &str, fields: bool, entries: &[(&str, &str)]) -> Vec<u8> {
    let mut bytes = vec![0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 52];
    word(&mut bytes, 5 + 2 * entries.len() as u16);
    let utf8 = |buffer: &mut Vec<u8>, s: &str| {
        buffer.push(1);
        word(buffer, s.len() as u16);
        buffer.extend_from_slice(s.as_bytes());
    };
    utf8(&mut bytes, name);
    bytes.extend([7, 0, 1]);
    utf8(&mut bytes, "java/lang/Object");
    bytes.extend([7, 0, 3]);
    for (name, descriptor) in entries {
        utf8(&mut bytes, name);
        utf8(&mut bytes, descriptor);
    }
    for n in [0x31, 2, 4, 0] {
        word(&mut bytes, n)
    }
    if !fields {
        word(&mut bytes, 0);
    }
    word(&mut bytes, entries.len() as u16);
    for i in 0..entries.len() as u16 {
        for n in [if fields { 1 } else { 0x10a }, 5 + i * 2, 6 + i * 2, 0] {
            word(&mut bytes, n)
        }
    }
    if fields {
        word(&mut bytes, 0);
    }
    word(&mut bytes, 0);
    bytes
}

pub fn install(package: &Path, tools: &Path, platform: &Path) -> io::Result<Vec<String>> {
    let source = path("FLUX_DECODER_CACHE")?;
    let dex = package.join("dex");
    fs::create_dir_all(&dex)?;
    fs::create_dir_all(package.join("assets/licences"))?;
    let notice="assets/licences/Vibe-Lib-licences.txt";
    fs::copy("../desktop/assets/Sillage-licences.txt",package.join(notice))?;
    let mut files = vec![notice.to_string()];
    for row in include_str!("../decoder.lock")
        .lines()
        .filter(|s| !s.starts_with('#') && !s.is_empty())
    {
        let (sha, name) = row
            .split_once("  ")
            .ok_or_else(|| io::Error::other("decoder.lock"))?;
        let file = source.join(name);
        let receipt = Command::new("shasum")
            .args(["-a", "256"])
            .arg(&file)
            .output()?;
        if !receipt.status.success() || !String::from_utf8_lossy(&receipt.stdout).starts_with(sha) {
            return Err(io::Error::other(format!("Décodeur non reconnu : {name}")));
        }
        let Some(abi) = name
            .strip_prefix("android-decoder-")
            .and_then(|s| s.strip_suffix(".tar.gz"))
        else {
            continue;
        };
        let unpack = package.join(abi);
        fs::create_dir_all(&unpack)?;
        run(Command::new("tar")
            .arg("-xzf")
            .arg(&file)
            .arg("-C")
            .arg(&unpack)
            .args(["./jni", "./source-receipt.txt", "./ThirdPartyNotices.txt"]))?;
        let audit = fs::read_to_string(unpack.join("source-receipt.txt"))?;
        if !audit.lines().any(|line| line == "audit=passed")
            || !audit.lines().any(|line| line == format!("abi={abi}"))
        {
            return Err(io::Error::other("Audit du décodeur absent"));
        }
        let notice = format!("assets/licences/libvlc-{abi}.txt");
        fs::copy(unpack.join("ThirdPartyNotices.txt"), package.join(&notice))?;
        files.push(notice);
        let folder = package.join("lib").join(abi);
        fs::create_dir_all(&folder)?;
        for lib in ["libvlc.so", "libvlcjni.so", "libc++_shared.so"] {
            fs::rename(unpack.join("jni").join(abi).join(lib), folder.join(lib))?;
            files.push(format!("lib/{abi}/{lib}"));
        }
    }
    let shim = package.join("org/videolan/libvlc");
    fs::create_dir_all(&shim)?;
    let renderer = shim.join("RendererDiscoverer.class");
    let description = shim.join("RendererDiscoverer$Description.class");
    fs::write(&renderer,declaration("org/videolan/libvlc/RendererDiscoverer",false,&[
        ("createDescriptionFromNative","(Ljava/lang/String;Ljava/lang/String;)Lorg/videolan/libvlc/RendererDiscoverer$Description;"),
        ("createItemFromNative","(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;IJ)Lorg/videolan/libvlc/RendererItem;")
    ]))?;
    fs::write(
        &description,
        declaration(
            "org/videolan/libvlc/RendererDiscoverer$Description",
            true,
            &[
                ("name", "Ljava/lang/String;"),
                ("longName", "Ljava/lang/String;"),
            ],
        ),
    )?;
    let bridge = package.join("fr/estrasse/flux/rust");
    fs::create_dir_all(&bridge)?;
    let launcher = bridge.join("DockActivity.class");
    fs::write(
        &launcher,
        bridge_class(
            "DockActivity",
            "android/app/NativeActivity",
            0x104,
            &[("onActivityResult", "(IILandroid/content/Intent;)V")],
        ),
    )?;
    let media = bridge.join("DockMediaFile.class");
    fs::write(
        &media,
        bridge_class(
            "DockMediaFile",
            "android/os/ProxyFileDescriptorCallback",
            0x101,
            &[
                ("onGetSize", "()J"),
                ("onRead", "(JI[B)I"),
                ("onRelease", "()V"),
            ],
        ),
    )?;
    let web = bridge.join("DockWebViewClient.class");
    fs::write(&web,bridge_class("DockWebViewClient","android/webkit/WebViewClient",0x101,&[("onRenderProcessGone","(Landroid/webkit/WebView;Landroid/webkit/RenderProcessGoneDetail;)Z")]))?;
    let mut d8 = Command::new(tools.join("d8"));
    let input: PathBuf = source.join("libvlc-classes.jar");
    run(d8
        .args(["--min-api", "26", "--lib"])
        .arg(platform)
        .arg("--output")
        .arg(&dex)
        .arg(input)
        .arg(renderer)
        .arg(description)
        .arg(launcher)
        .arg(web)
        .arg(media))?;
    fs::rename(dex.join("classes.dex"), package.join("classes.dex"))?;
    files.push("classes.dex".into());
    Ok(files)
}

/// NativeActivity, WebViewClient and Android's proxy descriptor use virtual Java callbacks.
/// Generate declarations, a private handle, and a five-byte constructor calling
/// super(). Picker and range callback implementations are registered in Rust.
fn bridge_class(name: &str, parent: &str, access: u16, methods: &[(&str, &str)]) -> Vec<u8> {
    let mut b = vec![0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 52];
    word(&mut b, 12 + 2 * methods.len() as u16);
    let mut utf = |s: &str| {
        b.push(1);
        word(&mut b, s.len() as u16);
        b.extend_from_slice(s.as_bytes());
    };
    for text in [
        format!("fr/estrasse/flux/rust/{name}").as_str(),
        parent,
        "<init>",
        "()V",
        "Code",
        "dockHandle",
        "J",
    ] {
        utf(text)
    }
    for (name, signature) in methods {
        utf(name);
        utf(signature);
    }
    let class = 8 + 2 * methods.len() as u16;
    for name in [1, 2] {
        b.push(7);
        word(&mut b, name);
    }
    b.extend([12, 0, 3, 0, 4]); // NameAndType <init>()V
    b.push(10);
    word(&mut b, class + 1);
    word(&mut b, class + 2);
    for v in [
        0x31,
        class,
        class + 1,
        0,
        1,
        2,
        6,
        7,
        0,
        1 + methods.len() as u16,
        1,
        3,
        4,
        1,
        5,
        0,
        17,
        1,
        1,
        0,
        5,
    ] {
        word(&mut b, v);
    }
    b.extend([0x2a, 0xb7]);
    word(&mut b, class + 3);
    b.push(0xb1);
    word(&mut b, 0);
    word(&mut b, 0);
    for i in 0..methods.len() as u16 {
        for v in [access, 8 + 2 * i, 9 + 2 * i, 0] {
            word(&mut b, v)
        }
    }
    word(&mut b, 0);
    b
}
