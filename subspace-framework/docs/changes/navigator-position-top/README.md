# Navigator at the top

## Intent

A person who wants the full width for a Space's list and detail should be
able to put the navigator in one strip above the panes instead of a side
column, in every Space, without any Space changing.

## Spec

- Settings › Layout › Navigator position offers Side or Top, saved as
  `layout.navigator-position`, Side by default, and is a draft until Save.
- At the top, `Workspace` draws no side column and puts the navigator in one
  strip-height row across the list and detail panes.
- The navigator flattens to a radio group of lozenges in draw order: section
  labels show as captions, header actions and the footer sit at the trailing
  edge, and the title names the group without showing.
- Left and Right move the focus between lozenges and stop at the ends;
  Enter or Space chooses, so moving past a view does not load it.
- `lozenge::LozengeGroup` is a radio group of pill buttons with optional
  glyphs, counts and disabled choices, with its Component gallery card.
- A chosen lozenge has an accent fill and an accent label held to 4.5:1.

## Delivery

Board-kit tests cover the flattened navigator, the arrow keys, the tab stop
and the lozenge contrast on light and dark themes. Shell tests cover the
Settings draft. The design guide, UI components catalogue and board
checklist describe it. The side stays the default, so nothing changes until
a person chooses Top.

## Tasks

- [x] `navigator_position` and the Settings switch.
- [x] The top strip and `LozengeGroup`.
- [x] Component gallery card, design guide, catalogue and board checklist.
