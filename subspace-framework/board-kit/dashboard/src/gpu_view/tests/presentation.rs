//! Publications use the real view's event, acceptance and observer path.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{AppContext as _, Context, Entity, RenderImage, TestAppContext, VisualTestContext};

use super::{Fixture, Host, VIEW_HEIGHT, VIEW_WIDTH, settle};
use crate::gpu_view::test_support::{
    GpuViewProbe, GpuViewProbeControl as _, GpuViewTestSupport as _, publication,
};
use crate::gpu_view::worker::WorkerEvent;
use crate::gpu_view::{
    DeviceSize, FrameId, FrameInput, FrameOutcome, GpuContext, GpuRenderer, GpuView,
};

pub(super) fn deliver(
    fixture: &Fixture,
    image: Arc<RenderImage>,
    animating: bool,
    cx: &mut VisualTestContext,
) {
    let input = fixture.view.read_with(cx, |view, _| {
        let (size, scale) = view.requested.expect("a render request");
        FrameInput {
            size,
            scale_factor: f32::from_bits(scale),
            index: view
                .presented_frame
                .as_ref()
                .map_or(0, |frame| frame.input().index + 1),
            time: Duration::ZERO,
            delta: Duration::ZERO,
            reduce_motion: false,
        }
    });
    _ = fixture
        .events
        .unbounded_send(WorkerEvent::Frame(publication(
            None, input, image, animating,
        )));
    settle(cx);
}

struct Threadless;

impl GpuRenderer for Threadless {
    type Scene = u32;

    fn new(_: &GpuContext) -> Self {
        unreachable!("the probe never starts a renderer");
    }

    fn resize(&mut self, _: &GpuContext, _: DeviceSize) {}

    fn update(&mut self, _: u32) {}

    fn render(&mut self, _: &GpuContext, _: &FrameInput, _: &wgpu::TextureView) -> FrameOutcome {
        unreachable!("the probe explicitly publishes each frame");
    }
}

fn mount(cx: &mut TestAppContext) -> (Entity<Host>, GpuViewProbe, &mut VisualTestContext) {
    cx.update(gpui_kit::init);
    let probe = Rc::new(RefCell::new(None));
    let attached = probe.clone();
    let (host, cx) = cx.add_window_view(move |window, cx: &mut Context<Host>| {
        let view = cx.new(|cx| GpuView::new::<Threadless>("probe", "Probe scene", window, cx));
        *attached.borrow_mut() = view.update(cx, |view, cx| view.attach_test_probe(cx));
        Host {
            view,
            shown: true,
            width: VIEW_WIDTH,
        }
    });
    settle(cx);
    let probe = probe.borrow_mut().take().expect("explicit headless probe");
    (host, probe, cx)
}

#[gpui_kit::test]
fn accepted_ids_do_not_follow_newer_queued_scenes(cx: &mut TestAppContext) {
    let (host, probe, cx) = mount(cx);
    let view = host.read_with(cx, |host, _| host.view.clone());
    let (first, second) = view.update(cx, |view, cx| {
        let first = view.submit_scene(1_u32, cx);
        let second = view.submit_scene(2_u32, cx);
        assert!(view.presented_frame().is_none());
        (first, second)
    });
    assert_eq!(probe.submitted_ids(), vec![first.clone(), second.clone()]);
    let input = probe.requested_input(7).unwrap();
    assert!(probe.publish(first.clone(), input));
    settle(cx);
    view.read_with(cx, |view, _| {
        assert_eq!(view.presented_frame().unwrap().id(), Some(&first));
        assert_eq!(view.presented_frame().unwrap().input(), &input);
    });
    assert!(probe.publish(second.clone(), probe.requested_input(8).unwrap()));
    settle(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.presented_frame().unwrap().id().cloned()),
        Some(second)
    );
}

#[gpui_kit::test]
fn delayed_duplicate_and_post_failure_publications_are_rejected(cx: &mut TestAppContext) {
    let (host, probe, cx) = mount(cx);
    let view = host.read_with(cx, |host, _| host.view.clone());
    let id = view.update(cx, |view, cx| view.submit_scene(1_u32, cx));
    assert!(probe.publish(id.clone(), probe.requested_input(8).unwrap()));
    settle(cx);
    for index in [7, 8] {
        assert!(probe.publish(FrameId::default(), probe.requested_input(index).unwrap()));
    }
    settle(cx);
    view.read_with(cx, |view, _| {
        assert_eq!(view.presented_frame().unwrap().id(), Some(&id));
        assert_eq!(view.stats().rendered, 1);
    });
    assert!(probe.fail("synthetic test failure"));
    settle(cx);
    assert!(probe.publish(id, probe.requested_input(9).unwrap()));
    settle(cx);
    view.read_with(cx, |view, _| {
        assert!(view.presented_frame().is_none());
        assert!(view.accepted_frame().is_none());
        assert_eq!(view.stats().rendered, 1);
    });
}

#[gpui_kit::test]
fn observers_see_resize_and_scale_invalidation_without_an_idle_loop(cx: &mut TestAppContext) {
    let (host, probe, cx) = mount(cx);
    let view = host.read_with(cx, |host, _| host.view.clone());
    let observed = Rc::new(RefCell::new(Vec::new()));
    let sink = observed.clone();
    let subscription = cx.update(|_, cx| {
        cx.observe(&view, move |view, cx| {
            sink.borrow_mut().push(
                view.read(cx)
                    .presented_frame()
                    .and_then(|frame| frame.id())
                    .cloned(),
            );
        })
    });
    let id = view.update(cx, |view, cx| view.submit_scene(1_u32, cx));
    let old_input = probe.requested_input(0).unwrap();
    assert!(probe.publish(id.clone(), old_input));
    settle(cx);
    assert_eq!(observed.borrow().last(), Some(&Some(id.clone())));
    host.update(cx, |host, cx| {
        host.width = VIEW_WIDTH * 1.5;
        cx.notify();
    });
    settle(cx);
    assert_eq!(observed.borrow().last(), Some(&None));
    let stale = FrameInput {
        index: 1,
        ..old_input
    };
    assert!(probe.publish(id.clone(), stale));
    settle(cx);
    view.read_with(cx, |view, _| {
        assert!(view.presented_frame().is_none());
        assert_eq!(view.accepted_frame().unwrap().id(), Some(&id));
    });
    assert!(probe.publish(id.clone(), probe.requested_input(2).unwrap()));
    settle(cx);
    assert_eq!(observed.borrow().last(), Some(&Some(id.clone())));
    let scale = cx.update(|window, _| window.scale_factor());
    cx.simulate_scale_factor_change(scale * 2.0);
    settle(cx);
    assert_eq!(observed.borrow().last(), Some(&None));
    assert!(probe.publish(id.clone(), probe.requested_input(3).unwrap()));
    settle(cx);
    assert_eq!(observed.borrow().last(), Some(&Some(id)));
    assert_eq!(
        probe.requested_input(3).unwrap().size.height,
        (VIEW_HEIGHT * scale * 2.0).ceil() as u32
    );
    let notifications = observed.borrow().len();
    settle(cx);
    assert_eq!(
        observed.borrow().len(),
        notifications,
        "no idle feedback loop"
    );
    drop(subscription);
}

#[gpui_kit::test]
fn attaching_twice_does_not_replace_the_probe(cx: &mut TestAppContext) {
    let (host, _, cx) = mount(cx);
    assert!(
        host.read_with(cx, |host, _| host.view.clone())
            .update(cx, |view, cx| view.attach_test_probe(cx))
            .is_none()
    );
}

#[gpui_kit::test]
fn an_unidentified_image_is_invalidated_by_a_single_device_pixel_resize(cx: &mut TestAppContext) {
    let (fixture, cx) = super::mount(cx);
    let observed = Rc::new(RefCell::new(Vec::new()));
    let sink = observed.clone();
    let subscription = cx.update(|_, cx| {
        cx.observe(&fixture.view, move |view, cx| {
            sink.borrow_mut()
                .push(view.read(cx).presented_frame().is_some());
        })
    });
    fixture.deliver(super::image(1), false, cx);
    assert_eq!(observed.borrow().last(), Some(&true));
    fixture.view.read_with(cx, |view, _| {
        assert!(view.presented_frame().unwrap().id().is_none());
    });
    let scale = cx.update(|window, _| window.scale_factor());
    fixture.host.update(cx, |host, cx| {
        host.width -= 1.0 / scale;
        cx.notify();
    });
    settle(cx);
    assert_eq!(observed.borrow().last(), Some(&false));
    assert!(
        fixture
            .view
            .read_with(cx, |view, _| view.accepted_frame().is_some())
    );
    drop(subscription);
}
