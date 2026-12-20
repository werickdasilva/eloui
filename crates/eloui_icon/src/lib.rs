//! Icon source contract for `eloui`.
//!
//! This crate intentionally contains no Xilem views. Icon-set crates only
//! implement [`IconSource`], while the Xilem view that renders icon sources
//! lives in `eloui`.

use std::{hash::Hash, sync::Arc};

use usvg::Tree;

pub use usvg;

/// A source of vector icons that can be rendered by `eloui`.
///
/// Implement this trait in an icon-set crate. Sources are used as part of a
/// view's identity, so they must be cheap to clone and compare.
pub trait IconSource: Clone + PartialEq + Eq + Hash + Send + Sync + 'static {
    /// Key used by the view to memoize rendered SVG output.
    ///
    /// Two equal sources should return equal cache keys. Sources that render
    /// differently must return different keys.
    type CacheKey: Clone + PartialEq + Eq + Hash + Send + Sync + 'static;

    /// Returns the cache key for this source.
    fn cache_key(&self) -> Self::CacheKey;

    /// Builds the SVG tree tinted with `color`, encoded as RGBA8.
    ///
    /// The view calls this again when the cache key or tint color changes.
    fn build_tree(&self, color: [u8; 4]) -> Arc<Tree>;
}
