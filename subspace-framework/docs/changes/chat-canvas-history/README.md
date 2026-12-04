# Chat canvas history

## Intent

Keep earlier canvas results available after an agent revises the same canvas
instance in response to another user message. This is a generic Framework
change, with no product configuration or service dependency.

The owner authorised the standalone port on the pinned public base, with
scoped checks and a local commit. Full gates remain with the coordinator.

## Spec

- The latest revision of an instance after each durable user message has one
  transcript card. Steering is a user message; assistant turns are not.
- A card selects its own version locally. Earlier cards never select a later
  revision by mistake. Hidden canvases have no highlighted card.
- Close removes the selected version. A provider close removes all open
  versions of that instance.
- Live notifications, cold restore and stream recovery use the same journal
  positions. Recovery does not count replayed user messages twice.
- Older journals and single open snapshots still restore without a migration.
- Pending opens and remembered versions retain the existing bounded limits.

## Delivery

The agent runtime queues compiled provider results until the ordered SDK
canvas notification arrives. It publishes durable user-message IDs first.
History replay derives row positions and the latest input per instance and
message. The chat tab owns presentation history keyed by instance and turn.

The port retains the pinned base's failure and watchdog flow. It adds queue
cleanup on chat close and recovery, then restores the SDK's open canvases.
Chat events, stream handling and pending canvas results have separate modules
so the imported code adds no module-size or cohesion findings.
There are no dependency, release, identity or product changes.

Adding `Canvas::turn` changes exhaustive struct construction for downstream
callers. New `ChatEvent` variants also affect exhaustive matches. Include
these API changes in the next normal Framework release.

The existing `shell::chat_canvas` gallery card still links its shared
components, because Spaces cannot depend on host chat. Its description now
names message-scoped cards. Real canvas fixtures and interactions are in the
host chat's headless tests, not a second renderer in the gallery.

## Tasks

- [x] Port generic canvas versions, cards and journal restoration.
- [x] Reconcile the runtime notification queue with the pinned public base.
- [x] Add focused coverage for old snapshots, ordering, bounded queues,
  revisions, steering, lag recovery and card selection.
- [x] Update the agent chat guide and gallery description.
- [ ] Coordinator runs the full project gates and release review checks.
- [ ] Coordinator captures fixture screenshots after the host capture pause.

## Verification

The focused command is:

```sh
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 \
mise exec -- cargo test -p subspace-agent -p subspace-chat \
  --features subspace-agent/copilot --locked canvas -- --test-threads=2
```

The host tests use GPUI's headless test context. No application or capture
build is launched. Screenshots and full gates are deliberately not claimed
by this local implementation.

The architecture and documentation-index checks pass. The rustqual findings
are identical to the pinned base's 84 existing findings; no baseline was
changed. The staged-change hooks pass, including formatting, secrets,
private terms and file hygiene.

The focused Copilot-enabled run passes 19 agent tests and 16 chat tests.
The same canvas filter with `--no-default-features` passes 10 agent tests.
The toolchain reports a non-fatal `rust-objcopy` warning because
`libLLVM.dylib` is missing; both test commands exit successfully.
