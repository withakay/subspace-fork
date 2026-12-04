use gpui_kit::{Hsla, Rgba};

use super::{OPAQUE_ALPHA, Tokens};
use crate::contrast::composite;

impl Tokens {
    /// Composites layers in draw order over the opaque window background.
    pub fn backdrop(&self, layers: &[Hsla]) -> Rgba {
        let mut base = Rgba::from(self.bg);
        base.a = OPAQUE_ALPHA;
        layers
            .iter()
            .fold(base, |under, layer| composite((*layer).into(), under))
    }

    pub fn accent_text(&self) -> Hsla {
        crate::accent::text(self).drawn()
    }

    pub fn accent_outline(&self) -> Hsla {
        crate::accent::outline(self).drawn()
    }
}
