//! The accent where it marks a state or reads as text: the current Space's
//! capsule, a lozenge group's chosen segment, a latched toolbar button, a
//! focused row, links, the navigator's title and a menu's check mark.
//!
//! Each [`Mark`] holds the colour the theme gives, the backgrounds it is
//! drawn on, composited as they show on screen, and the contrast it needs:
//! 4.5:1 for text and a glyph with text (WCAG 1.4.3), 3:1 for a glyph alone,
//! an outline or a focus ring (WCAG 1.4.11). A component draws
//! [`Mark::drawn`]: the theme's colour where it passes on every background,
//! otherwise that colour moved towards the theme's strong text colour until
//! it does ([`contrast::legible`]). [`marks`] lists every one, so a theme
//! lint measures what the components draw.

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui_kit::component::{Theme, ThemeSet, try_parse_color};
use gpui_kit::{Hsla, Rgba};

use crate::Tokens;
use crate::contrast::{self, NON_TEXT_CONTRAST, TEXT_CONTRAST, worst};
use crate::density::Density;
use crate::tokens::ThemeTones;

/// One accent mark: its colour, where it is drawn and the contrast it needs.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    name: &'static str,
    color: Hsla,
    target: Hsla,
    backgrounds: Vec<Rgba>,
    minimum: f64,
}

impl Mark {
    /// `color` on each of `backgrounds` (opaque, as composited on screen),
    /// needing `minimum`. A failing colour moves towards `tokens.fg_strong`.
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

    /// What the mark is, such as "current Space label".
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// The contrast the mark needs.
    pub fn minimum(&self) -> f64 {
        self.minimum
    }

    /// The colour to draw: the theme's where it passes, otherwise moved
    /// towards the strong text colour until it does.
    pub fn drawn(&self) -> Hsla {
        contrast::legible(self.color, self.target, &self.backgrounds, self.minimum)
    }

    /// The theme's own colour's lowest contrast on the backgrounds.
    pub fn raw(&self) -> f64 {
        worst(self.color, &self.backgrounds)
    }

    /// The drawn colour's lowest contrast on the backgrounds.
    pub fn measured(&self) -> f64 {
        worst(self.drawn(), &self.backgrounds)
    }
}

/// The surfaces text sits on, each over the window: the window, a pane, a
/// raised surface, a sidebar, the top bar and a selected row.
pub fn surfaces(tokens: &Tokens) -> Vec<Rgba> {
    [
        tokens.bg,
        tokens.pane,
        tokens.surface,
        tokens.sidebar,
        tokens.chrome,
        tokens.select,
    ]
    .iter()
    .map(|surface| tokens.backdrop(&[*surface]))
    .collect()
}

/// Accent text and a glyph with text, such as a link, the navigator's title
/// or a menu's check mark, on any of [`surfaces`].
pub fn text(tokens: &Tokens) -> Mark {
    Mark::new(
        "accent text",
        tokens.accent,
        surfaces(tokens),
        TEXT_CONTRAST,
        tokens,
    )
}

/// An accent outline or focus ring on any of [`surfaces`].
pub fn outline(tokens: &Tokens) -> Mark {
    Mark::new(
        "accent outline",
        tokens.accent,
        surfaces(tokens),
        NON_TEXT_CONTRAST,
        tokens,
    )
}

/// Every accent mark the Framework draws for `tokens`.
pub fn marks(tokens: &Tokens) -> Vec<Mark> {
    vec![
        text(tokens),
        outline(tokens),
        crate::glass::label_mark(tokens),
        crate::glass::ring_mark(tokens),
        crate::glass::count_mark(tokens),
        crate::lozenge::label_mark(tokens),
        crate::icon_button::latched_mark(tokens),
        crate::icon_button::glyph_latch_mark(tokens, tokens.controls.toolbar_look),
    ]
}

/// One theme variant's name and its accent marks.
pub type VariantMarks = (String, Vec<Mark>);

/// The accent marks of each variant in a theme document, with the
/// variant's colours, Subspace tones and density as the app applies them.
// qual:api - an app's theme checks measure its documents with it.
pub fn theme_marks(document: &str) -> Result<Vec<VariantMarks>, String> {
    let set: ThemeSet = serde_json::from_str(document).map_err(|error| error.to_string())?;
    let raw: serde_json::Value =
        serde_json::from_str(document).map_err(|error| error.to_string())?;
    let blocks = raw["themes"].as_array().cloned().unwrap_or_default();
    set.themes
        .into_iter()
        .zip(blocks)
        .map(|(config, block)| {
            let name = config.name.to_string();
            let tokens = variant_tokens(config, &block["subspace"])?;
            Ok((name, marks(&tokens)))
        })
        .collect()
}

/// The tokens for one variant: its density, its theme with the switch
/// rule, then its tones, in the order `Tokens::current` reads them.
fn variant_tokens(
    config: gpui_kit::component::ThemeConfig,
    subspace: &serde_json::Value,
) -> Result<Tokens, String> {
    let mut theme = Theme::default();
    theme.apply_config(&Rc::new(config));
    crate::toggle::track::apply(&mut theme);
    let density = Density::from_json(&subspace["density"].to_string());
    let tones = tones(&subspace["tones"])?;
    let tokens = Tokens::with_theme(Tokens::with_density(&density), &theme);
    Ok(Tokens::with_tones(tokens, &tones))
}

fn tones(block: &serde_json::Value) -> Result<ThemeTones, String> {
    let Some(map) = block.as_object() else {
        return Ok(ThemeTones::default());
    };
    map.iter()
        .map(|(name, value)| {
            let text = value.as_str().unwrap_or_default();
            try_parse_color(text)
                .map(|color| (name.clone(), color))
                .map_err(|error| format!("tone {name}: {error}"))
        })
        .collect::<Result<BTreeMap<_, _>, _>>()
        .map(ThemeTones)
}

#[cfg(test)]
mod tests;
