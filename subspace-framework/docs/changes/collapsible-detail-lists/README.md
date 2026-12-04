# Collapsible detail lists

## Intent and scope

Extract the residual generic DetailList from fork change 0035, using
`022417a7` as a reference. The owner authorised this extraction onto public
base `7a4889657c47528c5c38ed44339b42f279b2fe97`.

Keep the public joined lozenges from #76 unchanged. Do not import the PR
inspector from change 0026.

## Specification

- A list header is a native disclosure button with its title and count.
- Lists longer than three items start folded. A Space's nonnegative
  whole-number `detail.collapse-after` setting overrides that threshold.
- Click, Enter and Space toggle the list. The choice survives refreshes of
  the same subject and resets when the subject changes.
- Folded children are not mounted. The caller owns scrolling and uses a
  virtualised child for large collections.

## Delivery and dependencies

Add the standalone component, headless tests, gallery fixtures and catalogue
entry. There is no dependency on other fork changes. PR-inspector adoption
is deferred to the separate inspector extraction; no product code changes.

## Verification

Tests cover threshold boundaries, setting validation and scope, disclosure
semantics, leading-edge alignment, pointer and keyboard activation, and a
subject change. GUI capture is paused at the owner's request; visual
evidence remains outstanding.

The five focused `detail_list` tests pass on GPUI Kit 0.11.0. The
documentation-index and Space-guide checks pass. The toolchain emits a
`rust-objcopy` warning about a missing `libLLVM.dylib` while stripping
debug information; it does not prevent the test binaries from running.
