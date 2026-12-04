use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

use super::{add, click, drawn, item_id, mount, queue_file, settle};
use crate::queue::view::{
    DIALOG_ID, QUEUE_INSPECTOR_ID, QUEUE_NAV_ID, repo_id, repository_send_id,
};

#[gpui_kit::test]
fn repository_headers_offer_keyboard_send_with_the_inspector_closed(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let queue = queue_file(dir.path());
    let a = add(&queue, "example/one", "Risk A", "Fix A.");
    add(&queue, "example/two", "Risk B", "Fix B.");
    let (space, cx) = mount(cx, dir.path(), None);
    click(cx, QUEUE_NAV_ID);
    space.update(cx, |space, cx| space.set_inspector(false, cx));
    settle(cx);
    assert!(!drawn(cx, QUEUE_INSPECTOR_ID));
    cx.update(|window, _| {
        for repo in ["example/one", "example/two"] {
            let button = window.find(repository_send_id(repo));
            assert_eq!(button.disabled(), Some(true));
            assert!(button.label().unwrap().contains(repo));
        }
    });
    click(cx, repository_send_id("example/one"));
    assert!(!drawn(cx, DIALOG_ID));
    click(cx, item_id(&a));
    cx.update(|window, cx| {
        let id = repository_send_id("example/one");
        assert_ne!(window.find(id.clone()).disabled(), Some(true));
        assert_eq!(
            window.find(repository_send_id("example/two")).disabled(),
            Some(true)
        );
        let focus = space.read(cx).focus.clone();
        focus.focus(window, cx);
        let mut reached = false;
        for _ in 0..24 {
            window.press("tab", cx);
            window.render_frame(cx);
            if window.find(id.clone()).focused() == Some(true) {
                reached = true;
                break;
            }
        }
        assert!(reached, "the repository action is a Tab stop");
        window.press("enter", cx);
    });
    settle(cx);
    assert!(drawn(cx, DIALOG_ID));
}

#[gpui_kit::test]
fn oversized_repository_send_explains_the_utf16_limit(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let queue = queue_file(dir.path());
    add(&queue, "example/one", "Risk A", &"🦀".repeat(16_000));
    add(&queue, "example/one", "Risk B", &"🦑".repeat(16_000));
    let (_, cx) = mount(cx, dir.path(), None);
    click(cx, QUEUE_NAV_ID);
    click(cx, repo_id("example/one"));
    cx.update(|window, _| {
        let button = window.find(repository_send_id("example/one"));
        assert_eq!(button.disabled(), Some(true));
        let label = button.label().unwrap();
        assert!(label.contains("60000") && label.contains("Select fewer prompts"));
    });
    click(cx, repository_send_id("example/one"));
    assert!(!drawn(cx, DIALOG_ID));
}
