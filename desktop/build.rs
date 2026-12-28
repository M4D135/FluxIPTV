//! Windows resource used by the desktop application and the standalone
//! migration helper. From the repository root, `rustc --edition 2021
//! desktop/build.rs -o build/icon` then `build/icon build/icon.res` emits
//! the resource for a separate rustc invocation with `-C link-arg=build/icon.res`.
use std::{env, fs, io, path::PathBuf};

// A Win32 .res record with ordinal type/name, neutral language and no timestamp.
fn record(out: &mut Vec<u8>, kind: u16, id: u16, flags: u16, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32_u32.to_le_bytes());
    for field in [0xffff, kind, 0xffff, id, 0, 0, flags, 0, 0, 0, 0, 0] {
        out.extend(field.to_le_bytes());
    }
    out.extend(data);
    out.resize(out.len().next_multiple_of(4), 0);
}

// The Mac icon set already contains 32 and 128 pixel PNGs of the same art.
fn png(mut chunks: &[u8], name: &[u8; 4]) -> Vec<u8> {
    while chunks.len() >= 8 {
        let n = u32::from_be_bytes(chunks[4..8].try_into().unwrap()) as usize;
        assert!((8..=chunks.len()).contains(&n), "Malformed AppIcon.icns");
        if &chunks[..4] == name {
            return chunks[8..n].to_vec();
        }
        chunks = &chunks[n..];
    }
    panic!("Missing icon size in AppIcon.icns");
}

fn icons() -> Vec<u8> {
    let chunks = &include_bytes!("assets/AppIcon.icns")[8..];
    let images = [
        (32, png(chunks, b"ic11")),
        (128, png(chunks, b"ic07")),
        (256, include_bytes!("assets/icon.png").to_vec()),
    ];
    let mut res = Vec::new();
    record(&mut res, 0, 0, 0, &[]); // Required null header.
    let mut group = vec![0, 0, 1, 0, images.len() as u8, 0];
    for (index, (size, image)) in images.into_iter().enumerate() {
        let id = (index + 1) as u16;
        assert!(image.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert_eq!(&image[16..20], &u32::to_be_bytes(size));
        assert_eq!(&image[20..24], &u32::to_be_bytes(size));
        assert_eq!(&image[24..26], &[8, 6]); // 8 bits per RGBA channel.
                                             // Each RT_ICON contains one unmodified PNG.
        record(&mut res, 3, id, 0x1010, &image);
        // GRPICONDIRENTRY uses zero to represent a 256-pixel dimension.
        group.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        group.extend((image.len() as u32).to_le_bytes());
        group.extend(id.to_le_bytes());
    }
    record(&mut res, 14, 1, 0x1030, &group); // RT_GROUP_ICON
    res
}

fn main() -> io::Result<()> {
    if let Some(path) = env::args_os().nth(1) {
        return fs::write(path, icons());
    }
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return Ok(());
    }
    println!("cargo:rerun-if-changed=assets/AppIcon.icns");
    println!("cargo:rerun-if-changed=assets/icon.png");
    let file = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("dock.res");
    fs::write(&file, icons())?;
    println!("cargo:rustc-link-arg-bins={}", file.display());
    Ok(())
}
