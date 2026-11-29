use super::{Pipe, meta, request};
use serde_json::{Value, json};
use std::sync::Arc;
use subspace_agent_tools::{Access, AgentTool, ApprovalPolicy, Arguments, Catalog};
use subspace_agent_tools::{Invocation, ToolSpec};
use subspace_core::log;

/// A read tool only this test registers, so its records are its own.
struct Probe(ToolSpec);

#[async_trait::async_trait]
impl AgentTool for Probe {
    fn spec(&self) -> &ToolSpec {
        &self.0
    }

    async fn call(&self, _: Invocation) -> Result<Value, String> {
        Ok(json!({"read": true}))
    }
}

fn probe_server() -> subspace_mcp::ToolServer {
    let probe = Probe(ToolSpec {
        name: "logging_probe_read",
        title: "Probe",
        description: "Probe",
        access: Access::Read,
        arguments: Arguments::Single { fields: Vec::new() },
        approval: ApprovalPolicy::None,
    });
    subspace_mcp::ToolServer::new(
        Catalog::new(vec![Arc::new(probe)]).unwrap(),
        subspace_mcp::Identity::new("subspace", "Subspace", "0.1.0"),
    )
}

/// The tool records after `after` that carry `field`.
fn tool_records(after: u64, field: (&str, &str)) -> Vec<log::Record> {
    log::recent_after(after)
        .into_iter()
        .filter(|record| {
            record.target == "agent.tools"
                && record
                    .fields
                    .iter()
                    .any(|(key, value)| (key.as_str(), value.as_str()) == field)
        })
        .collect()
}

#[tokio::test]
async fn a_registered_stdio_tool_call_is_logged_once_as_a_success() {
    let before = log::recent().last().map_or(0, |record| record.seq);
    let mut pipe = Pipe::with_server(probe_server());
    let response = pipe
        .call(request(
            903,
            "tools/call",
            json!({"_meta": meta(json!({})), "name": "logging_probe_read", "arguments": {"text": "opaque-test-value"}}),
        ))
        .await;
    assert_eq!(response["result"]["structuredContent"]["read"], true);
    let records = tool_records(before, ("tool", "logging_probe_read"));
    assert_eq!(records.len(), 1);
    let field = |name: &str| {
        records[0]
            .fields
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    };
    assert_eq!(field("outcome"), Some("success"));
    assert_eq!(field("caller"), Some("mcp"));
    assert_eq!(field("arguments"), Some("object:1"));
    assert_eq!(field("result"), Some("object:1"));
    assert!(
        !serde_json::to_string(&records)
            .unwrap()
            .contains("opaque-test")
    );
}

#[tokio::test]
async fn unknown_stdio_tools_are_logged_once_without_changing_protocol_errors() {
    let before = log::recent().last().map_or(0, |record| record.seq);
    let mut pipe = Pipe::open();
    // The unique structural count identifies this call without logging a key,
    // value, request id, or the attacker-controlled tool name.
    let arguments: serde_json::Map<_, _> = (0..37)
        .map(|index| (format!("private-key-{index}"), json!("opaque-test-secret")))
        .collect();
    let response = pipe.call(request(901, "tools/call", json!({
        "_meta":meta(json!({})), "name":"opaque-test-unknown-name-secret", "arguments":arguments,
    }))).await;
    assert_eq!(response["error"]["code"], -32602);
    let records = tool_records(before, ("arguments", "object:37"));
    assert_eq!(records.len(), 1);
    let encoded = serde_json::to_string(&records).unwrap();
    assert!(encoded.contains("unknown_tool") && encoded.contains("mcp"));
    assert!(!encoded.contains("opaque-test") && !encoded.contains("private-key"));
    let invalid = pipe
        .call(request(
            902,
            "tools/call",
            json!({
                "_meta":meta(json!({})), "name":"echo_read", "arguments":{"action":"unknown"},
            }),
        ))
        .await;
    assert_eq!(invalid["result"]["isError"], true);
}
