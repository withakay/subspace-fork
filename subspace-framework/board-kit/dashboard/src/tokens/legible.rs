//! Colours that stay legible on what they are drawn over: the layered
//! backdrop, and the accent for text and outlines.

use gpui_kit::{Hsla, Rgba};

use super::{OPAQUE_ALPHA, Tokens};
use crate::contrast::composite;

impl Tokens {
    /// `layers` drawn in order over the window background, as the one
    /// opaque colour they show.
    pub fn backdrop(&self, layers: &[Hsla]) -> Rgba {
        let mut window = Rgba::from(self.bg);
        window.a = OPAQUE_ALPHA;
        layers
            .iter()
            .fold(window, |under, layer| composite((*layer).into(), under))
    }

    /// `color` drawn on each of `backgrounds` (see [`Self::backdrop`]): as it
    /// is where it keeps `ratio`, otherwise moved towards the strong text
    /// colour until it does ([`crate::contrast::legible`]). Use
    /// [`crate::contrast::TEXT_CONTRAST`] for text and
    /// [`crate::contrast::NON_TEXT_CONTRAST`] for a glyph alone or an outline.
    pub fn legible(&self, color: Hsla, backgrounds: &[Rgba], ratio: f64) -> Hsla {
        crate::contrast::legible(color, self.fg_strong, backgrounds, ratio)
    }

    /// The accent for text, such as a link, on any surface text sits on.
    /// Draw accent text in it, never in [`Self::accent`] itself.
    pub fn accent_text(&self) -> Hsla {
        crate::accent::text(self).drawn()
    }

    /// The accent for an outline or focus ring on any surface.
    pub fn accent_outline(&self) -> Hsla {
        crate::accent::outline(self).drawn()
    }
}
