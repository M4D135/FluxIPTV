use super::*;
#[test]
fn indexing_uses_media_only_and_keeps_folder_identity() {
    assert!(video("application/octet-stream", "Film.MKV"));
    assert!(video("video/mp4", "Episode"));
    assert!(!video("text/plain", "login.txt"));
    assert!(!video("application/json", "cloud.json"));
    let mut scan = Scan {
        root: Location {
            tree: "content://example/tree/test".into(),
            title: "Famille".into(),
            origin: Origin::Network,
            class: Class::Videos,
            recursive: false,
        },
        videos: vec![
            Video {
                title: "Film".into(),
                uri: "content://example/doc/1".into(),
                nested: false,
            },
            Video {
                title: "Saison 1 / 02".into(),
                uri: "content://example/doc/2".into(),
                nested: true,
            },
        ],
    };
    let mut roots = vec![];
    assert_eq!(scan.root.attach(&mut roots).unwrap(), 0);
    assert_eq!(scan.visible().count(), 1);
    scan.root.recursive = true;
    scan.root.class = Class::Series;
    assert_eq!(scan.visible().count(), 2);
    assert_eq!(scan.root.attach(&mut roots).unwrap(), 0);
    assert_eq!(roots.len(), 1);
    assert_eq!(roots[0].class.label(), "Séries");
    scan.root.tree = "file:///not-allowed".into();
    assert!(scan.root.attach(&mut roots).is_err());
}
