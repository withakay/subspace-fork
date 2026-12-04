# Quiet refresh and shared detail header

## Intent and scope

Extract generic Framework support from fork change 0039, using `2b0abaae`
as a reference, onto public base
`7a4889657c47528c5c38ed44339b42f279b2fe97`.

## Specification

- Keep valid data mounted during background reads and transient failures.
  Replace equal models only when their value changes.
- The owner rejects stale results and clears data across account, scope
  or access changes.
- Frames and inspectors use one detail header. It shows kind and a readable
  subtitle, navigation, refresh, external Open, Add to chat, optional actions
  and Close. Busy refresh cannot issue a duplicate read, including in overflow.
- A refresh turns its own glyph. Remove the shell's busy underline and
  duplicate status-bar spinner, but keep existing product activity marks.

## Delivery and dependencies

Add `refresh::Refreshing`, `set_if_changed`, change-reporting list setters,
inspector-only row stepping, `ListDashboard::refresh_detail`,
`list::detail_actions`, `PanelActions` builders and `Inspector::detail_header`.
Add gallery states and headless tests. Keep existing inspector sizing and
the newer glass and joined-lozenge geometry.

The component has no dependency on DetailList or the PR-inspector change
0026. Product-specific loader changes, render-count capture instrumentation
and PR-inspector adoption are not imported. Spaces must adopt retained-data
state and their own detail refresh method separately. This extraction does
not claim that every product loader is quiet.

`ListState::set_groups` and `set_status` now return `bool`; callers that
explicitly require a unit-returning callback must discard the result.
`StatusFacts::loading` is removed. These public API changes require the
normal next minor release; Release Please owns version updates.

## Verification

Tests cover retained allocation for pending and equal reads, changed and
failed responses, initial retry and scope reset, list selection and scroll,
inspector-only navigation, readable subtitles, shared inspector rendering
and busy refresh in both inline and overflow controls.

GUI capture is paused at the owner's request. Screenshots and product
loader adoption remain outside this candidate.

The dashboard, gallery and shell library suites pass together on GPUI Kit
0.11.0. Architecture, documentation links, unused dependencies and the
rustqual baseline check pass. The extraction uses two build jobs, no
incremental compilation and no debug information.
Clippy passes for all targets of the three affected crates with warnings
denied.

The full workspace `make check`, packaging and pre-push gate have not run.
This is a local candidate, not release or PR clearance.
