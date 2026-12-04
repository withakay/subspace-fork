# Repository-scoped queue send

## Intent

Port candidate 0056 onto the public base. Send a repository's checked prompts
without clearing checks in other repositories or requiring the inspector.

## Specification

Each repository header has a visible, keyboard-accessible **Send as one task…**
action. It opens the existing confirmation for that repository's checked
prompts, ignoring repository case. Empty or oversized selections and an open
confirmation disable it. Oversized prompts explain the UTF-16 limit.

The inspector and hidden-inspector toolbar keep their whole-selection actions.
Successful sends clear only the submitted checks. The existing configured
repository authority, frozen confirmation, queue claims, dispatch outcome
handling and local settlement remain unchanged.

## Delivery

Use the existing shared action button and modal path. Scoped checks cover
keyboard activation, disabled reasons, mixed selection, one request and
remaining queue items. No new service, dependency, configuration or public API.
Repository header composition lives in its own view module, with the Space
still owning selection and confirmation state.
The existing workspace zones, text edges and dock persistence are unchanged.
Identity, tools, contracts, caching, search and notification integrations are
unchanged, so the other board checklist items are not applicable.

GUI capture is paused by the owner. Screenshots and full project gates remain
with the coordinator; this change is not PR-ready without that evidence.

Verified with Rust 1.99.0 and GPUI Kit 0.11.0:

- `cargo test -p subspace-github-copilot-agents-board queue:: --locked`:
  24 passed, including configured scope, held claims and recovery tests.
- `scripts/check-docs-index.py` and `scripts/check-board-docs.py`: passed.
- `cargo fmt --all` and `git diff --check`: passed.
- `mise run quality`: passed with zero findings, also with this queue commit
  isolated from the search candidate.

The toolchain emits non-fatal `rust-objcopy` warnings about a missing
`libLLVM.dylib` while stripping build-script and test debug information.

## Tasks

- [x] Add repository filtering and reuse the confirmation and send pipeline.
- [x] Add header actions and scoped regression tests.
- [x] Update the Space guide.
- [ ] Coordinator: full gates and fixture screenshots.
