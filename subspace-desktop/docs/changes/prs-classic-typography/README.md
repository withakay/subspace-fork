# Full inspector typography

## Intent

Match the Classic list panel's typography when an app enables the full PR
inspector, without changing the default summary or the diff composer panel.

## Specification

- The full inspector title uses the configured heading family and size.
- Full-detail PR rows use compact trailing metadata. The review and check
  slots stay fixed; other fields use their trimmed text width.
- Summary mode retains its existing row metadata. The diff panel keeps its
  existing title size and font treatment.

## Delivery

This depends on the [full inspector extraction](../prs-state-pill/README.md).
It reuses `heading_font`, `Tokens::heading_size`, `ListDashboard::row_trailing`
and the shared glyph-slot width. No shared header or refresh changes are
needed. The source patch's unrelated test-credential adjustment is excluded.

The existing `github` registration, workspace, key bindings, data access,
settings, cache, contracts and tools are unchanged. No new Framework
component is introduced.

## Tasks

- [x] Use the heading role only in the full inspector.
- [x] Use compact metadata only for PR rows in full-detail mode.
- [x] Add headless heading-size and mode-switching regression tests.
- [ ] Capture fixture screenshots when the owner resumes GUI capture.
- [ ] Run full project gates and publication reviews before a PR.

## Verification

The heading regression test fails before the full inspector uses its
heading-role renderer. After the change, all 286 PRs library tests pass,
including the heading-size, fixed status-slot and mode-switching checks.
Desktop architecture, format, documentation and quality checks pass.

The metadata renderer has a narrow test-quality annotation because the
static call graph cannot follow the `ListDashboard` renderer callback.
The headless mode-switching test renders the actual rows and checks their
status-slot bounds.

The pinned Rust toolchain still warns about a missing LLVM library during
debug-info stripping; the test command exits successfully. GUI capture and
full project gates remain pending.
