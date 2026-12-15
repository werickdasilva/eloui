//! Reactive storage for the current theme.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use xilem::core::Resource;

use crate::ThemeData;

/// A shared handle to the current [`ThemeData`].
///
/// This is the value provided to the environment. It stays the same across
/// rebuilds; only its contents change when [`set`](Self::set) is called.
/// That makes runtime theme switching work even though Xilem 0.5's
/// `provides` view does not re-run its initializer on rebuild.
///
/// Widgets should read it through
/// [`current_theme`](crate::current_theme) or
/// [`resolve_component`](crate::resolve_component) rather than looking up
/// `ThemeData` directly.
#[derive(Clone, Debug)]
pub struct ThemeStore {
    inner: Arc<RwLock<Arc<ThemeData>>>,
    revision: Arc<AtomicU64>,
}

impl ThemeStore {
    /// Creates a store with an initial theme.
    pub fn new(theme: ThemeData) -> Self {
        Self {
            inner: Arc::new(RwLock::new(Arc::new(theme))),
            revision: Arc::new(AtomicU64::new(0)),
        }
    }

    /// Returns the current theme snapshot.
    ///
    /// Cloning the returned [`Arc`] is cheap.
    pub fn current(&self) -> Arc<ThemeData> {
        let guard = self
            .inner
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Arc::clone(&guard)
    }

    /// Replaces the current theme.
    ///
    /// Returns `true` if the theme actually changed.
    pub fn set(&self, theme: ThemeData) -> bool {
        self.set_arc(Arc::new(theme))
    }

    /// Replaces the current theme with an existing snapshot.
    ///
    /// Returns `true` if the theme actually changed.
    pub fn set_arc(&self, theme: Arc<ThemeData>) -> bool {
        let mut guard = self
            .inner
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if Arc::ptr_eq(&guard, &theme) || **guard == *theme {
            return false;
        }

        *guard = theme;
        self.revision.fetch_add(1, Ordering::SeqCst);
        true
    }

    /// Updates the current theme with a function.
    ///
    /// Returns `true` if the resulting theme differs from the previous one.
    /// The read-modify-write happens under a single write lock, so concurrent
    /// updates cannot overwrite each other.
    pub fn update(&self, update: impl FnOnce(&ThemeData) -> ThemeData) -> bool {
        let mut guard = self
            .inner
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let next = update(&guard);
        if **guard == next {
            return false;
        }

        *guard = Arc::new(next);
        self.revision.fetch_add(1, Ordering::SeqCst);
        true
    }

    /// Monotonically increasing version of the theme.
    ///
    /// This is useful for memoization keys: views that read the theme should
    /// include this value in their `memoize` key, or avoid memoizing across a
    /// theme read.
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::SeqCst)
    }
}

impl Resource for ThemeStore {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_replaces_theme_and_bumps_revision() {
        let store = ThemeStore::new(ThemeData::light());
        assert_eq!(store.revision(), 0);
        assert!(!store.current().is_dark());

        assert!(store.set(ThemeData::dark()));
        assert_eq!(store.revision(), 1);
        assert!(store.current().is_dark());

        assert!(!store.set(ThemeData::dark()));
        assert_eq!(store.revision(), 1);
    }

    #[test]
    fn update_only_bumps_when_changed() {
        let store = ThemeStore::new(ThemeData::light());
        assert!(!store.update(|_| ThemeData::light()));
        assert_eq!(store.revision(), 0);

        assert!(store.update(|_| ThemeData::dark()));
        assert_eq!(store.revision(), 1);
    }

    #[test]
    fn clones_share_the_same_store() {
        let store = ThemeStore::new(ThemeData::light());
        let clone = store.clone();
        assert!(clone.set(ThemeData::dark()));
        assert!(store.current().is_dark());
    }
}
