//! Bundled icon set for `eloui`.
//!
//! [`Icon`] implements [`eloui_icon::IconSource`], so values can be passed
//! directly to `eloui::view::icon` (and to `.icon(...)` slots that accept an
//! icon view). The set is a curated subset of
//! [Lucide](https://lucide.dev) icons (ISC license, see `LICENSE-lucide`),
//! drawn on a 24×24 grid with a 2px round stroke that is tinted with the
//! color supplied by the view.
//!
//! ```rust
//! use eloui_icons::Icon;
//!
//! let search = Icon::Search;
//! assert_eq!(search.name(), "search");
//! ```

use std::sync::Arc;

use eloui_icon::{IconSource, usvg};

/// A bundled vector icon.
///
/// Each variant maps to one SVG file under `icons/`. Icons are stroke-based:
/// `build_tree` tints every stroke with the requested color and keeps the
/// shape transparent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    /// `arrow-down`
    ArrowDown,
    /// `arrow-left`
    ArrowLeft,
    /// `arrow-right`
    ArrowRight,
    /// `arrow-up`
    ArrowUp,
    /// `bell`
    Bell,
    /// `calendar`
    Calendar,
    /// `check`
    Check,
    /// `chevron-down`
    ChevronDown,
    /// `chevron-left`
    ChevronLeft,
    /// `chevron-right`
    ChevronRight,
    /// `chevron-up`
    ChevronUp,
    /// `circle-check`
    CircleCheck,
    /// `circle-x`
    CircleX,
    /// `clock`
    Clock,
    /// `copy`
    Copy,
    /// `download`
    Download,
    /// `ellipsis`
    Ellipsis,
    /// `ellipsis-vertical`
    EllipsisVertical,
    /// `external-link`
    ExternalLink,
    /// `eye`
    Eye,
    /// `eye-off`
    EyeOff,
    /// `grip-vertical`
    GripVertical,
    /// `heart`
    Heart,
    /// `house`
    House,
    /// `info`
    Info,
    /// `list-filter`
    ListFilter,
    /// `lock`
    Lock,
    /// `lock-open`
    LockOpen,
    /// `log-out`
    LogOut,
    /// `mail`
    Mail,
    /// `menu`
    Menu,
    /// `minus`
    Minus,
    /// `pencil`
    Pencil,
    /// `plus`
    Plus,
    /// `refresh-cw`
    RefreshCw,
    /// `search`
    Search,
    /// `settings`
    Settings,
    /// `siren`
    Siren,
    /// `star`
    Star,
    /// `trash`
    Trash,
    /// `upload`
    Upload,
    /// `user`
    User,
    /// `users`
    Users,
    /// `x`
    X,
}

impl Icon {
    /// Every bundled icon, in declaration order.
    pub const ALL: &'static [Icon] = &[
        Icon::ArrowDown,
        Icon::ArrowLeft,
        Icon::ArrowRight,
        Icon::ArrowUp,
        Icon::Bell,
        Icon::Calendar,
        Icon::Check,
        Icon::ChevronDown,
        Icon::ChevronLeft,
        Icon::ChevronRight,
        Icon::ChevronUp,
        Icon::CircleCheck,
        Icon::CircleX,
        Icon::Clock,
        Icon::Copy,
        Icon::Download,
        Icon::Ellipsis,
        Icon::EllipsisVertical,
        Icon::ExternalLink,
        Icon::Eye,
        Icon::EyeOff,
        Icon::GripVertical,
        Icon::Heart,
        Icon::House,
        Icon::Info,
        Icon::ListFilter,
        Icon::Lock,
        Icon::LockOpen,
        Icon::LogOut,
        Icon::Mail,
        Icon::Menu,
        Icon::Minus,
        Icon::Pencil,
        Icon::Plus,
        Icon::RefreshCw,
        Icon::Search,
        Icon::Settings,
        Icon::Siren,
        Icon::Star,
        Icon::Trash,
        Icon::Upload,
        Icon::User,
        Icon::Users,
        Icon::X,
    ];

    /// The Lucide file name backing this icon (without `.svg`).
    pub fn name(self) -> &'static str {
        match self {
            Self::ArrowDown => "arrow-down",
            Self::ArrowLeft => "arrow-left",
            Self::ArrowRight => "arrow-right",
            Self::ArrowUp => "arrow-up",
            Self::Bell => "bell",
            Self::Calendar => "calendar",
            Self::Check => "check",
            Self::ChevronDown => "chevron-down",
            Self::ChevronLeft => "chevron-left",
            Self::ChevronRight => "chevron-right",
            Self::ChevronUp => "chevron-up",
            Self::CircleCheck => "circle-check",
            Self::CircleX => "circle-x",
            Self::Clock => "clock",
            Self::Copy => "copy",
            Self::Download => "download",
            Self::Ellipsis => "ellipsis",
            Self::EllipsisVertical => "ellipsis-vertical",
            Self::ExternalLink => "external-link",
            Self::Eye => "eye",
            Self::EyeOff => "eye-off",
            Self::GripVertical => "grip-vertical",
            Self::Heart => "heart",
            Self::House => "house",
            Self::Info => "info",
            Self::ListFilter => "list-filter",
            Self::Lock => "lock",
            Self::LockOpen => "lock-open",
            Self::LogOut => "log-out",
            Self::Mail => "mail",
            Self::Menu => "menu",
            Self::Minus => "minus",
            Self::Pencil => "pencil",
            Self::Plus => "plus",
            Self::RefreshCw => "refresh-cw",
            Self::Search => "search",
            Self::Settings => "settings",
            Self::Siren => "siren",
            Self::Star => "star",
            Self::Trash => "trash",
            Self::Upload => "upload",
            Self::User => "user",
            Self::Users => "users",
            Self::X => "x",
        }
    }

    /// Looks up an icon by its [`Icon::name`].
    pub fn from_name(name: &str) -> Option<Icon> {
        Icon::ALL.iter().copied().find(|icon| icon.name() == name)
    }

    fn svg(self) -> &'static str {
        match self {
            Self::ArrowDown => include_str!("../icons/arrow-down.svg"),
            Self::ArrowLeft => include_str!("../icons/arrow-left.svg"),
            Self::ArrowRight => include_str!("../icons/arrow-right.svg"),
            Self::ArrowUp => include_str!("../icons/arrow-up.svg"),
            Self::Bell => include_str!("../icons/bell.svg"),
            Self::Calendar => include_str!("../icons/calendar.svg"),
            Self::Check => include_str!("../icons/check.svg"),
            Self::ChevronDown => include_str!("../icons/chevron-down.svg"),
            Self::ChevronLeft => include_str!("../icons/chevron-left.svg"),
            Self::ChevronRight => include_str!("../icons/chevron-right.svg"),
            Self::ChevronUp => include_str!("../icons/chevron-up.svg"),
            Self::CircleCheck => include_str!("../icons/circle-check.svg"),
            Self::CircleX => include_str!("../icons/circle-x.svg"),
            Self::Clock => include_str!("../icons/clock.svg"),
            Self::Copy => include_str!("../icons/copy.svg"),
            Self::Download => include_str!("../icons/download.svg"),
            Self::Ellipsis => include_str!("../icons/ellipsis.svg"),
            Self::EllipsisVertical => include_str!("../icons/ellipsis-vertical.svg"),
            Self::ExternalLink => include_str!("../icons/external-link.svg"),
            Self::Eye => include_str!("../icons/eye.svg"),
            Self::EyeOff => include_str!("../icons/eye-off.svg"),
            Self::GripVertical => include_str!("../icons/grip-vertical.svg"),
            Self::Heart => include_str!("../icons/heart.svg"),
            Self::House => include_str!("../icons/house.svg"),
            Self::Info => include_str!("../icons/info.svg"),
            Self::ListFilter => include_str!("../icons/list-filter.svg"),
            Self::Lock => include_str!("../icons/lock.svg"),
            Self::LockOpen => include_str!("../icons/lock-open.svg"),
            Self::LogOut => include_str!("../icons/log-out.svg"),
            Self::Mail => include_str!("../icons/mail.svg"),
            Self::Menu => include_str!("../icons/menu.svg"),
            Self::Minus => include_str!("../icons/minus.svg"),
            Self::Pencil => include_str!("../icons/pencil.svg"),
            Self::Plus => include_str!("../icons/plus.svg"),
            Self::RefreshCw => include_str!("../icons/refresh-cw.svg"),
            Self::Search => include_str!("../icons/search.svg"),
            Self::Settings => include_str!("../icons/settings.svg"),
            Self::Siren => include_str!("../icons/siren.svg"),
            Self::Star => include_str!("../icons/star.svg"),
            Self::Trash => include_str!("../icons/trash.svg"),
            Self::Upload => include_str!("../icons/upload.svg"),
            Self::User => include_str!("../icons/user.svg"),
            Self::Users => include_str!("../icons/users.svg"),
            Self::X => include_str!("../icons/x.svg"),
        }
    }
}

impl IconSource for Icon {
    type CacheKey = Icon;

    fn cache_key(&self) -> Icon {
        *self
    }

    fn build_tree(&self, color: [u8; 4]) -> Arc<usvg::Tree> {
        let [r, g, b, a] = color;
        let stroke = format!(
            r#"stroke="rgb({r},{g},{b})" stroke-opacity="{}""#,
            f32::from(a) / 255.0
        );
        let svg = self.svg().replacen(r#"stroke="currentColor""#, &stroke, 1);
        Arc::new(
            usvg::Tree::from_str(&svg, &usvg::Options::default())
                .expect("bundled eloui icon SVG must parse"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_parses_and_has_unique_name() {
        let mut names = std::collections::HashSet::new();
        for icon in Icon::ALL {
            assert!(names.insert(icon.name()), "duplicate icon name");
            assert_eq!(Icon::from_name(icon.name()), Some(*icon));
            let tree = icon.build_tree([255, 0, 0, 255]);
            assert!(!tree.root().children().is_empty());
        }
    }

    #[test]
    fn cache_key_is_the_icon_itself() {
        assert_eq!(Icon::Check.cache_key(), Icon::Check);
        assert_ne!(Icon::Check.cache_key(), Icon::X);
    }

    #[test]
    fn unknown_name_returns_none() {
        assert_eq!(Icon::from_name("not-an-icon"), None);
    }
}
