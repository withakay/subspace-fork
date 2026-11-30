# TSX Spaces developer mode

Back to the [change records](../README.md).

## Intent

A person should be able to write, test and run their own TSX Space as an
unsigned draft inside the app, with an agent's help, without a draft being
able to escape its folder, run native code or reach the network.

## Spec

- Settings › TSX Spaces gains **Developer mode**, off by default.
- On, the Space lists owner-only drafts in `tsx/drafts/` (app ID
  `draft.<name>`, release key `unsigned`, with their own storage and
  grants). A signed package's verified source shows read-only with
  **Fork to draft**.
- A draft is edited in GPUI Kit's code editor, tested and built with the
  `nsh` CLI and hot reloaded, with an Output inspector.
- The `tsx_read` and `tsx_write` agent tools exist only in developer mode and
  never touch packages, grants, roots or settings. Writing, testing and
  building need a person's approval in the app.
- A draft guard keeps drafts TS-only: an allow-listed `nsh.json`, no Rust,
  Cargo, mise or package files, imports only of nsh or the draft, and no loop
  in a shader's naga module.
- nsh runs with a cleared environment under macOS's `sandbox-exec`. Where
  there is no sandbox, a draft does not run.
- `nsh-platform-gpui` gains its `shader` feature, with a shader draft
  template.
- The desktop architecture check lets only the TSX Space include data from
  `tsx-spaces/system-monitor` (`SHARED_DATA_EXEMPTIONS`), so the system
  monitor template and the tool examples cannot drift from that package.

## Delivery

TSX Space tests cover the guard's refusals, the sandbox profile, the fake nsh
builds and tests, the agent tools' approval and the drafts' storage. The
change needs its own security review, and a maintainer's approval of the
architecture-check exemption, before it is proposed upstream.

## Tasks

- [x] Drafts, the guard and the sandbox.
- [x] The studio: source view, editor, Output and the draft actions.
- [x] The agent tools and their approval.
- [ ] Security review.
- [ ] Maintainer approval of the architecture-check exemption.
