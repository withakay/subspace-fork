//! The source pane: the file list, then the open file in a code editor.

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, ClickEvent, Context, Div, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, div, px,
};
use subspace_framework::dashboard::workspace;
use subspace_framework::dashboard::{Tokens, feedback, fields};

use crate::TsxSpaces;
use crate::drafts::RelPath;
use crate::studio::Source;

/// The width of the source pane's file list.
const FILE_LIST_WIDTH_PX: f32 = 200.;

/// The source pane: the file list, then the open file in a code editor.
pub(crate) fn source_pane(
    this: &TsxSpaces,
    tokens: &Tokens,
    cx: &mut Context<TsxSpaces>,
) -> AnyElement {
    let Some(source) = &this.source else {
        return feedback::empty(
            tokens,
            "tsx-source-empty",
            "No source open",
            "Select a package or draft.",
        )
        .into_any_element();
    };
    h_flex()
        .size_full()
        .child(file_list(source, tokens, cx))
        .child(editor_column(source, tokens))
        .into_any_element()
}

/// The files of the draft or package, the open one selected.
fn file_list(source: &Source, tokens: &Tokens, cx: &mut Context<TsxSpaces>) -> impl IntoElement {
    let rows: Vec<AnyElement> = source
        .files
        .iter()
        .enumerate()
        .map(|(index, path)| {
            let selected = source.open.as_ref() == Some(path);
            file_row(index, path, selected, tokens, cx)
        })
        .collect();
    v_flex()
        .id("tsx-files")
        .test_support()
        .w(px(FILE_LIST_WIDTH_PX))
        .flex_shrink_0()
        .h_full()
        .overflow_y_scroll()
        .py_1()
        .border_r_1()
        .border_color(tokens.line)
        .children(rows)
}

/// The open file in a code editor, under the last error, if any.
fn editor_column(source: &Source, tokens: &Tokens) -> Div {
    let label = source
        .open
        .as_ref()
        .map_or_else(|| "Source".to_owned(), |path| format!("Source of {path}"));
    v_flex()
        .flex_1()
        .min_w_0()
        .h_full()
        .children(source.error.clone().map(|error| {
            feedback::error_banner_with_actions(
                tokens,
                "tsx-source-error",
                "Not done",
                error,
                Vec::<AnyElement>::new(),
            )
        }))
        .child(
            div()
                .id("tsx-editor")
                .test_support()
                .flex_1()
                .min_h_0()
                .child(fields::code_editor(&source.editor, label).h_full()),
        )
}

fn file_row(
    index: usize,
    path: &RelPath,
    selected: bool,
    tokens: &Tokens,
    cx: &mut Context<TsxSpaces>,
) -> AnyElement {
    let open = path.clone();
    div()
        .id(("tsx-file", index))
        .px(workspace::text_edge(tokens))
        .py_1()
        .text_size(tokens.secondary_size())
        .text_color(if selected {
            tokens.fg_strong
        } else {
            tokens.fg
        })
        .when(selected, |row| row.bg(tokens.select))
        .cursor_pointer()
        .hover(|row| row.bg(tokens.button_hover))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.open_file(open.clone(), window, cx);
        }))
        .child(path.to_string())
        .test_support()
        .into_any_element()
}
