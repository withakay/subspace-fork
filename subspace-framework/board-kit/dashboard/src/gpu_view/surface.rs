//! macOS: frames drawn without a copy. Three IOSurface-backed `420f` pixel
//! buffers take turns; the GPU converts each frame into one of them and the
//! view paints it with `Window::paint_surface`.

use std::ptr::NonNull;
use std::time::{Duration, Instant};

use objc2_core_foundation::{CFBoolean, CFDictionary, CFRetained, CFString, CFType};
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferCreate, CVPixelBufferGetIOSurface,
    kCVPixelBufferIOSurfacePropertiesKey, kCVPixelBufferMetalCompatibilityKey,
    kCVPixelFormatType_420YpCbCr8BiPlanarFullRange, kCVReturnSuccess,
};
use objc2_io_surface::IOSurfaceRef;

use super::readback::Offscreen;
use super::schedule::free_slot;
use super::{DeviceSize, GpuContext};

mod convert;
mod metal;
use convert::Convert;
use metal::{Plane, plane_texture};

/// Buffers in the ring: one being written, one on show, one GPUI may still
/// be reading.
const SLOTS: usize = 3;
/// How long the render thread waits for a buffer that an IOSurface user
/// still holds before it writes it anyway.
const IN_USE_WAIT: Duration = Duration::from_millis(16);
const IN_USE_POLL: Duration = Duration::from_millis(1);

/// A pixel buffer handed to the UI thread.
pub(crate) struct Published {
    slot: usize,
    buffer: SharedBuffer,
}

impl Published {
    pub(crate) fn slot(&self) -> usize {
        self.slot
    }

    pub(crate) fn buffer(&self) -> CFRetained<CVPixelBuffer> {
        self.buffer.0.clone()
    }
}

/// A Core Video pixel buffer passed between threads.
struct SharedBuffer(CFRetained<CVPixelBuffer>);

// SAFETY: a CVPixelBuffer is a reference-counted Core Foundation object;
// retaining and releasing it is thread-safe. The render thread writes its
// IOSurface only through Metal, and only while the buffer is neither the
// newest published nor one of the last two painted.
unsafe impl Send for SharedBuffer {}

/// One buffer of the ring and the GPU textures over its two planes.
struct Slot {
    buffer: CFRetained<CVPixelBuffer>,
    surface: CFRetained<IOSurfaceRef>,
    luma: wgpu::TextureView,
    chroma: wgpu::TextureView,
}

/// The ring and the conversion passes.
pub(crate) struct SurfaceRing {
    slots: Vec<Slot>,
    size: DeviceSize,
    published: Option<usize>,
    painted: [Option<usize>; 2],
    convert: Convert,
}

impl SurfaceRing {
    /// The conversion passes, after a test buffer proves IOSurfaces work.
    pub(crate) fn new(gpu: &GpuContext) -> Result<Self, String> {
        let probe = DeviceSize::new(2, 2);
        let slots = make_slots(gpu, probe)?;
        Ok(Self {
            slots,
            size: probe,
            published: None,
            painted: [None, None],
            convert: Convert::new(gpu),
        })
    }

    /// GPUI painted `slot`: it may read it, and the one painted before.
    pub(crate) fn painted(&mut self, slot: usize) {
        if self.painted[0] != Some(slot) {
            self.painted = [Some(slot), self.painted[0]];
        }
    }

    /// Converts `target` into a free buffer and waits for the GPU; `None`
    /// while every buffer is busy.
    pub(crate) fn present(
        &mut self,
        gpu: &GpuContext,
        target: &Offscreen,
    ) -> Result<Option<Published>, String> {
        if self.size != target.size {
            // GPUI keeps its own references to the old buffers.
            self.slots = make_slots(gpu, target.size)?;
            self.size = target.size;
            self.published = None;
            self.painted = [None, None];
        }
        let Some(index) = free_slot(SLOTS, self.published, self.painted) else {
            return Ok(None);
        };
        let slot = &self.slots[index];
        wait_until_unused(&slot.surface);
        self.convert.run(gpu, target, slot)?;
        self.published = Some(index);
        Ok(Some(Published {
            slot: index,
            buffer: SharedBuffer(slot.buffer.clone()),
        }))
    }
}

fn wait_until_unused(surface: &IOSurfaceRef) {
    let began = Instant::now();
    while surface.is_in_use() && began.elapsed() < IN_USE_WAIT {
        std::thread::sleep(IN_USE_POLL);
    }
}

fn make_slots(gpu: &GpuContext, size: DeviceSize) -> Result<Vec<Slot>, String> {
    (0..SLOTS).map(|_| make_slot(gpu, size)).collect()
}

fn make_slot(gpu: &GpuContext, size: DeviceSize) -> Result<Slot, String> {
    let buffer = pixel_buffer(size)?;
    let surface = CVPixelBufferGetIOSurface(Some(&buffer))
        .ok_or_else(|| "The pixel buffer has no IOSurface".to_owned())?;
    let half = DeviceSize::new(size.width / 2, size.height / 2);
    let luma = plane_texture(gpu, &surface, 0, size, Plane::Luma)?;
    let chroma = plane_texture(gpu, &surface, 1, half, Plane::Chroma)?;
    Ok(Slot {
        buffer,
        surface,
        luma: luma.create_view(&wgpu::TextureViewDescriptor::default()),
        chroma: chroma.create_view(&wgpu::TextureViewDescriptor::default()),
    })
}

/// An IOSurface-backed, Metal-compatible `420f` pixel buffer.
fn pixel_buffer(size: DeviceSize) -> Result<CFRetained<CVPixelBuffer>, String> {
    let surface_properties = CFDictionary::<CFString, CFType>::from_slices(&[], &[]);
    // SAFETY: the keys are Core Video's own constant strings.
    let keys: [&CFString; 2] = unsafe {
        [
            kCVPixelBufferIOSurfacePropertiesKey,
            kCVPixelBufferMetalCompatibilityKey,
        ]
    };
    let values: [&CFType; 2] = [surface_properties.as_ref(), CFBoolean::new(true).as_ref()];
    let attributes = CFDictionary::<CFString, CFType>::from_slices(&keys, &values);
    let mut out: *mut CVPixelBuffer = std::ptr::null_mut();
    // SAFETY: the attributes dictionary maps CFString keys to CF values as
    // Core Video expects, and `out` is a valid place for the result.
    let status = unsafe {
        CVPixelBufferCreate(
            None,
            size.width as usize,
            size.height as usize,
            kCVPixelFormatType_420YpCbCr8BiPlanarFullRange,
            Some(attributes.as_opaque()),
            NonNull::from(&mut out),
        )
    };
    let out = NonNull::new(out).filter(|_| status == kCVReturnSuccess);
    // SAFETY: a successful create returns a +1 retained buffer.
    out.map(|buffer| unsafe { CFRetained::from_raw(buffer) })
        .ok_or_else(|| format!("The pixel buffer was not made (Core Video status {status})"))
}
