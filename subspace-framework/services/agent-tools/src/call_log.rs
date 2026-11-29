//! One bounded terminal record per dispatched call. Payloads never enter the logger.
//!
//! Tool names come only from trusted registrations or a fixed builtin allowlist.
//! Unknown diagnostics are suppressed: pattern redaction cannot prove an opaque
//! string is not a credential, a prompt, or an echoed service response.

use crate::{AgentTool, Invocation};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;
use subspace_core::log::{Level, Logger};

mod approval;
mod failure;
use failure::safe_failure;

static NEXT_CALL: AtomicU64 = AtomicU64::new(1);
const MAX_TOOL_NAME_BYTES: usize = 96;

#[derive(Clone, Copy)]
pub enum Caller {
    Copilot,
    Mcp,
    Pi,
}

impl Caller {
    fn name(self) -> &'static str {
        match self {
            Self::Copilot => "copilot_chat",
            Self::Mcp => "mcp",
            Self::Pi => "pi_chat",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Success,
    Failed,
    Refused,
    Partial,
    Interrupted,
    UnknownTool,
    Unmatched,
}

const OUTCOME_DETAILS: &[(&str, &str)] = &[
    ("success", ""),
    (
        "failed",
        "Diagnostic suppressed because it may contain private data.",
    ),
    (
        "refused",
        "Approval was not granted. No operations were executed.",
    ),
    (
        "partial_failure",
        "One or more operations failed. Inspect targets before retrying; no retry was attempted.",
    ),
    (
        "interrupted_unknown",
        "The caller stopped waiting. Mutation completion is unknown; inspect targets before retrying.",
    ),
    ("unknown_tool", "The requested tool is not registered."),
    (
        "unmatched_completion",
        "Completion was observed without a start; duration and invocation outcome are unknown.",
    ),
];

impl Outcome {
    pub fn from_result(result: &Result<Value, String>) -> Self {
        match result {
            Ok(_) => Self::Success,
            Err(_) => Self::Failed,
        }
    }

    fn name(self) -> &'static str {
        self.details().0
    }

    fn diagnostic(self) -> &'static str {
        self.details().1
    }

    fn details(self) -> (&'static str, &'static str) {
        OUTCOME_DETAILS[self as usize]
    }
}

/// Owns the call's monotonic clock. Dropping an unfinished call records uncertainty,
/// not successful cancellation: a blocking mutation may still be running.
pub struct CallLog {
    id: u64,
    caller: Caller,
    tool: &'static str,
    started: Option<Instant>,
    arguments: String,
    finished: bool,
}

impl CallLog {
    pub fn new(caller: Caller, tool: Option<&'static str>, arguments: &Value) -> Self {
        Self {
            id: NEXT_CALL.fetch_add(1, Ordering::Relaxed),
            caller,
            tool: tool.map(registered_name).unwrap_or("unknown"),
            started: Some(Instant::now()),
            arguments: shape(arguments),
            finished: false,
        }
    }

    /// A process-local generated correlation number, never a caller-provided id.
    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn set_tool(&mut self, name: &'static str) {
        self.tool = registered_name(name);
    }

    pub fn without_start(mut self) -> Self {
        self.started = None;
        self
    }

    /// Transfers ownership to the dispatch handler when a live event arrived first.
    pub fn handled_elsewhere(mut self) {
        self.finished = true;
    }

    pub async fn run(
        &mut self,
        tool: &dyn AgentTool,
        invocation: Invocation,
    ) -> Result<Value, String> {
        self.set_tool(tool.spec().name);
        let (invocation, refused) = approval::observe(invocation);
        let result = tool.call(invocation).await;
        self.record(tool, &refused, &result);
        result
    }

    /// Classifies a finished call and writes its terminal record. A call path
    /// that keeps process-local reply metadata beside the result reuses this
    /// step after its own call, so both paths classify the same way.
    fn record(
        &mut self,
        tool: &dyn AgentTool,
        refused: &AtomicBool,
        result: &Result<Value, String>,
    ) {
        let (outcome, error) = tool.log_outcome(result);
        self.finish(
            approval::outcome(outcome, refused),
            result.as_ref().ok(),
            error,
        );
    }

    pub fn finish(&mut self, outcome: Outcome, result: Option<&Value>, error: Option<&str>) {
        if self.finished {
            return;
        }
        self.finished = true;
        self.emit(outcome, result, error);
    }

    fn emit(&self, outcome: Outcome, result: Option<&Value>, error: Option<&str>) {
        let call = self.id.to_string();
        let duration = self
            .started
            .map(|start| start.elapsed().as_millis().to_string())
            .unwrap_or_else(|| "unknown".into());
        let result = result.map(shape).unwrap_or_else(|| "unavailable".into());
        let error = error
            .map(safe_failure)
            .unwrap_or_else(|| outcome.diagnostic().into());
        Logger::new("agent.tools")
            .with_capture_level(Level::Info)
            .record(
                Level::Info,
                "tool invocation",
                &[
                    ("schema", "1"),
                    ("call", &call),
                    ("caller", self.caller.name()),
                    ("tool", self.tool),
                    ("duration_ms", &duration),
                    ("outcome", outcome.name()),
                    ("arguments", &self.arguments),
                    ("result", &result),
                    ("failure", &error),
                ],
            );
    }
}

impl Drop for CallLog {
    fn drop(&mut self) {
        self.finish(Outcome::Interrupted, None, None);
    }
}

/// Shared dispatch for chat, Pi and resource-backed MCP calls.
pub async fn dispatch(
    tool: &dyn AgentTool,
    invocation: Invocation,
    caller: Caller,
) -> Result<Value, String> {
    CallLog::new(caller, Some(tool.spec().name), &invocation.arguments)
        .run(tool, invocation)
        .await
}

fn shape(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(_) => "boolean".into(),
        Value::Number(_) => "number".into(),
        Value::String(_) => "string".into(),
        Value::Array(values) => format!("array:{}", values.len()),
        Value::Object(values) => format!("object:{}", values.len()),
    }
}

fn registered_name(name: &'static str) -> &'static str {
    if name.len() <= MAX_TOOL_NAME_BYTES
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
    {
        name
    } else {
        "registered_tool"
    }
}

#[cfg(test)]
mod tests;
