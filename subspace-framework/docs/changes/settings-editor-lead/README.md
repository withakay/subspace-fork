# Space settings lead content

## Intent

Show a Space's non-secret connection status before its connection fields
without creating a second settings editor or changing Save and Cancel.
The owner approved this bounded Framework change.

## Spec

- `BoardSettingsEditor::lead` returns optional content, absent by default.
- The host places it after Background updates and before connection fields.
- The lead uses the retained editor's cached state, enabled state and
  notifications. Neither renderer performs I/O or exposes saved secrets.
- Existing snapshot, validation, persistence and cancellation paths stay intact.

## Delivery

Extend the existing type-erased editor and compose the lead into the host's
Space page. This is an additive API with a default trait implementation.
No product or service integration is included.

## Tasks

- [x] Add the optional lead hook and host placement.
- [x] Document the hook and integration checklist.
- [x] Add headless geometry coverage for Background updates, lead, secret
  input and regular editor order.
- [ ] Coordinator runs the focused tests and full Framework gates.
- [ ] Coordinator supplies isolated capture evidence after the host capture pause.
