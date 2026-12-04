use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{ElementId, SharedString, TestAppContext};

use super::{Document, Policy, Scope, SearchView, Service, populated, search};

fn scope_id(board: &str) -> ElementId {
    ElementId::from((
        ElementId::from("search-scope"),
        SharedString::from(board.to_owned()),
    ))
}

fn populated_sources(root: &std::path::Path) -> Service {
    let (_, scope) = populated(root);
    let other = Scope {
        board: "other".into(),
        ..scope.clone()
    };
    let service = Service::open(
        root.to_owned(),
        scope.app.clone(),
        vec!["irc".into(), "other".into()],
    )
    .unwrap();
    service
        .set_policy(
            "other",
            Policy {
                enabled: true,
                ..Policy::default()
            },
        )
        .unwrap();
    service.activate(&other).unwrap();
    service
        .upsert(
            &other,
            &[Document {
                id: "other-result".into(),
                title: "Other deployment".into(),
                body: "deployment evidence".into(),
                metadata: "src/main.py".into(),
                parent_id: None,
                kind: "message".into(),
                url: None,
                navigation: "other-result".into(),
                refreshed_at: chrono::Utc::now().timestamp(),
                payload: None,
            }],
        )
        .unwrap();
    service
}

#[gpui_kit::test]
fn search_starts_with_all_boards_and_a_choice_limits_the_results(cx: &mut TestAppContext) {
    let root = tempfile::tempdir().unwrap();
    let service = populated_sources(root.path());
    cx.update(gpui_kit::init);
    let (view, cx) = cx.add_window_view(|window, cx| {
        SearchView::new(
            service,
            vec![
                ("irc".into(), "IRC".into()),
                ("other".into(), "Other".into()),
            ],
            "irc".into(),
            window,
            cx,
        )
    });
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, _| view.all));
    search(&view, cx);
    view.read_with(cx, |view, _| {
        assert_eq!(view.response.as_ref().unwrap().hits.len(), 2)
    });
    cx.update(|window, cx| {
        window.render_frame(cx);
        window.click(scope_id("other"), cx);
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
    view.read_with(cx, |view, _| {
        let hits = &view.response.as_ref().unwrap().hits;
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].target.scope.board, "other");
        assert_eq!(view.excerpts.len(), hits.len());
        assert_eq!(view.excerpts[0].language, Some("python"));
    });
}
