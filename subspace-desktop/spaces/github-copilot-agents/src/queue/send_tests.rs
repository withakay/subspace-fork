//! Sending queued prompts as one task, with a fake sender: no test can start
//! a real task.

use std::path::Path;

use gpui_kit::{Entity, TestAppContext, VisualTestContext};
use subspace_framework::client_github::copilot_agents::{StartTask, TaskScope};
use subspace_framework::core::copilot_agent_tasks::TaskStore;

use super::tests::{Calls, KIND, click, drawn, fake, ids_left, mount, queued, task};
use super::view::{ALLOW_ID, CANCEL_ID, DIALOG_ID, QUEUE_NAV_ID, SEND_ID, START_ID, item_id};
use crate::CopilotAgents;
use crate::model::cloud_key;

/// Opens the Queue, selects `ids` and opens the confirmation.
fn select_and_open(cx: &mut VisualTestContext, ids: &[String]) {
    click(cx, QUEUE_NAV_ID);
    for id in ids {
        click(cx, item_id(id));
    }
    click(cx, SEND_ID);
}

/// The one task asked for holds the first two prompts, not the third, and
/// opens no pull request.
fn assert_one_task_of_a_and_b(calls: &Calls) {
    let calls = calls.lock().expect("calls").clone();
    assert_eq!(calls.len(), 1, "exactly one task");
    let (sent, scope): &(StartTask, TaskScope) = &calls[0];
    assert_eq!(sent.repo, "example/one");
    assert!(
        sent.prompt
            .starts_with("# Copilot task: 2 queued items in example/one")
    );
    assert!(sent.prompt.contains("Risk A") && sent.prompt.contains("Risk B"));
    assert!(!sent.prompt.contains("Risk C"));
    assert!(!sent.create_pull_request, "the switch was turned off");
    assert!(
        scope
            .configured_repos
            .iter()
            .any(|repo| repo == "example/one")
    );
}

/// The sent prompts' subjects link to the task; the kept one's does not.
fn assert_linked(dir: &Path) {
    let store = TaskStore::new(dir.join("copilot-agent-tasks.json"));
    for subject in ["risk-a", "risk-b"] {
        let refs = store.tasks(&format!("{KIND}:{subject}")).expect("refs");
        assert_eq!(refs.len(), 1, "{subject} links to the task");
        assert_eq!(refs[0].task_id, "test-only-task");
    }
    assert!(
        store
            .tasks(&format!("{KIND}:risk-c"))
            .expect("refs")
            .is_empty()
    );
}

/// The list shows again with the new task selected.
fn assert_task_selected(space: &Entity<CopilotAgents>, cx: &mut VisualTestContext) {
    assert!(!drawn(cx, DIALOG_ID));
    space.read_with(cx, |space, _| {
        assert!(!space.queue.showing, "the new task shows in the list");
        assert_eq!(
            space.list.selected().map(ToString::to_string),
            Some(cloud_key("test-only-task"))
        );
    });
}

#[gpui_kit::test]
fn a_sent_batch_is_one_task_and_leaves_the_queue(cx: &mut TestAppContext) {
    let fixture = queued(&[
        ("example/one", "Risk A"),
        ("example/one", "Risk B"),
        ("example/one", "Risk C"),
    ]);
    let (sender, calls) = fake(Ok(task("test-only-task", "example/one")));
    let (space, cx) = mount(cx, fixture.dir.path(), Some(sender));
    select_and_open(cx, &fixture.ids[..2]);
    assert!(drawn(cx, DIALOG_ID), "the combined prompt shows first");
    assert!(drawn(cx, "github-copilot-agents-queue-prompt"));
    assert!(
        calls.lock().expect("calls").is_empty(),
        "nothing is sent yet"
    );

    click(cx, ALLOW_ID);
    click(cx, START_ID);
    assert_one_task_of_a_and_b(&calls);
    assert_eq!(ids_left(&fixture.queue), fixture.ids[2..]);
    assert_linked(fixture.dir.path());
    assert_task_selected(&space, cx);
}

#[gpui_kit::test]
fn a_failed_send_keeps_the_prompts_and_says_why(cx: &mut TestAppContext) {
    let fixture = queued(&[("example/one", "Risk A")]);
    let (sender, calls) = fake(Err("Test-only refusal".into()));
    let (space, cx) = mount(cx, fixture.dir.path(), Some(sender));
    select_and_open(cx, &fixture.ids);
    click(cx, START_ID);
    assert_eq!(calls.lock().expect("calls").len(), 1, "never retried");
    assert_eq!(fixture.queue.items().expect("items").len(), 1);
    assert!(drawn(cx, DIALOG_ID), "the dialog stays open");
    let error = space.read_with(cx, |space, _| {
        space
            .queue
            .confirm
            .as_ref()
            .and_then(|confirm| confirm.error.clone())
    });
    assert!(error.is_some_and(|error| error.contains("Test-only refusal")));
    click(cx, START_ID);
    assert_eq!(
        calls.lock().expect("calls").len(),
        2,
        "the user may try again"
    );

    click(cx, CANCEL_ID);
    assert!(!drawn(cx, DIALOG_ID));
    space.read_with(cx, |space, _| assert!(space.queue.showing));
}
