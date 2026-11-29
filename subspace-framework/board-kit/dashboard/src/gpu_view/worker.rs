//! The render thread of one `GpuView`: it owns the renderer and the targets,
//! renders the frames the view asks for and sends them back.

use std::any::Any;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use gpui_kit::RenderImage;

use super::readback::{Offscreen, Readback};
use super::{DeviceSize, FrameInput, FrameOutcome, GpuContext, GpuRenderer, GpuStatus};

/// What the view sends its render thread.
pub(crate) enum Command {
    Scene(Box<dyn Any + Send>),
    Render(FrameRequest),
    /// GPUI painted this surface buffer.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Painted(usize),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FrameRequest {
    pub(crate) size: DeviceSize,
    pub(crate) scale_factor: f32,
    pub(crate) reduce_motion: bool,
}

/// What the render thread sends back.
pub(crate) enum WorkerEvent {
    Started(GpuStatus),
    Frame(FrameDone),
    Failed(String),
}

pub(crate) struct FrameDone {
    pub(crate) presented: Presented,
    pub(crate) animating: bool,
    pub(crate) elapsed: Duration,
}

/// A finished frame.
pub(crate) enum Presented {
    #[cfg(target_os = "macos")]
    Surface(super::surface::Published),
    Image(Arc<RenderImage>),
}

/// The view's end of the channel to its render thread.
pub(crate) enum Link {
    Thread(Sender<Command>),
    /// No render thread: GPUI's deterministic test scheduler runs the app,
    /// and a thread of its own would wake it from outside.
    Off,
    /// Tests: the commands, kept.
    #[cfg(test)]
    Probe(std::rc::Rc<std::cell::RefCell<Vec<Command>>>),
}

impl Link {
    pub(crate) fn send(&self, command: Command) {
        match self {
            // A stopped thread has already reported why.
            Self::Thread(sender) => _ = sender.send(command),
            Self::Off => {}
            #[cfg(test)]
            Self::Probe(commands) => commands.borrow_mut().push(command),
        }
    }
}

/// A renderer behind a trait object: scenes arrive as `Any`.
trait AnyRenderer: Send {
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

type Factory = Box<dyn FnOnce(&GpuContext) -> Box<dyn AnyRenderer> + Send>;

/// Starts the render thread of a view that renders with `R`. With `off`, as
/// under GPUI's test scheduler, it starts nothing: the link drops every
/// command and no event comes back.
pub(crate) fn spawn<R: GpuRenderer>(off: bool) -> (Link, UnboundedReceiver<WorkerEvent>) {
    if off {
        return (Link::Off, unbounded().1);
    }
    let (commands, inbox) = std::sync::mpsc::channel();
    let (events, outbox) = unbounded();
    let factory: Factory = Box::new(|gpu| Box::new(R::new(gpu)));
    let started = std::thread::Builder::new().name("gpu-view".into()).spawn({
        let events = events.clone();
        move || run(factory, &inbox, &events)
    });
    if let Err(error) = started {
        _ = events.unbounded_send(WorkerEvent::Failed(format!(
            "The render thread did not start: {error}"
        )));
    }
    (Link::Thread(commands), outbox)
}

fn run(factory: Factory, inbox: &Receiver<Command>, events: &UnboundedSender<WorkerEvent>) {
    let gpu = match super::device::shared() {
        Ok(gpu) => gpu,
        Err(reason) => {
            _ = events.unbounded_send(WorkerEvent::Failed(reason));
            return;
        }
    };
    let renderer = factory(&gpu.context);
    let mut worker = Worker::new(gpu.context.clone(), renderer);
    _ = events.unbounded_send(WorkerEvent::Started(GpuStatus::Ready {
        adapter: gpu.adapter.clone().into(),
        zero_copy: worker.zero_copy(),
    }));
    while let Some(batch) = next_batch(inbox) {
        if let Some(event) = worker.apply(batch)
            && events.unbounded_send(event).is_err()
        {
            return;
        }
    }
}

/// Every command waiting, after blocking for the first; `None` once the
/// view is gone.
fn next_batch(inbox: &Receiver<Command>) -> Option<Vec<Command>> {
    let mut batch = vec![inbox.recv().ok()?];
    loop {
        match inbox.try_recv() {
            Ok(command) => batch.push(command),
            Err(TryRecvError::Empty) => return Some(batch),
            Err(TryRecvError::Disconnected) => return None,
        }
    }
}

/// Where a frame goes after the renderer drew it.
enum Output {
    #[cfg(target_os = "macos")]
    Surfaces(super::surface::SurfaceRing),
    Readback(Readback),
}

struct Worker {
    gpu: GpuContext,
    renderer: Box<dyn AnyRenderer>,
    output: Output,
    offscreen: Option<Offscreen>,
    /// A request waiting for a free surface buffer.
    pending: Option<FrameRequest>,
    started: Instant,
    last_frame: Option<Instant>,
    frames: u64,
}

impl Worker {
    fn new(gpu: GpuContext, renderer: Box<dyn AnyRenderer>) -> Self {
        let output = output(&gpu);
        Self {
            gpu,
            renderer,
            output,
            offscreen: None,
            pending: None,
            started: Instant::now(),
            last_frame: None,
            frames: 0,
        }
    }

    fn zero_copy(&self) -> bool {
        !matches!(self.output, Output::Readback(_))
    }

    /// Applies a batch of commands; renders the newest request, if any.
    fn apply(&mut self, batch: Vec<Command>) -> Option<WorkerEvent> {
        for command in batch {
            match command {
                Command::Scene(scene) => {
                    if !self.renderer.update(scene) {
                        subspace_core::log::Logger::new(super::LOG_TARGET)
                            .warn("a scene of the wrong type was dropped");
                    }
                }
                Command::Render(request) => self.pending = Some(request),
                Command::Painted(slot) => self.painted(slot),
            }
        }
        let request = self.pending.take()?;
        match self.render(request) {
            Ok(Some(done)) => Some(WorkerEvent::Frame(done)),
            Ok(None) => {
                self.pending = Some(request);
                None
            }
            Err(reason) => Some(WorkerEvent::Failed(reason)),
        }
    }

    #[cfg(target_os = "macos")]
    fn painted(&mut self, slot: usize) {
        if let Output::Surfaces(ring) = &mut self.output {
            ring.painted(slot);
        }
    }

    #[cfg(not(target_os = "macos"))]
    fn painted(&mut self, _slot: usize) {}

    /// One frame, or `None` while every surface buffer is busy.
    fn render(&mut self, request: FrameRequest) -> Result<Option<FrameDone>, String> {
        let began = Instant::now();
        let size = target_size(request.size, self.zero_copy());
        if self
            .offscreen
            .as_ref()
            .is_none_or(|target| target.size != size)
        {
            self.offscreen = Some(Offscreen::new(&self.gpu, size));
            self.renderer.resize(&self.gpu, size);
        }
        let Some(target) = self.offscreen.as_ref() else {
            return Ok(None);
        };
        let input = self.input(request, size, began);
        let outcome = self.renderer.render(&self.gpu, &input, &target.view);
        let Some(presented) = present(&mut self.output, &self.gpu, target)? else {
            return Ok(None);
        };
        self.frames += 1;
        self.last_frame = Some(began);
        Ok(Some(FrameDone {
            presented,
            animating: outcome == FrameOutcome::Animating,
            elapsed: began.elapsed(),
        }))
    }

    fn input(&self, request: FrameRequest, size: DeviceSize, now: Instant) -> FrameInput {
        FrameInput {
            size,
            scale_factor: request.scale_factor,
            time: now - self.started,
            delta: self.last_frame.map(|last| now - last).unwrap_or_default(),
            index: self.frames,
            reduce_motion: request.reduce_motion,
        }
    }
}

/// The size a target has: even on the surface path, as `420f` halves both
/// sides for its chroma plane.
pub(crate) fn target_size(size: DeviceSize, even: bool) -> DeviceSize {
    let side = |value: u32| {
        let value = value.max(1);
        if even {
            value.next_multiple_of(2)
        } else {
            value
        }
    };
    DeviceSize::new(side(size.width), side(size.height))
}

#[cfg(target_os = "macos")]
fn output(gpu: &GpuContext) -> Output {
    match super::surface::SurfaceRing::new(gpu) {
        Ok(ring) => Output::Surfaces(ring),
        Err(reason) => {
            subspace_core::log::Logger::new(super::LOG_TARGET)
                .warn(format!("reading frames back: {reason}"));
            Output::Readback(Readback::new())
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn output(_gpu: &GpuContext) -> Output {
    Output::Readback(Readback::new())
}

fn present(
    output: &mut Output,
    gpu: &GpuContext,
    target: &Offscreen,
) -> Result<Option<Presented>, String> {
    match output {
        #[cfg(target_os = "macos")]
        Output::Surfaces(ring) => Ok(ring.present(gpu, target)?.map(Presented::Surface)),
        Output::Readback(readback) => Ok(Some(Presented::Image(readback.read(gpu, target)?))),
    }
}

#[cfg(test)]
mod tests {
    use super::target_size;
    use crate::gpu_view::DeviceSize;

    #[test]
    fn surface_targets_have_even_sides_and_none_is_empty() {
        assert_eq!(
            target_size(DeviceSize::new(301, 200), true),
            DeviceSize::new(302, 200)
        );
        assert_eq!(
            target_size(DeviceSize::new(301, 0), false),
            DeviceSize::new(301, 1)
        );
        assert_eq!(
            target_size(DeviceSize::new(0, 0), true),
            DeviceSize::new(2, 2)
        );
    }
}
