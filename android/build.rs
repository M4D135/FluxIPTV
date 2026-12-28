//! Keeping the visible build number tied to the APK avoids stale settings labels.
fn main() {
    println!("cargo:rerun-if-changed=AndroidManifest.xml");
    let manifest = include_str!("AndroidManifest.xml");
    let attribute = |name: &str| {
        manifest
            .split_once(&format!("android:{name}=\""))
            .and_then(|(_, rest)| rest.split_once('"'))
            .map(|(value, _)| value)
            .expect("Missing Android version attribute")
    };
    assert_eq!(attribute("versionName"), env!("CARGO_PKG_VERSION"));
    let code: u32 = attribute("versionCode")
        .parse()
        .expect("Invalid versionCode");
    println!("cargo:rustc-env=ANDROID_VERSION_CODE={code}");
}
