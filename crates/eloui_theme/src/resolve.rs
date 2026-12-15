//! Helpers for reading the theme from the Xilem environment.

use std::sync::Arc;

use xilem::core::{Resource, ViewPathTracker};

use crate::{ComponentTheme, FocusRing, ThemeData, ThemeStore};

/// Reads a [`Resource`] value provided in the environment, if any.
///
/// This is an Xilem-0.5-specific helper: it accesses the environment through
/// [`ViewPathTracker`](xilem::core::ViewPathTracker), which is the public
/// integration point available in this version. Keep theme reads centralized
/// through this crate so a future Xilem API change only affects this module.
pub fn env_resource<T, C>(ctx: &mut C) -> Option<T>
where
    T: Resource + Clone + 'static,
    C: ViewPathTracker,
{
    let env = ctx.environment();
    let slot = env.get_slot_for_type::<T>()?;
    env.slots
        .get(slot as usize)
        .and_then(|slot| slot.item.as_ref())
        .and_then(|item| item.value.downcast_ref::<T>())
        .cloned()
}

/// Returns the current theme snapshot from the nearest [`ThemeStore`], if
/// one was provided.
pub fn current_theme<C>(ctx: &mut C) -> Option<Arc<ThemeData>>
where
    C: ViewPathTracker,
{
    env_resource::<ThemeStore, _>(ctx).map(|store| store.current())
}

/// Returns the resolved focus ring.
///
/// Falls back to [`FocusRing::default`] when no [`ThemeStore`] was provided.
pub fn focus_ring<C>(ctx: &mut C) -> FocusRing
where
    C: ViewPathTracker,
{
    current_theme(ctx)
        .map(|theme| *theme.focus_ring())
        .unwrap_or_default()
}

/// Resolves a component theme.
///
/// Precedence:
///
/// 1. `explicit` (the per-instance theme set on the widget);
/// 2. a component theme provided directly in the environment
///    (`provides::<T>`);
/// 3. an extension of type `T` registered on the current [`ThemeData`];
/// 4. [`ComponentTheme::from_theme_data`] on the current [`ThemeData`];
/// 5. [`Default`].
///
/// Widgets should call this in both `build` and `rebuild`, and store the
/// result in their `ViewState` so it can be used from `message`.
pub fn resolve_component<C, T>(ctx: &mut C, explicit: Option<&T>) -> T
where
    C: ViewPathTracker,
    T: ComponentTheme,
{
    if let Some(theme) = explicit {
        return theme.clone();
    }

    if let Some(theme) = env_resource::<T, _>(ctx) {
        return theme;
    }

    if let Some(theme) = current_theme(ctx) {
        if let Some(extension) = theme.extension::<T>() {
            return extension.clone();
        }
        return T::from_theme_data(&theme);
    }

    T::default()
}
