//! Live execution telemetry only. History/transcript mapping never writes records.

use super::{ChatId, EventQueue, lock};
use serde_json::Value;
use std::collections::HashMap;
use subspace_agent_tools::Catalog;
use subspace_agent_tools::call_log::{CallLog, Caller, Outcome};

enum Observed {
    Running(CallLog),
    Custom,
    Done,
}

#[derive(Default)]
pub(super) struct ToolCalls {
    calls: HashMap<String, Observed>,
}

impl ToolCalls {
    /// Only the Copilot SDK handler claims a call ID.
    #[cfg(any(test, feature = "copilot"))]
    fn custom(&mut self, id: &str) {
        if let Some(Observed::Running(call)) = self.calls.insert(id.to_owned(), Observed::Custom) {
            call.handled_elsewhere();
        }
    }

    fn observe(&mut self, caller: Caller, kind: &str, data: &Value, catalog: &Catalog) {
        let Some(id) = data["toolCallId"].as_str() else {
            return;
        };
        match kind {
            "tool.execution_start" | "tool_execution_start" => {
                self.start(caller, id, data, catalog)
            }
            "tool.execution_complete" | "tool_execution_end" => {
                self.complete(caller, id, data, catalog)
            }
            _ => {}
        }
    }

    fn start(&mut self, caller: Caller, id: &str, data: &Value, catalog: &Catalog) {
        if self.calls.contains_key(id) {
            return;
        }
        let name = data["toolName"].as_str().unwrap_or_default();
        let state = if pi_bridge_tool(caller, name, catalog) {
            Observed::Custom
        } else {
            let arguments = data
                .get("arguments")
                .or_else(|| data.get("args"))
                .unwrap_or(&Value::Null);
            Observed::Running(CallLog::new(caller, tool_name(name, catalog), arguments))
        };
        self.calls.insert(id.to_owned(), state);
    }

    fn complete(&mut self, caller: Caller, id: &str, data: &Value, catalog: &Catalog) {
        let previous = self.calls.remove(id);
        let next = match previous {
            Some(Observed::Running(mut call)) => {
                call.finish(
                    completion_outcome(data),
                    data.get("result"),
                    failure_text(data),
                );
                Observed::Done
            }
            Some(other) => other,
            None => Self::unmatched(caller, data, catalog),
        };
        self.calls.insert(id.to_owned(), next);
    }

    fn unmatched(caller: Caller, data: &Value, catalog: &Catalog) -> Observed {
        let name = data["toolName"].as_str().unwrap_or_default();
        if pi_bridge_tool(caller, name, catalog) {
            return Observed::Custom;
        }
        let mut call = CallLog::new(caller, tool_name(name, catalog), &Value::Null).without_start();
        call.finish(Outcome::Unmatched, data.get("result"), failure_text(data));
        Observed::Done
    }

    pub(super) fn interrupt(&mut self) {
        for state in self.calls.values_mut() {
            if matches!(state, Observed::Running(_)) {
                *state = Observed::Done;
            }
        }
    }

    #[cfg(test)]
    fn pending_count(&self) -> usize {
        self.calls
            .values()
            .filter(|state| matches!(state, Observed::Running(_)))
            .count()
    }

    #[cfg(test)]
    fn recorded_count(&self) -> usize {
        self.calls
            .values()
            .filter(|state| matches!(state, Observed::Done))
            .count()
    }
}

impl EventQueue {
    #[cfg(feature = "copilot")]
    pub(super) fn custom_tool_call(&self, chat: ChatId, id: &str) {
        lock(&self.tool_calls).entry(chat).or_default().custom(id);
    }

    #[cfg(feature = "copilot")]
    pub(super) fn observe_tools(&self, chat: ChatId, value: &Value, catalog: &Catalog) {
        let kind = value["type"].as_str().unwrap_or_default();
        let data = value.get("data").unwrap_or(value);
        lock(&self.tool_calls).entry(chat).or_default().observe(
            Caller::Copilot,
            kind,
            data,
            catalog,
        );
    }

    pub(super) fn observe_pi_tools(&self, chat: ChatId, value: &Value, catalog: &Catalog) {
        let kind = value["type"].as_str().unwrap_or_default();
        lock(&self.tool_calls)
            .entry(chat)
            .or_default()
            .observe(Caller::Pi, kind, value, catalog);
    }

    pub(super) fn interrupt_tools(&self, chat: ChatId) {
        if let Some(calls) = lock(&self.tool_calls).get_mut(&chat) {
            calls.interrupt();
        }
    }

    pub(super) fn forget_tools(&self, chat: ChatId) {
        lock(&self.tool_calls).remove(&chat);
    }
}

fn pi_bridge_tool(caller: Caller, name: &str, catalog: &Catalog) -> bool {
    // Pi's existing bridge has no execution-call-ID claim. Keep its known
    // catalog calls dispatch-owned without applying that assumption to Copilot.
    matches!(caller, Caller::Pi) && catalog.get(name).is_some()
}

fn tool_name(name: &str, catalog: &Catalog) -> Option<&'static str> {
    catalog
        .get(name)
        .map(|tool| tool.spec().name)
        .or_else(|| builtin_name(name))
}

/// The Copilot CLI's baseline tools. Without the Copilot engine no Copilot
/// event reaches the tracker, so the list is empty.
#[cfg(feature = "copilot")]
const COPILOT_BUILTIN_TOOLS: &[&str] = super::builtins::FALLBACK_BUILTIN_TOOLS;
#[cfg(not(feature = "copilot"))]
const COPILOT_BUILTIN_TOOLS: &[&str] = &[];

fn builtin_name(name: &str) -> Option<&'static str> {
    COPILOT_BUILTIN_TOOLS
        .iter()
        .copied()
        .chain([
            "ask_user",
            "list_canvas_capabilities",
            "open_canvas",
            "invoke_canvas_action",
            "read",
            "write",
            "bash",
            "edit",
            "grep",
            "find",
            "ls",
        ])
        .find(|known| *known == name)
}

fn completion_outcome(data: &Value) -> Outcome {
    match (data["success"].as_bool(), data["isError"].as_bool()) {
        (Some(false), _) | (_, Some(true)) => Outcome::Failed,
        (Some(true), _) | (_, Some(false)) => Outcome::Success,
        _ => Outcome::Interrupted,
    }
}

fn failure_text(data: &Value) -> Option<&str> {
    data["error"]["message"]
        .as_str()
        .or_else(|| data["error"].as_str())
}

#[cfg(test)]
#[path = "tool_logging/tests.rs"]
mod tests;
