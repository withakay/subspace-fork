//! A collapsible list in a detail pane or inspector: a header with the
//! list's title, its count and a chevron, then the items. A list of more
//! than [`collapse_after`] items starts collapsed, showing the header only;
//! a shorter one starts expanded.
//!
//! The header is a disclosure button with an expanded state: a click,
//! Enter or Space folds or unfolds the list. The choice lasts while the same item is shown
//! (`subject`); a different item starts at the default again.
//!
//! The threshold is [`DEFAULT_COLLAPSE_AFTER`] unless a board's config file
//! sets `detail.collapse-after` to a whole number, which wins for that
//! board.

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window,
};
use subspace_lucide::IconName;

use crate::icon_button::IconButton;
use crate::tokens::Tokens;

/// Lists of more items than this start collapsed.
pub const DEFAULT_COLLAPSE_AFTER: usize = 3;

/// The board config key that overrides [`DEFAULT_COLLAPSE_AFTER`].
pub const COLLAPSE_AFTER_KEY: &str = "detail.collapse-after";

/// The threshold for `board`: its config file's `detail.collapse-after`
/// when that is a whole number, else [`DEFAULT_COLLAPSE_AFTER`].
pub fn collapse_after(board: &str, cx: &App) -> usize {
    let saved = crate::services(cx)
        .and_then(|services| services.config.board_settings.get(board))
        .and_then(|values| values.get(COLLAPSE_AFTER_KEY))
        .and_then(serde_json::Value::as_u64);
    threshold(saved)
}

/// A saved whole number wins; anything else is the default.
fn threshold(saved: Option<u64>) -> usize {
    saved
        .and_then(|value| usize::try_from(value).ok())
        .unwrap_or(DEFAULT_COLLAPSE_AFTER)
}

/// Whether a list of `count` items starts expanded.
pub fn expanded_by_default(count: usize, collapse_after: usize) -> bool {
    count <= collapse_after
}

/// The person's choice for one list, for the item it was made on.
#[derive(Default)]
struct Fold {
    subject: SharedString,
    expanded: Option<bool>,
}

impl Fold {
    /// The choice for `subject`, forgetting one made on another item.
    fn expanded(&mut self, subject: &SharedString) -> Option<bool> {
        if &self.subject != subject {
            self.subject = subject.clone();
            self.expanded = None;
        }
        self.expanded
    }
}

/// A collapsible list. `id` is unique in the pane, `title` names the list,
/// such as "Risks", and `board` is the Space's id, whose config can change
/// the threshold.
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

    /// The item the pane shows, such as its key; a new one resets the fold.
    pub fn subject(mut self, subject: impl Into<SharedString>) -> Self {
        self.subject = subject.into();
        self
    }

    /// The number of items, when it is not the number of children, such as
    /// a list drawn as one element or one that shows only its first items.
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
        let toggle = {
            let fold = fold.clone();
            move |cx: &mut App| {
                fold.update(cx, |fold, cx| {
                    fold.expanded = Some(!expanded);
                    cx.notify();
                });
            }
        };
        let label = SharedString::from(format!("{} {count}", self.title));
        // The same disclosure button as a list group's: a chevron and the
        // title with its count, muted.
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
            .on_click(move |_, _, cx| toggle(cx));
        v_flex()
            .id(self.id)
            .test_support()
            .gap_1()
            // The header keeps its own width at the leading edge.
            .child(h_flex().child(header))
            .when(expanded, |list| list.children(self.items))
    }
}

#[cfg(test)]
mod tests;
