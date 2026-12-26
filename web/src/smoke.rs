//! Feature-gated tests, compiled into a separate offline test package only.
use super::*;
fn stage(value: &str) {
    attr(&doc().body().unwrap(), "data-check", value)
}
pub async fn run() {
    stage("file");
    let content = js_sys::Array::new();
    content.push(&JsValue::from_str("#EXTM3U\n#EXTINF:-1 group-title=\"Films\",Été\nhttps://media.invalid/movie/demo/file.mp4\n#EXTINF:-1,<tag>\nhttps://media.invalid/live/demo/2.ts"));
    let file = web_sys::File::new_with_str_sequence(&content, "catalog.m3u").unwrap();
    let data = provider::file(file, provider::MAX_LIST).await.unwrap();
    let (head, catalog) = local_data(data, None).unwrap();
    assert_eq!(catalog.items.len(), 2);
    assert!(matches!(&head.source,Source::Playlist(s)if s.is_empty()));
    assert!(reference(&head.alias, &catalog.items[0]).ends_with(":m3u-z845qg-1s4ndoa"));
    stage("webcrypto");
    let mut pin = Pin::make("9302").await.unwrap();
    assert!(!pin.check("1111", now()).await);
    assert!(pin.check("9302", now()).await);
    for _ in 0..5 {
        assert!(!pin.check("x", now()).await)
    }
    assert!(!pin.check("9302", now()).await);
    assert!(pin.check("9302", now() + 31000).await);
    stage("indexeddb");
    let slot = "local-offline-smoke";
    let mut many = catalog.clone();
    many.items.resize(4050, catalog.items[0].clone());
    vault::save(slot, &head, &many, || true).await.unwrap();
    assert!(vault::save(slot, &head, &catalog, || false).await.is_err());
    let (h, restored) = vault::restore(slot).await.unwrap().unwrap();
    assert_eq!(restored.items.len(), 4050);
    assert_eq!(h.alias, head.alias);
    assert_eq!(restored.items[4049].title, "Été");
    vault::forget(slot).await.unwrap();
    assert!(vault::restore(slot).await.unwrap().is_none());
    stage("catalog");
    update(|a| a.install(head, catalog, None, false));
    element("films").click();
    assert_eq!(APP.with_borrow(|a| a.matches.len()), 1);
    element("row-0").click();
    assert!(shown("detail-dialog"));
    element("star").click();
    element("dismiss").click();
    element("stars").click();
    assert_eq!(APP.with_borrow(|a| a.matches.len()), 1);
    element("all").click();
    set("search", "ete");
    update(|a| {
        a.filter();
        assert_eq!(a.matches, [0])
    });
    element("live").click();
    assert!(doc().query_selector("#list tag").unwrap().is_none());
    stage("personal");
    let raw = APP.with_borrow(|a| a.family.backup(now()).unwrap());
    assert!(!raw.contains("media.invalid"));
    let f = Family::restore(&raw).unwrap();
    assert!(!f.me().portable_state.favorite_lists.is_empty());
    update(|a| {
        let alias = a.alias();
        let restored = f.paired(alias, alias).unwrap();
        assert!(restored.me().fav(&a.ids[0]));
        a.family = restored;
        a.demo_list()
    });
    element("series").click();
    element("row-36").click();
    assert_eq!(APP.with_borrow(|a| a.episodes.len()), 192);
    element("more-title").click();
    element("follow").click();
    assert_eq!(APP.with_borrow(|a| a.me().followed_series.len()), 1);
    element("dismiss").click();
    element("settings").click();
    assert!(doc().get_element_by_id("page-10").is_some());
    stage("pass");
    text("status", "Autotest Web réussi.");
}
