# Contributing to eloui

Thanks for your interest in contributing! This document covers the basics for
getting a change in.

## Project layout

- `crates/eloui` — the component library. Public API lives in
  `src/view/` (Xilem views) backed by widgets in `src/widgets/` (Masonry
  widgets), plus `src/theme/` integration.
- `crates/eloui_theme` — theme tokens, typography, metrics and reactive
  theme storage. No Xilem views here.
- `crates/eloui_icon` — the `IconSource` contract only.
- `crates/eloui_icons` — a small bundled Lucide icon set implementing
  `IconSource`.

## Adding a widget

Most components come in pairs:

1. A **widget** in `crates/eloui/src/widgets/<name>.rs` — a Masonry widget
   that owns interaction, layout, painting and accessibility.
2. A **view** in `crates/eloui/src/view/<name>.rs` — the Xilem-facing builder
   API (`snake_case` constructor + chained builders + theme resolution via
   `eloui_theme`).

Export both from the respective `mod.rs`. Follow the conventions of a
similar existing widget (e.g. `button` for actions, `text_input` for input,
`popover` for overlays).

Every widget should:

- Expose `Role`, `disabled` state, and relevant state (`toggled`,
  `selected`, `expanded`, values) through `accessibility()`.
- Invalidate accessibility when state changes (`set_*` methods should call
  `request_accessibility_update()` when the node depends on the value).
- Have interaction tests using the Masonry test harness (see existing
  `widgets::<name>::tests::interaction` modules).
- Have a runnable example under `crates/eloui/examples/<name>.rs` wrapped in
  `scroll_area` so content is never clipped.

## Before opening a PR

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
```

CI runs exactly these checks on every PR.

## Conventions

- Commit messages: `feat:`, `fix:`, `docs:`, `chore:` prefixes with a short
  imperative summary (see `git log` for style).
- Rust edition 2024, rust-version 1.100 — keep compatibility.
- No new dependencies without discussion in an issue first.
- Icons: prefer `eloui_icons::Icon` or ask users to bring their own
  `IconSource`; do not inline SVG path data in widgets.

## Reporting bugs / requesting features

Open an issue describing the problem or the widget you need. For widgets,
mention the closest existing component and the expected behavior.
