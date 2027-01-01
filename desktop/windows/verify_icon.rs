//! Read a linked PE32+ file without starting it. The release workflow checks
//! both the archive's main executable and the installed migration helper.
use std::{env, fs, path::Path};

fn word(bytes: &[u8], offset: usize) -> usize {
    u16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap()) as usize
}
fn number(bytes: &[u8], offset: usize) -> usize {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize
}

// Resource directory offsets are relative to the table. The image data
// addresses in its leaf entries, by contrast, are relative to the PE base.
fn resource(table: &[u8], base: usize, kind: usize, id: usize) -> &[u8] {
    let mut node = 0;
    for (depth, key) in [kind, id, 0].into_iter().enumerate() {
        let start = node + 16 + 8 * word(table, node + 12);
        let entry = (0..word(table, node + 14))
            .map(|i| start + 8 * i)
            .find(|&p| number(table, p) == key)
            .expect("Missing icon resource");
        let target = number(table, entry + 4);
        assert_eq!(target >> 31, usize::from(depth < 2));
        node = target & 0x7fff_ffff;
    }
    let start = number(table, node)
        .checked_sub(base)
        .expect("Bad resource address");
    &table[start..start + number(table, node + 4)]
}

fn check(file: &Path) {
    let bytes = fs::read(file).expect("Cannot read program");
    let pe = number(&bytes, 0x3c);
    assert_eq!(
        &bytes[pe..pe + 6],
        b"PE\0\0d\x86",
        "Expected an x64 PE file"
    );
    let optional = pe + 24;
    assert_eq!(word(&bytes, optional), 0x20b);
    let base = number(&bytes, optional + 128); // IMAGE_DIRECTORY_ENTRY_RESOURCE
    let size = number(&bytes, optional + 132);
    assert!(size > 0, "No PE resources");
    let sections = optional + word(&bytes, pe + 20);
    let start = (0..word(&bytes, pe + 6))
        .map(|i| sections + 40 * i)
        .find_map(|s| {
            let offset = base.checked_sub(number(&bytes, s + 12))?;
            (offset + size <= number(&bytes, s + 16)).then(|| number(&bytes, s + 20) + offset)
        })
        .expect("Cannot locate resource table");
    let table = &bytes[start..start + size];
    let group = resource(table, base, 14, 1);
    assert_eq!(&group[..6], &[0, 0, 1, 0, 3, 0]);
    assert_eq!(group.len(), 6 + 3 * 14);
    for (index, side) in [32_u32, 128, 256].into_iter().enumerate() {
        let record = &group[6 + 14 * index..];
        assert_eq!(&record[..8], &[side as u8, side as u8, 0, 0, 1, 0, 32, 0]);
        let png = resource(table, base, 3, word(record, 12));
        assert_eq!(number(record, 8), png.len());
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&png[16..20], &side.to_be_bytes());
        assert_eq!(&png[20..24], &side.to_be_bytes());
        if side == 256 {
            assert!(
                png == include_bytes!("../assets/icon.png"),
                "Wrong 256 px icon"
            );
        } else {
            assert!(
                include_bytes!("../assets/AppIcon.icns")
                    .windows(png.len())
                    .any(|p| p == png),
                "Unknown small icon"
            );
        }
    }
    println!("{} · Vibe Player 32, 128, 256 px", file.display());
}
fn main() {
    let files = env::args_os().skip(1);
    assert!(files.len() > 0, "Specify at least one x64 executable");
    for file in files {
        check(Path::new(&file));
    }
}
