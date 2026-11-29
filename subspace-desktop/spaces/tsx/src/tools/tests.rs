use std::sync::Arc;

use serde_json::{Value, json};
use subspace_framework::agent_tools::call_log::Outcome;
use subspace_framework::agent_tools::test_support::{RecordingApproval, environment};
use subspace_framework::agent_tools::{
    Access, AgentTool, Approval, ApprovalPolicy, Invocation, ToolEnvironment, Unattended,
    Unmonitored,
};
use subspace_framework::core::config::Config;

use super::agent_tools;
use crate::drafts::{Drafts, Name};
use crate::store::Paths;
use crate::toolchain::fake_nsh;

/// A config file in a fresh folder, with developer mode `on`.
fn config(on: bool) -> (tempfile::TempDir, std::path::PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("config.json");
    let text = json!({"tsxSpaces": {"settings": {"developerMode": on}, "permissions": {}}});
    std::fs::write(&file, text.to_string()).unwrap();
    (folder, file)
}

fn tools_for(file: &std::path::Path) -> Vec<Arc<dyn AgentTool>> {
    let environment = ToolEnvironment {
        config_file: Some(file.to_path_buf()),
        ..environment(Config::default())
    };
    agent_tools(&environment)
}

fn tool(tools: &[Arc<dyn AgentTool>], name: &str) -> Arc<dyn AgentTool> {
    tools
        .iter()
        .find(|tool| tool.spec().name == name)
        .unwrap()
        .clone()
}

async fn call(tool: &Arc<dyn AgentTool>, arguments: Value, allow: bool) -> Result<Value, String> {
    tool.call(Invocation {
        arguments,
        approval: Arc::new(RecordingApproval::new(allow)),
        monitor: Arc::new(Unmonitored),
    })
    .await
}

fn writes(operations: Value) -> Value {
    json!({ "operations": operations })
}

#[test]
fn with_developer_mode_off_no_draft_tool_is_offered() {
    let (_folder, file) = config(false);
    assert!(tools_for(&file).is_empty());
    let (_folder, file) = config(true);
    let tools = tools_for(&file);
    let names: Vec<&str> = tools.iter().map(|tool| tool.spec().name).collect();
    assert_eq!(names, ["tsx_read", "tsx_write"]);
    let write = tool(&tools, "tsx_write");
    assert_eq!(write.spec().access, Access::Write);
    assert_eq!(write.spec().approval, ApprovalPolicy::PerCall);
}

#[test]
fn the_write_tool_logs_partial_and_unstarted_batches_as_they_are() {
    let (_folder, file) = config(true);
    let write = tool(&tools_for(&file), "tsx_write");
    let partial = Ok(json!({"approved": true, "results": [
        {"index": 0, "success": false, "error": "Synthetic write failure."},
        {"index": 1, "success": true, "value": {}}
    ]}));
    assert_eq!(write.log_outcome(&partial).0, Outcome::Partial);
    let unstarted = Ok(json!({"approved": true, "results": [
        {"index": 0, "success": false, "started": false, "error": "Not started."}
    ]}));
    assert_eq!(write.log_outcome(&unstarted).0, Outcome::Interrupted);
}

#[tokio::test]
async fn turning_developer_mode_off_stops_the_tools_at_once() {
    let (_folder, file) = config(true);
    let tools = tools_for(&file);
    std::fs::write(&file, json!({"tsxSpaces": {"settings": {}}}).to_string()).unwrap();
    let read = call(
        &tool(&tools, "tsx_read"),
        json!({"action": "overview"}),
        true,
    )
    .await;
    assert!(read.unwrap_err().contains("Developer mode is off"));
    let write = call(
        &tool(&tools, "tsx_write"),
        writes(json!([{"action": "create_draft", "name": "x"}])),
        true,
    )
    .await;
    assert!(write.unwrap_err().contains("Developer mode is off"));
    assert!(Drafts::of(&Paths::beside(&file)).list().is_empty());
}

#[tokio::test]
async fn an_agent_writes_a_panel_tests_and_builds_it_without_touching_settings() {
    fake_nsh();
    let (_folder, file) = config(true);
    let before = std::fs::read(&file).unwrap();
    let tools = tools_for(&file);
    let write = tool(&tools, "tsx_write");
    let result = call(
        &write,
        writes(json!([
            {"action": "create_draft", "name": "cpu"},
            {"action": "write_file", "draft": "cpu", "path": "App.tsx", "content": "mount(Panel)"},
            {"action": "test", "draft": "cpu"},
            {"action": "build", "draft": "cpu"},
        ])),
        true,
    )
    .await
    .unwrap();
    let text = result.to_string();
    assert!(text.contains("\"passed\":true"), "{text}");
    let read = tool(&tools, "tsx_read");
    let file_text = call(
        &read,
        json!({"action": "read_file", "draft": "cpu", "path": "App.tsx"}),
        true,
    )
    .await
    .unwrap();
    assert_eq!(file_text["content"], "mount(Panel)");
    let output = call(&read, json!({"action": "output", "draft": "cpu"}), true)
        .await
        .unwrap();
    assert!(
        output["output"]["build"]
            .as_str()
            .unwrap()
            .starts_with("Build passed")
    );
    // No setting, root or grant changed.
    assert_eq!(std::fs::read(&file).unwrap(), before);
}

#[tokio::test]
async fn build_and_test_errors_come_back_to_the_agent() {
    fake_nsh();
    let (_folder, file) = config(true);
    let tools = tools_for(&file);
    let write = tool(&tools, "tsx_write");
    let result = call(
        &write,
        writes(json!([
            {"action": "create_draft", "name": "broken"},
            {"action": "write_file", "draft": "broken", "path": "App.tsx", "content": "BROKEN FAILTEST"},
            {"action": "build", "draft": "broken"},
            {"action": "test", "draft": "broken"},
        ])),
        true,
    )
    .await
    .unwrap();
    let text = result.to_string();
    assert!(text.contains("App.tsx:1:1 error: BROKEN"), "{text}");
    assert!(text.contains("1 failed"), "{text}");
    assert!(text.contains("\"passed\":false"), "{text}");
}

#[tokio::test]
async fn paths_outside_a_draft_and_denied_batches_write_nothing() {
    let (folder, file) = config(true);
    let tools = tools_for(&file);
    let write = tool(&tools, "tsx_write");
    for path in ["../escape.tsx", "/tmp/escape.tsx", ".nsh/out/bundle.js"] {
        let refused = call(
            &write,
            writes(json!([{"action": "write_file", "draft": "x", "path": path, "content": "x"}])),
            true,
        )
        .await;
        assert!(refused.is_err(), "{path}");
    }
    let denied = call(
        &write,
        writes(json!([{"action": "create_draft", "name": "nope"}])),
        false,
    )
    .await
    .unwrap_err();
    assert!(denied.contains("Nothing ran"), "{denied}");
    assert!(
        Drafts::of(&Paths::beside(&file))
            .open(&Name::parse("nope").unwrap())
            .is_err()
    );
    assert!(!folder.path().join("escape.tsx").exists());
}

#[test]
fn no_draft_tool_action_can_grant_trust_or_change_settings() {
    let (_folder, file) = config(true);
    for tool in tools_for(&file) {
        let names = tool.spec().arguments.action_names();
        for name in names {
            for forbidden in [
                "grant",
                "permission",
                "trust",
                "root",
                "setting",
                "install",
                "remove_package",
                "developer",
            ] {
                assert!(
                    !name.contains(forbidden),
                    "{} offers {name}",
                    tool.spec().name
                );
            }
        }
    }
}

/// The MCP server and the generated commands approve as [`Unattended`]
/// does: every batch, but never in the app.
async fn call_unattended(tool: &Arc<dyn AgentTool>, operations: Value) -> Result<Value, String> {
    let approval: Arc<dyn Approval> = Arc::new(Unattended);
    tool.call(Invocation {
        arguments: writes(operations),
        approval,
        monitor: Arc::new(Unmonitored),
    })
    .await
}

#[tokio::test]
async fn without_a_person_in_the_app_nothing_is_written_tested_or_built() {
    fake_nsh();
    let (_folder, file) = config(true);
    let tools = tools_for(&file);
    let write = tool(&tools, "tsx_write");
    let created = call_unattended(&write, json!([{"action": "create_draft", "name": "cpu"}])).await;
    assert!(created.is_ok(), "{created:?}");
    let draft = Drafts::of(&Paths::beside(&file))
        .open(&Name::parse("cpu").unwrap())
        .unwrap();
    let before = draft
        .read(&crate::drafts::RelPath::parse("App.tsx").unwrap())
        .unwrap();
    for operation in [
        json!({"action": "write_file", "draft": "cpu", "path": "App.tsx", "content": "changed"}),
        json!({"action": "delete_file", "draft": "cpu", "path": "App.tsx"}),
        json!({"action": "test", "draft": "cpu"}),
        json!({"action": "build", "draft": "cpu"}),
    ] {
        let refused = call_unattended(&write, json!([operation]))
            .await
            .unwrap_err();
        assert!(
            refused.contains("approve the batch in the app"),
            "{refused}"
        );
    }
    assert_eq!(
        draft
            .read(&crate::drafts::RelPath::parse("App.tsx").unwrap())
            .unwrap(),
        before
    );
    assert!(!draft.dir.join(".nsh").exists());
}

#[tokio::test]
async fn an_agent_cannot_ask_nsh_for_native_code() {
    let (_folder, file) = config(true);
    let tools = tools_for(&file);
    let write = tool(&tools, "tsx_write");
    call(
        &write,
        writes(json!([{"action": "create_draft", "name": "n"}])),
        true,
    )
    .await
    .unwrap();
    for (path, content) in [
        ("nsh.json", r#"{"name":"n","rust":["native"]}"#),
        ("nsh.json", r#"{"name":"n","root":"native"}"#),
        ("nsh.json", r#"{"name":"n","dependencies":{"acme":"1"}}"#),
        ("build.rs", "fn main() {}"),
        ("native/Cargo.toml", "[package]"),
        ("mise.toml", "[tools]"),
        ("package.json", "{}"),
        ("NSH.JSON", r#"{"name":"n","rust":["native"]}"#),
    ] {
        let refused = call(
            &write,
            writes(
                json!([{"action": "write_file", "draft": "n", "path": path, "content": content}]),
            ),
            true,
        )
        .await;
        let failed = refused
            .as_ref()
            .map_or(true, |result| result["results"][0]["success"] == false);
        assert!(failed, "{path}: {refused:?}");
    }
    let draft = Drafts::of(&Paths::beside(&file))
        .open(&Name::parse("n").unwrap())
        .unwrap();
    let manifest = draft
        .read(&crate::drafts::RelPath::parse("nsh.json").unwrap())
        .unwrap();
    assert!(!manifest.contains("rust"), "{manifest}");
    assert!(!draft.dir.join("build.rs").exists());
}
