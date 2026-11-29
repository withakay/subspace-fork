# Failed-state actions for list Spaces

## Intent

A list Space that signs in through a CLI or another flow of its own should
offer that action where the failure shows, so a person can recover without
leaving the Space.

## Spec

- `ListDashboard::failed_actions` returns the Space's own actions for the
  failed state, before Retry (and Configure when no rows show). The first
  leads, and Retry steps back to neutral, so the state keeps one primary
  action. Empty by default.
- `ListDashboard::failed_note` returns a line under the failed state, such as
  the progress of a sign-in that one of those actions started. None by
  default.
- The refresh banner over retained rows shows the same actions.

## Delivery

Both hooks default to nothing, so no Space changes. What the Framework gives
a board lists them.

## Tasks

- [x] `failed_actions` and `failed_note` in the failed state and the banner.
- [x] What the Framework gives a board.
