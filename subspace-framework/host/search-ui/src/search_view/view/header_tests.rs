use std::{cell::Cell, rc::Rc};

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{ElementId, SharedString, TestAppContext, px, size};

use crate::full_text::{Policy, Service};
use crate::search_view::{SearchView, SearchViewEvent};

#[gpui_kit::test]
fn scope_choices_fit_the_header_and_select_a_board(cx: &mut TestAppContext) {
    let root = tempfile::tempdir().unwrap();
    let boards: Vec<_> = (0..8)
        .map(|index| (format!("board-{index}"), format!("Board {index}")))
        .collect();
    let service = Service::open(
        root.path().to_owned(),
        "test-app".into(),
        boards.iter().map(|(id, _)| id.clone()).collect(),
    )
    .unwrap();
    for (id, _) in &boards {
        service
            .set_policy(
                id,
                Policy {
                    enabled: true,
                    ..Policy::default()
                },
            )
            .unwrap();
    }
    cx.update(gpui_kit::init);
    let (view, cx) = cx.add_window_view(|window, cx| {
        SearchView::new(service, boards, "board-0".into(), window, cx)
    });
    cx.run_until_parked();
    for width in [420., 1600.] {
        cx.simulate_resize(size(px(width), px(500.)));
        cx.update(|window, cx| {
            window.render_frame(cx);
            let free = window.find("search-scope-scroll").bounds();
            let rerank = window.find("search-rerank").bounds();
            let group = window.find("search-scope").bounds();
            assert!(free.right() <= rerank.left());
            if width > 1000. {
                assert!(group.size.width < free.size.width);
            }
            let id = |key: &str| {
                ElementId::from((
                    ElementId::from("search-scope"),
                    SharedString::from(key.to_owned()),
                ))
            };
            assert_eq!(window.find(id("all-boards")).selected(), Some(true));
            assert!(
                window.find(id("all-boards")).bounds().left()
                    < window.find(id("board-0")).bounds().left()
            );
            window.click(id("board-0"), cx);
            assert_eq!(view.read(cx).scope_board.as_deref(), Some("board-0"));
            assert!(!view.read(cx).all);
            window.click(id("all-boards"), cx);
            assert!(view.read(cx).all);
            assert!(view.read(cx).scope_board.is_none());
        });
    }
}

#[gpui_kit::test]
fn the_shared_header_closes_search_by_pointer_and_escape(cx: &mut TestAppContext) {
    let root = tempfile::tempdir().unwrap();
    let service = Service::open(
        root.path().to_owned(),
        "test-app".into(),
        vec!["test-board".into()],
    )
    .unwrap();
    cx.update(gpui_kit::init);
    let (view, cx) = cx.add_window_view(|window, cx| {
        SearchView::new(
            service,
            vec![("test-board".into(), "Test board".into())],
            "test-board".into(),
            window,
            cx,
        )
    });
    let closed = Rc::new(Cell::new(0));
    let observed = closed.clone();
    cx.update(|window, cx| {
        window
            .subscribe(&view, cx, move |_, event: &SearchViewEvent, _, _| {
                if matches!(event, SearchViewEvent::Close) {
                    observed.set(observed.get() + 1);
                }
            })
            .detach();
    });
    cx.simulate_resize(size(px(420.), px(500.)));
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.render_frame(cx);
        let header = window.find("surface-header").bounds();
        let sources = window.find("search-sources").bounds();
        let close = window.find("surface-close");
        assert_eq!(close.label(), Some("Close search"));
        assert!(sources.right() <= close.bounds().left());
        assert!(close.bounds().right() <= header.right());
        window.click("surface-close", cx);
    });
    cx.run_until_parked();
    assert_eq!(closed.get(), 1);
    cx.update(|window, cx| {
        view.update(cx, |view, cx| view.focus(window, cx));
        window.render_frame(cx);
        window.press("escape", cx);
    });
    cx.run_until_parked();
    assert_eq!(closed.get(), 2);
}
