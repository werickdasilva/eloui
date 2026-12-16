# eloui_theme

Theme foundation for the `eloui` ecosystem.

This crate contains the design tokens and the extension protocol shared by all
widgets, whether they live in `eloui` or in third-party crates:

- `ColorScheme` and `ColorRole`: semantic color roles such as `primary`,
  `secondary`, `success`, `warning`, `error`, and their `on_*` and
  `*_container` variants.
- `TextTheme`: typography scale with colors derived from `ColorScheme`.
- `Spacing` and `Radius`: global metric scales.
- `FocusRing`: keyboard focus ring token.
- `ThemeData`: immutable, fully resolved theme snapshot.
- `ThemeStore`: reactive `Resource` that keeps the current theme available to
  the view tree.
- `ThemeExtension`: typed programmatic overrides.
- `ComponentTheme`: protocol each component uses to derive its own theme from
  `ThemeData`.

## Basic usage

```rust
use eloui_theme::{ThemeData, ThemeStore};
use xilem::core::provides;

struct AppState {
    theme: ThemeStore,
}

let state = AppState {
    theme: ThemeStore::new(ThemeData::dark()),
};
```

At the application root:

```rust
provides(
    |state: &mut AppState| state.theme.clone(),
    app_logic,
);
```

Changing the theme at runtime:

```rust
state.theme.set(ThemeData::light());
```

Because the `ThemeStore` in the environment is stable, the next rebuild
observes the new theme. This works around the Xilem 0.5 limitation where
`provides` does not re-run its initializer on rebuild.

## Overriding individual tokens (`copyWith` style)

Rust has no optional named parameters, so the `copyWith` pattern is expressed
with chainable `with_*` methods that consume and return a modified copy.

`TextStyle` can change any individual field without rebuilding the whole style:

```rust
use eloui_theme::{FontWeight, TextVariant, ThemeData, palette};

let theme = ThemeData::dark();
let body = theme
    .text_style(TextVariant::BodyMedium)
    .with_font_size(18.0)
    .with_font_weight(FontWeight::BOLD)
    .with_line_height(26.0)
    .with_letter_spacing(0.5)
    .with_color(palette::PURPLE_600);
```

`TextTheme::with_style` replaces one role and keeps the rest of the type scale,
while `ThemeData::with_text_style` does the same on a theme snapshot:

```rust
let custom_theme = theme
    .clone()
    .with_text_style(TextVariant::BodyMedium, body);
```

Structs with public fields can also use Rust's struct update syntax directly:

```rust
use eloui_theme::ColorScheme;

let scheme = ColorScheme {
    primary: palette::PURPLE_600,
    ..theme.color_scheme().clone()
};
let themed = theme.with_color_scheme(scheme);
```

## Semantic colors

`ColorScheme` exposes CSS/daisyUI-style roles such as `primary`, `secondary`,
`tertiary`, `success`, `warning`, and `error`, together with their foreground
(`on_*`) and container (`*_container`) variants. Components should consume
roles through the theme rather than raw palette constants:

```rust
use eloui_theme::{ColorRole, ThemeData};

let theme = ThemeData::dark();
let background = theme.color(ColorRole::Primary);
let foreground = theme.color(ColorRole::OnPrimary);
```

To replace one role, use `ColorRole` with `with_color`. This is the
`ColorScheme` equivalent of a `copyWith` call and leaves the other roles
untouched:

```rust
use eloui_theme::{ColorRole, ThemeData, palette};

let themed = ThemeData::dark().with_color(ColorRole::Primary, palette::PURPLE_600);
```

At the widget level, `TextView::color_role(...)` resolves a role from the
active `ThemeData` and falls back to `ColorScheme::default()` when no theme is
provided:

```rust
use eloui::{theme::ColorRole, view::text};

let secondary = text("Secondary text").color_role(ColorRole::Secondary);
let error = text("Something went wrong").color_role(ColorRole::Error);
```

## Creating a component theme

Component themes live next to their widget or in an extension crate. Implement
`ComponentTheme` and mark the type as `Resource` to allow direct subtree
overrides:

```rust
use eloui_theme::{ComponentTheme, ThemeData};
use xilem::core::Resource;

#[derive(Clone, Debug, PartialEq)]
pub struct CardTheme {
    pub background: xilem::Color,
}

impl Default for CardTheme {
    fn default() -> Self {
        Self {
            background: eloui_theme::ColorScheme::default().surface_container,
        }
    }
}

impl ComponentTheme for CardTheme {
    fn from_theme_data(theme: &ThemeData) -> Self {
        Self {
            background: theme.color_scheme().surface_container,
        }
    }
}

impl Resource for CardTheme {}
```

Inside the view's `build`/`rebuild`:

```rust
let theme = eloui_theme::resolve_component(ctx, self.theme.as_deref());
```

The resolution order is: explicit per-instance theme, direct `Resource` in the
environment, extension registered on `ThemeData`, theme derived from
`ThemeData`, then `Default`.

## Status

The following are not part of this crate yet:

- external theme loading (JSON/TOML);
- VS Code theme import;
- palette generation from a seed color (HCT);
- operating system theme detection.
