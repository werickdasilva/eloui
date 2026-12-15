# eloui_theme

Theme foundation for the `eloui` ecosystem.

This crate contains the design tokens and the extension protocol shared by all
widgets, whether they live in `eloui` or in third-party crates:

- `ColorScheme`: semantic color roles.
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
