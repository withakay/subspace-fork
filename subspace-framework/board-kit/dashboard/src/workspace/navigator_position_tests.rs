//! With the navigator at the top, the workspace has no side column: the
//! navigator is one strip of lozenge radio buttons above the panes, flat
//! whatever its rows' indent, lined up with the strip height.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Render, Role,
    Styled as _, TestAppContext, TestSupportExt as _, VisualTestContext, Window, div, px,
};
use subspace_lucide::IconName;

use super::navigator_position::{set_top, top};
use super::{NavRow, Navigator, Pane, Workspace, nav_section, strip_height};
use crate::tabs::{TabSpec, pane_tab_bar, tab};
use crate::{Activate, DASHBOARD_CONTEXT};

const VIEWS: [(&str, &str); 3] = [("view-a", "Alpha"), ("view-b", "Beta"), ("view-c", "Gamma")];

/// A workspace whose navigator has a section, three views (the third
/// indented under the second, as a tree would be) and a header action. A
/// click on a view chooses it.
struct Shell {
    chosen: Rc<Cell<usize>>,
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tabs = pane_tab_bar("top-tabs")
            .selected_index(0)
            .child(tab(TabSpec::new("Runs", IconName::ListChecks)));
        let rows = VIEWS.iter().enumerate().map(|(index, (key, label))| {
            let chosen = self.chosen.clone();
            NavRow::new(*key, *label)
                .count("3")
                .indent(u8::from(index == 2))
                .selected(self.chosen.get() == index)
                .on_click(move |_, _, _| chosen.set(index))
        });
        let navigator = Navigator::new("Runs")
            .action(div().id("top-action").test_support().w(px(20.)).h(px(20.)))
            .child(nav_section("Views", cx))
            .children(rows);
        div()
            .key_context(DASHBOARD_CONTEXT)
            .w(px(1000.))
            .h(px(600.))
            .child(
                Workspace::new("top-workspace")
                    .navigator(navigator)
                    .pane(Pane::new("top-pane").tabs(tabs).child(div().size_full())),
            )
    }
}

fn mount(cx: &mut TestAppContext) -> (Rc<Cell<usize>>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::prefs::init_file(None, cx);
        cx.bind_keys([KeyBinding::new("enter", Activate, Some(DASHBOARD_CONTEXT))]);
        set_top(true, cx);
    });
    let chosen = Rc::new(Cell::new(0));
    let shared = chosen.clone();
    let (_, cx) = cx.add_window_view(move |_, _| Shell { chosen: shared });
    draw(cx);
    (chosen, cx)
}

fn draw(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.update(|window, cx| window.render_frame(cx));
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn the_side_is_the_default(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::prefs::init_file(None, cx);
        assert!(!top(cx));
    });
}

#[gpui_kit::test]
fn the_top_draws_a_radio_row_above_the_panes_and_no_side_column(cx: &mut TestAppContext) {
    let (_, cx) = mount(cx);
    cx.update(|window, cx| {
        assert!(window.try_find("workspace-navigator-slot").is_none());
        let group = window.find("workspace-navigator-body");
        assert_eq!(group.role(), Some(Role::RadioGroup));
        assert_eq!(group.label(), Some("Runs"));
        for (index, (key, label)) in VIEWS.iter().enumerate() {
            let view = window.find(*key);
            assert_eq!(view.role(), Some(Role::RadioButton));
            assert_eq!(view.label(), Some(*label));
            assert_eq!(view.selected(), Some(index == 0));
        }
        assert!(window.try_find("workspace-navigator-title").is_none());
        let strip = window.find("workspace-navigator").bounds();
        assert_eq!(strip.size.height, strip_height(window, cx));
        let tabs = window.find("workspace-tab-strip").bounds();
        assert!(
            tabs.top() >= strip.bottom(),
            "the strip sits above the pane"
        );
        assert_eq!(strip.size.width, px(1000.), "the strip spans the panes");
    });
}

#[gpui_kit::test]
fn a_nested_row_is_a_lozenge_in_the_same_row(cx: &mut TestAppContext) {
    let (_, cx) = mount(cx);
    cx.update(|window, _| {
        let beta = window.find("view-b").bounds();
        let gamma = window.find("view-c").bounds();
        assert_eq!(gamma.top(), beta.top(), "the strip is flat");
        assert_eq!(
            gamma.left(),
            beta.right(),
            "the views join in one segmented group"
        );
        let strip = window.find("workspace-navigator").bounds();
        let first = window.find("view-a").bounds();
        assert!(
            first.left() - strip.left() > px(40.),
            "the section shows as a caption before the first lozenge"
        );
        let action = window.find("top-action").bounds();
        assert!(action.left() > gamma.right(), "actions trail the lozenges");
    });
}

#[gpui_kit::test]
fn a_click_on_a_lozenge_switches_the_view(cx: &mut TestAppContext) {
    let (chosen, cx) = mount(cx);
    cx.update(|window, cx| window.click("view-b", cx));
    draw(cx);
    assert_eq!(chosen.get(), 1);
    cx.update(|window, _| {
        assert_eq!(window.find("view-b").selected(), Some(true));
        assert_eq!(window.find("view-a").selected(), Some(false));
    });
}

#[gpui_kit::test]
fn tab_reaches_the_chosen_lozenge_and_the_arrows_and_enter_choose(cx: &mut TestAppContext) {
    let (chosen, cx) = mount(cx);
    cx.update(|window, cx| {
        window.focus_next(cx);
        window.render_frame(cx);
        assert_eq!(window.find("view-a").focused(), Some(true));
        window.press("right", cx);
        assert_eq!(window.find("view-b").focused(), Some(true));
        assert_eq!(chosen.get(), 0, "moving the focus does not load a view");
        window.press("enter", cx);
        assert_eq!(chosen.get(), 1);
        window.press("left", cx);
        assert_eq!(window.find("view-a").focused(), Some(true));
        window.press("left", cx);
        assert_eq!(
            window.find("view-a").focused(),
            Some(true),
            "it stops at the first"
        );
    });
}

#[test]
fn each_run_between_section_labels_is_one_segmented_group() {
    use super::row_order::run_ends;
    use crate::lozenge::Ends;
    let runs = vec![
        vec!["a".into(), "b".into(), "c".into()],
        vec!["by-repo".into()],
    ];
    let ends = run_ends(&runs);
    assert_eq!(
        ends["a"],
        Ends {
            first: true,
            last: false
        }
    );
    assert_eq!(ends["b"], Ends::default());
    assert_eq!(
        ends["c"],
        Ends {
            first: false,
            last: true
        }
    );
    assert_eq!(ends["by-repo"], Ends::ALONE);
}
