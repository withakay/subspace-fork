# Search scope and excerpt styling

## Intent

Port candidate 0057 onto the public base. Let people search all cached Spaces
or a named Space and read code excerpts without changing result activation.

## Specification

Search starts with **All boards** selected. Enabled sources follow Space order.
The current Space stays visible but disabled when caching is off. The neutral
radio group scrolls horizontally and leaves room for Local rerank.

Recognised path metadata enables the existing syntax highlighter. Diff lines
keep their added or removed markers and use the corresponding theme colours.
Paired inline-code marks receive a neutral fill when syntax does not apply.
Plain or incomplete fragments stay plain. Highlight ranges respect UTF-8
boundaries and do not overlap. The result row remains the sole open action.

## Delivery

Extend the shared lozenge component with an opt-in neutral treatment and an
interactive gallery example. Preserve default and joined groups, including
their sizing, dividers, keyboard navigation and theme controls.
Neutral groups use a named constructor, like joined groups. Source-policy
input creation and gallery sample construction have separate helpers.

Keep search refresh generations, retained result selection and account
revalidation. Cache excerpt preparation per response and highlight palette;
invalidate it when either changes. No dependency or product configuration.

Scoped tests cover source order, default and selected scope, excerpt styles,
Unicode boundaries, neutral radio interaction and narrow header geometry.
The coordinator owns full gates and fixture screenshots. Host GUI capture is
paused, so visual evidence is still required before a PR is ready.

Verified with Rust 1.99.0 and GPUI Kit 0.11.0:

- `cargo test -p subspace-search-ui -p subspace-dashboard -p
  subspace-component-gallery-board --lib --locked`: Search UI 23 passed,
  Dashboard 837 passed and one existing performance probe ignored, gallery
  47 passed. This includes the existing joined-lozenge regressions.
- `scripts/check-architecture.py`, `scripts/check-docs-index.py` and
  `scripts/check-board-docs.py`: passed.
- `cargo fmt --all` and `git diff --check`: passed.
- `mise run quality`: passed with zero new findings and no baseline changes.

Both workspaces used this worktree's desktop target directory to reuse build
artifacts. The toolchain emits non-fatal `rust-objcopy` warnings about a missing
`libLLVM.dylib` when stripping debug information.

## Tasks

- [x] Port source choices and neutral lozenges without replacing joined groups.
- [x] Port safe excerpt styling and keep current search lifecycle behaviour.
- [x] Add regression tests, catalogue example and search documentation.
- [ ] Coordinator: full gates and fixture screenshots.
