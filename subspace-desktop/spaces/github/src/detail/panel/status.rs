//! The reviewers and the checks of a pull request, each a collapsible
//! detail list.

use gpui_kit::component::{Selectable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Div, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use subspace_framework::client_github::model::{GhCheck, ItemKind, display_name};
use subspace_framework::dashboard::action::{Intent, action_button};
use subspace_framework::dashboard::detail_list::DetailList;
use subspace_framework::dashboard::panel::IconName;
use subspace_framework::dashboard::truncated;
use subspace_framework::dashboard::{Dashboard, Tokens, links};

use super::{
    HEADING_RULE_GAP_PX, OnAction, PanelAction, PanelInput, SECTION_GAP_PX, glyph, heading, note,
};
use crate::model::{CHECKS_SHOWN, check_summary, is_failed_check};
use crate::rows::{check_glyph, reviewer_badge};

/// The collapsible list `id`, titled `title`, of `count` rows for the item
/// `key`.
pub(super) fn detail_list(id: &'static str, title: &str, key: &str, count: usize) -> DetailList {
    DetailList::new(id, title.to_owned(), <crate::Github as Dashboard>::ID)
        .subject(key.to_owned())
        .count(count)
}

/// A detail list with a section's rule above it.
pub(super) fn ruled(list: DetailList, tokens: &Tokens) -> Div {
    div()
        .mt(px(SECTION_GAP_PX))
        .pt(px(HEADING_RULE_GAP_PX))
        .border_t_1()
        .border_color(tokens.line)
        .child(list)
}

/// The reviewers of a pull request.
pub(super) fn reviewers(body: Div, input: &PanelInput<'_>, tokens: &Tokens) -> Div {
    if input.item.kind != ItemKind::Pr {
        return body;
    }
    match input.detail {
        None => body
            .child(heading("Reviewers", tokens))
            .child(note("…", tokens)),
        Some(detail) if detail.reviewers.is_empty() => body
            .child(heading("Reviewers", tokens))
            .child(note("None", tokens)),
        Some(detail) => {
            let rows = detail.reviewers.iter().map(|reviewer| {
                let (badge, tag) = reviewer_badge(reviewer.state);
                h_flex()
                    .gap_2()
                    .child(glyph(badge, tokens))
                    .child(
                        div()
                            .text_color(tokens.fg_strong)
                            .child(display_name(&reviewer.user).to_string()),
                    )
                    .child(note(tag, tokens))
                    .into_any_element()
            });
            let count = detail.reviewers.len();
            let list = detail_list("gh-reviewers", "Reviewers", &input.item.key, count);
            body.child(ruled(list.children(rows), tokens))
        }
    }
}

/// The checks of a pull request, collapsed to the failing ones above
/// `CHECKS_SHOWN`.
pub(super) fn checks(body: Div, input: &PanelInput<'_>, tokens: &Tokens, on: &OnAction) -> Div {
    let Some(detail) = input.detail.filter(|d| !d.check_runs.is_empty()) else {
        return body;
    };
    let runs = &detail.check_runs;
    let collapsed = runs.len() > CHECKS_SHOWN && !input.checks_open;
    let toggle =
        (runs.len() > CHECKS_SHOWN).then(|| checks_toggle(input, tokens, on).into_any_element());
    let rows = runs
        .iter()
        .enumerate()
        .filter(|(_, check)| !collapsed || is_failed_check(check))
        .map(|(index, check)| check_row(index, check, tokens).into_any_element());
    let list = detail_list("gh-checks", "Checks", &input.item.key, runs.len());
    body.child(ruled(list.children(toggle.into_iter().chain(rows)), tokens))
}

/// The summary line that shows all checks or only the failing ones.
fn checks_toggle(input: &PanelInput<'_>, _tokens: &Tokens, on: &OnAction) -> impl IntoElement {
    let on = on.clone();
    let summary = input
        .detail
        .map(|detail| check_summary(&detail.check_runs))
        .unwrap_or_default();
    let verb = if input.checks_open {
        "show failing"
    } else {
        "show all"
    };
    action_button(
        "gh-checks-toggle",
        Intent::Quiet,
        Some(IconName::ListChecks),
        format!("{summary} · {verb}"),
    )
    .selected(input.checks_open)
    .toggled(input.checks_open)
    .on_click(move |_, window, cx| on(PanelAction::ToggleChecks, window, cx))
}

fn check_row(index: usize, check: &GhCheck, tokens: &Tokens) -> impl IntoElement {
    let (mark, word) = check_glyph(check.state);
    let url = check
        .url
        .clone()
        .filter(|url| links::safe_url(url).is_some());
    h_flex()
        .gap_2()
        .child(glyph(mark, tokens))
        .child(
            truncated::text(
                SharedString::from(format!("check-name:{}", check.name)),
                check.name.clone(),
            )
            .flex_1()
            .text_color(tokens.fg),
        )
        .child(note(word, tokens))
        .when_some(url, |row, url| {
            row.child(
                div()
                    .id(("gh-check-link", index))
                    .aria_label(crate::inspector::link_label(&check.name, &url))
                    .cursor_pointer()
                    .text_color(tokens.accent)
                    .child("↗")
                    .on_click(move |_, _, cx| {
                        links::open(&url, cx);
                    }),
            )
        })
}
