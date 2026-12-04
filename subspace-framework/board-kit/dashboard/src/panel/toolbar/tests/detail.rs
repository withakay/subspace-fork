use std::{cell::Cell, rc::Rc};

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, Role,
    TestAppContext, TestSupportExt as _, Window, div, px, size,
};

use super::{item, settle};
use crate::{
    list::ServiceLink,
    panel::{PanelActions, PanelHeader},
    workspace::Inspector,
};

struct Fixture {
    refreshes: Rc<Cell<usize>>,
    busy: bool,
}

impl Render for Fixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let refreshes = self.refreshes.clone();
        Inspector::new("detail-inspector", "Finding")
            .detail_header(
                PanelHeader {
                    kind: "Finding".into(),
                    id: "ffdd8faa-a720-4101-a20f-63d7ebbb86a3".into(),
                    link: Some(ServiceLink::new(
                        "Open in GitHub",
                        "https://example.com/item",
                    )),
                    ..Default::default()
                },
                PanelActions::new(|_, _| {}, None)
                    .refresh(self.busy, move |_, _| refreshes.set(refreshes.get() + 1)),
            )
            .child(
                div()
                    .id("retained-content")
                    .test_support()
                    .child("Last valid content"),
            )
    }
}

#[gpui_kit::test]
fn an_inspector_uses_the_detail_header_and_busy_refresh_rejects_duplicate_reads(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::init);
    let refreshes = Rc::new(Cell::new(0));
    let (view, cx) = cx.add_window_view(|_, _| Fixture {
        refreshes: refreshes.clone(),
        busy: false,
    });
    cx.simulate_resize(size(px(800.), px(500.)));
    settle(cx);
    cx.update(|window, cx| {
        let heading = window.find("panel-header-title");
        assert_eq!(heading.role(), Some(Role::Heading));
        assert_eq!(heading.label(), Some("Finding"));
        assert!(window.try_find("panel-header-id").is_none());
        assert_eq!(window.find("panel-link").label(), Some("Open in GitHub"));
        window.click("panel-refresh", cx);
    });
    assert_eq!(refreshes.get(), 1);
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.busy = true;
            cx.notify();
        })
    });
    settle(cx);
    cx.update(|window, cx| {
        window.click("panel-refresh", cx);
        assert!(window.find("retained-content").visible());
    });
    assert_eq!(
        refreshes.get(),
        1,
        "busy refresh cannot issue a duplicate read"
    );
    cx.update(|_, cx| crate::icon_button::IconButtonSize::ExtraLarge.apply(cx));
    cx.simulate_resize(size(px(260.), px(500.)));
    settle(cx);
    cx.update(|window, cx| {
        window.click("overflow-toolbar-button", cx);
        let refresh = item(window, "Refresh");
        window.within("popup-menu").click(refresh, cx);
    });
    assert_eq!(refreshes.get(), 1, "overflow preserves busy state");
}

#[test]
fn subtitles_suppress_opaque_keys_but_keep_friendly_labels() {
    for key in [
        "ffdd8faa-a720-4101-a20f-63d7ebbb86a3",
        "0123456789abcdef0123456789abcdef",
        "abcdefabcdefabcdef",
    ] {
        let header = PanelHeader {
            id: key.into(),
            ..Default::default()
        };
        assert_eq!(header.subtitle(), None);
        assert_eq!(header.id.as_ref(), key, "copy keeps the original ID");
    }
    for key in [
        "api #421",
        "1234",
        "example-tools",
        "deadbeef",
        "dead-beef-dead-beef",
    ] {
        let header = PanelHeader {
            id: key.into(),
            ..Default::default()
        };
        assert_eq!(header.subtitle().as_deref(), Some(key));
    }
    let header = PanelHeader {
        id: "ffdd8faa-a720-4101-a20f-63d7ebbb86a3".into(),
        label: Some("rule-42".into()),
        ..Default::default()
    };
    assert_eq!(header.subtitle().as_deref(), Some("rule-42"));
}
