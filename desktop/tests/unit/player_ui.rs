use super::*;

fn channels_fixture() -> Catalog {
    Catalog {
        items: ["Horizon", "Arena", "News", "Arena Max", "Horizon HD"]
            .into_iter()
            .enumerate()
            .map(|(i, name)| Item {
                id: i.to_string(),
                title: name.into(),
                kind: Kind::Live,
                group: if i % 2 == 0 { "Info" } else { "Sport" }.into(),
                ..Default::default()
            })
            .collect(),
        guide_url: None,
    }
}
#[test]
fn filtered_enter_uses_visible_row_and_wraps() {
    let cat = channels_fixture();
    let group = [4, 2, 1, 3, 0];
    let mut list = Channels {
        search: "arena".into(),
        ..Default::default()
    };
    list.refresh(&group, &cat, 0);
    assert_eq!(list.selected(&group), Some(1));
    list.next(-1);
    assert_eq!(list.selected(&group), Some(3));
    list.next(1);
    assert_eq!(list.selected(&group), Some(1));
    list.search = "inconnue".into();
    list.refresh(&group, &cat, 0);
    list.next(1);
    assert_eq!(list.selected(&group), None);
}
#[test]
fn category_changes_stay_within_the_permitted_subset() {
    let cat = channels_fixture();
    let group = [4, 0, 1];
    let mut list = Channels {
        groups: vec!["".into(), "Info".into(), "Sport".into()],
        ..Default::default()
    };
    list.change(-1, &group, &cat, 0);
    list.next(1);
    assert_eq!(list.selected(&group), Some(1));
    list.change(-1, &group, &cat, 1);
    assert_eq!(list.selected(&group), Some(0));
    list.next(1);
    assert_eq!(list.selected(&group), Some(4));
}
#[test]
fn compact_mode_is_reversible_and_keeps_previous_size() {
    let ctx = Context::default();
    let r = ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                vec2(1250., 720.),
            )),
            ..Default::default()
        },
        |ctx| {
            let small = Window::shrink(ctx, true);
            assert!(small.restore(ctx));
        },
    );
    let commands = &r.viewport_output[&egui::ViewportId::ROOT].commands;
    assert!(commands
        .iter()
        .any(|c| matches!(c,Cmd::InnerSize(s) if *s==vec2(1250.,720.))));
    assert!(matches!(commands.last(), Some(Cmd::Fullscreen(true))));
}
