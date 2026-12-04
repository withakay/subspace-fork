//! The existing detail panel body, composed inside the inspector.

use gpui_kit::component::v_flex;
use gpui_kit::{
    AnyElement, App, InteractiveElement as _, IntoElement as _, ParentElement as _, Styled as _,
    TestSupportExt as _,
};
use subspace_framework::client_github::model::GhItem;
use subspace_framework::dashboard::Tokens;

use crate::Github;
use crate::detail;
use crate::rows::state_icon;

/// Full properties, actions, checks, description and activity, without
/// duplicating the summary inspector's footer actions.
pub(super) fn body(board: &Github, item: &GhItem, cx: &App) -> AnyElement {
    let tokens = Tokens::current(cx);
    let full = board.item_detail_of(&item.key);
    let summary = detail::detail(item, full, board.now);
    v_flex()
        .id("gh-full-detail")
        .test_support()
        .w_full()
        .min_w_0()
        .child(detail::inspector_props(
            &summary,
            state_icon(item),
            &tokens,
            cx,
        ))
        .child(detail::panel_extra(
            board.panel_input(item, &tokens),
            &tokens,
            board.panel_actions(),
        ))
        .into_any_element()
}
