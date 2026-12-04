//! The first line's box, not the full wrapped heading's height.

use gpui_kit::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, RenderOnce,
    SharedString, Styled as _, TestSupportExt as _, Window, div,
};

#[derive(IntoElement)]
pub(super) struct GroupSlot {
    id: SharedString,
    heading_size: Pixels,
    child: AnyElement,
}

impl GroupSlot {
    pub(super) fn new(id: String, heading_size: Pixels, child: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            heading_size,
            child: child.into_any_element(),
        }
    }
}

impl RenderOnce for GroupSlot {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        // Use the inherited line-height, with the title's actual font size.
        // The child keeps the row font/icon size. No theme-specific offset.
        let mut heading = window.text_style();
        heading.font_size = self.heading_size.into();
        div()
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .h(heading.line_height_in_pixels(window.rem_size()))
            .child(div().id(self.id).test_support().child(self.child))
    }
}
