//! Collapsible lists in detail panes and inspectors.
//!
//! Lists longer than [`DEFAULT_COLLAPSE_AFTER`] start folded. A Space can
//! override that threshold with `detail.collapse-after` in its settings.
//! The element keeps a disclosure choice for the current subject only.

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window,
};
use subspace_lucide::IconName;

use crate::icon_button::IconButton;
use crate::tokens::Tokens;

/// Lists with more items than this start folded.
pub const DEFAULT_COLLAPSE_AFTER: usize = 3;
/// The Space setting that overrides [`DEFAULT_COLLAPSE_AFTER`].
pub const COLLAPSE_AFTER_KEY: &str = "detail.collapse-after";

/// The Space's configured threshold, or the default for invalid settings.
pub fn collapse_after(board: &str, cx: &App) -> usize {
    let saved = crate::services(cx)
        .and_then(|services| services.config.board_settings.get(board))
        .and_then(|values| values.get(COLLAPSE_AFTER_KEY))
        .and_then(serde_json::Value::as_u64);
    saved
        .and_then(|value| usize::try_from(value).ok())
        .unwrap_or(DEFAULT_COLLAPSE_AFTER)
}

/// Whether a list starts expanded before a person makes a choice.
pub fn expanded_by_default(count: usize, collapse_after: usize) -> bool {
    count <= collapse_after
}

#[derive(Default)]
struct Fold {
    subject: SharedString,
    expanded: Option<bool>,
}

impl Fold {
    fn expanded(&mut self, subject: &SharedString) -> Option<bool> {
        if &self.subject != subject {
            self.subject = subject.clone();
            self.expanded = None;
        }
        self.expanded
    }
}

/// A detail list with a native disclosure button, title and count.
///
/// `id` must be unique within the pane. Use [`Self::subject`] to reset the
/// disclosure when the selected item, account or scope changes. Children
/// are not mounted while folded. For large lists, supply a virtualised child.
#[derive(IntoElement)]
pub struct DetailList {
    id: ElementId,
    title: SharedString,
    board: SharedString,
    subject: SharedString,
    count: Option<usize>,
    items: Vec<AnyElement>,
}

impl DetailList {
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        board: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            board: board.into(),
            subject: SharedString::default(),
            count: None,
            items: Vec::new(),
        }
    }

    /// Stable identity of the item, account and scope being inspected.
    pub fn subject(mut self, subject: impl Into<SharedString>) -> Self {
        self.subject = subject.into();
        self
    }

    /// Total count when a child contains several items or a partial list.
    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }
}

impl ParentElement for DetailList {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.items.extend(elements);
    }
}

impl RenderOnce for DetailList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::current(cx);
        let count = self.count.unwrap_or(self.items.len());
        let fold = window.use_keyed_state((self.id.clone(), "detail-list-fold"), cx, |_, _| {
            Fold::default()
        });
        let chosen = fold.update(cx, |fold, _| fold.expanded(&self.subject));
        let expanded =
            chosen.unwrap_or_else(|| expanded_by_default(count, collapse_after(&self.board, cx)));
        let label = SharedString::from(format!("{} {count}", self.title));
        let header = IconButton::new(ElementId::from((self.id.clone(), "header")))
            .focus_on_click()
            .justify_start()
            .text_color(tokens.muted)
            .rounded(tokens.control_radius)
            .icon(if expanded {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            })
            .label(label.clone())
            .accessibility_label(label)
            .aria_expanded(expanded)
            .on_click(move |_, _, cx| {
                fold.update(cx, |fold, cx| {
                    fold.expanded = Some(!expanded);
                    cx.notify();
                });
            });
        v_flex()
            .id(self.id)
            .test_support()
            .gap_1()
            .child(h_flex().child(header))
            .when(expanded, |list| list.children(self.items))
    }
}

#[cfg(test)]
mod tests;
