# PRs state pill, arrow keys and full detail

## Intent

The PRs Space should show a pull request's state the way GitHub does, let
the arrow keys move to the next pull request, and let an app show the full
detail in the inspector.

## Spec

- The board kit's `Pill` gains an optional glyph and `Pill::state`, which
  draws the tone as the glyph and a one-pixel outline and the label in the
  foreground, for 4.5:1 text and a 3:1 outline.
- `ListDashboard::prop_pill` draws a panel property as a status pill.
- A row's leading glyph sits in a fixed slot (`list::glyph_slot`), so titles
  line up whatever the glyph's width.
- The PRs Space draws the State as GitHub's state pill: Draft grey, Open
  green, Merged purple, Closed red, with the text kept.
- Down and Up step to the next or previous pull request, past repository
  headers.
- `Github::set_full_detail` shows the full detail panel in the inspector.

## Delivery

PRs tests cover the arrow keys past repository headers, the full detail in
the inspector and the glyph slot. The Component gallery's `Pill` card shows
the state pill with a glyph.

Extracted onto the pinned public base without the segmented-lozenge and
collapsible-detail-list change. The summary inspector keeps its existing
checks sections. The full inspector reuses the existing detail body.
No quiet-refresh or shared inspector-header changes are included.

This is local candidate preparation only. GUI capture is paused by the
owner. Screenshots, full project checks and PR review clearance are still
required before publication.

## Tasks

- [x] `Pill` glyph and state, `prop_pill`, `glyph_slot`.
- [x] PRs state pill, arrow keys and full detail.
- [x] Component gallery card.
- [ ] Capture before and after states with fictional fixtures when capture resumes.
