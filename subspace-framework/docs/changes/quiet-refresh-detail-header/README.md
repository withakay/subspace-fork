# Quiet refresh and one detail header

## Intent

A refresh should not make what is on show flicker, blank or jump, and every
detail panel and inspector should share one header with the same controls.

## Spec

- A refresh keeps what is shown and redraws only for a change:
  `refresh::Refreshing` and `refresh::set_if_changed` hold loaded content,
  and the `ListState` setters report whether anything changed.
- Reload is the only progress sign and turns its own glyph
  (`IconButton::spins_glyph`). The busy underline under the toolbar and the
  status bar's loading state go. An app that shows activity in its toolbar
  mark keeps it.
- One detail header (`panel::header_strip`, `Inspector::detail_header`,
  `list::detail_actions`, `list::board_callback`,
  `ListDashboard::refresh_detail`) has previous, next, Refresh, Open and
  Close, and a subtitle that never shows an opaque key.
- The inspector takes the detail panel's width rules: at least 320 px and at
  most 75 % of the window.
- A capture `renders:<name>` step counts window renders.
- The PRs, Copilot Agents and Actions Spaces follow the rule and use the
  header.

## Delivery

Board-kit tests cover `Refreshing`, `set_if_changed`, the header's subtitle
and controls. Space tests cover the header in each inspector. Design guide
rules 12 and 13 state both.

## Tasks

- [x] `refresh`, the setters and Reload's glyph.
- [x] The shared detail header and the inspector's width.
- [x] PRs, Copilot Agents and Actions.
- [x] Design guide and UI components catalogue.
