use super::*;
#[test]
fn stale_results_cannot_replace_the_open_title_or_restart_loading() {
    let ctx = Context::default();
    let mut d = Dock::default();
    let (tx, rx) = channel();
    d.movie = Some(rx);
    d.dismiss_details();
    assert!(tx.send(Ok(MovieInfo::default())).is_err());
    let (tx, rx) = channel();
    d.import = Some(rx);
    assert!(tx
        .send(Ok((
            Source::Playlist("test".into()),
            Catalog {
                items: vec![Item::default()],
                guide_url: None
            }
        )))
        .is_ok());
    for _ in 0..100 {
        d.poll(&ctx);
    }
    assert_eq!(d.year, 1);
    assert!(d.import.is_none() && d.metadata.is_none());
    assert_eq!(d.results, vec![0]);
}

#[test]
fn filters_preserve_selection_and_exclude_completed_items() {
    let mut d = Dock::default();
    for n in 0..165000 {
        d.catalog.items.push(Item {
            id: n.to_string(),
            title: format!("Épisode {n}"),
            kind: Kind::Movie,
            group: if n % 2 == 0 { "FR" } else { "BE" }.into(),
            ..Default::default()
        });
    }
    d.tab = 2;
    d.query = "episode 164998".into();
    d.group = "FR".into();
    d.filter();
    assert_eq!(d.results, [164998]);
    d.lib.favorite("164998");
    d.tab = 4;
    d.filter();
    assert_eq!(d.results, [164998]);
    d.tab = 5;
    d.filter();
    assert!(d.results.is_empty());
    d.lib.record("164998", 60000, 100000, 1000);
    d.filter();
    assert_eq!(d.results, [164998]);
    d.lib.record("164998", 99000, 100000, 1001);
    d.filter();
    assert!(d.results.is_empty());
}
#[test]
fn initial_layout_and_catalog_render_without_a_window() {
    let ctx = Context::default();
    let mut d = Dock::new(&ctx);
    let out = ctx.run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| d.show_form(ui));
    });
    assert!(!out.shapes.is_empty());
    d.catalog.items.push(Item {
        title: "Film".into(),
        ..Default::default()
    });
    d.filter();
    let out = ctx.run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| d.browse(ui));
    });
    assert!(!out.shapes.is_empty());
}
