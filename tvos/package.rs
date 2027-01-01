//! Build the Rust tvOS bundle from tvos/, for an Apple silicon simulator or a device.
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
    let sim = env::args().nth(1).as_deref() == Some("sim");
    let isolated = sim && env::args().nth(2).as_deref() == Some("--isolated");
    let test_id = if env::args().nth(3).as_deref() == Some("--media") {
        "com.m4d135.FluxIPTV.RustTV.SuiteMedia"
    } else {
        "com.m4d135.FluxIPTV.RustTV.SuiteTest"
    };
    let sdk = if sim { "appletvsimulator" } else { "appletvos" };
    let platform = if sim { "AppleTVSimulator" } else { "AppleTVOS" };
    let arch = if sim {
        "aarch64-apple-tvos-sim"
    } else {
        "aarch64-apple-tvos"
    };
    let subdir = if sim {
        "tvos-arm64_x86_64-simulator"
    } else {
        "tvos-arm64"
    };
    let sdk_path = Command::new("xcrun")
        .args(["--sdk", sdk, "--show-sdk-path"])
        .output()?;
    assert!(sdk_path.status.success());
    let sdk_path = String::from_utf8_lossy(&sdk_path.stdout);
    let vlc = PathBuf::from(env::var_os("VLCKIT_XCFRAMEWORK").expect("VLCKIT_XCFRAMEWORK requis"))
        .join(subdir)
        .canonicalize()?;
    let out = PathBuf::from("../build/tvos").join(sdk);
    let bundle = out.join("Payload/DockTV.app");
    fs::create_dir_all(&out)?;
    fs::create_dir_all("../build/cargo")?;
    let target = PathBuf::from("../build/cargo").canonicalize()?;
    let mut cargo = Command::new("cargo");
    cargo
        .env("SDKROOT", sdk_path.trim())
        .env("TVOS_DEPLOYMENT_TARGET", "17.0")
        .env("CARGO_TARGET_DIR", &target)
        .args([
            "rustc", "--bin", "dock-tv", "--locked", "-j", "2", "--target", arch,
        ]);
    // Cross-target Cargo builds can otherwise hold the host workspace lock.
    // The optional isolated profile inherits the exact release settings.
    let profile = if sim {
        "debug"
    } else if env::args().nth(2).as_deref() == Some("--dist") {
        cargo.args([
            "--profile",
            "tvosdist",
            "--config",
            r#"profile.tvosdist.inherits="release""#,
        ]);
        "tvosdist"
    } else {
        cargo.arg("--release");
        "release"
    };
    cargo.args([
        "--",
        "-C",
        &format!("link-arg=-F{}", vlc.display()),
        "-C",
        "link-arg=-Wl,-needed_framework,VLCKit",
        "-C",
        "link-arg=-Wl,-rpath,@executable_path/Frameworks",
    ]);
    if isolated {
        // Simulator Security.framework obtains Keychain access groups from
        // the embedded plist, independent of production signing.
        let plist = out.join("tests.plist");
        fs::write(
            &plist,
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>application-identifier</key><string>LOCALTESTS.{test_id}</string>
<key>keychain-access-groups</key><array><string>LOCALTESTS.{test_id}</string></array>
</dict></plist>"#
            ),
        )?;
        cargo.arg("-C").arg(format!(
            "link-arg=-Wl,-sectcreate,__TEXT,__entitlements,{}",
            plist.canonicalize()?.display()
        ));
    }
    run(&mut cargo)?;
    // Reusing a signed bundle would ship its previous provisioning profile,
    // signatures and any obsolete resources in the next unsigned archive.
    if bundle.try_exists()? {
        if bundle.is_symlink()
            || out.join("Payload").is_symlink()
            || bundle.join(".garder").exists()
        {
            return Err(io::Error::other("Paquet tvOS protégé ou lié"));
        }
        fs::remove_dir_all(&bundle)?;
    }
    fs::create_dir_all(&bundle)?;
    fs::copy(
        target.join(arch).join(profile).join("dock-tv"),
        bundle.join("dock-tv"),
    )?;
    for f in [
        "Info.plist",
        "mire.mp4",
        "VLCKit-LGPL.txt",
        "PrivacyInfo.xcprivacy",
    ] {
        fs::copy(f, bundle.join(f))?;
    }
    fs::copy(
        "../core/assets/bibliotheque.png",
        bundle.join("bibliotheque.png"),
    )?;
    fs::copy("../desktop/assets/Sillage-licences.txt",bundle.join("Vibe-Lib-licences.txt"))?;
    for folder in ["Backdrops", "DockPacks"] {
        run(Command::new("ditto").arg(folder).arg(bundle.join(folder)))?;
    }
    let fw = bundle.join("Frameworks/VLCKit.framework");
    fs::create_dir_all(&fw)?;
    let input = vlc.join("VLCKit.framework");
    fs::copy(input.join("Info.plist"), fw.join("Info.plist"))?;
    if sim {
        run(Command::new("xcrun")
            .arg("lipo")
            .arg(input.join("VLCKit"))
            .args(["-thin", "arm64", "-output"])
            .arg(fw.join("VLCKit")))?;
    } else {
        fs::copy(input.join("VLCKit"), fw.join("VLCKit"))?;
    }
    let icons = out.join("assets.plist");
    run(Command::new("xcrun")
        .args([
            "actool",
            "--platform",
            sdk,
            "--target-device",
            "tv",
            "--minimum-deployment-target",
            "17.0",
            "--app-icon",
            "App Icon & Top Shelf Image",
            "--output-partial-info-plist",
        ])
        .arg(&icons)
        .arg("--compile")
        .arg(&bundle)
        .arg("Assets.xcassets"))?;
    let info = bundle.join("Info.plist");
    let edit = |command: String| {
        run(Command::new("/usr/libexec/PlistBuddy")
            .arg("-c")
            .arg(command)
            .arg(&info))
    };
    edit(format!("Merge {}", icons.display()))?;
    if isolated {
        edit(format!("Set :CFBundleIdentifier {test_id}"))?;
    }
    edit("Add :CFBundleSupportedPlatforms array".into())?;
    edit(format!(
        "Add :CFBundleSupportedPlatforms:0 string {platform}"
    ))?;
    edit(format!("Add :DTPlatformName string {sdk}"))?;
    if sim {
        for p in [&fw, &bundle] {
            run(Command::new("codesign")
                .args(["--force", "--sign", "-", "--timestamp=none"])
                .arg(p))?;
        }
    } else {
        run(Command::new("ditto").current_dir(&out).args([
            "-c",
            "-k",
            "--norsrc",
            "--keepParent",
            "Payload",
            "Dock-IPTV-Rust-tvOS.ipa",
        ]))?;
    }
    println!("Paquet {}", Path::new(&bundle).display());
    Ok(())
}
