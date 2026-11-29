//! The detail panel of a list dashboard: the title, the properties, the
//! sections and the dashboard's extra content.

use std::rc::Rc;

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Context, Div, ElementId, FontWeight, IntoElement, ParentElement, SharedString,
    Styled, Window, div, px,
};

use super::super::{
    Body, Detail, ListDashboard, ListState, PANEL_TITLE_MARGIN_PX, PANEL_TITLE_SIZE_PX,
    PROP_LABEL_WIDTH_PX, PROP_ROW_MIN_HEIGHT_PX, Row, SECTION_TOP_MARGIN_PX,
    SECTION_TOP_PADDING_PX, Section, update,
};
use crate::panel::{self, PanelActions, PanelBody, PanelHeader};
use crate::rich::{self, Format};
use crate::tokens::Tokens;
use crate::typography::heading_font;

const SECTION_HEADING_SIZE_PX: f32 = 13.;

/// A panel section's text.
// qual:api - dashboards draw their own panel sections with it.
pub fn render_body(id: impl Into<ElementId>, body: &Body, tokens: &Tokens) -> AnyElement {
    match body {
        Body::Text(text) => div()
            .text_color(tokens.fg)
            .whitespace_normal()
            .child(rich::plain_text(id, text))
            .into_any_element(),
        Body::Markdown(text) => rich::rich_text(id, Format::Markdown, text).into_any_element(),
        Body::Html(text) => rich::rich_text(id, Format::Html, text).into_any_element(),
    }
}

/// A property's status pill: its glyph and tone, where the dashboard draws
/// the property as one.
type PropPill = Option<(crate::panel::IconName, crate::Tone)>;

/// A property's value: a status pill with its glyph and the value as text,
/// or the selectable plain value.
fn prop_value(id: ElementId, value: &SharedString, pill: PropPill) -> AnyElement {
    match pill {
        Some((icon, tone)) => h_flex()
            .child(
                crate::badge::Pill::new(id, value.clone())
                    .hue(tone)
                    .icon(icon)
                    .state(),
            )
            .into_any_element(),
        // Selectable, so the panel's menu can copy a value or send it to
        // the chat.
        None => rich::plain_text(id, value).into_any_element(),
    }
}

/// The label and value pairs at the top of the panel.
fn panel_props(detail: &Detail, pills: &[PropPill], tokens: &Tokens) -> Div {
    let id = detail.id.clone();
    v_flex()
        .text_size(tokens.row_font)
        .children(detail.props.iter().enumerate().map(|(at, (label, value))| {
            let pill = pills.get(at).copied().flatten();
            h_flex()
                .min_h(px(PROP_ROW_MIN_HEIGHT_PX))
                .gap_3()
                .child(
                    div()
                        .w(px(PROP_LABEL_WIDTH_PX))
                        .flex_shrink_0()
                        .text_color(tokens.muted)
                        .child(label.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(tokens.fg_strong)
                        .child(prop_value(
                            ElementId::Name(format!("prop-{id}-{at}").into()),
                            value,
                            pill,
                        )),
                )
        }))
}

/// One headed block of text under the properties.
fn panel_section(
    detail_id: &SharedString,
    index: usize,
    section: &Section,
    tokens: &Tokens,
    heading_font: &SharedString,
) -> Div {
    v_flex()
        .mt(px(SECTION_TOP_MARGIN_PX))
        .pt(px(SECTION_TOP_PADDING_PX))
        .gap_1()
        .border_t_1()
        .border_color(tokens.line)
        .text_size(tokens.row_font)
        .child(
            div()
                .font_family(heading_font.clone())
                .text_size(tokens.heading_size(SECTION_HEADING_SIZE_PX))
                .text_color(tokens.muted)
                .child(section.heading.clone()),
        )
        .child(render_body(
            ElementId::Name(format!("section-{detail_id}-{index}").into()),
            &section.body,
            tokens,
        ))
}

/// The dashboard's extra content under the sections, and whether that
/// content owns the scrolling.
struct Extra {
    content: Option<AnyElement>,
    owns_scroll: bool,
}

/// Everything the panel scrolls: the title, the properties, the sections
/// and the dashboard's extra content.
fn panel_body(
    detail: &Detail,
    pills: &[PropPill],
    extra: Extra,
    tokens: &Tokens,
    heading_font: SharedString,
) -> Div {
    let Extra {
        content: extra,
        owns_scroll: content_owns_scroll,
    } = extra;
    let sections =
        detail.sections.iter().enumerate().map(|(index, section)| {
            panel_section(&detail.id, index, section, tokens, &heading_font)
        });
    v_flex()
        .when(content_owns_scroll, |body| {
            body.flex_1().min_h_0().overflow_hidden()
        })
        .child(
            div()
                .flex_shrink_0()
                .mb(px(PANEL_TITLE_MARGIN_PX))
                .font_family(heading_font.clone())
                .text_size(tokens.heading_size(PANEL_TITLE_SIZE_PX))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tokens.fg_strong)
                .child(detail.title.clone()),
        )
        .child(panel_props(detail, pills, tokens).flex_shrink_0())
        .children(sections)
        .children(extra.map(|extra| {
            v_flex()
                .mt(px(SECTION_TOP_MARGIN_PX))
                .when(content_owns_scroll, |extra| {
                    extra.flex_1().min_h_0().overflow_hidden()
                })
                .child(extra)
        }))
}

/// Closes the panel, from the panel's own back and close buttons.
fn close_callback<D: ListDashboard>(
    cx: &mut Context<D>,
) -> impl Fn(&mut Window, &mut App) + 'static {
    let entity = cx.entity().downgrade();
    move |_: &mut Window, cx: &mut App| {
        _ = entity.update(cx, |this: &mut D, cx| {
            update(this, cx, ListState::close_detail);
        });
    }
}

/// The header controls of an inspector that shows the selected row's
/// detail ([`crate::workspace::Inspector::detail_header`]): previous and
/// next through the visible rows, past group headers and stopping at the
/// ends, Refresh, which turns while [`Dashboard::busy`] and calls
/// [`ListDashboard::refresh_detail`], and Close, which calls `on_close`.
///
/// [`Dashboard::busy`]: crate::Dashboard::busy
// qual:api - a Space builds its detail header's controls with it.
pub fn detail_actions<D: ListDashboard>(
    board: &D,
    key: SharedString,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
    cx: &mut Context<D>,
) -> PanelActions {
    let entity = cx.entity().downgrade();
    let stepper = entity.clone();
    let step: panel::StepCallback = Rc::new(move |step, _, cx| {
        _ = stepper.update(cx, |this: &mut D, cx| {
            update(this, cx, |list| {
                list.step_item(step);
            });
        });
    });
    PanelActions::new(on_close, Some(step)).refresh(board.busy(cx), move |window, cx| {
        _ = entity.update(cx, |this: &mut D, cx| this.refresh_detail(&key, window, cx));
    })
}

/// A callback that runs `action` on the board, such as the board's own
/// close for [`detail_actions`]. It does nothing once the board is gone.
// qual:api - a Space passes its inspector's close to `detail_actions` with it.
pub fn board_callback<D: 'static>(
    cx: &Context<D>,
    action: fn(&mut D, &mut Context<D>),
) -> impl Fn(&mut Window, &mut App) + 'static {
    let entity = cx.entity().downgrade();
    move |_: &mut Window, cx: &mut App| {
        _ = entity.update(cx, |this: &mut D, cx| action(this, cx));
    }
}

pub(crate) fn detail_panel<D: ListDashboard>(
    board: &D,
    row: &Row,
    window: &mut Window,
    cx: &mut Context<D>,
) -> Option<AnyElement> {
    let detail = board.detail(&row.key)?;
    let extra = board.panel_extra(&row.key, cx);
    let tokens = Tokens::current(cx);
    let content_owns_scroll = board.panel_content_owns_scroll(&row.key);
    let pills: Vec<PropPill> = detail
        .props
        .iter()
        .map(|(label, _)| board.prop_pill(&row.key, label))
        .collect();
    let body = PanelBody {
        content: panel_body(
            &detail,
            &pills,
            Extra {
                content: extra,
                owns_scroll: content_owns_scroll,
            },
            &tokens,
            heading_font(cx),
        )
        .into_any_element(),
        footer: board.panel_footer(&row.key, cx),
        scroll: board.panel_scroll_handle(&row.key),
        content_owns_scroll,
    };
    let close = close_callback(cx);
    let entity = cx.entity().downgrade();
    let step: panel::StepCallback = Rc::new(move |step, _, cx| {
        _ = entity.update(cx, |this: &mut D, cx| {
            update(this, cx, |list| {
                list.step_row(step);
            });
        });
    });
    let header = PanelHeader {
        icon: Some(row.icon.clone()),
        kind: detail.kind,
        id: detail.id,
        label: board.panel_header_label(&row.key),
        link: detail.link,
    };
    let entity = cx.entity().downgrade();
    let key = row.key.clone();
    let actions =
        PanelActions::new(close, Some(step)).refresh(board.busy(cx), move |window, cx| {
            _ = entity.update(cx, |this: &mut D, cx| this.refresh_detail(&key, window, cx));
        });
    Some(panel::frame(header, body, actions, window, cx))
}
