//! Runs in its own test process so the real logger's global file and capture
//! settings cannot interfere with library unit tests.

use async_trait::async_trait;
use base64::Engine;
use serde_json::{Value, json};
use std::sync::Arc;
use subspace_agent_tools::call_log::{CallLog, Caller, Outcome};
use subspace_agent_tools::{
    Access, AgentTool, ApprovalPolicy, Arguments, Invocation, ToolSpec, Unattended, Unmonitored,
};
use subspace_core::log::{self, Config, Level};

struct ErrorFixture;

#[async_trait]
impl AgentTool for ErrorFixture {
    fn spec(&self) -> &ToolSpec {
        static SPEC: ToolSpec = ToolSpec {
            name: "file_logging_fixture",
            title: "Fixture",
            description: "Fixture",
            access: Access::Read,
            approval: ApprovalPolicy::None,
            arguments: Arguments::Single { fields: Vec::new() },
        };
        &SPEC
    }

    async fn call(&self, invocation: Invocation) -> Result<Value, String> {
        Err(format!(
            "Azure DevOps create preflight HTTP 400 TF401320 required System.AreaPath {}",
            invocation.arguments
        ))
    }
}

fn canaries() -> Vec<String> {
    let encode =
        |value: Value| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(value.to_string());
    let jwt = format!(
        "{}.{}.unsigned-test-placeholder",
        encode(json!({"alg":"none","typ":"JWT"})),
        encode(json!({"sub":"test-only-user"}))
    );
    vec![
        "Authorization: Bearer test-only-auth-value".into(),
        jwt,
        "https://invalid.test/private-path?sig=test-only-sas-value".into(),
        format!(
            "-----BEGIN {}-----\ntest-only-key-material\n-----END {}-----",
            "PRIVATE KEY", "PRIVATE KEY"
        ),
        "opaque-remembered-test-secret".into(),
    ]
}

fn payload(canaries: &[String]) -> Value {
    let mut fields = serde_json::Map::new();
    for canary in canaries {
        fields.insert(canary.clone(), json!([canary]));
    }
    Value::Object(fields)
}

fn field<'a>(record: &'a log::Record, key: &str) -> &'a str {
    &record
        .fields
        .iter()
        .find(|(name, _)| name == key)
        .unwrap()
        .1
}

#[tokio::test]
async fn every_call_reaches_ring_and_file_at_error_capture_without_secret_payloads() {
    let dir = tempfile::tempdir().unwrap();
    log::init(Config::new(dir.path().into(), "tool-test", Level::Error)).unwrap();
    log::set_level(Level::Error);
    let canaries = canaries();
    let arguments = payload(&canaries);
    let mut failed = CallLog::new(Caller::Copilot, Some("file_logging_fixture"), &arguments);
    let id = failed.id();
    let result = failed
        .run(
            &ErrorFixture,
            Invocation {
                arguments: arguments.clone(),
                approval: Arc::new(Unattended),
                monitor: Arc::new(Unmonitored),
            },
        )
        .await;
    assert!(result.unwrap_err().contains(&canaries[4]));
    let mut succeeded = CallLog::new(Caller::Mcp, Some("file_logging_fixture"), &arguments);
    succeeded.finish(Outcome::Success, Some(&arguments), None);
    let records = log::recent();
    assert_eq!(records.len(), 2);
    assert_eq!(field(&records[0], "call"), id.to_string());
    assert!(field(&records[0], "duration_ms").parse::<u128>().is_ok());
    assert_eq!(field(&records[0], "outcome"), "failed");
    let failure = field(&records[0], "failure");
    assert!(
        failure.contains("TF401320")
            && failure.contains("HTTP 400")
            && failure.contains("System.AreaPath")
    );
    let file = std::fs::read_to_string(dir.path().join("tool-test.log")).unwrap();
    let serialized = serde_json::to_string(&records).unwrap();
    for canary in &canaries {
        assert!(!serialized.contains(canary) && !file.contains(canary));
    }
    assert!(!file.contains("test-only-key-material") && !file.contains("private-path"));
    assert!(file.lines().all(|line| line.len() < 2048));
    let persisted: Vec<log::Record> = file
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(persisted, records);
}
