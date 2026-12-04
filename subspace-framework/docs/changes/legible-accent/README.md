# Legible accent treatments

## Intent and scope

Extract remaining generic contrast work from fork change 0041, with
`a47cc456` as a reference, onto public base
`7a4889657c47528c5c38ed44339b42f279b2fe97`.

Keep the newer glass selection from #75 and the joined-lozenge API,
dimensions, tint, corners and divider ownership from #76.

## Specification

- Accent text and labelled glyphs keep 4.5:1 contrast. Accent outlines and
  focus borders keep 3:1, after compositing their actual backgrounds.
- Passing colours stay unchanged. Failing colours move towards strong
  text, then black or white. If no candidate passes every background,
  choose the best worst-case contrast and let theme lint report the failure.
- Apply the rule to external links, menu checks and stars, navigator titles
  and focus, flat navigation selection and counts, chosen lozenge labels
  and outlines, and flat or glyph-latched toolbar buttons.
- Keep glass material, hover behaviour, rims, shadows and control geometry.

## Delivery and dependencies

Reuse the switch colour algorithm through `contrast::legible`. Add
`accent::Mark`, `marks` and `theme_marks` so rendering and lint use the
same colour descriptions. Apply theme density and tone overrides when
linting bundled variants. No dependencies or theme files change.

This work has no dependency on the PR inspector, DetailList or quiet-refresh
APIs. It follows the quiet-refresh commit in this branch only to keep
overlapping toolbar edits separate and ordered. Existing component gallery
cards exercise the corrected colours; navigation also includes a deliberately
faint flat accent fixture.

## Verification

Unit tests cover passing and faint accents, tone overrides, invalid theme
documents and preservation of glass material and joined dimensions. Host
theme lint measures every bundled variant without fixing the catalogue size
in the test. Existing lozenge and switch tests retain their contrast checks.

GUI capture is paused at the owner's request. Visual evidence is outstanding.

The dashboard, gallery and shell library suites pass together on GPUI Kit
0.11.0, including the bundled-theme lint. Architecture, documentation links,
unused dependencies and the rustqual baseline check pass. No baseline or
theme file was changed to obtain a passing result.
Clippy passes for all targets of the three affected crates with warnings
denied. The toolchain still emits a non-fatal `rust-objcopy` warning about
missing `libLLVM.dylib` while stripping debug information.

The full workspace `make check`, packaging and pre-push gate have not run.
This is a local candidate, not release or PR clearance.
