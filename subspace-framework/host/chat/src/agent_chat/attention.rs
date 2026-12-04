//! Pure selection and deduplication of chat events that need user attention.

use subspace_agent::{ChatEvent, ChatId, FailureCategory, TurnFailure};

use super::Pending;
use super::tab_run::ShownFailure;
use super::tabs::Tab;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatAttentionKind {
    TurnCompleted,
    WaitingForInput,
}

pub enum ChatPanelEvent {
    Close,
    Attention {
        kind: ChatAttentionKind,
        chat: ChatId,
    },
}

pub(super) struct TabUpdate {
    pub(super) transcript: Option<ChatEvent>,
    pub(super) attention: Option<ChatAttentionKind>,
}

/// What one chat's event changes in its own tab.
pub(super) fn apply_chat_event(tab: &mut Tab, event: ChatEvent) -> TabUpdate {
    match event {
        request @ (ChatEvent::Approval { .. } | ChatEvent::Question { .. }) => {
            apply_request_event(tab, request)
        }
        selected @ (ChatEvent::Usage(_)
        | ChatEvent::Mode(_)
        | ChatEvent::SelectedModel { .. }
        | ChatEvent::ModelConfirmed { .. }
        | ChatEvent::SelectedAgent(_)
        | ChatEvent::SelectedMode(_)) => apply_selection(tab, selected),
        canvas @ (ChatEvent::CanvasOpened(_)
        | ChatEvent::CanvasRemembered(_)
        | ChatEvent::CanvasRestored(_)
        | ChatEvent::CanvasUserMessage(_)
        | ChatEvent::CanvasHistory { .. }
        | ChatEvent::CanvasClosed(_)) => apply_canvas(tab, canvas),
        event => apply_tab_event(tab, event),
    }
}

fn apply_tab_event(tab: &mut Tab, event: ChatEvent) -> TabUpdate {
    let mut update = empty_update();
    match event {
        ChatEvent::Ready { session_id } => {
            tab.ready();
            tab.session = Some(session_id);
        }
        ChatEvent::History(entries) => tab.entries = entries,
        entry @ ChatEvent::Entry(_) => {
            recovered(tab);
            if let ChatEvent::Entry(row) = &entry {
                tab.canvas_row_turns
                    .entry(row.id.clone())
                    .or_insert(tab.canvas_turn);
            }
            update.transcript = Some(entry);
        }
        delta @ ChatEvent::Delta { .. } => {
            recovered(tab);
            tab.resume();
            update.transcript = Some(delta);
        }
        ChatEvent::TurnDone => {
            update.attention = tab.end().then_some(ChatAttentionKind::TurnCompleted);
        }
        ChatEvent::AttachmentsAccepted(ids) => {
            tab.images.retain(|image| !ids.contains(&image.id));
        }
        // A notice: a turn the runtime is still running goes on.
        ChatEvent::Error(error) => tab.set_error(error),
        ChatEvent::Failure(failure) => apply_failure(tab, *failure),
        ChatEvent::Title(title) => tab.title = title.into(),
        _ => {}
    }
    update
}

/// A failure is shown until the next turn. The runtime ends a turn that
/// failed with its own `TurnDone`, and a failed steering message leaves the
/// turn running. A stopped or silent runtime disconnects the chat at once:
/// it cannot take this chat's messages until a new one has it ready.
fn apply_failure(tab: &mut Tab, failure: TurnFailure) {
    let details = super::failure_view::tab_error_details(&failure, tab);
    tab.errors.accept_failure(details);
    let reconnect = failure.category.needs_reconnect();
    tab.failure = Some(ShownFailure::new(failure));
    if reconnect {
        tab.disconnect();
    }
}

/// A stopped runtime finishes no turn: every tab disconnects, so the status
/// line ends, open requests go and Reconnect is enabled. No tab is ready
/// until a new runtime opens it. Returns whether a turn ended.
pub(super) fn end_turns(tabs: &mut [Tab], stopped: bool) -> bool {
    let mut ended = false;
    if stopped {
        for tab in tabs {
            ended |= tab.disconnect();
        }
    }
    ended
}

/// Output after a "not responding" failure means the runtime recovered and
/// re-armed the turn: the failure no longer holds, the chat is usable and
/// the turn runs again until its own end.
fn recovered(tab: &mut Tab) {
    let silent = tab
        .failure
        .as_ref()
        .is_some_and(|shown| shown.failure.category == FailureCategory::NotResponding);
    if silent {
        tab.failure = None;
        tab.ready();
        tab.resume();
    }
}

fn apply_canvas(tab: &mut Tab, event: ChatEvent) -> TabUpdate {
    match event {
        ChatEvent::CanvasOpened(mut canvas) => {
            std::sync::Arc::make_mut(&mut canvas).turn = tab.canvas_turn;
            remember_canvas(tab, canvas.clone());
            if let Err(error) = tab.canvases.open(canvas) {
                tab.set_error(error);
            }
        }
        ChatEvent::CanvasRemembered(canvas) => remember_canvas(tab, canvas),
        ChatEvent::CanvasRestored(canvas) => {
            restore_canvas(tab, canvas);
            tab.canvases.hidden = tab.canvas_restore_hidden;
            tab.canvases.gallery = tab.canvas_restore_gallery && !tab.canvases.items.is_empty();
        }
        ChatEvent::CanvasClosed(id) => {
            while tab.canvases.items.iter().any(|item| item.id == id) {
                tab.canvases.close(&id);
            }
        }
        ChatEvent::CanvasUserMessage(id) => {
            if !tab.canvas_row_turns.contains_key(&id) {
                tab.canvas_row_turns.insert(id, tab.canvas_turn);
                subspace_agent::canvas::advance_turn(&mut tab.canvas_turn, "user.message");
            }
        }
        ChatEvent::CanvasHistory { turn, rows } => {
            tab.canvas_restore_hidden = tab.canvases.hidden;
            tab.canvas_restore_gallery = tab.canvases.gallery;
            tab.canvas_history.clear();
            tab.canvas_order.clear();
            tab.canvases.items.clear();
            tab.canvases.selected = 0;
            tab.canvases.gallery = false;
            tab.canvas_turn = turn;
            tab.canvas_row_turns = rows;
        }
        _ => {}
    }
    empty_update()
}

fn restore_canvas(tab: &mut Tab, mut canvas: std::sync::Arc<subspace_agent::canvas::Canvas>) {
    let mut versions: Vec<_> = tab
        .canvas_history
        .iter()
        .filter(|((id, _), _)| *id == canvas.id)
        .map(|(_, canvas)| canvas.clone())
        .collect();
    versions.sort_by_key(|version| version.turn);
    if versions.is_empty() {
        let row_turn = tab.entries.iter().rev().find_map(|row| {
            let subspace_agent::Entry::Tool(call) = &row.entry else {
                return None;
            };
            (call.detail.strip_prefix("canvasInstanceId=") == Some(canvas.id.as_str()))
                .then(|| tab.canvas_row_turns.get(&row.id).copied())
                .flatten()
        });
        std::sync::Arc::make_mut(&mut canvas).turn = row_turn.unwrap_or(tab.canvas_turn);
        remember_canvas(tab, canvas.clone());
        versions.push(canvas);
    }
    for version in versions {
        if let Err(error) = tab.canvases.open(version) {
            tab.set_error(error);
            break;
        }
    }
    sort_restored_canvases(tab);
}

fn sort_restored_canvases(tab: &mut Tab) {
    let selected = tab.canvases.current().cloned();
    tab.canvases.items.sort_by_key(|canvas| {
        tab.canvas_order
            .iter()
            .position(|(id, turn)| id == &canvas.id && *turn == canvas.turn)
            .unwrap_or(usize::MAX)
    });
    if let Some(selected) = selected
        && let Some(index) = tab
            .canvases
            .items
            .iter()
            .position(|canvas| canvas.id == selected.id && canvas.turn == selected.turn)
    {
        tab.canvases.selected = index;
    }
}

fn remember_canvas(tab: &mut Tab, canvas: std::sync::Arc<subspace_agent::canvas::Canvas>) {
    let key = (canvas.id.clone(), canvas.turn);
    if tab.canvas_history.len() >= subspace_agent::canvas::MAX_CANVAS_HISTORY
        && !tab.canvas_history.contains_key(&key)
    {
        let evicted = tab
            .canvas_history
            .keys()
            .find(|(id, turn)| {
                !tab.canvases
                    .items
                    .iter()
                    .any(|open| &open.id == id && &open.turn == turn)
            })
            .cloned();
        if let Some(id) = evicted {
            tab.canvas_history.remove(&id);
            tab.canvas_order.retain(|key| key != &id);
        }
    }
    if !tab.canvas_history.contains_key(&key) {
        tab.canvas_order.push(key.clone());
    }
    tab.canvas_history.insert(key, canvas);
}

fn apply_request_event(tab: &mut Tab, event: ChatEvent) -> TabUpdate {
    match event {
        ChatEvent::Approval {
            request_id,
            summary,
        } => add_request(
            tab,
            request_id.clone(),
            Pending::Approval {
                id: request_id,
                summary,
            },
        ),
        ChatEvent::Question {
            request_id,
            question,
            choices,
        } => add_request(
            tab,
            request_id.clone(),
            Pending::Question {
                id: request_id,
                text: question,
                choices,
            },
        ),
        _ => empty_update(),
    }
}

fn add_request(tab: &mut Tab, request_id: String, pending: Pending) -> TabUpdate {
    if !tab.notified_requests.insert(request_id) {
        return empty_update();
    }
    tab.pending.push(pending);
    TabUpdate {
        transcript: None,
        attention: tab
            .running()
            .is_some_and(|turn| turn.notify)
            .then_some(ChatAttentionKind::WaitingForInput),
    }
}

/// What the runtime confirmed for one chat's own settings.
fn apply_selection(tab: &mut Tab, event: ChatEvent) -> TabUpdate {
    match event {
        ChatEvent::Usage(usage) => tab.usage = usage,
        ChatEvent::Mode(yolo) => {
            tab.yolo = yolo;
            tab.confirm_yolo = false;
        }
        ChatEvent::SelectedModel { model, effort } => {
            tab.model = Some(model);
            tab.effort = effort;
        }
        ChatEvent::ModelConfirmed { model } => tab.model = Some(model),
        ChatEvent::SelectedAgent(agent) => tab.agent = Some(agent),
        ChatEvent::SelectedMode(mode) => tab.mode = mode,
        _ => {}
    }
    empty_update()
}

fn empty_update() -> TabUpdate {
    TabUpdate {
        transcript: None,
        attention: None,
    }
}

#[cfg(test)]
mod attachment_tests {
    use super::apply_chat_event;
    use crate::agent_chat::tabs::Tab;
    use subspace_agent::{ChatEvent, ImageAttachment};

    fn image(id: u64) -> ImageAttachment {
        ImageAttachment {
            id,
            data: vec![id as u8].into(),
            mime_type: "image/png".into(),
            display_name: format!("{id}.png"),
        }
    }

    #[test]
    fn failed_send_keeps_drafts_and_acceptance_removes_only_sent_ids() {
        let mut tab = Tab::new(1);
        tab.images = vec![image(10), image(20)];
        apply_chat_event(&mut tab, ChatEvent::Error("send failed".into()));
        assert_eq!(
            tab.images.iter().map(|image| image.id).collect::<Vec<_>>(),
            vec![10, 20],
            "runtime rejection must retain every draft"
        );
        apply_chat_event(&mut tab, ChatEvent::AttachmentsAccepted(vec![10]));
        assert_eq!(
            tab.images.iter().map(|image| image.id).collect::<Vec<_>>(),
            vec![20],
            "an accepted send must not remove a newer or unrelated draft"
        );
    }
}

#[cfg(test)]
mod canvas_version_tests {
    use super::apply_chat_event;
    use crate::agent_chat::tabs::Tab;
    use std::sync::Arc;
    use subspace_agent::ChatEvent;
    use subspace_agent::canvas::{Canvas, CanvasContent, CanvasKind};

    fn chart(source: &str) -> Arc<Canvas> {
        Arc::new(Canvas {
            id: "shared-instance".into(),
            turn: 0,
            kind: CanvasKind::Chart,
            title: "Risks".into(),
            caption: String::new(),
            opened_at: String::new(),
            source: source.into(),
            content: CanvasContent::Error(source.into()),
        })
    }

    #[test]
    fn earlier_turn_canvas_is_not_replaced_by_same_instance_revision() {
        let mut tab = Tab::new(1);
        tab.ready();
        tab.begin();
        for _ in 0..3 {
            apply_chat_event(&mut tab, ChatEvent::CanvasOpened(chart("open")));
        }
        apply_chat_event(&mut tab, ChatEvent::TurnDone);
        apply_chat_event(&mut tab, ChatEvent::CanvasUserMessage("second".into()));
        tab.begin();
        apply_chat_event(&mut tab, ChatEvent::CanvasOpened(chart("historical")));
        assert_eq!(tab.canvases.position(), "2 of 2");
        assert_eq!(tab.canvases.items[0].source, "open");
        assert_eq!(tab.canvases.items[1].source, "historical");
    }

    #[test]
    fn restored_versions_open_in_turn_order() {
        let mut tab = Tab::new(1);
        let first = chart("first");
        let mut second = (*chart("second")).clone();
        second.turn = 1;
        apply_chat_event(&mut tab, ChatEvent::CanvasRemembered(first.clone()));
        apply_chat_event(&mut tab, ChatEvent::CanvasRemembered(Arc::new(second)));
        apply_chat_event(&mut tab, ChatEvent::CanvasRestored(first));
        assert_eq!(tab.canvases.position(), "2 of 2");
        assert_eq!(tab.canvases.items[0].source, "first");
        assert_eq!(tab.canvases.items[1].source, "second");
        assert_eq!(tab.canvas_history.len(), 2);
    }

    #[test]
    fn an_old_single_snapshot_still_restores() {
        let mut tab = Tab::new(1);
        let canvas = chart("old format");
        apply_chat_event(&mut tab, ChatEvent::CanvasRemembered(canvas.clone()));
        apply_chat_event(&mut tab, ChatEvent::CanvasRestored(canvas));
        assert_eq!(tab.canvases.position(), "1 of 1");
        assert_eq!(tab.canvases.current().unwrap().source, "old format");
    }

    #[test]
    fn provider_close_removes_all_open_versions_but_keeps_their_cards() {
        let mut tab = Tab::new(1);
        apply_chat_event(&mut tab, ChatEvent::CanvasOpened(chart("first")));
        apply_chat_event(&mut tab, ChatEvent::CanvasUserMessage("u1".into()));
        apply_chat_event(&mut tab, ChatEvent::CanvasOpened(chart("second")));
        assert_eq!(tab.canvases.items.len(), 2);
        apply_chat_event(&mut tab, ChatEvent::CanvasClosed("shared-instance".into()));
        assert!(tab.canvases.items.is_empty());
        assert_eq!(tab.canvas_history.len(), 2);
    }

    #[test]
    fn restore_without_a_snapshot_uses_the_tool_rows_turn() {
        use subspace_agent::{Entry, ToolCall, ToolStatus, TranscriptEntry};

        let mut tab = Tab::new(1);
        tab.canvas_turn = 3;
        tab.canvas_row_turns.insert("tool:old".into(), 1);
        tab.entries.push(TranscriptEntry {
            id: "tool:old".into(),
            entry: Entry::Tool(ToolCall {
                call_id: "old".into(),
                title: "Canvas".into(),
                detail: "canvasInstanceId=shared-instance".into(),
                status: ToolStatus::Done,
                result: String::new(),
            }),
        });
        apply_chat_event(&mut tab, ChatEvent::CanvasRestored(chart("old")));
        assert_eq!(tab.canvases.current().unwrap().turn, 1);
        assert!(
            tab.canvas_history
                .contains_key(&("shared-instance".into(), 1))
        );
    }

    #[test]
    fn restore_keeps_journal_order_across_distinct_instances() {
        let mut tab = Tab::new(1);
        let first = chart("first");
        let mut middle = (*chart("middle")).clone();
        middle.id = "other".into();
        let mut last = (*chart("last")).clone();
        last.turn = 1;
        for canvas in [first.clone(), Arc::new(middle.clone()), Arc::new(last)] {
            apply_chat_event(&mut tab, ChatEvent::CanvasRemembered(canvas));
        }
        apply_chat_event(&mut tab, ChatEvent::CanvasRestored(Arc::new(middle)));
        apply_chat_event(&mut tab, ChatEvent::CanvasRestored(first));
        assert_eq!(
            tab.canvases
                .items
                .iter()
                .map(|canvas| canvas.source.as_str())
                .collect::<Vec<_>>(),
            ["first", "middle", "last"]
        );
        assert_eq!(tab.canvases.position(), "3 of 3");
    }

    fn reload_canvases(tab: &mut Tab) {
        use std::collections::HashMap;
        use subspace_agent::{Entry, ToolCall, ToolStatus, TranscriptEntry};

        let rows: Vec<_> = ["c1", "c2", "c3"]
            .into_iter()
            .map(|id| TranscriptEntry {
                id: format!("tool:{id}"),
                entry: Entry::Tool(ToolCall {
                    call_id: id.into(),
                    title: "Canvas".into(),
                    detail: "canvasInstanceId=shared-instance".into(),
                    status: ToolStatus::Done,
                    result: String::new(),
                }),
            })
            .collect();
        let turns = HashMap::from([
            ("u1".into(), 0),
            ("u2".into(), 1),
            ("tool:c1".into(), 1),
            ("tool:c2".into(), 1),
            ("tool:c3".into(), 2),
        ]);
        apply_chat_event(tab, ChatEvent::History(rows));
        apply_chat_event(
            tab,
            ChatEvent::CanvasHistory {
                turn: 2,
                rows: turns,
            },
        );
        let mut first = (*chart("first")).clone();
        first.turn = 1;
        let mut second = (*chart("steered")).clone();
        second.turn = 2;
        apply_chat_event(tab, ChatEvent::CanvasRemembered(Arc::new(first.clone())));
        apply_chat_event(tab, ChatEvent::CanvasRemembered(Arc::new(second)));
        apply_chat_event(tab, ChatEvent::CanvasRestored(Arc::new(first)));
    }

    fn canvas_cards(tab: &Tab) -> Vec<(String, u64)> {
        use crate::agent_chat::canvas::last_canvas_call;

        tab.entries
            .iter()
            .enumerate()
            .filter_map(|(index, row)| {
                let turn = tab.canvas_row_turns[&row.id];
                last_canvas_call(
                    &tab.entries,
                    &tab.canvas_row_turns,
                    index,
                    turn,
                    "shared-instance",
                )
                .then_some((row.id.clone(), turn))
            })
            .collect()
    }

    #[test]
    fn lag_reload_replaces_missed_turn_with_cold_restore_state() {
        let mut lagged = Tab::new(1);
        apply_chat_event(&mut lagged, ChatEvent::CanvasUserMessage("u1".into()));
        apply_chat_event(&mut lagged, ChatEvent::CanvasOpened(chart("first")));
        // The live stream missed u2, so this version temporarily has the wrong turn.
        apply_chat_event(&mut lagged, ChatEvent::CanvasOpened(chart("steered")));
        lagged.canvases.hidden = true;
        lagged.canvases.gallery = true;
        let mut cold = Tab::new(2);
        reload_canvases(&mut lagged);
        reload_canvases(&mut cold);
        let versions = |tab: &Tab| {
            tab.canvases
                .items
                .iter()
                .map(|canvas| (canvas.turn, canvas.source.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(versions(&lagged), versions(&cold));
        assert_eq!(
            versions(&cold),
            [(1, "first".into()), (2, "steered".into())]
        );
        assert_eq!(canvas_cards(&lagged), canvas_cards(&cold));
        assert_eq!(
            canvas_cards(&cold),
            [("tool:c2".into(), 1), ("tool:c3".into(), 2)]
        );
        assert_eq!(lagged.canvas_turn, 2);
        assert!(lagged.canvases.hidden, "reload keeps the canvas hidden");
        assert!(lagged.canvases.gallery, "reload keeps the gallery");
        apply_chat_event(&mut lagged, ChatEvent::CanvasUserMessage("u2".into()));
        assert_eq!(
            lagged.canvas_turn, 2,
            "a replayed message is not counted twice"
        );
    }

    #[test]
    fn routed_canvas_follows_its_user_message() {
        let mut tab = Tab::new(1);
        apply_chat_event(&mut tab, ChatEvent::CanvasUserMessage("u1".into()));
        apply_chat_event(&mut tab, ChatEvent::CanvasOpened(chart("first")));
        assert!(
            tab.canvas_history
                .contains_key(&("shared-instance".into(), 1)),
            "the canvas must use the user-message count in the durable journal"
        );
    }
}
