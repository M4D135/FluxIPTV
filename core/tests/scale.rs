use dock_core::{parse_m3u, Kind};
use std::fmt::Write;
use std::time::Instant;

#[test]
fn large_playlist_preserves_positions() {
    let size = 165_000;
    let mut list = String::with_capacity(size * 90);
    for id in 0..size {
        writeln!(list,"#EXTINF:-1 group-title=\"FR | Films\",Document {id}\nhttps://media.invalid/movie/a/b/{id}.mp4").unwrap();
    }
    let started = Instant::now();
    let catalog = parse_m3u(&list, "").unwrap();
    assert_eq!(catalog.items.len(), size);
    let parsed = started.elapsed();
    let start = Instant::now();
    assert_eq!(
        catalog.search("document 164999 films", Some(Kind::Movie), None),
        [size - 1]
    );
    let search = start.elapsed();
    eprintln!("{size} records, decode {parsed:.3?}, search {search:.3?}");
}
