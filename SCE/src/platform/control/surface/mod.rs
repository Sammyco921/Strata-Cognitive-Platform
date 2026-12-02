//! Control Surface definitions.
//!
//! Each surface defines the intent types it accepts and the tool mappings
//! it supports. All surfaces share the same ControlLayer pipeline —
//! no surface bypasses the permission system or constructs runtime objects.

use crate::platform::control::intent::ControlIntent;

/// Enum identifying each control surface type.
///
/// Used by CapabilityGraph for deterministic surface→capability mapping.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ControlSurfaceType {
    Desktop,
    SystemIntelligence,
    Workflow,
}

/// Trait for a control surface.
///
/// Each surface (Desktop, System Intelligence, Workflow) implements this trait
/// to declare what intents it supports. Surfaces are PURE CONFIGURATION —
/// they contain no execution logic and no runtime state.
pub trait ControlSurface: std::fmt::Debug {
    /// Human-readable name.
    fn name(&self) -> &'static str;

    /// Returns true if this surface can handle the given intent.
    fn supports(&self, intent: &ControlIntent) -> bool;

    /// List all intent types this surface supports.
    fn supported_intents(&self) -> Vec<&'static str>;
}
