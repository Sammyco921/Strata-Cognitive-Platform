//! # Intent Generation Layer — Phase H
//!
//! Converts ambiguous user goals into structured ControlIntent sequences.
//!
//! ## Strict Rules
//!
//! - MUST NOT call tools
//! - MUST NOT access OS
//! - MUST NOT bypass ControlLayer
//! - MUST output only ControlIntent structures

use crate::agent::{ContextSnapshot, OptionalConstraints, UserGoal};
use crate::platform::control::intent::ControlIntent;
use crate::platform::control::permission::PermissionTier;

/// Converts a user goal into a structured sequence of ControlIntents.
///
/// All logic is pure pattern matching on known goal patterns.
/// No AI, no heuristics, no tool calls.
pub struct IntentGenerationLayer;

impl IntentGenerationLayer {
    /// Generate structured intents from a user goal.
    ///
    /// Known goal patterns are matched by keywords and structure.
    /// Unknown goals return an empty vec (no hallucination).
    pub fn generate_intents(
        goal: &UserGoal,
        _context: &ContextSnapshot,
        constraints: &OptionalConstraints,
    ) -> Vec<ControlIntent> {
        let input = goal.0.to_lowercase();

        let mut intents = Self::match_goal_patterns(&input);

        // Apply constraints
        if constraints.prefer_readonly {
            intents.retain(|i| i.default_permission_tier() == PermissionTier::ReadOnly);
        }

        if let Some(max) = constraints.max_intents {
            intents.truncate(max);
        }

        intents
    }

    /// Match the input text against known goal patterns.
    ///
    /// Each pattern produces a deterministic intent or intent sequence.
    /// Unrecognized input returns an empty vec.
    fn match_goal_patterns(input: &str) -> Vec<ControlIntent> {
        // System introspection goals
        if input.contains("cpu") && (input.contains("usage") || input.contains("load")) {
            return vec![ControlIntent::GetCPUUsage];
        }
        if input.contains("memory") || input.contains("ram") || input.contains("memory pressure")
        {
            return vec![ControlIntent::GetMemoryPressure];
        }
        if input.contains("battery") || input.contains("power") {
            return vec![ControlIntent::GetBatteryHealth];
        }
        if input.contains("storage") || input.contains("disk space") || input.contains("disk usage")
        {
            return vec![ControlIntent::GetStorageUsage];
        }
        if input.contains("uptime") || input.contains("how long") {
            return vec![ControlIntent::GetSystemUptime];
        }
        if input.contains("disk health") || input.contains("verify disk") {
            return vec![ControlIntent::GetDiskHealth];
        }
        if input.contains("installed apps") || input.contains("installed application") {
            return vec![ControlIntent::GetInstalledApplicationsInventory];
        }

        // System diagnostics
        if input.contains("diagnostics") || input.contains("system info") || input.contains("status")
        {
            return vec![ControlIntent::SystemDiagnostics {
                category: crate::platform::control::intent::DiagCategory::All,
            }];
        }

        // File operations
        if input.starts_with("read ") && input.contains("file") {
            // Extract path — simplified; real impl would parse properly
            let path = input
                .strip_prefix("read ")
                .and_then(|s| s.strip_prefix("file "))
                .unwrap_or("")
                .trim();
            if !path.is_empty() && path != "file" {
                return vec![ControlIntent::FileRead {
                    path: path.to_string(),
                }];
            }
        }
        if (input.contains("list") || input.contains("show")) && input.contains("directory") {
            let path = input
                .split("directory")
                .nth(1)
                .unwrap_or("")
                .trim()
                .to_string();
            let path = if path.is_empty() { ".".into() } else { path };
            return vec![ControlIntent::FileListDirectory { path }];
        }

        // Application control
        if input.contains("running apps") || input.contains("what's running") || input.contains("what is running") || input.contains("applications are running") {
            return vec![ControlIntent::ListRunningApplications];
        }
        if input.contains("installed") && (input.contains("safari") || input.contains("chrome"))
        {
            let bundle = if input.contains("safari") {
                "com.apple.Safari"
            } else {
                "com.google.Chrome"
            };
            return vec![ControlIntent::CheckApplicationInstalled {
                bundle_id: bundle.into(),
            }];
        }

        // Performance summary
        if input.contains("performance") || input.contains("slow") {
            return vec![ControlIntent::PerformanceSummary {
                scope: crate::platform::control::intent::PerfScope::System,
            }];
        }

        // Resource awareness
        if input.contains("resource") && input.contains("usage") {
            return vec![ControlIntent::ResourceAwareness {
                resource: crate::platform::control::intent::ResourceType::Cpu,
            }];
        }

        vec![]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cpu_usage_goal() {
        let goal = UserGoal("show me CPU usage".into());
        let intents = IntentGenerationLayer::generate_intents(
            &goal,
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
        );
        assert_eq!(intents, vec![ControlIntent::GetCPUUsage]);
    }

    #[test]
    fn test_memory_pressure_goal() {
        let goal = UserGoal("what is the memory pressure".into());
        let intents = IntentGenerationLayer::generate_intents(
            &goal,
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
        );
        assert_eq!(intents, vec![ControlIntent::GetMemoryPressure]);
    }

    #[test]
    fn test_battery_goal() {
        let goal = UserGoal("check battery health".into());
        let intents = IntentGenerationLayer::generate_intents(
            &goal,
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
        );
        assert_eq!(intents, vec![ControlIntent::GetBatteryHealth]);
    }

    #[test]
    fn test_storage_goal() {
        let goal = UserGoal("how much disk space is used".into());
        let intents = IntentGenerationLayer::generate_intents(
            &goal,
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
        );
        assert_eq!(intents, vec![ControlIntent::GetStorageUsage]);
    }

    #[test]
    fn test_system_uptime_goal() {
        let goal = UserGoal("how long has the system been up".into());
        let intents = IntentGenerationLayer::generate_intents(
            &goal,
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
        );
        assert_eq!(intents, vec![ControlIntent::GetSystemUptime]);
    }

    #[test]
    fn test_disk_health_goal() {
        let goal = UserGoal("verify disk health".into());
        let intents = IntentGenerationLayer::generate_intents(
            &goal,
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
        );
        assert_eq!(intents, vec![ControlIntent::GetDiskHealth]);
    }

    #[test]
    fn test_installed_apps_goal() {
        let goal = UserGoal("list installed applications".into());
        let intents = IntentGenerationLayer::generate_intents(
            &goal,
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
        );
        assert_eq!(intents, vec![ControlIntent::GetInstalledApplicationsInventory]);
    }

    #[test]
    fn test_diagnostics_goal() {
        let goal = UserGoal("run system diagnostics".into());
        let intents = IntentGenerationLayer::generate_intents(
            &goal,
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
        );
        assert_eq!(
            intents,
            vec![ControlIntent::SystemDiagnostics {
                category: crate::platform::control::intent::DiagCategory::All,
            }]
        );
    }

    #[test]
    fn test_running_apps_goal() {
        let goal = UserGoal("what applications are running".into());
        let intents = IntentGenerationLayer::generate_intents(
            &goal,
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
        );
        assert_eq!(intents, vec![ControlIntent::ListRunningApplications]);
    }

    #[test]
    fn test_unknown_goal_returns_empty() {
        let goal = UserGoal("do something completely random".into());
        let intents = IntentGenerationLayer::generate_intents(
            &goal,
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
        );
        assert!(intents.is_empty());
    }

    #[test]
    fn test_readonly_constraint_filters_write_intents() {
        let goal = UserGoal("check battery health".into());
        let mut constraints = OptionalConstraints::default();
        constraints.prefer_readonly = true;
        let intents = IntentGenerationLayer::generate_intents(
            &goal,
            &ContextSnapshot::default(),
            &constraints,
        );
        // Battery health is read-only, so it passes the filter
        assert_eq!(intents, vec![ControlIntent::GetBatteryHealth]);
    }

    #[test]
    fn test_max_intents_constraint() {
        let goal = UserGoal("diagnostics".into());
        let mut constraints = OptionalConstraints::default();
        constraints.max_intents = Some(1);
        let intents = IntentGenerationLayer::generate_intents(
            &goal,
            &ContextSnapshot::default(),
            &constraints,
        );
        assert_eq!(intents.len(), 1);
    }

    #[test]
    fn test_list_directory_goal() {
        let goal = UserGoal("list directory /tmp".into());
        let intents = IntentGenerationLayer::generate_intents(
            &goal,
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
        );
        assert_eq!(
            intents,
            vec![ControlIntent::FileListDirectory {
                path: "/tmp".into()
            }]
        );
    }

    #[test]
    fn test_check_app_installed_safari() {
        let goal = UserGoal("is safari installed".into());
        let intents = IntentGenerationLayer::generate_intents(
            &goal,
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
        );
        assert_eq!(
            intents,
            vec![ControlIntent::CheckApplicationInstalled {
                bundle_id: "com.apple.Safari".into()
            }]
        );
    }
}
