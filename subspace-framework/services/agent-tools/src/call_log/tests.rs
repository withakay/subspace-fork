use super::{CallLog, Caller, Outcome, dispatch, safe_failure, shape};
use crate::{
    Access, AgentTool, ApprovalPolicy, Arguments, Invocation, ToolSpec, Unattended, Unmonitored,
};
use async_trait::async_trait;
use serde_json::{Value, json};
use std::sync::Arc;
use subspace_core::log;

struct LogFixture(Result<Value, String>);

#[async_trait]
impl AgentTool for LogFixture {
    fn spec(&self) -> &ToolSpec {
        static SPEC: ToolSpec = ToolSpec {
            name: "logging_fixture",
            title: "Fixture",
            description: "Fixture",
            access: Access::Read,
            approval: ApprovalPolicy::None,
            arguments: Arguments::Single { fields: Vec::new() },
        };
        &SPEC
    }

    async fn call(&self, invocation: Invocation) -> Result<Value, String> {
        if invocation.arguments.is_null() {
            return Err("Batch requires 1..20 operations.".into());
        }
        self.0.clone()
    }
}

fn invocation(arguments: Value) -> Invocation {
    Invocation {
        arguments,
        approval: Arc::new(Unattended),
        monitor: Arc::new(Unmonitored),
    }
}

fn record(id: u64) -> log::Record {
    log::recent()
        .into_iter()
        .find(|record| {
            record.target == "agent.tools"
                && record
                    .fields
                    .iter()
                    .any(|(key, value)| key == "call" && value == &id.to_string())
        })
        .unwrap()
}

#[tokio::test]
async fn dispatch_preserves_results_and_records_one_terminal_failure_or_success() {
    for (outcome, expected) in [
        (Ok(json!({"error":"ordinary result data"})), "success"),
        (Ok(json!({"approved":false,"results":[]})), "success"),
        (Err("opaque-test-secret".into()), "failed"),
    ] {
        let tool = LogFixture(outcome.clone());
        let mut call = CallLog::new(
            Caller::Copilot,
            Some("logging_fixture"),
            &json!({"private-key":"private-value"}),
        );
        let id = call.id();
        let actual = call
            .run(&tool, invocation(json!({"private-key":"private-value"})))
            .await;
        assert_eq!(actual, outcome);
        let logged = record(id);
        let encoded = serde_json::to_string(&logged).unwrap();
        assert!(!encoded.contains("private-key") && !encoded.contains("private-value"));
        assert!(!encoded.contains("opaque-test-secret"));
        assert!(
            logged
                .fields
                .iter()
                .any(|(key, value)| key == "outcome" && value == expected)
        );
        assert!(
            logged
                .fields
                .iter()
                .any(|(key, value)| key == "caller" && value == "copilot_chat")
        );
        assert_eq!(
            log::recent()
                .iter()
                .filter(|item| item
                    .fields
                    .iter()
                    .any(|(key, value)| key == "call" && value == &id.to_string()))
                .count(),
            1
        );
    }
}

#[test]
fn the_default_outcome_follows_only_the_result_variant() {
    assert_eq!(
        Outcome::from_result(&Ok(json!({"error":"data"}))),
        Outcome::Success
    );
    assert_eq!(Outcome::from_result(&Err("failed".into())), Outcome::Failed);
}

#[tokio::test]
async fn dispatch_includes_validation_failures_without_changing_the_error() {
    let result = dispatch(
        &LogFixture(Ok(json!({}))),
        invocation(Value::Null),
        Caller::Mcp,
    )
    .await;
    assert_eq!(result.unwrap_err(), "Batch requires 1..20 operations.");
}

#[test]
fn dropped_calls_are_interrupted_not_claimed_to_have_stopped_mutations() {
    let call = CallLog::new(Caller::Pi, None, &json!([]));
    let id = call.id();
    drop(call);
    let logged = record(id);
    assert!(
        logged
            .fields
            .iter()
            .any(|(key, value)| key == "outcome" && value == "interrupted_unknown")
    );
    assert!(
        logged
            .fields
            .iter()
            .any(|(key, value)| key == "tool" && value == "unknown")
    );
}

struct PendingFixture(tokio::sync::Notify);

struct CustomApprovalFixture;

#[async_trait]
impl AgentTool for CustomApprovalFixture {
    fn spec(&self) -> &ToolSpec {
        static SPEC: ToolSpec = ToolSpec {
            name: "custom_approval_logging_fixture",
            title: "Fixture",
            description: "Fixture",
            access: Access::Write,
            approval: ApprovalPolicy::PerCall,
            arguments: Arguments::Single { fields: Vec::new() },
        };
        &SPEC
    }

    async fn call(&self, invocation: Invocation) -> Result<Value, String> {
        if !invocation
            .approval
            .approve("exact private preview".into())
            .await?
        {
            return Err("Not approved".into());
        }
        Ok(json!({"changed":true}))
    }
}

#[tokio::test]
async fn non_batch_tools_record_the_observed_refusal_without_rewriting_the_result() {
    let (approval, invocation) = crate::test_support::invocation(json!({}), false);
    let mut call = CallLog::new(
        Caller::Copilot,
        Some("custom_approval_logging_fixture"),
        &json!({}),
    );
    let id = call.id();
    assert_eq!(
        call.run(&CustomApprovalFixture, invocation)
            .await
            .unwrap_err(),
        "Not approved"
    );
    assert_eq!(approval.summaries(), ["exact private preview"]);
    let logged = record(id);
    assert!(
        logged
            .fields
            .iter()
            .any(|(key, value)| key == "outcome" && value == "refused")
    );
    assert!(
        !serde_json::to_string(&logged)
            .unwrap()
            .contains("exact private preview")
    );
}

#[async_trait]
impl AgentTool for PendingFixture {
    fn spec(&self) -> &ToolSpec {
        static SPEC: ToolSpec = ToolSpec {
            name: "pending_logging_fixture",
            title: "Fixture",
            description: "Fixture",
            access: Access::Read,
            approval: ApprovalPolicy::None,
            arguments: Arguments::Single { fields: Vec::new() },
        };
        &SPEC
    }

    async fn call(&self, _: Invocation) -> Result<Value, String> {
        self.0.notify_one();
        std::future::pending().await
    }
}

#[tokio::test]
async fn dropping_a_polled_dispatch_future_records_one_interrupted_terminal() {
    let tool = Arc::new(PendingFixture(tokio::sync::Notify::new()));
    let owned = tool.clone();
    let mut call = CallLog::new(Caller::Copilot, Some("pending_logging_fixture"), &json!({}));
    let id = call.id();
    let task = tokio::spawn(async move { call.run(owned.as_ref(), invocation(json!({}))).await });
    tool.0.notified().await;
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    assert!(
        record(id)
            .fields
            .iter()
            .any(|(key, value)| key == "outcome" && value == "interrupted_unknown")
    );
    assert_eq!(
        log::recent()
            .iter()
            .filter(|item| item
                .fields
                .iter()
                .any(|(key, value)| key == "call" && value == &id.to_string()))
            .count(),
        1
    );
}

#[test]
fn untrusted_payloads_and_names_never_enter_a_bounded_record() {
    // Readable, non-working canaries, including an opaque remembered-secret shape.
    let jwt = [
        "eyJ",
        &"testonly".repeat(4),
        ".",
        &"unsigned".repeat(4),
        ".placeholder",
    ]
    .concat();
    let private = format!(
        "-----BEGIN {}-----\ntest-only-material\n-----END {}-----",
        "PRIVATE KEY", "PRIVATE KEY"
    );
    let error = format!(
        "Authorization: Bearer test-only-auth {jwt} https://invalid.test/?sig=test-only-sas {private} opaque-remembered-test-secret {}",
        "界".repeat(10_000)
    );
    let value = json!({error.clone(): [error.clone()]});
    let mut call = CallLog::new(Caller::Mcp, None, &value);
    let id = call.id();
    call.finish(Outcome::Failed, Some(&value), Some(&error));
    let encoded = serde_json::to_string(&record(id)).unwrap();
    for canary in [
        "test-only-auth",
        "test-only-sas",
        "test-only-material",
        "opaque-remembered-test-secret",
        jwt.as_str(),
    ] {
        assert!(!encoded.contains(canary), "canary escaped into log");
    }
    assert!(encoded.len() < 2048);
    assert_eq!(shape(&value), "object:1");
    assert_eq!(shape(&json!([{}, [], "text"])), "array:3");
}

#[test]
fn only_known_failure_text_survives_complete_redaction() {
    assert_eq!(
        safe_failure("Batch requires 1..20 operations."),
        "Batch requires 1..20 operations."
    );
    assert_eq!(
        safe_failure("Repository is not configured: opaque-test-secret"),
        "Repository is not configured. Check the tool's configured scope."
    );
    assert_eq!(
        safe_failure("unknown opaque-test-secret"),
        "Diagnostic suppressed because it may contain private data."
    );
}
