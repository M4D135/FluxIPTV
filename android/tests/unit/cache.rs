use super::*;
use dock_core::Item;
struct TestVault(Option<Key>);
impl Vault for TestVault {
    fn wrap(&mut self, key: &Key) -> io::Result<[u8; WRAPPED]> {
        self.0 = Some(key.clone());
        Ok([0; WRAPPED])
    }
    fn unwrap_key(&mut self, _: &[u8; WRAPPED]) -> io::Result<Key> {
        self.0.clone().ok_or_else(invalid)
    }
}
fn check(dir: &Path, n: usize) {
    let source = if n == 1 {
        Source::parse("https://source.invalid/list").unwrap()
    } else {
        Source::Playlist(format!(
            "#EXTM3U\n{}",
            "https://source.invalid/list\n".repeat(9000)
        ))
    };
    let first = Header {
        source,
        guide: Some("https://guide.invalid".into()),
        saved: 123,
    };
    let catalog = Catalog {
        items: (0..n)
            .map(|i| Item {
                title: format!("Reportage {i}"),
                url: format!("https://example.invalid/{i}"),
                ..Default::default()
            })
            .collect(),
        guide_url: None,
    };
    let mut vault = TestVault(None);
    let p = prepare(dir, 1, &first, &catalog, &mut vault).unwrap();
    assert!(!slot_file(dir, 1).exists());
    p.publish().unwrap();
    let original = slot_file(dir, 1);
    let mut data = std::fs::read(&original).unwrap();
    assert!(!data.windows(7).any(|s| s == b"invalid"));
    assert_eq!(header(dir, 1, &mut vault).unwrap().saved, 123);
    let (_, loaded) = restore(dir, 1, &mut vault).unwrap();
    assert_eq!(loaded.items.len(), n);
    assert_eq!(loaded.items[n - 1].title, catalog.items[n - 1].title);
    let mut rejected = TestVault(None);
    assert!(restore(dir, 1, &mut rejected).is_err());
    let pending = prepare(dir, 1, &first, &catalog, &mut rejected).unwrap();
    drop(pending);
    assert_eq!(std::fs::read_dir(dir).unwrap().count(), 1);
    assert_eq!(std::fs::read(&original).unwrap(), data);
    std::fs::write(slot_file(dir, 2), &data).unwrap();
    assert!(restore(dir, 2, &mut vault).is_err());
    std::fs::write(&original, &data[..data.len() - 1]).unwrap();
    assert!(restore(dir, 1, &mut vault).is_err());
    let at = data.len() - 24;
    data[at] ^= 1;
    std::fs::write(&original, data).unwrap();
    assert!(restore(dir, 1, &mut vault).is_err());
    assert_eq!(header(dir, 1, &mut vault).unwrap().saved, 123);
}
#[test]
fn encrypted_catalogue_small_and_multiblock_cancel_and_refresh() {
    for size in [1, 30000] {
        let dir = std::env::temp_dir().join(format!("dock-android-{}-{size}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        check(&dir, size);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
