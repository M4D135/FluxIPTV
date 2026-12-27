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
#[test]
fn production_import_once_then_local_reopen_without_fetch() {
    use crate::{
        browse::{document, take_finished, worker},
        house::Member,
        import::{Catalogue, FirstLayout, Layout},
    };
    use std::{fmt::Write as _, time::Instant};
    let size = if std::env::var_os("DOCK_ANDROID_SCALE").is_some() {
        165000
    } else {
        1000
    };
    let dir = std::env::temp_dir().join(format!("dock-android-import-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let mut list = String::from("#EXTM3U\n");
    for i in 0..size {
        writeln!(
            list,
            "#EXTINF:-1 group-title=\"FR {}\",Télé {i}\nhttps://ex.invalid/{i}.ts",
            i % 125
        )
        .unwrap();
    }
    let bytes = list.len();
    let begin = Instant::now();
    let path = dir.clone();
    let mut pending = worker(move || {
        let mut vault = TestVault(None);
        let source = Source::Playlist(document(list.as_bytes())?);
        drop(list);
        let header = Header {
            source,
            guide: Some("https://epg.invalid/guide".into()),
            saved: 7,
        };
        let item = Catalogue::fetch(header, 0, &path, &mut vault, &Member::default())?;
        Ok((vault, item))
    });
    let (mut vault, mut batch) = loop {
        if let Some(result) = take_finished(&mut pending) {
            break result.unwrap();
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    assert!(batch.stored && batch.slot == 0 && !batch.bar.tiles.is_empty());
    assert_eq!(batch.browser.matches.len(), size);
    let scope = batch.scope.clone();
    let first = batch.browser.current().unwrap().id.clone();
    batch.draft.take().unwrap().publish().unwrap();
    drop(batch);
    let elapsed = begin.elapsed();
    for _ in 0..1000 {
        assert!(take_finished(&mut pending).is_none());
    }
    start_restore(&dir, 0).unwrap();
    let other = Instant::now();
    let mut member = Member::default();
    member.hidden.insert(first.clone());
    let restored = Catalogue::restore(&dir, 0, &mut vault, &member).unwrap();
    assert!(restored.stored && restored.draft.is_none());
    assert_eq!(restored.header.saved, 7);
    assert_eq!(restored.scope, scope);
    assert_eq!(restored.browser.catalog.items.len(), size);
    assert_eq!(restored.browser.matches.len(), size - 1);
    assert_ne!(restored.browser.current().unwrap().id, first);
    println!("Chaîne M3U de {size} entrées, {bytes} octets. Import {elapsed:?}, réouverture filtrée {:?}.",other.elapsed());
    use crate::scene::{Screen, UI};
    let mut browser = restored.browser;
    browser.filter = 1;
    let art = std::collections::BTreeMap::new();
    let render = |b: &crate::browse::Browser| {
        UI {
            member: &member,
            browser: b,
            scope: &scope,
            group: "",
            folder: None,
            note: "",
            bar: &restored.bar,
            art: &art,
        }
        .render(Screen::Catalog)
    };
    let initial = Instant::now();
    let html = render(&browser);
    assert!(!html.contains("https://ex.invalid"));
    assert!(html.contains("Télé 1"));
    assert!(browser.sidebar.borrow().is_some());
    let first_layout = initial.elapsed();
    let redraw = Instant::now();
    for _ in 0..100 {
        browser.step(1);
        let new = render(&browser);
        assert!(new.contains("Télé "));
    }
    println!("Génération HTML du direct, {size} chaînes. Premier écran {first_layout:?}, 100 déplacements {:?}.",redraw.elapsed());
    browser.refresh(&member.library);
    assert!(browser.sidebar.borrow().is_none());
    let mut layout = FirstLayout::default();
    for state in [false, true, false, true] {
        assert_eq!(layout.poll(Some(state)), Layout::Waiting);
        assert!(start_restore(&dir, 0).is_err());
    }
    assert_eq!(layout.poll(Some(true)), Layout::Ready);
    finish_restore(&dir, 0);
    assert!(start_restore(&dir, 0).is_ok());
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn webview_stuck_falls_back_to_native_without_another_request() {
    use crate::import::{FirstLayout, Layout};
    let mut f = FirstLayout::default();
    for _ in 1..20 {
        assert_eq!(f.poll(Some(false)), Layout::Waiting);
    }
    assert_eq!(f.poll(Some(false)), Layout::Native);
    assert_eq!(FirstLayout::default().poll(None), Layout::Ready);
}
