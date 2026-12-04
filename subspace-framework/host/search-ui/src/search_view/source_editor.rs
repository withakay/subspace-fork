//! Retained input states for a source's cache policy.

use gpui_kit::component::input::InputState;
use gpui_kit::{AppContext as _, Context, Window};

use super::{SearchView, SourceEditor};
use crate::full_text::Policy;

pub(super) fn source_editor(
    board: String,
    policy: Policy,
    window: &mut Window,
    cx: &mut Context<SearchView>,
) -> SourceEditor {
    let days = cx.new(|cx| {
        let mut input = InputState::new(window, cx);
        input.set_value(policy.retention_days.to_string(), window, cx);
        input
    });
    let gigabytes = cx.new(|cx| {
        let mut input = InputState::new(window, cx);
        input.set_value(
            (policy.max_bytes as f64 / 1_000_000_000.).to_string(),
            window,
            cx,
        );
        input
    });
    SourceEditor {
        board,
        policy,
        days,
        gigabytes,
    }
}
