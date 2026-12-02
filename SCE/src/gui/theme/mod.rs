//! # GUI design system: tokens, theme application, and reusable components.
//!
//! Warm cream (default) / espresso palettes. No emoji, no blue.

pub mod tokens;
pub mod apply;
pub mod components;

pub use tokens::{Theme, ThemeName, Palette};
pub use apply::apply;
pub use components::{card, section_header, primary_button, secondary_button, ghost_button,
    danger_button, badge, cta, BadgeKind};