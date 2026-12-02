//! System Intelligence Surface (D2).
//!
//! Handles diagnostic queries, compatibility checks,
//! performance reporting, and resource awareness.
//!
//! Read-only surface — all intents map to PermissionTier::ReadOnly.

use crate::platform::control::intent::ControlIntent;
use crate::platform::control::surface::ControlSurface;

#[derive(Debug)]
pub struct SystemIntelligenceSurface;

impl ControlSurface for SystemIntelligenceSurface {
    fn name(&self) -> &'static str {
        "system_intelligence"
    }

    fn supports(&self, intent: &ControlIntent) -> bool {
        matches!(
            intent,
            ControlIntent::SystemDiagnostics { .. }
                | ControlIntent::CompatibilityCheck { .. }
                | ControlIntent::PerformanceSummary { .. }
                | ControlIntent::ResourceAwareness { .. }
        )
    }

    fn supported_intents(&self) -> Vec<&'static str> {
        vec![
            "system_diagnostics",
            "compatibility_check",
            "performance_summary",
            "resource_awareness",
        ]
    }
}
