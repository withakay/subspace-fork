//! Sending a selection of queued prompts as one cloud task: the
//! confirmation, the one request, and what follows once GitHub confirms it.

use std::sync::Arc;

use gpui_kit::{AppContext as _, Context};
use subspace_framework::client_github::copilot_agents::{StartTask, Task, TaskScope};
use subspace_framework::core::copilot_agent_tasks::{Submission, TaskRef, TaskStore};
use subspace_framework::core::copilot_task_queue::{QueuedPrompt, TaskQueue};
use subspace_framework::dashboard::{DashboardEvent, Toast, services};

use super::Confirm;
use crate::CopilotAgents;
use crate::keys::Picking;
use crate::model::{Kind, cloud_key};

// qual:allow(coupling, oi) reason: "One file per concern of the Copilot Agents Space; this one owns sending queued prompts as one task."
impl CopilotAgents {
    /// Opens the confirmation with the selection's combined prompt.
    pub(crate) fn open_send(&mut self, cx: &mut Context<Self>) {
        let Ok(combined) = self.queue.combined() else {
            return;
        };
        self.queue.confirm = Some(Confirm {
            combined,
            items: self.queue.selection(),
            allow: true,
            sending: false,
            error: None,
        });
        cx.notify();
    }

    /// Closes the confirmation, unless a send is pending.
    pub(crate) fn cancel_send(&mut self, cx: &mut Context<Self>) -> bool {
        if self.queue.sending() {
            return false;
        }
        self.queue.confirm = None;
        cx.notify();
        true
    }

    pub(crate) fn set_send_allow(&mut self, allow: bool, cx: &mut Context<Self>) {
        if let Some(confirm) = self
            .queue
            .confirm
            .as_mut()
            .filter(|confirm| !confirm.sending)
        {
            confirm.allow = allow;
            cx.notify();
        }
    }

    /// Starts the one task. Exactly one request per Start; an ambiguous
    /// failure is shown and never retried.
    pub(crate) fn start_send(&mut self, cx: &mut Context<Self>) {
        let scope = self.send_scope(cx);
        let Some(sender) = self.queue.sender.clone() else {
            if let Some(confirm) = self.queue.confirm.as_mut() {
                confirm.error = Some("Subspace has no GitHub credential sources.".into());
            }
            cx.notify();
            return;
        };
        let Some(confirm) = self
            .queue
            .confirm
            .as_mut()
            .filter(|confirm| !confirm.sending)
        else {
            return;
        };
        confirm.sending = true;
        confirm.error = None;
        let task = StartTask {
            repo: confirm.combined.repo.clone(),
            prompt: confirm.combined.prompt.clone(),
            model: None,
            base_ref: None,
            create_pull_request: confirm.allow,
            subject: None,
        };
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { sender(task, scope, Submission::default()) })
                .await;
            _ = this.update(cx, |this, cx| this.finish_send(result, cx));
        })
        .detach();
        cx.notify();
    }

    /// The configured repositories and the batch's own: the Space that
    /// queued each prompt checked its repository against its own tracked
    /// repositories, and the user confirms it here.
    fn send_scope(&self, cx: &gpui_kit::App) -> TaskScope {
        let mut configured_repos = services(cx)
            .map(|services| services.config.repos.clone())
            .unwrap_or_default();
        if let Some(confirm) = &self.queue.confirm {
            configured_repos.push(confirm.combined.repo.clone());
        }
        TaskScope { configured_repos }
    }

    fn finish_send(&mut self, result: Result<Task, String>, cx: &mut Context<Self>) {
        let Some(confirm) = self.queue.confirm.as_mut() else {
            return;
        };
        let task = match result {
            Ok(task) => task,
            Err(error) => {
                confirm.sending = false;
                confirm.error = Some(format!(
                    "The task was not confirmed: {error}. The prompts stay queued. Check the Cloud tasks list before you send them again."
                ));
                cx.notify();
                return;
            }
        };
        let Some(confirm) = self.queue.confirm.take() else {
            return;
        };
        let sent = confirm.items;
        let ids: Vec<String> = sent.iter().map(|item| item.id.clone()).collect();
        self.queue.selected.retain(|id| !ids.contains(id));
        self.queue.items.retain(|item| !ids.contains(&item.id));
        cx.emit(DashboardEvent::Toast(Toast::info(format!(
            "Copilot task started for {} queued prompt{}",
            sent.len(),
            if sent.len() == 1 { "" } else { "s" }
        ))));
        self.after_send(task, sent, ids, cx);
    }

    /// The new task is in GitHub: forget the sent prompts, link their
    /// subjects to the task, and show it in the list.
    fn after_send(
        &mut self,
        task: Task,
        sent: Vec<QueuedPrompt>,
        ids: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        let queue = self.queue.store.clone();
        let store = self.store.clone();
        let saved = task.clone();
        cx.spawn(async move |this, cx| {
            let warnings = cx
                .background_spawn(async move { forget_and_link(queue, store, saved, &sent, &ids) })
                .await;
            _ = this.update(cx, |this, cx| {
                for warning in warnings {
                    cx.emit(DashboardEvent::Toast(Toast::error(warning)));
                }
                this.load_queue(cx);
            });
        })
        .detach();
        let key = cloud_key(&task.id);
        self.known.insert(task.id.clone(), task.clone());
        self.tasks.retain(|old| old.id != task.id);
        self.tasks.insert(0, task);
        self.queue.showing = false;
        self.pick_filter(Picking::Kind, Kind::Cloud.id(), cx);
        subspace_framework::dashboard::list::update(self, cx, |list| {
            list.select(key.into());
            list.scroll_to_selected();
        });
        self.show_list(cx);
    }
}

/// Removes the sent prompts and records the task under each sent subject.
/// The task exists either way, so each failure is a warning: never start the
/// task again.
fn forget_and_link(
    queue: Option<TaskQueue>,
    store: Option<Arc<TaskStore>>,
    task: Task,
    sent: &[QueuedPrompt],
    ids: &[String],
) -> Vec<String> {
    let entry = TaskRef {
        repo: task.repo,
        task_id: task.id,
        created_at: task.created_at,
        monitor: true,
    };
    let mut warnings = Vec::new();
    if queue
        .as_ref()
        .is_none_or(|queue| queue.remove(ids).is_err())
    {
        warnings.push(format!(
            "Copilot task {} started, but the sent prompts could not leave the queue. Remove them; do not send them again.",
            entry.task_id
        ));
    }
    let mut subjects: Vec<String> = sent
        .iter()
        .filter_map(|item| item.subject.clone())
        .collect();
    subjects.sort();
    subjects.dedup();
    if subjects.is_empty() {
        subjects.push(format!("other:{}", entry.task_id));
    }
    let linked = store.as_ref().is_some_and(|store| {
        subjects
            .iter()
            .all(|subject| store.record(subject, entry.clone()).is_ok())
    });
    if !linked {
        warnings.push(format!(
            "Copilot task {} started, but its link to the queued items could not be saved. Keep its GitHub link; do not start it again.",
            entry.task_id
        ));
    }
    warnings
}
