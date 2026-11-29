//! GPU checks of the readback and surface paths. They skip on a machine
//! without a graphics adapter.

use std::time::Duration;

use super::readback::Offscreen;
use super::{DeviceSize, FrameInput, FrameOutcome, GpuContext, GpuRenderer};

/// Clears to the colour of its scene.
struct Solid {
    colour: wgpu::Color,
}

impl GpuRenderer for Solid {
    type Scene = wgpu::Color;

    fn new(_: &GpuContext) -> Self {
        Self {
            colour: wgpu::Color::BLACK,
        }
    }

    fn resize(&mut self, _: &GpuContext, _: DeviceSize) {}

    fn update(&mut self, scene: wgpu::Color) {
        self.colour = scene;
    }

    fn render(
        &mut self,
        gpu: &GpuContext,
        _: &FrameInput,
        target: &wgpu::TextureView,
    ) -> FrameOutcome {
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(self.colour),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..wgpu::RenderPassDescriptor::default()
        }));
        gpu.queue.submit([encoder.finish()]);
        FrameOutcome::Idle
    }
}

fn gpu() -> Option<GpuContext> {
    match super::device::shared() {
        Ok(gpu) => Some(gpu.context.clone()),
        Err(reason) => {
            eprintln!("skipped: {reason}");
            None
        }
    }
}

/// Mid grey in linear light, which sRGB encodes as 188.
const GREY: wgpu::Color = wgpu::Color {
    r: 0.5,
    g: 0.5,
    b: 0.5,
    a: 1.,
};
const GREY_ENCODED: u8 = 188;

/// An offscreen target of `size`, cleared to `colour` by [`Solid`].
fn solid_target(
    gpu: &GpuContext,
    size: DeviceSize,
    colour: wgpu::Color,
    scale_factor: f32,
) -> Offscreen {
    let target = Offscreen::new(gpu, size);
    let mut solid = Solid { colour };
    let input = FrameInput {
        size,
        scale_factor,
        time: Duration::ZERO,
        delta: Duration::ZERO,
        index: 0,
        reduce_motion: false,
    };
    solid.render(gpu, &input, &target.view);
    target
}

#[test]
fn the_readback_path_reads_the_rendered_pixels() {
    let Some(gpu) = gpu() else {
        assert!(super::device::shared().is_err());
        return;
    };
    let target = solid_target(&gpu, DeviceSize::new(70, 3), GREY, 1.);
    let image = super::readback::Readback::new()
        .read(&gpu, &target)
        .expect("readback");
    let bytes = image.as_bytes(0).expect("one frame");
    assert_eq!(bytes.len(), 70 * 3 * 4);
    assert!(bytes.chunks(4).all(|pixel| {
        pixel[..3]
            .iter()
            .all(|value| value.abs_diff(GREY_ENCODED) <= 1)
            && pixel[3] == 255
    }));
}

#[cfg(target_os = "macos")]
#[test]
// qual:allow(complexity, unsafe) reason: "The check reads the planes of the pixel buffer the GPU wrote, which Core Video exposes only through raw base addresses."
fn the_surface_path_writes_full_range_bt601_planes() {
    use objc2_core_video::{
        CVPixelBufferGetBaseAddressOfPlane, CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags,
        CVPixelBufferUnlockBaseAddress,
    };
    let Some(gpu) = gpu() else {
        assert!(super::device::shared().is_err());
        return;
    };
    let red = wgpu::Color {
        r: 1.,
        g: 0.,
        b: 0.,
        a: 1.,
    };
    let target = solid_target(&gpu, DeviceSize::new(8, 4), red, 2.);
    let mut ring = super::surface::SurfaceRing::new(&gpu).expect("IOSurface ring");
    let published = ring
        .present(&gpu, &target)
        .expect("conversion")
        .expect("a free buffer");
    let buffer = published.buffer();
    // SAFETY: the buffer is locked read-only while its planes are read, and
    // each plane is at least one sample long.
    let (y, cb, cr) = unsafe {
        CVPixelBufferLockBaseAddress(&buffer, CVPixelBufferLockFlags::ReadOnly);
        let luma = CVPixelBufferGetBaseAddressOfPlane(&buffer, 0).cast::<u8>();
        let chroma = CVPixelBufferGetBaseAddressOfPlane(&buffer, 1).cast::<u8>();
        let samples = (*luma, *chroma, *chroma.add(1));
        CVPixelBufferUnlockBaseAddress(&buffer, CVPixelBufferLockFlags::ReadOnly);
        samples
    };
    // Pure red: Y = 0.299, Cb = 0.5 - 0.168736, Cr = 1.0, in 8 bits.
    assert!(y.abs_diff(76) <= 1, "luma {y}");
    assert!(cb.abs_diff(85) <= 1, "blue difference {cb}");
    assert!(cr.abs_diff(255) <= 1, "red difference {cr}");
    assert_eq!(published.slot(), 0);
}
#[cfg(target_os = "macos")]
#[test]
fn the_ring_never_writes_a_buffer_gpui_may_read() {
    let Some(gpu) = gpu() else {
        assert!(super::device::shared().is_err());
        return;
    };
    let size = DeviceSize::new(4, 4);
    let target = super::readback::Offscreen::new(&gpu, size);
    let mut ring = super::surface::SurfaceRing::new(&gpu).expect("IOSurface ring");
    let present = |ring: &mut super::surface::SurfaceRing| {
        ring.present(&gpu, &target)
            .expect("conversion")
            .map(|published| published.slot())
    };
    assert_eq!(present(&mut ring), Some(0));
    ring.painted(0);
    assert_eq!(present(&mut ring), Some(1));
    ring.painted(1);
    assert_eq!(present(&mut ring), Some(2));
    assert_eq!(present(&mut ring), None, "0 and 1 painted, 2 published");
    ring.painted(2);
    assert_eq!(present(&mut ring), Some(0));
}
