use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    Context, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Render, Role,
    Styled as _, TestAppContext, TestSupportExt as _, VisualTestContext, Window, div, px,
};

use super::{DEFAULT_COLLAPSE_AFTER, DetailList, collapse_after, expanded_by_default, threshold};

#[test]
fn more_than_three_items_start_collapsed() {
    assert_eq!(DEFAULT_COLLAPSE_AFTER, 3);
    assert!(expanded_by_default(3, 3));
    assert!(!expanded_by_default(4, 3));
    assert!(expanded_by_default(0, 3));
}

#[test]
fn a_saved_whole_number_overrides_the_default() {
    assert_eq!(threshold(None), 3);
    assert_eq!(threshold(Some(10)), 10);
    assert_eq!(threshold(Some(0)), 0);
}

/// One list of `count` rows about the item `subject`.
struct Pane {
    subject: Rc<RefCell<&'static str>>,
    count: usize,
}

impl Render for Pane {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let rows =
            (0..self.count).map(|index| div().id(("row", index)).test_support().child("row"));
        div().w(px(600.)).child(
            DetailList::new("risks", "Risks", "fixture")
                .subject(*self.subject.borrow())
                .children(rows),
        )
    }
}

fn mount(
    count: usize,
    board_override: Option<u64>,
    cx: &mut TestAppContext,
) -> (Rc<RefCell<&'static str>>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        if let Some(value) = board_override {
            let mut config = subspace_core::config::Config::default();
            let mut values = serde_json::Map::new();
            values.insert(super::COLLAPSE_AFTER_KEY.into(), value.into());
            config.board_settings.insert("fixture".into(), values);
            cx.set_global(crate::Services {
                credentials: Arc::new(subspace_core::credentials::Credentials::from_system(
                    &config,
                )),
                config: Arc::new(config),
                tools: Default::default(),
                search: None,
                config_file: Default::default(),
            });
            assert_eq!(collapse_after("fixture", cx), value as usize);
            assert_eq!(collapse_after("other", cx), 3);
        }
    });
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
fn a_long_list_starts_collapsed_and_a_short_one_expanded(cx: &mut TestAppContext) {
    let (_, cx) = mount(4, None, cx);
    assert!(!shown(cx));
    cx.update(|window, _| {
        let header = window.find(header());
        assert_eq!(header.role(), Some(Role::Button));
        assert_eq!(header.expanded(), Some(false));
    });
}

#[gpui_kit::test]
fn three_items_start_expanded(cx: &mut TestAppContext) {
    let (_, cx) = mount(3, None, cx);
    assert!(shown(cx));
}

#[gpui_kit::test]
fn a_board_override_changes_the_threshold(cx: &mut TestAppContext) {
    let (_, cx) = mount(4, Some(10), cx);
    assert!(shown(cx));
}

#[gpui_kit::test]
fn the_header_toggles_by_click_and_keyboard_and_a_new_item_resets(cx: &mut TestAppContext) {
    let (subject, cx) = mount(5, None, cx);
    cx.update(|window, cx| window.click(header(), cx));
    cx.update(|window, cx| window.render_frame(cx));
    assert!(shown(cx), "a click expands it");
    cx.update(|window, cx| {
        window.focus_next(cx);
        window.render_frame(cx);
        assert_eq!(window.find(header()).focused(), Some(true));
        window.press("enter", cx);
        window.render_frame(cx);
    });
    assert!(!shown(cx), "Enter collapses it again");
    cx.update(|window, cx| {
        window.press("space", cx);
        window.render_frame(cx);
    });
    assert!(shown(cx), "Space expands it");
    *subject.borrow_mut() = "second";
    cx.update(|window, cx| {
        window.refresh();
        window.render_frame(cx);
    });
    assert!(!shown(cx), "a new item starts at the default");
}

#[gpui_kit::test]
fn the_header_starts_at_the_leading_edge(cx: &mut TestAppContext) {
    let (_, cx) = mount(5, None, cx);
    cx.update(|window, _| {
        let list = window.find("risks").bounds();
        let header = window.find(header()).bounds();
        assert_eq!(header.left(), list.left());
        assert!(
            header.size.width < list.size.width,
            "it keeps its own width"
        );
    });
}
