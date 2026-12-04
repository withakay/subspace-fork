//! Repository headers and their scoped send actions.

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::{Disableable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, ClickEvent, Context, IntoElement as _, ParentElement as _, Styled as _, div,
};
use subspace_framework::core::copilot_task_queue::{CombineError, QueuedPrompt};
use subspace_framework::dashboard::Tokens;
use subspace_framework::dashboard::action::{Intent, action_button};
use subspace_framework::dashboard::workspace;
use subspace_framework::lucide::IconName;

use super::{repo_id, repository_send_id};
use crate::CopilotAgents;

/// A repository's header: Select all, its count and its own send action.
pub(super) fn header(
    space: &CopilotAgents,
    repo: &str,
    items: &[&QueuedPrompt],
    tokens: &Tokens,
    cx: &mut Context<CopilotAgents>,
) -> AnyElement {
    let chosen = items
        .iter()
        .filter(|item| space.queue.selected.contains(&item.id))
        .count();
    let name = repo.to_owned();
    h_flex()
        .w_full()
        .gap_2()
        .px(workspace::text_edge(tokens))
        .min_h(tokens.row_height)
        .py_1()
        .bg(tokens.sidebar)
        .border_b_1()
        .border_color(tokens.line)
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .gap_2()
                .child(
                    Checkbox::new(repo_id(repo))
                        .label(repo.to_owned())
                        .accessibility_label(format!("Select all in {repo}"))
                        .checked(chosen == items.len())
                        .indeterminate(chosen > 0 && chosen < items.len())
                        .disabled(space.queue.sending())
                        .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                            this.select_repository(&name, *checked, cx);
                        })),
                )
                .child(
                    div()
                        .text_color(tokens.muted)
                        .child(items.len().to_string()),
                ),
        )
        .child(send_button(space, repo, cx))
        .into_any_element()
}

fn send_button(space: &CopilotAgents, repo: &str, cx: &mut Context<CopilotAgents>) -> AnyElement {
    let reason = space.queue.repository_combined(repo).err().map(send_reason);
    let label = format!("Send the selected prompts in {repo} as one task");
    let accessible = match &reason {
        Some(reason) => format!("{label}. {reason}"),
        None => label,
    };
    let repo = repo.to_owned();
    action_button(
        repository_send_id(&repo),
        Intent::Neutral,
        Some(IconName::Send),
        "Send as one task…",
    )
    .accessibility_label(accessible)
    .disabled(space.queue.confirm.is_some() || reason.is_some())
    .when_some(reason, |button, reason| button.tooltip(reason))
    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
        this.open_repository_send(&repo, window, cx);
    }))
    .into_any_element()
}
fn send_reason(error: CombineError) -> String {
    match error {
        CombineError::TooLong { chars, limit } => format!(
            "The combined prompt is {chars} UTF-16 characters; a task takes at most {limit}. Select fewer prompts."
        ),
        error => error.to_string(),
    }
}
