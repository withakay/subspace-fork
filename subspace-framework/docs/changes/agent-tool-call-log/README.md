# Agent tool-call log

## Intent

Each agent tool call should leave one bounded log record, so a person can
see what an agent did without the log holding the data it read or wrote.

## Spec

- `call_log` in `subspace-agent-tools` writes one bounded `agent.tools`
  record for each custom tool call through Copilot, Pi and MCP, and for live
  builtin tool events.
- A record holds only the shape of the arguments and the result and a safe
  failure summary, never their values.
- Records stay captured when the global level is Error
  (`Logger::with_capture_level`).
- The TSX Spaces `tsx_write` wrapper forwards the batch classification.

## Delivery

Agent-tools, runtime and MCP tests cover the record shape, the bounds, the
failure summary and the capture level.

## Tasks

- [x] `call_log` and its records.
- [x] Copilot, Pi, MCP and builtin events.
- [x] The `tsx_write` wrapper.
