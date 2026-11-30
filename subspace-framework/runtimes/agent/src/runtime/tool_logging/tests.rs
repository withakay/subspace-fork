use super::{Observed, ToolCalls, builtin_name};
use serde_json::json;
use subspace_agent_tools::call_log::Caller;
use subspace_agent_tools::{BoardDoc, Catalog, HELP_TOOL, help_tool};
use subspace_core::log;

fn records_after(sequence: u64) -> Vec<log::Record> {
    log::recent_after(sequence)
        .into_iter()
        .filter(|record| record.target == "agent.tools")
        .collect()
}

fn pending_id(calls: &ToolCalls, key: &str) -> u64 {
    let Some(Observed::Running(call)) = calls.calls.get(key) else {
        panic!("expected running call")
    };
    call.id()
}

fn custom_catalog() -> Catalog {
    Catalog::new(
        help_tool(vec![BoardDoc {
            id: "fixture",
            title: "Fixture",
            markdown: "# Fixture",
            images: &[],
        }])
        .into_iter()
        .collect(),
    )
    .unwrap()
}

fn records_for(ids: &[u64]) -> Vec<log::Record> {
    let ids: Vec<_> = ids.iter().map(u64::to_string).collect();
    log::recent()
        .into_iter()
        .filter(|record| {
            record.target == "agent.tools"
                && record
                    .fields
                    .iter()
                    .any(|(key, value)| key == "call" && ids.contains(value))
        })
        .collect()
}

#[test]
fn custom_starts_without_handler_entry_record_failure_and_interruption() {
    let mut calls = ToolCalls::default();
    let catalog = custom_catalog();
    calls.observe(
        Caller::Copilot,
        "tool.execution_start",
        &json!({"toolCallId":"before-handler-failure","toolName":HELP_TOOL}),
        &catalog,
    );
    calls.observe(
        Caller::Copilot,
        "tool.execution_start",
        &json!({"toolCallId":"before-handler-interruption","toolName":HELP_TOOL}),
        &catalog,
    );
    let ids = [
        pending_id(&calls, "before-handler-failure"),
        pending_id(&calls, "before-handler-interruption"),
    ];
    calls.observe(
        Caller::Copilot,
        "tool.execution_complete",
        &json!({"toolCallId":"before-handler-failure","success":false}),
        &catalog,
    );
    calls.interrupt();
    let records = records_for(&ids);
    assert_eq!(records.len(), 2);
    let encoded = serde_json::to_string(&records).unwrap();
    assert!(encoded.contains(HELP_TOOL));
    assert!(encoded.contains("failed") && encoded.contains("interrupted_unknown"));
}

#[test]
fn a_custom_completion_without_handler_or_start_is_not_silently_excluded() {
    let before = log::recent().last().map_or(0, |record| record.seq);
    let mut calls = ToolCalls::default();
    // Synthetic code identifies this observation without putting its raw call ID in a log.
    calls.observe(Caller::Copilot, "tool.execution_complete", &json!({"toolCallId":"custom-orphan","toolName":HELP_TOOL,"success":false,"error":{"message":"HTTP 418 TF9900123"}}), &custom_catalog());
    let records: Vec<_> = records_after(before)
        .into_iter()
        .filter(|record| {
            record
                .fields
                .iter()
                .any(|(key, value)| key == "failure" && value.contains("TF9900123"))
        })
        .collect();
    assert_eq!(records.len(), 1);
    assert!(
        records[0]
            .fields
            .iter()
            .any(|(key, value)| key == "tool" && value == HELP_TOOL)
    );
    assert!(
        records[0]
            .fields
            .iter()
            .any(|(key, value)| key == "duration_ms" && value == "unknown")
    );
    assert!(
        records[0]
            .fields
            .iter()
            .any(|(key, value)| key == "outcome" && value == "unmatched_completion")
    );
}

#[test]
fn an_actual_handler_claim_supersedes_a_custom_start_without_emitting_a_second_record() {
    let mut calls = ToolCalls::default();
    let catalog = custom_catalog();
    calls.observe(
        Caller::Copilot,
        "tool.execution_start",
        &json!({"toolCallId":"start-before-handler","toolName":HELP_TOOL}),
        &catalog,
    );
    let event_id = pending_id(&calls, "start-before-handler");
    calls.custom("start-before-handler");
    calls.observe(
        Caller::Copilot,
        "tool.execution_complete",
        &json!({"toolCallId":"start-before-handler","success":true}),
        &catalog,
    );
    calls.interrupt();
    assert!(records_for(&[event_id]).is_empty());
    assert_eq!(calls.recorded_count(), 0);
}

#[test]
fn pi_catalog_tools_stay_excluded_without_a_bridge_call_id_claim_contract() {
    let mut calls = ToolCalls::default();
    let catalog = custom_catalog();
    calls.observe(
        Caller::Pi,
        "tool_execution_start",
        &json!({"toolCallId":"pi-bridge-call","toolName":HELP_TOOL}),
        &catalog,
    );
    calls.observe(
        Caller::Pi,
        "tool_execution_end",
        &json!({"toolCallId":"pi-bridge-call","toolName":HELP_TOOL,"isError":false}),
        &catalog,
    );
    calls.interrupt();
    assert_eq!(calls.pending_count(), 0);
    assert_eq!(calls.recorded_count(), 0);
}

#[test]
fn live_calls_interleave_deduplicate_and_close_with_truthful_outcomes() {
    let before = log::recent().last().map_or(0, |record| record.seq);
    let mut calls = ToolCalls::default();
    let empty = Catalog::default();
    calls.observe(Caller::Copilot, "tool.execution_start", &json!({"toolCallId":"a", "toolName":"bash", "arguments":{"command":"never-log-this-command"}}), &empty);
    calls.observe(
        Caller::Copilot,
        "tool.execution_start",
        &json!({"toolCallId":"b", "toolName":"view"}),
        &empty,
    );
    let ids = [
        pending_id(&calls, "a").to_string(),
        pending_id(&calls, "b").to_string(),
    ];
    calls.observe(
        Caller::Copilot,
        "tool.execution_complete",
        &json!({"toolCallId":"b", "success":false, "error":{"message":"never-log-this-error"}}),
        &empty,
    );
    calls.observe(
        Caller::Copilot,
        "tool.execution_complete",
        &json!({"toolCallId":"b", "success":false}),
        &empty,
    );
    calls.interrupt();
    let records = records_after(before);
    let own: Vec<_> = records
        .iter()
        .filter(|record| {
            record
                .fields
                .iter()
                .any(|(key, value)| key == "call" && ids.contains(value))
        })
        .collect();
    assert_eq!(own.len(), 2);
    let text = serde_json::to_string(&own).unwrap();
    assert!(text.contains("failed") && text.contains("interrupted_unknown"));
    assert!(!text.contains("never-log-this"));
}

#[test]
fn handler_owned_completions_are_not_logged_again_even_without_a_start() {
    let mut calls = ToolCalls::default();
    calls.custom("custom-call");
    calls.observe(
        Caller::Copilot,
        "tool.execution_complete",
        &json!({"toolCallId":"custom-call", "success":true}),
        &Catalog::default(),
    );
    assert_eq!(calls.pending_count(), 0);
    assert_eq!(calls.recorded_count(), 0);
}

#[test]
fn unmatched_events_have_no_invented_duration_or_attacker_controlled_name() {
    let before = log::recent().last().map_or(0, |record| record.seq);
    let mut calls = ToolCalls::default();
    calls.observe(
        Caller::Copilot,
        "tool.execution_complete",
        &json!({"toolCallId":"orphan", "toolName":"opaque-test-name-secret", "success":true}),
        &Catalog::default(),
    );
    let records = records_after(before);
    let text = serde_json::to_string(&records).unwrap();
    assert!(text.contains("unmatched_completion"));
    assert!(text.contains("unknown"));
    assert!(!text.contains("opaque-test-name-secret"));
    assert_eq!(builtin_name("ask_user"), Some("ask_user"));
}

#[test]
fn history_messages_do_not_create_invocation_records() {
    let mut calls = ToolCalls::default();
    calls.observe(
        Caller::Pi,
        "response",
        &json!({"messages":[{"role":"toolResult", "toolCallId":"old"}]}),
        &Catalog::default(),
    );
    assert_eq!(calls.pending_count(), 0);
    assert_eq!(calls.recorded_count(), 0);
}
