# PR state pill, keyboard selection and full inspector

## Intent

Prepare the approved pull request inspector extraction on the pinned public
base. Keep the state label readable, select pull requests with the arrow
keys, and let an app opt into the existing full detail body.

## Specification

- State retains its label and adds its GitHub glyph and theme tone.
- Down and Up select visible pull requests, skipping repository headers and
  folded rows. An open page stays open as its selection changes.
- The default inspector remains the summary. `Github::set_full_detail`
  selects the full detail body without adding a setting or changing storage.
- Full detail reuses the existing properties, reviewers, actions, composer,
  checks, description and activity. It does not duplicate footer actions.

## Delivery

The shared pill, property hook and glyph slot are recorded in the
[Framework change](../../../../subspace-framework/docs/changes/prs-state-pill/README.md).
This extraction keeps the public base's summary checks sections. It does
not require collapsible detail lists, segmented controls, quiet-refresh
changes or a new inspector header.

The owner requested two logical commits, one for this extraction and one
for its dependent typography change. The first therefore includes the
Framework helpers and their PRs consumer together.

## Board checklist: github

- Identity, product registration, artwork and process ownership are unchanged.
- The existing workspace, text edge, strips, navigator positions, dock
  preferences, toolbar and status hooks remain in use.
- `ListDashboard::prop_pill` and `list::glyph_slot` use the shared treatment.
  The shared pill's Component gallery card demonstrates all four states.
- Arrow actions use the Space's key context and `list::update`, so existing
  selection loading still runs. Help lists the new keyboard behaviour.
- Menus, dialogs, settings, credentials, experiments, cache, refresh, search,
  tools, chat context, notifications, contracts, links and logging are
  unchanged. No new integration is needed in these areas.
- Pure state and navigation tests and headless interaction tests accompany
  the extraction.
- Screenshots are pending. The owner paused GUI capture; do not mark this
  candidate ready for a PR until fixture captures and required checks pass.

## Tasks

- [x] Extract the shared pill, property hook and glyph slot.
- [x] Extract keyboard selection and optional full detail.
- [x] Keep unrelated detail-list and refresh/header changes out.
- [ ] Complete verification and fixture captures before publication.

## Local verification

- PRs library tests: 284 passed, including headless inspector and keyboard tests.
- Framework pill tests: 3 passed, including default-token contrast.
- Framework list tests: 23 passed.
- Component gallery sample tests: 19 passed.
- Architecture, format, documentation and quality checks passed in both projects.

The pinned Rust toolchain reports a missing LLVM library when stripping
debug information. The test commands still exit successfully. Full
`make check`, screenshot evidence and publication reviews remain pending.
