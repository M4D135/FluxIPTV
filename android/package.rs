//! Run from rust/android. Builds an unsigned APK using the installed SDK and NDK.
#[path = "packaging/decoder.rs"]
mod decoder;
#[path = "packaging/ui.rs"]
mod ui;
use std::{env, fs, io, path::PathBuf, process::Command};

fn path(name: &str) -> io::Result<PathBuf> {
    env::var_os(name)
        .ok_or_else(|| io::Error::other(format!("{name} manquant")))
        .and_then(|value| PathBuf::from(value).canonicalize())
}

fn run(cmd: &mut Command) -> io::Result<()> {
    let status = cmd.status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "{} a échoué ({status})",
            cmd.get_program().to_string_lossy()
        )))
    }
}

fn main() -> io::Result<()> {
    let ndk = path("NDK")?.join("bin");
    let sdk = path("ANDROID_HOME")?;
    let tools = path("BUILD_TOOLS")?;
    let target = env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| "../build/cargo".into());
    let package = target.join("dock-android/pkg");
    let dest = PathBuf::from(
        env::args_os()
            .nth(1)
            .ok_or_else(|| io::Error::other("Chemin de l’APK de sortie requis"))?,
    );
    fs::create_dir_all(&package)?;
    let package = package.canonicalize()?;
    let raw = package.join("raw.apk");
    let assets = decoder::install(
        &package,
        &tools,
        &sdk.join("platforms/android-35/android.jar"),
    )?;
    if env::args().nth(1).as_deref() == Some("--verify-decoder") {
        return Ok(());
    }
    let ui = ui::stage(&package)?;
    let aapt = tools.join("aapt");
    let mut cargo = Command::new("cargo");
    cargo
        .args([
            "build",
            "--lib",
            "--locked",
            "--offline",
            "--release",
            "-j",
            "2",
        ])
        .env("CARGO_TARGET_DIR", &target);
    let arch = [
        (
            "arm64-v8a",
            "aarch64-linux-android",
            "aarch64-linux-android",
        ),
        (
            "armeabi-v7a",
            "armv7-linux-androideabi",
            "armv7a-linux-androideabi",
        ),
        ("x86_64", "x86_64-linux-android", "x86_64-linux-android"),
    ];
    for (_, triple, prefix) in arch {
        let cc = ndk.join(format!("{prefix}26-clang"));
        let key = triple.replace('-', "_");
        let target_name = key.to_ascii_uppercase();
        cargo
            .args(["--target", triple])
            .env(format!("CC_{key}"), &cc)
            .env(format!("AR_{key}"), ndk.join("llvm-ar"))
            .env(format!("CARGO_TARGET_{target_name}_LINKER"), &cc)
            .env(
                format!("CARGO_TARGET_{target_name}_RUSTFLAGS"),
                "-Clink-arg=-Wl,-z,max-page-size=16384",
            );
    }
    run(&mut cargo)?;
    run(Command::new(&aapt)
        .args([
            "package",
            "-f",
            "-M",
            "AndroidManifest.xml",
            "-S",
            "res",
            "-A",
        ])
        .arg(ui)
        .arg("-I")
        .arg(sdk.join("platforms/android-35/android.jar"))
        .args(["-0", "mp4", "-F"])
        .arg(&raw))?;
    let mut add = Command::new(&aapt);
    add.current_dir(&package).arg("add").arg(&raw).args(assets);
    for (abi, triple, _) in arch {
        let lib = format!("lib/{abi}/libdock_android.so");
        fs::create_dir_all(package.join("lib").join(abi))?;
        fs::copy(
            target.join(triple).join("release/libdock_android.so"),
            package.join(&lib),
        )?;
        add.arg(lib);
    }
    run(&mut add)?;
    run(Command::new(tools.join("zipalign"))
        .args(["-f", "-P", "16", "4"])
        .arg(&raw)
        .arg(&dest))?;
    run(Command::new(tools.join("zipalign"))
        .args(["-c", "-P", "16", "4"])
        .arg(&dest))?;
    println!("APK non signé   {}", dest.display());
    Ok(())
}
