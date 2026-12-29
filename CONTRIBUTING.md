# Contributing to eloui

Thanks for your interest in contributing! This document covers the basics for
getting a change in.

## Project layout

The workspace separates low-level widgets, theme tokens and high-level views:

- `crates/eloui_base` — the base layer and standalone Masonry widget crate.
  It owns widget implementations (`src/widgets/`) plus the style primitives
  they consume (`src/style.rs`: `FocusRing`, `TextStyle` and default widget
  styles). It must not depend on `eloui_theme`, Xilem views or component-icon
  crates.
- `crates/eloui_theme` — semantic theme tokens, typography, metrics and
  reactive theme storage. It builds on `eloui_base`'s style primitives and
  re-exports them, but contains no widgets or Xilem views.
- `crates/eloui` — the component library and integration layer. Public Xilem
  views live in `src/view/`. Each view resolves its component theme through
  `eloui_theme` and passes the resolved colors, typography, focus ring and
  metrics to the corresponding widget from `eloui_base`.
- `crates/eloui_icon` — the `IconSource` contract only.
- `crates/eloui_icons` — a small bundled Lucide icon set implementing
  `IconSource`.

In short: **widgets belong in `eloui_base`, theme tokens in `eloui_theme`,
and views plus theme-to-widget integration in `eloui`.** The integration test
`crates/eloui/tests/architecture.rs` enforces these boundaries automatically.

## Adding a widget

Most components come in pairs:

1. A **widget** in `crates/eloui_base/src/widgets/<name>.rs` — a Masonry
   widget that owns interaction, layout, painting and accessibility. Keep it
   independent from `eloui_theme`: accept explicit style structs or
   `eloui_base::style` primitives so it remains usable standalone.
2. A **view** in `crates/eloui/src/view/<name>.rs` — the Xilem-facing builder
   API (`snake_case` constructor + chained builders + theme resolution via
   `eloui_theme`). The view derives the widget's style structs from the active
   theme and passes them into `eloui_base`.

Export the widget and any public style types from
`crates/eloui_base/src/widgets/mod.rs`; export the view and its component
theme from `crates/eloui/src/view/mod.rs`. Follow the conventions of a similar
existing widget (e.g. `button` for actions, `text_input` for input, `popover`
for overlays).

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
