//! How a segment is drawn: its place in the joined outline, and the chosen
//! segment's legible accent marking.

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{BoxShadow, Hsla, InteractiveElement, Rgba, Styled, px};

use crate::accent::Mark;
use crate::contrast::{TEXT_CONTRAST, composite};
use crate::tokens::Tokens;

/// The fill of a chosen lozenge: the accent, faint, as on the current
/// Space's tab in the app's top bar (`glass::accent_material`).
const CHOSEN_FILL: f32 = 0.12;
/// The keyboard focus ring's width, inside the 1 px outline.
const FOCUS_RING_PX: f32 = 2.;

/// How a chosen segment is marked: an accent-tinted fill and accent text
/// and glyph, as the current Space is in the top bar. The outline does not
/// change. The theme's accent is used as it is where it keeps 4.5:1 on the
/// fill; otherwise it moves towards the theme's strong text colour until it
/// does ([`label_mark`], [`crate::accent`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Chosen {
    pub(crate) fill: Hsla,
    pub(crate) label: Hsla,
}

/// The surfaces a lozenge sits on, each over the window background: a
/// navigator strip, the window, a pane and a dialog or panel.
pub(crate) fn surfaces(tokens: &Tokens) -> [Rgba; 4] {
    let base: Rgba = tokens.bg.into();
    [tokens.sidebar, tokens.bg, tokens.pane, tokens.surface]
        .map(|surface| composite(surface.into(), base))
}

pub(crate) fn chosen_colours(tokens: &Tokens) -> Chosen {
    let fill = tokens.accent.opacity(CHOSEN_FILL);
    Chosen {
        fill,
        label: label_mark(tokens).drawn(),
    }
}

/// The chosen segment's label and glyph on its fill over each surface.
pub(crate) fn label_mark(tokens: &Tokens) -> Mark {
    let fill = tokens.accent.opacity(CHOSEN_FILL);
    let filled = surfaces(tokens).map(|surface| composite(fill.into(), surface));
    Mark::new(
        "chosen lozenge label",
        tokens.accent,
        filled.to_vec(),
        TEXT_CONTRAST,
        tokens,
    )
}

/// Where a segment sits in its group: the first has the pill's rounded
/// left end, the last its rounded right end, one alone both, and any in
/// between square corners.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ends {
    pub first: bool,
    pub last: bool,
}

impl Ends {
    /// The segment at `index` of `len`.
    pub fn of(index: usize, len: usize) -> Self {
        Self {
            first: index == 0,
            last: index + 1 == len,
        }
    }

    /// A segment alone: both ends rounded.
    pub const ALONE: Self = Self {
        first: true,
        last: true,
    };
}

/// How one segment shows: its marking when chosen, the keyboard focus ring,
/// whether it is disabled, and where it sits in its group.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    pub(crate) chosen: Option<Chosen>,
    pub(crate) ring: bool,
    pub(crate) disabled: bool,
    pub(crate) ends: Ends,
}

/// One segment of a segmented lozenge group. Every segment has the `line`
/// outline, chosen or not; the segments join, each drawing the divider on
/// its left and the last also closing the right. The chosen segment
/// ([`Chosen`]) takes the accent fill and label. The keyboard focus adds a
/// 2 px ring in the strong text colour inside the outline. Navigator rows
/// at the top of a Space share it.
pub(crate) fn segment_style<E: Styled + InteractiveElement + FluentBuilder>(
    segment: E,
    look: Look,
    tokens: &Tokens,
) -> E {
    let ends = look.ends;
    segment
        .flex_shrink_0()
        .gap_1()
        .items_center()
        .h(tokens.row_height)
        .px(tokens.pad_x)
        .border_t_1()
        .border_b_1()
        .border_l_1()
        .when(ends.last, |segment| segment.border_r_1())
        .border_color(tokens.line)
        .when(ends.first, |segment| segment.rounded_l_full())
        .when(ends.last, |segment| segment.rounded_r_full())
        .when_some(look.chosen, |segment, chosen| segment.bg(chosen.fill))
        .when(look.ring, |segment| {
            segment.shadow(vec![
                BoxShadow::new(px(0.), px(0.), tokens.fg_strong)
                    .spread_radius(px(FOCUS_RING_PX))
                    .inset(),
            ])
        })
        .when(look.chosen.is_none() && !look.disabled, |segment| {
            segment
                .cursor_pointer()
                .hover(|style| style.bg(tokens.hair))
        })
}
