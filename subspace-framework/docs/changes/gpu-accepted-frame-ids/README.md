# Accepted GPU frame identities

## Intent

A Space needs to match an overlay or hit-test snapshot to the scene accepted
for display, rather than to a newer scene still queued for rendering.
This change adds generic submission identities without changing GPU output.

## Spec

- `submit_scene` returns an opaque, cloneable `FrameId`. `set_scene` remains
  source-compatible and discards that ID.
- The worker adopts the ID only when it accepts the scene type. Successful
  publication carries that ID and the actual `FrameInput` together.
- The view adopts metadata together with the image or IOSurface. It rejects
  older and duplicate counters and all publications after renderer failure.
- `accepted_frame` retains the last accepted identity across viewport
  changes. `presented_frame` hides incompatible size and scale. Surface
  targets may have one pixel of even-side padding.
- Observers see viewport invalidation and replacement without an idle loop.
- Explicit headless probes use the normal event and acceptance path.
  They are available only for tests and the existing `test-support` feature.

## Delivery

The base is public main at `7a4889657c47528c5c38ed44339b42f279b2fe97`.
Patch 0052 is separable from native Metal layer patch 0051. The existing
worker already publishes successful images and IOSurfaces through
`WorkerEvent::Frame`. Metadata travels in that event, so no native view,
Metal layer, layer command, output variant or platform dependency is needed.
The buffer reservation, backpressure retry, image retirement and surface
painting code remain in place. No manifest or lockfile changes are needed.

The public types have private fields. Snapshot contents and retention stay
with the owning Space. The [integration guide](../../board-integration.md#gpu-submission-identity-for-overlays)
documents the additive API and its publication boundary.

Unlike an ID-only comparison, paint-time invalidation compares whether a
compatible frame exists. This also notifies observers for a publication
that predates the first scene and therefore has no submission ID.
Viewport matching uses the existing target-size calculation. Only surfaces
allow even-side padding; a one-pixel image resize invalidates coordinates.

## Tasks

- [x] Add generic scene IDs and publication metadata on existing outputs.
- [x] Preserve `set_scene` and expose accepted and viewport-valid readers.
- [x] Add headless tests for delayed, duplicate and post-failure rejection,
      viewport invalidation, observer notifications and explicit probes.
- [x] Check typed scene adoption and metadata on both existing output paths.
- [x] Run targeted tests, formatting, Clippy and repository documentation checks.
- [x] Run quality checks and commit hooks before the local commit.

## Verification

Verification uses targeted jobs with a maximum of two Cargo jobs,
debug information disabled and incremental compilation disabled.
The full workspace gate and packaging are outside this disk-bounded local
port. No GUI, push or pull request is part of this change.

- `cargo test -p subspace-dashboard --lib --features gpu-view,test-support
  --locked gpu_view:: -- --test-threads=2`: 45 passed, none failed or ignored.
- Mutation check: temporarily changing the rejection comparison from `<=`
  to `<` made the delayed/duplicate publication regression fail on its ID
  assertion. Restoring `<=` returned all 45 tests to green.
- Architecture checks pass. Board documentation and index checks pass.
- The quality gate passes at 100%, with no new findings in the changed code.
- `cargo clippy -p subspace-dashboard --features gpu-view,test-support
  --all-targets --locked -- -D warnings` passes.
- Dashboard doctests pass: one passed, three existing ignored examples.
- Both worker output tests pass with `--nocapture`, with no adapter-skip
  messages. This exercises surface backpressure and readback publication.
- Commit hooks pass, including formatting, secret and private-term checks.
- The toolchain emits non-fatal `rust-objcopy` warnings about a missing
  `libLLVM.dylib` during debug stripping. Builds and tests still succeed.
