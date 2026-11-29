//! The `queue` action: the prompts queued for one cloud task, without
//! their text.

use serde_json::{Value, json};
use subspace_framework::agent_tools::envelope;
use subspace_framework::core::copilot_task_queue::TaskQueue;

/// The queued prompts, without their text: the repository, where each came
/// from, its title, when it was queued, its length and the first line.
pub(super) fn queue_payload(queue: Option<&TaskQueue>) -> Result<Value, String> {
    let items = queue
        .ok_or("The queue is unavailable: Subspace has no state directory.")?
        .items()
        .map_err(|error| format!("Cannot read the queue: {error}"))?;
    let items: Vec<Value> = items
        .iter()
        .map(|item| {
            json!({
                "id": item.id,
                "repo": item.repo,
                "source": item.source,
                "subject": item.subject,
                "title": item.title,
                "queuedAt": item.queued_at,
                "promptChars": item.prompt.encode_utf16().count(),
                "preview": crate::queue::preview(&item.prompt),
            })
        })
        .collect();
    Ok(envelope::untrusted(
        "copilot-task-queue",
        json!({"items": items, "count": items.len()}),
    ))
}
