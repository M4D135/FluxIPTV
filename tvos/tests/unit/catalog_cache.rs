use super::*;
use dock_core::Item;
fn fixture() -> (Cache, Source, Secret) {
    let source = Source::Xtream {
        server: "https://example.invalid".into(),
        username: "local".into(),
        password: "demo".into(),
    };
    let secret = key().unwrap();
    let dir = std::env::temp_dir().join(format!(
        "dock-tv-catalog-test-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    (Cache::new(&dir, &source, &secret).unwrap(), source, secret)
}
fn catalog(n: usize) -> Catalog {
    Catalog {
        items: (0..n)
            .map(|i| Item {
                id: format!("demo{i}"),
                url: format!("https://example.invalid/local/channel/{i}"),
                title: format!("Émission {i}"),
                ..Default::default()
            })
            .collect(),
        guide_url: None,
    }
}
#[test]
fn frequency_matches_the_four_original_modes() {
    use Frequency::*;
    for (f, age, launch, open) in [
        (Launch, 3600, true, false),
        (Daily, 23 * 3600, false, false),
        (Daily, DAY, true, true),
        (ThreeDays, 71 * 3600, false, false),
        (ThreeDays, 73 * 3600, true, true),
        (Manual, 400 * DAY, false, false),
        (Manual, -3600, true, true),
    ] {
        assert_eq!(f.due(500 * DAY, 500 * DAY + age, true), launch);
        assert_eq!(f.due(500 * DAY, 500 * DAY + age, false), open);
    }
    assert_eq!(Daily.next().next().next().next(), Daily);
}
#[test]
fn private_catalog_roundtrip_tamper_rotation_and_deletion() {
    let (cache, mut source, secret) = fixture();
    let dir = cache.path.parent().unwrap();
    let pending = cache.stage(&catalog(30_000), 1234).unwrap();
    assert!(cache.read().is_none());
    pending.commit().unwrap();
    let list = load(Some(&cache), Frequency::Daily, false, 1245, || {
        panic!("unnecessary refresh")
    })
    .unwrap();
    assert_eq!(list.catalog.items.len(), 30_000);
    assert_eq!(list.origin, Origin::Kept);
    assert_eq!(list.catalog.items[29145].title, "Émission 29145");
    assert!(Cache::new(dir, &source, &key().unwrap())
        .unwrap()
        .read()
        .is_none());
    if let Source::Xtream { password, .. } = &mut source {
        password.push('2');
    }
    let rotated = Cache::new(dir, &source, &secret).unwrap();
    assert_eq!(cache.path, rotated.path);
    assert!(rotated.read().is_none());
    let mut bytes = fs::read(&cache.path).unwrap();
    assert!(!bytes.windows(15).any(|w| w == b"example.invalid"));
    bytes[28] ^= 1;
    fs::write(&cache.path, &bytes).unwrap();
    assert!(cache.read().is_none());
    fs::write(&cache.path, &bytes[..25]).unwrap();
    assert!(cache.read().is_none());
    cache.remove();
    assert!(!cache.path.exists());
    fs::remove_dir(dir).unwrap();
}
#[test]
fn outages_and_cancelled_updates_never_replace_a_working_list() {
    let (cache, _, _) = fixture();
    let read = |force, provider: Result<Catalog, String>| {
        load(Some(&cache), Frequency::Manual, force, 400 * DAY, || {
            provider
        })
    };
    assert!(read(false, Err("offline".into())).is_err());
    cache.stage(&catalog(19), 1).unwrap().commit().unwrap();
    drop(cache.stage(&catalog(7), 2).unwrap());
    assert_eq!(read(false, Ok(catalog(1))).unwrap().catalog.items.len(), 19);
    for failure in [Err("offline".into()), Ok(Catalog::default())] {
        let stale = read(true, failure).unwrap();
        assert_eq!((stale.saved, stale.origin), (1, Origin::Offline));
    }
    assert_eq!(read(true, Ok(catalog(7))).unwrap().origin, Origin::Provider);
    cache.remove();
    fs::remove_dir(cache.path.parent().unwrap()).unwrap();
}
