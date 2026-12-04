# Group heading glyph alignment

## Intent

Keep fold arrows and leading icons aligned with the first heading line when
a group name wraps or its font size changes. The owner approved this
bounded Framework change.

## Spec

- Fold arrows and both default and Space-supplied icons use the first
  heading line's centre, not the wrapped paragraph's centre.
- The alignment follows the configured heading size and inherited line height.
- Row-sized headings retain their existing font size. Unwrapped item rows
  retain their existing height.
- Selection, folding, keyboard navigation and context menus keep their
  existing handlers.

## Delivery

Use a private stateless layout slot that resolves the heading line height
from the window's text style. Keep the child icon and arrow at their
existing sizes. The pixel font size comes from the existing typography
setting, not a new offset. No public API or dependency changes.

## Tasks

- [x] Place group arrows and leading icons in first-line slots.
- [x] Add headless geometry tests for wrapped large headings, default glyphs,
  custom icons, row-sized headings and unwrapped item height.
- [x] Extend the existing `list::render` gallery fixture with a long heading
  and a custom leading icon.
- [ ] Coordinator runs focused tests and full Framework gates.
- [ ] Coordinator supplies isolated capture evidence after the host capture pause.
