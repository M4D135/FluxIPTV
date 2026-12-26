use super::*;
use dock_core::Item;
struct TestVault(Option<Key>);
impl Vault for TestVault {
    fn wrap(&mut self, key: &Key) -> io::Result<[u8; WRAPPED]> {
        self.0 = Some(key.clone());
        Ok([42; WRAPPED])
    }
    fn unwrap_key(&mut self, seal: &[u8; WRAPPED]) -> io::Result<Key> {
        if seal != &[42; WRAPPED] {
            return Err(invalid());
        }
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
    let mut wrong = TestVault(Some(Zeroizing::new([1u8; 32])));
    assert!(restore(dir, 1, &mut wrong).is_err());
    let saved = data[MAGIC.len()];
    data[MAGIC.len()] ^= 1;
    std::fs::write(&original, &data).unwrap();
    assert!(restore(dir, 1, &mut vault).is_err());
    data[MAGIC.len()] = saved;
    std::fs::write(&original, &data).unwrap();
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
    let max = if std::env::var_os("DOCK_ANDROID_SCALE").is_some() {
        165000
    } else {
        30000
    };
    for size in [1, max] {
        let dir = std::env::temp_dir().join(format!("dock-android-{}-{size}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let start = std::time::Instant::now();
        check(&dir, size);
        println!(
            "Catalogue de {size} titres, contrôles complets en {:?}",
            start.elapsed()
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
#[test]
fn crash_marker_stops_a_restore_loop_until_a_manual_reopen_succeeds() {
    let dir = std::env::temp_dir().join(format!("dock-android-startup-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    assert!(start_restore(&dir, 1).is_ok());
    for _ in 0..10 {
        assert!(start_restore(&dir, 1).is_err())
    }
    assert!(start_restore(&dir, 2).is_ok());
    assert!(start_restore(&dir, 9).is_err());
    finish_restore(&dir, 1);
    assert!(start_restore(&dir, 1).is_ok());
    assert!(start_restore(&dir, 2).is_err());
    finish_restore(&dir, 1);
    finish_restore(&dir, 2);
    std::fs::remove_dir(dir).unwrap();
}
#[test]
fn source_vault_replacement_clear_rejected_save_and_foreign_format() {
    let dir = std::env::temp_dir().join(format!("dock-android-vault-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let file = slot_file(&dir, 0);
    let mut v = TestVault(None);
    let mut h = Header {
        source: Source::Playlist("https://source.invalid/list".into()),
        guide: None,
        saved: 42,
    };
    let catalog = crate::browse::showroom();
    assert!(header(&dir, 0, &mut v).is_err());
    prepare(&dir, 0, &h, &catalog, &mut v)
        .unwrap()
        .publish()
        .unwrap();
    h.saved = 99;
    prepare(&dir, 0, &h, &catalog, &mut v)
        .unwrap()
        .publish()
        .unwrap();
    assert_eq!(header(&dir, 0, &mut v).unwrap().saved, 99);
    let mut other = TestVault(None);
    h.source = Source::Playlist("a".repeat(MAX_HEADER + 1));
    assert!(prepare(&dir, 0, &h, &catalog, &mut other).is_err());
    assert_eq!(header(&dir, 0, &mut v).unwrap().saved, 99);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    let mut writer = Limit {
        target: Vec::new(),
        left: 16,
    };
    assert!(writer.write_all(&[1; 16]).is_ok());
    assert!(writer.write_all(&[2]).is_err());
    let mut data = std::fs::read(&file).unwrap();
    data.push(0);
    std::fs::write(&file, data).unwrap();
    assert!(restore(&dir, 0, &mut v).is_err());
    std::fs::write(&file, b"another format").unwrap();
    assert!(restore(&dir, 0, &mut v).is_err());
    std::fs::remove_file(file).unwrap();
    assert!(restore(&dir, 0, &mut v).is_err());
    std::fs::remove_dir(dir).unwrap();
}
