//! Geometry against the first heading line, not the wrapped paragraph centre.

use gpui_kit::component::{Icon, Sizable as _, v_flex};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyElement, App, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, TestSupportExt as _,
    Window, div, px, relative,
};

use super::{group_row, item_row};
use crate::list::{Detail, Group, ListDashboard, ListState, Row};
use crate::tokens::{Tokens, Tone};
use crate::typography::{GroupHeading, Typography};
use crate::{Dashboard, DashboardEvent, Glyph, Wrap};

struct Fixture {
    focus: FocusHandle,
    list: ListState,
    custom_icon: bool,
    matches_row: bool,
}

impl EventEmitter<DashboardEvent> for Fixture {}
impl Focusable for Fixture {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl Dashboard for Fixture {
    const ID: &'static str = "group-alignment-fixture";
    const TITLE: &'static str = "Group alignment";
    fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            list: ListState::default(),
            custom_icon: true,
            matches_row: false,
        }
    }
    fn reload(&mut self, _: &mut Window, _: &mut Context<Self>) {}
}
impl ListDashboard for Fixture {
    fn list(&self) -> &ListState {
        &self.list
    }
    fn list_mut(&mut self) -> &mut ListState {
        &mut self.list
    }
    fn detail(&self, _: &str) -> Option<Detail> {
        None
    }
    fn group_heading_matches_row(&self) -> bool {
        self.matches_row
    }
    fn group_leading(&self, _: &Group, _: &App) -> Option<AnyElement> {
        self.custom_icon.then(|| {
            div()
                .id("fixture-group-icon")
                .test_support()
                .child(Icon::from(subspace_lucide::IconName::TriangleAlert).xsmall())
                .into_any_element()
        })
    }
}
impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = Tokens::current(cx);
        let row = Row {
            key: "item".into(),
            icon: Glyph::new("◆", Tone::Blue),
            id: None,
            title: "Item row".into(),
            trailing: vec![],
            done: false,
            indent: 0,
        };
        let group = Group {
            key: "repo".into(),
            icon: Glyph::new("◆", Tone::Blue),
            name: "Example repository with a deliberately long group name".into(),
            count: None,
            rows: vec![],
        };
        v_flex()
            .w(px(340.))
            .line_height(relative(1.5))
            .child(group_row(self, &group, false, &tokens, cx))
            .child(item_row(self, &row, &tokens, cx))
    }
}

#[gpui_kit::test]
fn wrapped_group_icons_and_fold_arrows_align_with_the_first_large_heading_line(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_global(Wrap(true));
        cx.set_global(Typography {
            group_heading: GroupHeading {
                size: 24.,
                ..GroupHeading::default()
            },
            ..Typography::default()
        });
    });
    let (fixture, cx) = cx.add_window_view(Fixture::new);
    for custom_icon in [true, false] {
        fixture.update(cx, |fixture, cx| {
            fixture.custom_icon = custom_icon;
            cx.notify();
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            let name = window.find("list-group-title:repo").bounds();
            let first_line_height = px(24. * 1.5);
            assert!(
                name.size.height > first_line_height,
                "the fixture must wrap"
            );
            let first_centre = name.top() + first_line_height / 2.;
            let glyph = if custom_icon {
                "fixture-group-icon"
            } else {
                "list-group-glyph:repo"
            };
            for id in [glyph, "list-group-fold-glyph:repo"] {
                let bounds = window.find(id).bounds();
                let centre = bounds.top() + bounds.size.height / 2.;
                assert!(
                    (centre - first_centre).abs() <= px(1.),
                    "{id}: centre={centre:?}, first line={first_centre:?}"
                );
            }
        });
    }
}

#[gpui_kit::test]
fn unwrapped_groups_and_row_sized_headings_keep_their_alignment(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (fixture, cx) = cx.add_window_view(Fixture::new);
    for wrap in [false, true] {
        cx.update(|_, cx| cx.set_global(Wrap(wrap)));
        fixture.update(cx, |fixture, cx| {
            fixture.matches_row = true;
            cx.notify();
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            let tokens = Tokens::current(cx);
            let name = window.find("list-group-title:repo").bounds();
            let first_centre = name.top() + tokens.row_font * 1.5 / 2.;
            for id in ["fixture-group-icon", "list-group-fold-glyph:repo"] {
                let bounds = window.find(id).bounds();
                assert!(
                    (bounds.top() + bounds.size.height / 2. - first_centre).abs() <= px(1.),
                    "{id}"
                );
            }
            let item = window.find("item").bounds();
            if !wrap {
                assert_eq!(item.size.height, tokens.row_height);
            }
        });
    }
}
