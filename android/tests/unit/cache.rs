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
        mpeg: false,
        stale_guide: Some(false),
        volatile: false,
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
        mpeg: false,
        stale_guide: Some(false),
        volatile: false,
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
            mpeg: false,
            stale_guide: Some(false),
            volatile: false,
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
            guide: None,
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

/// Optional release benchmark. Run one fresh process per measurement, with no
/// credential, remote service, JNI or GPU in the measured path.
#[test]
fn profile_import_and_reopen() {
    if std::env::var_os("DOCK_ANDROID_SCALE").is_none() {
        return;
    }
    use crate::{
        browse::Browser,
        dock::Bar,
        house::{Member, Selection},
        scene::{Screen, UI},
    };
    use std::{fmt::Write as _, time::Instant};
    let size = 165000;
    let dir = std::env::temp_dir().join(format!("dock-android-bench-{}", std::process::id()));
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
    let mut vault = TestVault(None);
    let mut member = Member::default();
    let t0 = Instant::now();
    let catalog = dock_core::parse_m3u(&list, "").unwrap();
    assert_eq!(catalog.items.len(), size);
    let t1 = Instant::now();
    let header = Header {
        mpeg: false,
        stale_guide: Some(false),
        volatile: false,
        source: Source::Playlist(list),
        guide: None,
        saved: 9,
    };
    member.hidden.insert(catalog.items[0].id.clone());
    let scope = dock_core::portable::alias(&header.source);
    let mut b = Browser::new(catalog, false);
    Selection::default().refine(&mut b, &member, &scope);
    let bar = Bar::build(&b, &member, &scope);
    assert!(!bar.tiles.is_empty());
    assert_eq!(b.matches.len(), size - 1);
    let t2 = Instant::now();
    let draft = prepare(&dir, 0, &header, &b.catalog, &mut vault).unwrap();
    draft.publish().unwrap();
    let t3 = Instant::now();
    let disk = std::fs::metadata(slot_file(&dir, 0)).unwrap().len();
    drop((header, b, bar, scope));
    let t4 = Instant::now();
    let restored = crate::import::Catalogue::restore(&dir, 0, &mut vault, &member).unwrap();
    let mut browser = restored.browser;
    assert_eq!(browser.matches.len(), size - 1);
    browser.filter = 1;
    let t5 = Instant::now();
    let art = std::collections::BTreeMap::new();
    let render = |b: &Browser| {
        UI {
            guide: None,
            member: &member,
            browser: b,
            scope: &restored.scope,
            group: "",
            folder: None,
            note: "",
            bar: &restored.bar,
            art: &art,
        }
        .render(Screen::Catalog)
    };
    let html = render(&browser);
    assert!(html.contains("Télé 1"));
    let t6 = Instant::now();
    for _ in 0..100 {
        browser.step(1);
        std::hint::black_box(render(&browser));
    }
    let t7 = Instant::now();
    fn us(t: Instant, start: Instant) -> u128 {
        (t - start).as_micros()
    }
    println!("benchmark entries={size} bytes={bytes} disk={disk} parse_us={} index_us={} write_us={} import_us={} reopen_us={} view_us={} move100_us={}",us(t1,t0),us(t2,t1),us(t3,t2),us(t3,t0),us(t5,t4),us(t6,t5),us(t7,t6));
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn repeated_resume_never_reloads_the_document_or_slows_completion() {
    use crate::import::{poll_nanos, LoadingPage};
    let page = LoadingPage::default();
    let local = Some("Lecture du catalogue local…");
    assert!(!page.unchanged(local));
    for _ in 0..1000 {
        assert!(page.unchanged(local));
    }
    assert!(!page.unchanged(None));
    assert!(!page.unchanged(None));
    assert!(!page.unchanged(local));
    assert!(!page.unchanged(Some("Actualisation…")));
    assert_eq!(poll_nanos(true, true), 50_000_000);
    assert_eq!(poll_nanos(true, false), 500_000_000);
    assert_eq!(poll_nanos(false, true), 0);
}
#[test]
fn cache_format_accepts_legacy_and_requires_exact_row_count() {
    use std::io::Cursor;
    let mut list = crate::browse::showroom();
    list.guide_url = Some("https://example.invalid/guide".into());
    list.items[0].description = "été\n\r\" \\ 🖥".into();
    list.items[0].catchup = Some(dock_core::Catchup {
        days: 3,
        mode: "append".into(),
        ..Default::default()
    });
    let old = serde_json::to_vec(&list).unwrap();
    let mut rows = Vec::new();
    records::write(&mut rows, &list).unwrap();
    for data in [&old, &rows] {
        let r = records::read(&mut Cursor::new(data)).unwrap();
        assert_eq!(serde_json::to_vec(&r).unwrap(), old);
    }
    for bytes in [
        b"DockRows1 [0,null]\n".as_slice(),
        b"DockRows1 [9999999999,null]\n",
        b"DockRows1 [1,null]\n",
        b"DockRows2 []\n",
        b"DockRows1 [1,null]\n{}\n",
        &rows[..rows.len() - 1],
    ] {
        assert!(records::read(&mut Cursor::new(bytes)).is_err());
    }
    rows.push(0);
    assert!(records::read(&mut Cursor::new(rows)).is_err());
}

#[test]
fn same_xtream_login_renews_a_full_vault_without_replacing_other_accounts() {
    use crate::house::House;
    let dir = std::env::temp_dir().join(format!("dock-rotation-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let mut v = TestVault(None);
    let account = |username: &str, number: u8| Header {
        mpeg: false,
        stale_guide: Some(false),
        volatile: false,
        source: Source::Xtream {
            server: "https://service.invalid/base/".into(),
            username: username.into(),
            password: format!("fixture-{number}"),
        },
        guide: None,
        saved: number as u64,
    };
    let mut previous = account("one", 1);
    previous.guide = Some("https://guide.invalid".into());
    let mut catalogue = crate::browse::showroom();
    let id = format!("{}:movie:123", previous.source.id());
    catalogue.items[24].id = id.clone();
    let mut house = House::default();
    house.slot = Some(3);
    house.current.library.favorite(&id);
    house
        .current
        .record(&catalogue.items[24], 23000, 242000, 123);
    house.save(&dir).unwrap();
    for slot in 0..8 {
        if slot != 3 {
            std::fs::write(slot_file(&dir, slot), b"unreadable").unwrap()
        }
    }
    prepare(&dir, 3, &previous, &catalogue, &mut v)
        .unwrap()
        .publish()
        .unwrap();
    let mut changed = account("one", 2);
    assert_eq!(incoming(&dir, None, &mut changed, &mut v).unwrap(), 3);
    assert_eq!(changed.guide, previous.guide);
    assert_eq!(changed.source.id(), previous.source.id());
    assert_eq!(
        dock_core::portable::alias(&changed.source),
        dock_core::portable::alias(&previous.source)
    );
    assert!(incoming(&dir, Some(3), &mut account("two", 2), &mut v).is_err());
    let mut another = account("one", 3);
    if let Source::Xtream { server, .. } = &mut another.source {
        *server = "https://service.invalid/different".into();
    }
    assert!(incoming(&dir, Some(3), &mut another, &mut v).is_err());
    let mut candidate = TestVault(None);
    drop(prepare(&dir, 3, &changed, &catalogue, &mut candidate).unwrap());
    assert_eq!(restore(&dir, 3, &mut v).unwrap().0.saved, 1);
    prepare(&dir, 3, &changed, &catalogue, &mut candidate)
        .unwrap()
        .publish()
        .unwrap();
    let house = House::open(&dir).unwrap();
    let (fresh, list) = restore(&dir, house.slot.unwrap(), &mut candidate).unwrap();
    assert!(matches!(fresh.source,Source::Xtream{password,..} if password=="fixture-2"));
    assert!(house.current.library.favorites.contains(&list.items[24].id));
    assert_eq!(house.current.resume(&list.items[24].id), 23000);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn volatile_playlist_never_touches_vault_or_slot() {
    let dir = std::env::temp_dir().join(format!("dock-volatile-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut vault = TestVault(None);
    let header = Header {
        saved: 1,
        source: Source::Playlist(
            "#EXTM3U\n#EXTINF:-1,Film\nhttps://media.invalid/film.mp4\n".into(),
        ),
        mpeg: false,
        guide: None,
        stale_guide: Some(false),
        volatile: true,
    };
    let batch = crate::import::Catalogue::fetch(
        header,
        0,
        &dir,
        &mut vault,
        &crate::house::Member::default(),
    )
    .unwrap();
    assert_eq!(batch.browser.catalog.items.len(), 1);
    assert!(batch.draft.is_none() && vault.0.is_none());
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn resume_keeps_the_completed_layout_and_publishes_changes_once() {
    use crate::import::{Document, FirstLayout, Layout};
    let frame = Document::default();
    let mut layout = FirstLayout::default();
    assert!(!frame.unchanged("Loading"));
    assert!(!frame.unchanged("Home"));
    assert_eq!(layout.poll(Some(true)), Layout::Waiting);
    for _ in 0..1000 {
        assert!(frame.unchanged("Home"));
    }
    assert_eq!(layout.poll(Some(true)), Layout::Ready);
    assert!(!frame.unchanged("Film"));
    assert!(frame.unchanged("Film"));
    assert!(!frame.unchanged("Home"));
}

#[test]
fn normal_back_and_destroy_free_only_owned_boot_marker() {
    use crate::import::{FirstLayout, Layout};
    let dir = std::env::temp_dir().join(format!("dock-android-guard-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    // Interrupted process on an unrelated source.
    start_restore(&dir, 1).unwrap();
    for _ in 0..3 {
        let waiting = RestoreMarker::automatic(&dir, 0).unwrap();
        assert!(RestoreMarker::automatic(&dir, 0).is_err());
        drop(waiting); // Back, worker error or normal onDestroy
        assert!(RestoreMarker::automatic(&dir, 1).is_err());
    }
    let marker = RestoreMarker::manual(&dir, 1);
    let mut layout = FirstLayout::default();
    for ready in [true, false, true] {
        assert_eq!(layout.poll(Some(ready)), Layout::Waiting);
        assert!(RestoreMarker::automatic(&dir, 1).is_err());
    }
    assert_eq!(layout.poll(Some(true)), Layout::Ready);
    drop(marker);
    drop(RestoreMarker::automatic(&dir, 1).unwrap());
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn guide_override_and_reset_are_local_atomic_and_leave_provider_catalogue_unchanged() {
    use crate::{house::Member, import::Catalogue};
    let dir = std::env::temp_dir().join(format!("dock-android-override-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let mut vault = TestVault(None);
    let list = "#EXTM3U url-tvg=\"https://guide.invalid/default.xml\"\n#EXTINF:-1 tvg-id=\"tv\",TV\nhttps://media.invalid/tv";
    let header = Header {
        source: Source::Playlist(list.into()),
        guide: Some("https://guide.invalid/personal.xml".into()),
        mpeg: false,
        stale_guide: Some(false),
        volatile: false,
        saved: 101,
    };
    let member = Member::default();
    let first = Catalogue::fetch(header, 1, &dir, &mut vault, &member).unwrap();
    first.draft.unwrap().publish().unwrap();
    let path = slot_file(&dir, 1);
    let before = std::fs::read(&path).unwrap();
    let saved_key = vault.0.clone();
    drop(set_guide(&dir, 1, None, false, &mut vault).unwrap());
    assert_eq!(std::fs::read(&path).unwrap(), before);
    vault.0 = saved_key;
    for url in [Some("https://guide.invalid/changed.xml"), None] {
        set_guide(&dir, 1, url.map(str::to_owned), false, &mut vault)
            .unwrap()
            .0
            .publish()
            .unwrap();
        let data = std::fs::read(&path).unwrap();
        assert!(!data.windows(7).any(|s| s == b"invalid"));
        let restored = Catalogue::restore(&dir, 1, &mut vault, &member).unwrap();
        assert_eq!(restored.header.saved, 101);
        assert_eq!(restored.header.guide.as_deref(), url);
        assert_eq!(
            restored.browser.catalog.guide_url.as_deref(),
            Some("https://guide.invalid/default.xml")
        );
        assert_eq!(restored.browser.catalog.items[0].guide_id, "tv");
    }
    let mut bad = std::fs::read(&path).unwrap();
    bad.pop();
    std::fs::write(&path, &bad).unwrap();
    assert!(set_guide(&dir, 1, None, false, &mut vault).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), bad);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn legacy_xmltv_override_is_never_reopened_or_refetched_after_an_offline_edit() {
    use crate::{house::Member, import::Catalogue};
    let dir = std::env::temp_dir().join(format!(
        "dock-android-legacy-override-{}",
        std::process::id()
    ));
    std::fs::create_dir(&dir).unwrap();
    let mut vault = TestVault(None);
    let list = "#EXTM3U url-tvg=\"https://guide.invalid/original.xml\"\n#EXTINF:-1 tvg-id=\"tv\",TV\nhttps://media.invalid/tv";
    let header = Header {
        source: Source::Playlist(list.into()),
        guide: Some("https://guide.invalid/old.xml".into()),
        mpeg: false,
        volatile: false,
        stale_guide: None,
        saved: 101,
    };
    let mut catalog = dock_core::parse_m3u(list, "").unwrap();
    catalog.guide_url = header.guide.clone();
    prepare(&dir, 1, &header, &catalog, &mut vault)
        .unwrap()
        .publish()
        .unwrap();
    let member = Member::default();
    for (url, mirrored) in [(Some("https://guide.invalid/new.xml"), true), (None, false)] {
        let (draft, stale) =
            set_guide(&dir, 1, url.map(str::to_owned), mirrored, &mut vault).unwrap();
        assert!(stale);
        draft.publish().unwrap();
        let data = Catalogue::restore(&dir, 1, &mut vault, &member).unwrap();
        assert_eq!(data.header.saved, 101);
        assert_eq!(data.header.guide.as_deref(), url);
        assert!(data.browser.catalog.guide_url.is_none());
        assert_eq!(data.browser.catalog.items[0].guide_id, "tv");
    }
    let source = self::header(&dir, 1, &mut vault).unwrap();
    let refreshed = Catalogue::fetch(source, 1, &dir, &mut vault, &member).unwrap();
    refreshed.draft.unwrap().publish().unwrap();
    let restored = Catalogue::restore(&dir, 1, &mut vault, &member).unwrap();
    assert_eq!(restored.header.stale_guide, Some(false));
    assert_eq!(
        restored.browser.catalog.guide_url.as_deref(),
        Some("https://guide.invalid/original.xml")
    );
    std::fs::remove_dir_all(dir).unwrap();
}
