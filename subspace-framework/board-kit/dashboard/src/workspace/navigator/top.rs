//! The navigator at the top (`navigator_position`): one strip of lozenge
//! radio buttons in place of the leading dock.

use gpui_kit::accesskit::Toggled;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ElementId, Entity, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Role, StatefulInteractiveElement as _, Styled, TestSupportExt as _, Window,
};

use super::super::row_order::{self, NavigatorRows, Step};
use super::super::row_parts::{count_mark, with_handlers, with_menu};
use super::super::text_edge;
use super::{NavRow, Navigator};
use crate::lozenge;
use crate::tokens::Tokens;

/// The navigator at the top (`navigator_position`): one strip of lozenges,
/// the strip's height, with the header actions and the footer at its
/// trailing edge. The title does not show; it names the radio group.
pub(super) fn strip(navigator: Navigator, window: &Window, cx: &App) -> impl IntoElement {
    let tokens = Tokens::current(cx);
    h_flex()
        .id("workspace-navigator")
        .test_support()
        .w_full()
        .min_w_0()
        .h(super::super::strip_height(window, cx))
        .gap_2()
        .px(text_edge(&tokens))
        .bg(tokens.sidebar)
        .border_b_1()
        .border_color(tokens.sidebar_line)
        .child(
            h_flex()
                .id("workspace-navigator-body")
                .test_support()
                .role(Role::RadioGroup)
                .aria_label(navigator.title)
                .flex_1()
                .min_w_0()
                .h_full()
                .items_center()
                .overflow_x_scroll()
                .children(navigator.children),
        )
        .children(navigator.actions)
        .children(navigator.footer.map(|footer| {
            h_flex()
                .flex_shrink_0()
                .gap_2()
                .text_size(tokens.secondary_size())
                .text_color(tokens.muted)
                .child(footer)
        }))
}

impl NavRow {
    /// The row at the top (`navigator_position`): a lozenge radio button.
    /// Indent and weight do not show, as the strip is flat. Only the chosen
    /// lozenge is a tab stop; Left and Right move the focus between lozenges
    /// and Space or Enter chooses the focused one, so moving past a view
    /// does not load it.
    pub(super) fn lozenge(
        self,
        focus: FocusHandle,
        rows: Option<Entity<NavigatorRows>>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let tokens = Tokens::current(cx);
        let ring = focus.is_focused(window) && window.last_input_was_keyboard();
        let mono = cx.theme().mono_font_family.clone();
        let focus = focus.tab_stop(self.selected);
        let marking = self.selected.then(|| lozenge::chosen_colours(&tokens));
        let text = if let Some(marking) = marking {
            marking.label
        } else if self.quiet {
            tokens.muted
        } else {
            tokens.fg
        };
        let keys = arrow_keys(focus.clone(), rows.clone());
        let ends = row_order::join_run(&self.key, window, cx);
        let pill = h_flex()
            .id(ElementId::Name(self.key))
            .test_support()
            .when(self.on_click.is_some(), |pill| pill.track_focus(&focus))
            .role(Role::RadioButton)
            .aria_label(self.label.clone())
            .aria_toggled(if self.selected {
                Toggled::True
            } else {
                Toggled::False
            })
            .aria_selected(self.selected)
            .map(|segment| {
                let look = lozenge::Look {
                    chosen: marking,
                    ring,
                    disabled: false,
                    ends,
                };
                lozenge::segment_style(segment, look, &tokens)
            })
            .text_size(tokens.secondary_size())
            .text_color(text)
            .children(self.leading.or_else(|| {
                self.icon.map(|icon| {
                    Icon::from(icon)
                        .xsmall()
                        .flex_shrink_0()
                        .text_color(marking.map_or(tokens.muted, |marking| marking.label))
                        .into_any_element()
                })
            }))
            .child(self.label)
            .children(self.count.map(|count| count_mark(count, mono, &tokens)))
            .children(self.trailing)
            .on_key_down(keys);
        let pill = with_handlers(pill, focus, rows, self.on_click.clone());
        let select = self.on_click.filter(|_| !self.selected);
        with_menu(pill, self.menu, select)
    }
}

/// Left and Right move the focus to the previous or next lozenge.
fn arrow_keys(
    focus: FocusHandle,
    rows: Option<Entity<NavigatorRows>>,
) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) {
    move |event, window, cx| {
        let modifiers = &event.keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform || modifiers.shift {
            return;
        }
        let step = match event.keystroke.key.as_str() {
            "left" => Step::Previous,
            "right" => Step::Next,
            _ => return,
        };
        cx.stop_propagation();
        row_order::step(rows.as_ref(), &focus, step, window, cx);
    }
}
