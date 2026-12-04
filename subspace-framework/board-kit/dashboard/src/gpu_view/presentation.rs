//! Opaque submission identity returned with an accepted render.

use std::sync::Arc;

use super::{DeviceSize, FrameInput};

/// The identity of one scene submission, not a renderer's frame counter.
/// Clones preserve identity; a default value creates a fresh identity.
#[derive(Clone, Debug, Default)]
pub struct FrameId(Arc<()>);

impl PartialEq for FrameId {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for FrameId {}

/// The render input and scene identity of a frame accepted by the view.
/// Acceptance does not report hardware scanout completion.
#[derive(Clone)]
pub struct PresentedFrame {
    input: FrameInput,
    id: Option<FrameId>,
}

impl PresentedFrame {
    pub(super) fn new(input: FrameInput, id: Option<FrameId>) -> Self {
        Self { input, id }
    }

    /// The actual render size, scale and frame index, not a newer UI viewport.
    pub fn input(&self) -> &FrameInput {
        &self.input
    }

    /// The exact scene submission drawn, absent before a scene was supplied.
    pub fn id(&self) -> Option<&FrameId> {
        self.id.as_ref()
    }

    /// A surface target can be padded by one pixel to an even side.
    pub(super) fn matches_request(&self, size: DeviceSize, scale: u32, surface: bool) -> bool {
        self.input.scale_factor.to_bits() == scale
            && self.input.size == super::worker::target_size(size, surface)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{FrameId, PresentedFrame};
    use crate::gpu_view::{DeviceSize, FrameInput};

    #[test]
    fn identities_are_unique_but_clones_keep_the_submission() {
        let id = FrameId::default();
        assert_eq!(id, id.clone());
        assert_ne!(id, FrameId::default());
    }

    #[test]
    fn size_and_scale_invalidation_allow_only_surface_padding() {
        let frame = PresentedFrame::new(
            FrameInput {
                size: DeviceSize::new(402, 202),
                scale_factor: 2.0,
                index: 0,
                time: Duration::ZERO,
                delta: Duration::ZERO,
                reduce_motion: false,
            },
            None,
        );
        assert!(frame.matches_request(DeviceSize::new(401, 201), 2.0_f32.to_bits(), true));
        assert!(!frame.matches_request(DeviceSize::new(401, 201), 1.0_f32.to_bits(), true));
        assert!(!frame.matches_request(DeviceSize::new(400, 200), 2.0_f32.to_bits(), true));
        assert!(!frame.matches_request(DeviceSize::new(404, 204), 2.0_f32.to_bits(), true));
        assert!(!frame.matches_request(DeviceSize::new(401, 201), 2.0_f32.to_bits(), false));
        assert!(frame.matches_request(DeviceSize::new(402, 202), 2.0_f32.to_bits(), false));
    }
}
