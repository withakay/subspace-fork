use super::{ChatEvent, ChatId, Event, EventQueue, compile};
use crate::canvas::MAX_CANVAS_HISTORY;
use serde_json::Value;
use std::collections::HashMap;

pub(crate) async fn remember(
    history: &[github_copilot_sdk::types::SessionEvent],
    chat: ChatId,
    events: &EventQueue,
) {
    let values = || {
        history
            .iter()
            .filter_map(|event| serde_json::to_value(event).ok())
    };
    let (turn, rows) = row_turns(values());
    events
        .push(Event::of(chat, ChatEvent::CanvasHistory { turn, rows }))
        .await;
    for snapshot in snapshots(values()) {
        if let Ok(mut canvas) = compile(events, snapshot.0, snapshot.1, snapshot.2).await {
            std::sync::Arc::make_mut(&mut canvas).turn = snapshot.3;
            events
                .push(Event::of(chat, ChatEvent::CanvasRemembered(canvas)))
                .await;
        }
    }
}

fn row_turns(events: impl Iterator<Item = Value>) -> (u64, HashMap<String, u64>) {
    let mut turn = 0;
    let mut rows = HashMap::new();
    for event in events {
        let kind = event["type"].as_str().unwrap_or_default();
        if let Some(id) = event["id"].as_str() {
            rows.entry(id.to_owned()).or_insert(turn);
        }
        if let Some(requests) = event["data"]["toolRequests"].as_array() {
            for request in requests {
                if let Some(id) = request["toolCallId"].as_str() {
                    rows.entry(format!("tool:{id}")).or_insert(turn);
                }
            }
        }
        if let Some(id) = event["data"]["toolCallId"].as_str() {
            rows.entry(format!("tool:{id}")).or_insert(turn);
        }
        crate::canvas::advance_turn(&mut turn, kind);
    }
    (turn, rows)
}

fn snapshots(events: impl Iterator<Item = Value>) -> Vec<(String, String, Value, u64)> {
    let mut snapshots: Vec<(String, String, Value, u64)> = Vec::new();
    let mut turn = 0;
    for event in events {
        let kind = event["type"].as_str().unwrap_or_default().to_owned();
        for data in inputs(event) {
            let (Some(id), Some(kind), Some(input)) = (
                data["instanceId"].as_str(),
                data["canvasId"].as_str(),
                data.get("input"),
            ) else {
                continue;
            };
            if input.is_null() {
                continue;
            }
            let version = (id.to_owned(), kind.to_owned(), input.clone(), turn);
            if let Some(index) = snapshots
                .iter()
                .position(|item| item.0 == id && item.3 == turn)
            {
                snapshots[index] = version;
            } else {
                if snapshots.len() == MAX_CANVAS_HISTORY {
                    snapshots.remove(0);
                }
                snapshots.push(version);
            }
        }
        crate::canvas::advance_turn(&mut turn, &kind);
    }
    snapshots
}

fn inputs(event: Value) -> Vec<Value> {
    match event["type"].as_str() {
        Some("session.canvas.opened") => vec![event["data"].clone()],
        Some("assistant.message") => event["data"]["toolRequests"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|request| request["name"] == "open_canvas")
            .map(|request| request["arguments"].clone())
            .collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::{row_turns, snapshots};
    use crate::canvas::advance_turn;
    use serde_json::{Value, json};
    use std::collections::HashMap;

    #[test]
    fn closed_canvases_keep_the_latest_sdk_input_for_reopening() {
        let history = [
            json!({"type":"session.canvas.opened","data":{"instanceId":"a","canvasId":"drawing","input":{"source":"old"}}}),
            json!({"type":"assistant.message","data":{"toolRequests":[{"name":"open_canvas","arguments":{"instanceId":"a","canvasId":"drawing","input":{"source":"new"}}}]}}),
            json!({"type":"session.canvas.opened","data":{"instanceId":"a","canvasId":"drawing"}}),
            json!({"type":"session.canvas.closed","data":{"instanceId":"a"}}),
        ];
        let restored = snapshots(history.into_iter());
        assert_eq!(restored.len(), 1);
        assert_eq!(restored[0].2["source"], "new");
        assert_eq!(
            restored[0].3, 0,
            "older histories need no stored turn field"
        );
    }

    #[test]
    fn old_single_snapshot_uses_the_journals_user_message_position() {
        let history = [
            json!({"type":"user.message","id":"u1"}),
            json!({"type":"assistant.message","data":{"toolRequests":[{
                "name":"open_canvas","toolCallId":"c1",
                "arguments":{"instanceId":"a","canvasId":"drawing"}
            }]}}),
            json!({"type":"session.canvas.opened","data":{
                "instanceId":"a","canvasId":"drawing","input":{"source":"old"}
            }}),
            json!({"type":"session.canvas.opened","data":{
                "instanceId":"a","canvasId":"drawing","input":null
            }}),
        ];
        let (turn, rows) = row_turns(history.iter().cloned());
        let restored = snapshots(history.into_iter());
        assert_eq!(turn, 1);
        assert_eq!(rows["tool:c1"], 1);
        assert_eq!(restored.len(), 1);
        assert_eq!(restored[0].2["source"], "old");
        assert_eq!(restored[0].3, 1);
    }

    #[test]
    fn history_retains_only_the_latest_bounded_versions_in_journal_order() {
        let history = (0..=crate::canvas::MAX_CANVAS_HISTORY).flat_map(|turn| {
            [
                json!({"type":"user.message","id":format!("u{turn}")}),
                json!({"type":"session.canvas.opened","data":{
                    "instanceId":"a","canvasId":"drawing","input":{"source":turn}
                }}),
            ]
        });
        let restored = snapshots(history);
        assert_eq!(restored.len(), crate::canvas::MAX_CANVAS_HISTORY);
        assert_eq!(restored[0].3, 2);
        assert_eq!(
            restored.last().unwrap().3,
            crate::canvas::MAX_CANVAS_HISTORY as u64 + 1
        );
    }

    fn steered_history() -> Vec<Value> {
        vec![
            json!({"type":"user.message","id":"u1","data":{"content":"first"}}),
            json!({"type":"assistant.turn_start","data":{"turnId":"1"}}),
            json!({"type":"assistant.message","data":{"toolRequests":[{"toolCallId":"c1","name":"open_canvas","arguments":{"instanceId":"a","canvasId":"drawing","input":{"source":"first"}}}]}}),
            json!({"type":"assistant.turn_start","data":{"turnId":"2"}}),
            json!({"type":"assistant.message","data":{"toolRequests":[{"toolCallId":"c2","name":"open_canvas","arguments":{"instanceId":"a","canvasId":"drawing","input":{"source":"revised"}}}]}}),
            json!({"type":"user.message","id":"u2","data":{"content":"steer","delivery":"steering"}}),
            json!({"type":"assistant.message","data":{"toolRequests":[{"toolCallId":"c3","name":"open_canvas","arguments":{"instanceId":"a","canvasId":"drawing","input":{"source":"steered"}}}]}}),
            json!({"type":"user.message","id":"u3","data":{"content":"second"}}),
            json!({"type":"assistant.message","data":{"toolRequests":[{"toolCallId":"c4","name":"open_canvas","arguments":{"instanceId":"a","canvasId":"drawing","input":{"source":"second"}}}]}}),
        ]
    }

    fn live_versions(events: &[Value], turns: &[u64]) -> HashMap<(String, u64), Value> {
        let mut versions = HashMap::new();
        for (event, turn) in events.iter().zip(turns) {
            for request in event["data"]["toolRequests"]
                .as_array()
                .into_iter()
                .flatten()
            {
                let args = &request["arguments"];
                let id = args["instanceId"].as_str().unwrap();
                versions.insert((id.to_owned(), *turn), args["input"]["source"].clone());
            }
        }
        versions
    }

    #[test]
    fn durable_user_messages_match_live_and_cold_replay() {
        let events = steered_history();
        let (last, rows) = row_turns(events.iter().cloned());
        let mut live = 0;
        let live_indexes: Vec<_> = events
            .iter()
            .map(|event| {
                let index = live;
                advance_turn(&mut live, event["type"].as_str().unwrap());
                index
            })
            .collect();
        assert_eq!(live_indexes, [0, 1, 1, 1, 1, 1, 2, 2, 3]);
        assert_eq!(last, live);
        assert_eq!(
            (
                rows["tool:c1"],
                rows["tool:c2"],
                rows["tool:c3"],
                rows["tool:c4"]
            ),
            (1, 1, 2, 3)
        );
        let live_versions = live_versions(&events, &live_indexes);
        let restored = snapshots(events.into_iter());
        assert_eq!(restored.len(), 3);
        assert_eq!(
            (restored[0].2["source"].as_str(), restored[0].3),
            (Some("revised"), 1)
        );
        assert_eq!(
            (restored[1].2["source"].as_str(), restored[1].3),
            (Some("steered"), 2)
        );
        assert_eq!(
            (restored[2].2["source"].as_str(), restored[2].3),
            (Some("second"), 3)
        );
        for (id, _, input, turn) in restored {
            assert_eq!(live_versions[&(id.clone(), turn)], input["source"]);
            let card = match turn {
                1 => "tool:c2",
                2 => "tool:c3",
                _ => "tool:c4",
            };
            assert_eq!(rows[card], turn);
        }
    }
}
