# Legible accent

## Intent

Where the accent marks a state or reads as text, it should stay legible on
every surface, also for a theme whose accent is faint on its own
surfaces, such as a yellow accent in a light theme.

## Spec

- `contrast::legible` is one implementation for switch tracks, lozenges and
  accent marks, with `TEXT_CONTRAST` (4.5:1) and `NON_TEXT_CONTRAST` (3:1).
- `Tokens` gains `backdrop`, `legible`, `accent_text` and `accent_outline`.
- The `accent` module lists every accent mark (`accent::marks`) with its
  composited backgrounds and minimum, and measures a theme document
  (`accent::theme_marks`).
- The current Space capsule's label, ring and count, a lozenge group's
  chosen segment, latched toolbar glyphs, links, the navigator's title and
  focus ring, menu checks and the Canvas gallery label draw from it.

## Delivery

A host test lints every bundled theme with `accent::theme_marks`. Board-kit
tests cover a fictional yellow-accent theme. Design guide rule 14 and the UI
components catalogue state the rule.

## Tasks

- [x] `contrast::legible` and the token methods.
- [x] The accent marks and the theme lint.
- [x] Design guide and catalogue.
