//! Explicit headless publications for consumer tests. No render thread or
//! automatic acceptance: every publication uses the normal worker event path.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use gpui_kit::{Context, RenderImage};

use super::worker::{Command, FrameDone, Link, Presented, WorkerEvent};
use super::{FrameId, FrameInput, GpuView, PresentedFrame};

/// A test's command recorder and explicit publication sender.
pub struct GpuViewProbe {
    commands: Rc<RefCell<Vec<Command>>>,
    events: UnboundedSender<WorkerEvent>,
}

/// Explicit test capability, following dashboard consumer fixture extensions.
pub trait GpuViewTestSupport: Sized + 'static {
    /// Attaches once to an existing, threadless GPUI test view. Returns `None`
    /// outside a test context or if a renderer/probe is already attached.
    fn attach_test_probe(&mut self, cx: &mut Context<Self>) -> Option<GpuViewProbe>;
}

impl GpuViewTestSupport for GpuView {
    fn attach_test_probe(&mut self, cx: &mut Context<Self>) -> Option<GpuViewProbe> {
        let (inbox, probe) = connection(&self.link, cx.is_test())?;
        self.link = Link::Probe(probe.commands.clone());
        self._events = Self::listen(inbox, cx);
        Some(probe)
    }
}

/// The publication controls of a headless render peer.
pub trait GpuViewProbeControl {
    /// The actual IDs emitted by scene submissions, in submission order.
    fn submitted_ids(&self) -> Vec<FrameId>;
    /// An input using the newest real viewport request and a chosen counter.
    fn requested_input(&self, index: u64) -> Option<FrameInput>;
    /// Sends a publication through the normal acceptance/order handler.
    /// Run the test scheduler afterwards; transport success is not acceptance.
    fn publish(&self, id: FrameId, input: FrameInput) -> bool;
    /// Sends a failure through the normal invalidation handler.
    fn fail(&self, reason: impl Into<String>) -> bool;
}

impl GpuViewProbeControl for GpuViewProbe {
    fn submitted_ids(&self) -> Vec<FrameId> {
        self.commands
            .borrow()
            .iter()
            .filter_map(|command| match command {
                Command::Scene(scene) => Some(scene.id.clone()),
                _ => None,
            })
            .collect()
    }

    fn requested_input(&self, index: u64) -> Option<FrameInput> {
        self.commands
            .borrow()
            .iter()
            .rev()
            .find_map(|command| match command {
                Command::Render(request) => Some(FrameInput {
                    size: request.size,
                    scale_factor: request.scale_factor,
                    time: Duration::ZERO,
                    delta: Duration::ZERO,
                    index,
                    reduce_motion: request.reduce_motion,
                }),
                _ => None,
            })
    }

    fn publish(&self, id: FrameId, input: FrameInput) -> bool {
        let image = image::RgbaImage::new(1, 1);
        let image = Arc::new(RenderImage::new(vec![image::Frame::new(image)]));
        self.events
            .unbounded_send(WorkerEvent::Frame(publication(
                Some(id),
                input,
                image,
                false,
            )))
            .is_ok()
    }

    fn fail(&self, reason: impl Into<String>) -> bool {
        self.events
            .unbounded_send(WorkerEvent::Failed(reason.into()))
            .is_ok()
    }
}

fn connection(
    link: &Link,
    is_test: bool,
) -> Option<(UnboundedReceiver<WorkerEvent>, GpuViewProbe)> {
    if !is_test || !matches!(link, Link::Off) {
        return None;
    }
    let commands = Rc::new(RefCell::new(Vec::new()));
    let (events, inbox) = unbounded();
    Some((inbox, GpuViewProbe { commands, events }))
}

pub(super) fn publication(
    id: Option<FrameId>,
    input: FrameInput,
    image: Arc<RenderImage>,
    animating: bool,
) -> FrameDone {
    FrameDone {
        presented: Presented::Image(image),
        animating,
        elapsed: Duration::ZERO,
        frame: PresentedFrame::new(input, id),
    }
}

#[cfg(test)]
mod tests {
    use super::connection;
    use crate::gpu_view::worker::Link;

    #[test]
    fn probe_connections_require_a_test_context_and_no_render_thread() {
        assert!(connection(&Link::Off, false).is_none());
        let (sender, _receiver) = std::sync::mpsc::channel();
        assert!(connection(&Link::Thread(sender), true).is_none());
        assert!(connection(&Link::Off, true).is_some());
    }
}
