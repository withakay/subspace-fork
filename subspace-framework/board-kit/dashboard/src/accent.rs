//! Accent colours measured on the backgrounds the shared controls draw.
//! A theme colour that passes stays unchanged. Otherwise it moves towards
//! strong text, with black and white fallbacks. Theme lint reports cases
//! where no candidate can meet the required contrast on every background.

use crate::{Tokens, contrast};
use gpui_kit::{Hsla, Rgba};

mod theme;
pub use theme::theme_marks;

/// One colour, its composited backgrounds and its required contrast.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    name: &'static str,
    color: Hsla,
    target: Hsla,
    backgrounds: Vec<Rgba>,
    minimum: f64,
}

impl Mark {
    pub fn new(
        name: &'static str,
        color: Hsla,
        backgrounds: Vec<Rgba>,
        minimum: f64,
        tokens: &Tokens,
    ) -> Self {
        Self {
            name,
            color,
            target: tokens.fg_strong,
            backgrounds,
            minimum,
        }
    }

    pub fn name(&self) -> &'static str {
        self.name
    }
    pub fn minimum(&self) -> f64 {
        self.minimum
    }
    pub fn drawn(&self) -> Hsla {
        contrast::legible(self.color, self.target, &self.backgrounds, self.minimum)
    }
    pub fn raw(&self) -> f64 {
        contrast::worst(self.color, &self.backgrounds)
    }
    pub fn measured(&self) -> f64 {
        contrast::worst(self.drawn(), &self.backgrounds)
    }
}

/// Ordinary text backgrounds, including the selected row.
pub fn surfaces(tokens: &Tokens) -> Vec<Rgba> {
    [
        tokens.bg,
        tokens.pane,
        tokens.surface,
        tokens.sidebar,
        tokens.chrome,
    ]
    .into_iter()
    .flat_map(|surface| {
        [
            tokens.backdrop(&[surface]),
            tokens.backdrop(&[surface, tokens.select]),
            tokens.backdrop(&[surface, tokens.hair]),
        ]
    })
    .collect()
}

pub fn text(tokens: &Tokens) -> Mark {
    Mark::new(
        "accent text",
        tokens.accent,
        surfaces(tokens),
        contrast::TEXT_CONTRAST,
        tokens,
    )
}

pub fn outline(tokens: &Tokens) -> Mark {
    Mark::new(
        "accent outline",
        tokens.accent,
        surfaces(tokens),
        contrast::NON_TEXT_CONTRAST,
        tokens,
    )
}

/// The accent treatments used by shared controls. Glass selection keeps
/// its newer neutral material; these are the accent-only parts.
pub fn marks(tokens: &Tokens) -> Vec<Mark> {
    vec![
        text(tokens),
        outline(tokens),
        crate::glass::label_mark(tokens),
        crate::glass::ring_mark(tokens),
        crate::glass::count_mark(tokens),
        crate::lozenge::label_mark(tokens),
        crate::lozenge::outline_mark(tokens),
        crate::icon_button::latched_mark(tokens),
        crate::icon_button::glyph_latch_mark(tokens, tokens.controls.toolbar_look),
        crate::icon_button::glyph_latch_mark(tokens, crate::tokens::ToolbarLook::FLAT),
    ]
}

pub type VariantMarks = (String, Vec<Mark>);

#[cfg(test)]
mod tests;
