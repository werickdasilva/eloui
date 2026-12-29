# eloui

A themed UI component library for [Xilem](https://github.com/linebender/xilem)
applications built on [Masonry](https://github.com/linebender/xilem).

`eloui` provides ready-to-use, accessible views — buttons, inputs, selection
controls, overlays and feedback widgets — whose colors, typography and metrics
resolve from a single `ThemeData`, with live theme switching through
`ThemeStore`.

## Features

- **Themed components** — every widget resolves colors, text styles, spacing
  and focus rings from `eloui::theme::ThemeData` / `ColorScheme`.
- **Reactive theming** — `ThemeStore` lets the whole UI switch between light
  and dark schemes (or custom themes) at runtime.
- **Accessibility** — widgets expose AccessKit roles, states and actions;
  keyboard focus, `Escape` dismissal and screen-reader labels are built in.
- **Overlay primitives** — `Popover`, `Tooltip`, `Selector` menus and custom
  overlays share a common subwindow-based `Overlay` with flipping, clamping
  and outside-press dismissal.
- **Xilem-native views** — components are ordinary `WidgetView`s and compose
  with `flex_col`, `flex_row`, `sized_box` and friends.

## Quick start

```rust
use eloui::theme::{ColorRole, TextVariant, ThemeData, ThemeStore};
use eloui::view::{button, text};
use xilem::masonry::layout::Length;
use xilem::view::{CrossAxisAlignment, flex_col};
use xilem::{WidgetView, WindowOptions, Xilem};

struct State {
    theme: ThemeStore,
}

fn on_press(state: &mut State) {
    // handle the press
}

fn app_logic(state: &mut State) -> impl WidgetView<State> + use<> {
    let content = flex_col((
        text("Hello, eloui!").variant(TextVariant::HeadlineMedium),
        text("A themed button below.").color_role(ColorRole::OnSurfaceVariant),
        button("Press me").primary().on_press(on_press),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(12.0));

    xilem::core::provides(|state: &mut State| state.theme.clone(), content)
}

fn main() {
    let theme = ThemeStore::new(ThemeData::light());
    let base_color = theme.current().color(ColorRole::Surface);
    let app = Xilem::new_simple(
        State { theme },
        app_logic,
        WindowOptions::new("eloui demo"),
    )
    .with_default_base_color(base_color);
    // app.run_in(...);
}
```

See the [`examples/`](crates/eloui/examples) directory for runnable demos of
every component (`cargo run -p eloui --example button`, and so on).

## Components

| Category      | Views                                                                            |
| ------------- | -------------------------------------------------------------------------------- |
| Actions       | `button`, `icon_button`, `toggle_button`, `menu`, `tag`                            |
| Selection     | `checkbox`, `radio`, `radio_group`, `switch`, `selector`, `combobox`, `multi_select`, `list_view`, `button_group`, `toggle_button_group` |
| Navigation    | `tabs`, `link` (text link, optional icon or custom child view), `link_with`, `pagination`, `breadcrumbs` (link and separator trail) |
| Input         | `form_field` (label, helper and error composition), `text_input` (single-line, read-only and password modes), `text_area` (multiline), `slider`, `pin_input` (`otp_input` alias; segmented OTP / PIN) |
| Feedback      | `progress`, `progress_circular`, `spinner`, `alert_banner`, `badge`, `toast`,     |
|               | `empty_state`, `skeleton`                                                       |
| Containers    | `card`, `disclosure` (`accordion` alias)                                          |
| Data display  | `avatar`, `avatar_group`, `divider`, `text`                                       |
| Overlay       | `dialog`, `popover`, `tooltip`, `scroll_area`, `icon`                             |

Specialized builders complement the views above: `badge_dot`, `breadcrumb`,
`dialog_with`, `disclosure_with`, `divider_vertical`, `menu_item`,
`menu_separator`, `popover_with` and `tab`. Aliases (`icon_button`, `link_with`,
`multi_select`, `otp_input`, `progress_circular`, `radio_group`,
`toggle_button_group`, `accordion`) and the `avatar_group`, `button_group`,
`text` builders are listed in the table or demonstrated in the examples.

## Workspace crates

- [`eloui_theme`](crates/eloui_theme) — semantic color tokens, typography,
  metrics and reactive theme storage.
- [`eloui_icon`](crates/eloui_icon) — the `IconSource` contract implemented by
  icon-set crates.
- [`eloui_icons`](crates/eloui_icons) — a small bundled set of 44 stroke
  icons (Lucide, ISC) ready to pass to `icon(...)` and `.icon(...)` slots.
  Optional: any type implementing `eloui_icon::IconSource` works, so apps
  can ship their own icon set instead.

## License

Licensed under the [Apache License, Version 2.0](LICENSE).
