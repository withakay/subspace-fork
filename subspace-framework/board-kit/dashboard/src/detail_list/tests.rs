use std::{cell::RefCell, rc::Rc, sync::Arc};

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    Context, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Render, Role,
    Styled as _, TestAppContext, TestSupportExt as _, VisualTestContext, Window, div,
};

use super::{
    COLLAPSE_AFTER_KEY, DEFAULT_COLLAPSE_AFTER, DetailList, collapse_after, expanded_by_default,
};

#[test]
fn the_threshold_includes_empty_and_exact_length_lists() {
    assert_eq!(DEFAULT_COLLAPSE_AFTER, 3);
    assert!(expanded_by_default(0, 3));
    assert!(expanded_by_default(3, 3));
    assert!(!expanded_by_default(4, 3));
    assert!(!expanded_by_default(1, 0));
}

struct Pane {
    subject: Rc<RefCell<&'static str>>,
    count: usize,
}

impl Render for Pane {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w_full().child(
            DetailList::new("risks", "Risks", "fixture")
                .subject(*self.subject.borrow())
                .children(
                    (0..self.count)
                        .map(|index| div().id(("row", index)).test_support().child("row")),
                ),
        )
    }
}

fn mount(
    count: usize,
    cx: &mut TestAppContext,
) -> (Rc<RefCell<&'static str>>, &mut VisualTestContext) {
    cx.update(gpui_kit::init);
    let subject = Rc::new(RefCell::new("first"));
    let shared = subject.clone();
    let (_, cx) = cx.add_window_view(move |_, _| Pane {
        subject: shared,
        count,
    });
    cx.update(|window, cx| window.render_frame(cx));
    (subject, cx)
}

fn header() -> ElementId {
    ElementId::from((ElementId::from("risks"), "header"))
}

fn shown(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, _| window.try_find(("row", 0usize)).is_some())
}

#[gpui_kit::test]
fn long_lists_start_folded_and_the_header_has_disclosure_semantics(cx: &mut TestAppContext) {
    let (_, cx) = mount(4, cx);
    assert!(!shown(cx));
    cx.update(|window, _| {
        let header = window.find(header());
        assert_eq!(header.role(), Some(Role::Button));
        assert_eq!(header.label(), Some("Risks 4"));
        assert_eq!(header.expanded(), Some(false));
        assert_eq!(header.bounds().left(), window.find("risks").bounds().left());
    });
}

#[gpui_kit::test]
fn short_lists_start_expanded(cx: &mut TestAppContext) {
    let (_, cx) = mount(3, cx);
    assert!(shown(cx));
}

#[gpui_kit::test]
fn click_enter_and_space_toggle_and_a_new_subject_resets(cx: &mut TestAppContext) {
    let (subject, cx) = mount(5, cx);
    cx.update(|window, cx| {
        window.click(header(), cx);
        window.render_frame(cx);
    });
    assert!(shown(cx));
    cx.update(|window, cx| {
        window.press("enter", cx);
        window.render_frame(cx);
    });
    assert!(!shown(cx));
    cx.update(|window, cx| {
        window.press("space", cx);
        window.render_frame(cx);
    });
    assert!(shown(cx));
    *subject.borrow_mut() = "second";
    cx.update(|window, cx| {
        window.refresh();
        window.render_frame(cx);
    });
    assert!(!shown(cx), "a new subject starts with the default");
}

#[gpui_kit::test]
fn settings_accept_only_whole_nonnegative_numbers_and_are_scoped(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let mut config = subspace_core::config::Config::default();
        for (board, value) in [
            ("large", serde_json::json!(10)),
            ("zero", serde_json::json!(0)),
            ("negative", serde_json::json!(-1)),
            ("fraction", serde_json::json!(1.5)),
            ("text", serde_json::json!("10")),
        ] {
            config.board_settings.insert(
                board.into(),
                serde_json::Map::from_iter([(COLLAPSE_AFTER_KEY.into(), value)]),
            );
        }
        cx.set_global(crate::Services {
            credentials: Arc::new(subspace_core::credentials::Credentials::from_system(
                &config,
            )),
            config: Arc::new(config),
            tools: Default::default(),
            search: None,
            config_file: Default::default(),
        });
        assert_eq!(collapse_after("large", cx), 10);
        assert_eq!(collapse_after("zero", cx), 0);
        for board in ["negative", "fraction", "text", "other"] {
            assert_eq!(collapse_after(board, cx), DEFAULT_COLLAPSE_AFTER);
        }
    });
}
