//! Global metric scales.

/// The spacing scale of the design system, in logical pixels.
///
/// Components should derive padding, gaps and margins from this scale
/// instead of hardcoding pixel values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spacing {
    /// 4 px.
    pub xs: f64,
    /// 8 px.
    pub sm: f64,
    /// 12 px.
    pub md: f64,
    /// 16 px.
    pub lg: f64,
    /// 24 px.
    pub xl: f64,
    /// 32 px.
    pub xxl: f64,
    /// 48 px.
    pub xxxl: f64,
}

impl Default for Spacing {
    fn default() -> Self {
        Self {
            xs: 4.0,
            sm: 8.0,
            md: 12.0,
            lg: 16.0,
            xl: 24.0,
            xxl: 32.0,
            xxxl: 48.0,
        }
    }
}

/// The corner radius scale of the design system, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radius {
    /// 2 px.
    pub xs: f64,
    /// 4 px.
    pub sm: f64,
    /// 6 px.
    pub md: f64,
    /// 8 px.
    pub lg: f64,
    /// 12 px.
    pub xl: f64,
    /// 16 px.
    pub xxl: f64,
    /// A large value for pill-shaped elements.
    ///
    /// Components that use this should still clamp the effective radius to
    /// half of the element's smallest dimension.
    pub full: f64,
}

impl Default for Radius {
    fn default() -> Self {
        Self {
            xs: 2.0,
            sm: 4.0,
            md: 6.0,
            lg: 8.0,
            xl: 12.0,
            xxl: 16.0,
            full: 9999.0,
        }
    }
}
