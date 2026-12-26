//! Combine only wasm-bindgen generated glue and the Wasm module into one local file.
//! Run after wasm-bindgen --target no-modules, passing the output directory and HTML path.
use std::{
    env,
    fs::{self, File},
    path::PathBuf,
    process::Command,
};

fn main() -> std::io::Result<()> {
    let mut args = env::args_os().skip(1);
    let inputs = PathBuf::from(args.next().expect("wasm-bindgen output directory"));
    let destination = args.next().expect("HTML output path");
    let bindings = fs::read_to_string(inputs.join("dock_web.js"))?;
    assert!(!bindings.to_ascii_lowercase().contains("</script"));
    let encoded = Command::new("base64")
        .stdin(File::open(inputs.join("dock_web_bg.wasm"))?)
        .output()?;
    assert!(encoded.status.success());
    let data = String::from_utf8(encoded.stdout)
        .unwrap()
        .replace(['\r', '\n'], "");
    let page = include_str!("index.html")
        .replace("/*BINDINGS*/", &bindings)
        .replace("/*WASM*/", &data);
    fs::write(destination, page)
}
