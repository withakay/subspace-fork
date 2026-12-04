use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

use super::{
    ALLOW_ID, DIALOG_ID, QUEUE_NAV_ID, START_ID, click, drawn, fake, item_id, mount_configured,
    queued, settle, task,
};
use crate::queue::view::repository_send_id;

#[gpui_kit::test]
fn repository_send_keeps_other_repositories_queued_and_checked(cx: &mut TestAppContext) {
    let fixture = queued(&[
        ("example/one", "Risk A"),
        ("EXAMPLE/ONE", "Risk B"),
        ("example/one", "Unchecked risk"),
        ("example/two", "Risk C"),
    ]);
    let [a, b, unchecked, other] = fixture.ids.as_slice() else {
        panic!("four prompts")
    };
    let (sender, calls) = fake(Ok(task("test-only-repo-task", "example/one")));
    let (space, cx) = mount_configured(cx, fixture.dir.path(), Some(sender));
    click(cx, QUEUE_NAV_ID);
    for id in [a, b, other] {
        click(cx, item_id(id));
    }
    click(cx, repository_send_id("example/one"));
    assert!(drawn(cx, DIALOG_ID));
    assert!(calls.lock().unwrap().is_empty(), "confirmation is required");
    space.read_with(cx, |space, _| {
        let confirm = space.queue.confirm.as_ref().unwrap();
        assert_eq!(
            confirm
                .items
                .iter()
                .map(|item| &item.id)
                .collect::<Vec<_>>(),
            [a, b]
        );
        assert!(confirm.combined.prompt.contains("Risk B"));
        assert!(!confirm.combined.prompt.contains("Risk C"));
        assert!(!confirm.combined.prompt.contains("Unchecked risk"));
        assert!(space.queue.selected.contains(other));
    });
    click(cx, ALLOW_ID);
    cx.update(|window, cx| {
        for repo in ["example/one", "example/two"] {
            assert_eq!(window.find(repository_send_id(repo)).disabled(), Some(true));
        }
        window.click(START_ID, cx);
        window.render_frame(cx);
        assert!(space.read(cx).queue.sending());
        assert_eq!(
            window.find(repository_send_id("example/two")).disabled(),
            Some(true)
        );
    });
    settle(cx);
    let calls = calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0.repo, "example/one");
    assert!(!calls[0].0.create_pull_request);
    assert_eq!(
        super::ids_left(&fixture.queue),
        [unchecked.clone(), other.clone()]
    );
    space.read_with(cx, |space, _| {
        assert_eq!(space.queue.selected.iter().collect::<Vec<_>>(), [other]);
    });
}
