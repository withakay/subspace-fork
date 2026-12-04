//! The scene value and its submission identity are adopted together.

use std::any::Any;

use crate::gpu_view::{DeviceSize, FrameId, FrameInput, FrameOutcome, GpuContext, GpuRenderer};

/// A renderer behind a trait object: scenes arrive as `Any`.
pub(super) trait AnyRenderer: Send {
    fn resize(&mut self, gpu: &GpuContext, size: DeviceSize);
    fn update(&mut self, scene: Box<dyn Any + Send>) -> bool;
    fn render(
        &mut self,
        gpu: &GpuContext,
        input: &FrameInput,
        target: &wgpu::TextureView,
    ) -> FrameOutcome;
}

impl<R: GpuRenderer> AnyRenderer for R {
    fn resize(&mut self, gpu: &GpuContext, size: DeviceSize) {
        GpuRenderer::resize(self, gpu, size);
    }

    // qual:allow(coupling, deh) reason: "Scenes cross to the render thread as Any; this checked downcast is the one place a scene becomes the renderer's own type."
    fn update(&mut self, scene: Box<dyn Any + Send>) -> bool {
        scene
            .downcast::<R::Scene>()
            .map(|scene| GpuRenderer::update(self, *scene))
            .is_ok()
    }

    fn render(
        &mut self,
        gpu: &GpuContext,
        input: &FrameInput,
        target: &wgpu::TextureView,
    ) -> FrameOutcome {
        GpuRenderer::render(self, gpu, input, target)
    }
}

pub(crate) struct Scene {
    pub(crate) value: Box<dyn Any + Send>,
    pub(crate) id: FrameId,
}

impl Scene {
    pub(super) fn apply(self, renderer: &mut dyn AnyRenderer, id: &mut Option<FrameId>) -> bool {
        if !renderer.update(self.value) {
            return false;
        }
        *id = Some(self.id);
        true
    }
}

#[cfg(test)]
mod tests {
    use std::any::Any;

    use super::{AnyRenderer, Scene};
    use crate::gpu_view::{DeviceSize, FrameId, FrameInput, FrameOutcome, GpuContext};

    struct SceneProbe;

    impl AnyRenderer for SceneProbe {
        fn resize(&mut self, _: &GpuContext, _: DeviceSize) {
            unreachable!("scene-only test");
        }

        fn render(
            &mut self,
            _: &GpuContext,
            _: &FrameInput,
            _: &wgpu::TextureView,
        ) -> FrameOutcome {
            unreachable!("scene-only test");
        }

        fn update(&mut self, scene: Box<dyn Any + Send>) -> bool {
            scene.is::<u32>()
        }
    }

    #[test]
    fn rejected_scene_types_do_not_adopt_their_submission_id() {
        let mut renderer = SceneProbe;
        let first = FrameId::default();
        let mut accepted = None;
        assert!(
            Scene {
                value: Box::new(1_u32),
                id: first.clone()
            }
            .apply(&mut renderer, &mut accepted)
        );
        assert!(
            !Scene {
                value: Box::new("wrong type"),
                id: FrameId::default()
            }
            .apply(&mut renderer, &mut accepted)
        );
        assert_eq!(accepted.as_ref(), Some(&first));
        let second = FrameId::default();
        assert!(
            Scene {
                value: Box::new(2_u32),
                id: second.clone()
            }
            .apply(&mut renderer, &mut accepted)
        );
        assert_eq!(accepted.as_ref(), Some(&second));
    }
}
