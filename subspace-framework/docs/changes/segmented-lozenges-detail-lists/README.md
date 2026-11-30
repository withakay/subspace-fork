# Segmented lozenges and collapsible detail lists

## Intent

A row of lozenges should read as one control, and long lists in a detail
pane or inspector, such as reviewers, checks or sessions, should fold so the
detail stays readable.

## Spec

- `lozenge::LozengeGroup` draws joined segments in one `line` outline that
  selection does not change. The first segment has the pill's rounded left
  end and the last its rounded right end (`Ends::of`); one segment alone is a
  whole pill. The chosen segment takes the accent fill and a label held to
  4.5:1.
- A navigator at the top draws each run of rows between section labels as
  one group.
- `detail_list::DetailList` is a disclosure header (title, count, chevron,
  expanded state) over a list. Above `DEFAULT_COLLAPSE_AFTER` (3) items it
  starts collapsed, unless the Space's config file sets
  `detail.collapse-after`. The choice lasts while the same item shows.
- The PRs Space (reviewers, checks and activity), Copilot Agents (sessions)
  and Actions (jobs) use it.

## Delivery

Tests cover the segment ends, the runs between section labels, the
collapse threshold and the kept choice. Component gallery cards, the UI
components catalogue, design guide rule 11 and the board checklist describe
both.

## Tasks

- [x] Segmented `LozengeGroup` and runs in the top navigator.
- [x] `DetailList` in the PRs, Copilot Agents and Actions Spaces.
- [x] Gallery cards, catalogue, design guide and board checklist.
