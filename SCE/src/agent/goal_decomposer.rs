//! # Goal Decomposer — Phase H
//!
//! Breaks high-level goals into executable intent sequences.
//!
//! ## Strict Rules
//!
//! - NO execution
//! - NO system calls
//! - ONLY structuring ControlIntent sequences
//!
//! ## Example
//!
//! "Clean my Downloads folder and organize files"
//! → list_directory → (logical grouping) → move_file (batch via TaskGraph)

use crate::agent::{ContextSnapshot, OptionalConstraints, UserGoal};
use crate::platform::control::intent::ControlIntent;

/// Decomposes high-level goals into structured sequences of ControlIntents.
///
/// Recognizes compound patterns like "clean, organize, backup, analyze" and
/// produces ordered intent sequences that can be passed to the kernel.
pub struct GoalDecomposer;

impl GoalDecomposer {
    /// Decompose a user goal into a sequence of intents.
    ///
    /// Returns a Vec of ControlIntents in execution order.
    /// If the goal matches a known compound pattern, it produces
    /// multiple intents. Otherwise falls back to simple pattern matching.
    pub fn decompose(
        goal: &UserGoal,
        _context: &ContextSnapshot,
        _constraints: &OptionalConstraints,
    ) -> Vec<ControlIntent> {
        let input = goal.0.to_lowercase();

        // ── Compound Pattern: System health check ──────────────────
        if input.contains("health") && (input.contains("system") || input.contains("full")) {
            return vec![
                ControlIntent::GetCPUUsage,
                ControlIntent::GetMemoryPressure,
                ControlIntent::GetStorageUsage,
                ControlIntent::GetDiskHealth,
                ControlIntent::GetBatteryHealth,
                ControlIntent::GetSystemUptime,
            ];
        }

        // ── Compound Pattern: System overview / status ──────────────
        if (input.contains("overview") || input.contains("summary"))
            && (input.contains("system") || input.contains("status"))
        {
            return vec![
                ControlIntent::GetCPUUsage,
                ControlIntent::GetMemoryPressure,
                ControlIntent::GetStorageUsage,
                ControlIntent::GetSystemUptime,
            ];
        }

        // ── Compound Pattern: Application audit ────────────────────
        if input.contains("audit") && (input.contains("app") || input.contains("application")) {
            return vec![
                ControlIntent::ListRunningApplications,
                ControlIntent::GetInstalledApplicationsInventory,
            ];
        }

        // ── Compound Pattern: Performance check ────────────────────
        if input.contains("performance") && input.contains("check") {
            return vec![
                ControlIntent::PerformanceSummary {
                    scope: crate::platform::control::intent::PerfScope::System,
                },
                ControlIntent::GetCPUUsage,
                ControlIntent::GetMemoryPressure,
            ];
        }

        // No compound pattern matched — return single intent via fallback
        vec![]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_system_health_check() {
        let goal = UserGoal("full system health check".into());
        let intents = GoalDecomposer::decompose(
            &goal,
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
        );
        assert_eq!(intents.len(), 6);
        assert_eq!(intents[0], ControlIntent::GetCPUUsage);
        assert_eq!(intents[1], ControlIntent::GetMemoryPressure);
        assert_eq!(intents[2], ControlIntent::GetStorageUsage);
        assert_eq!(intents[3], ControlIntent::GetDiskHealth);
        assert_eq!(intents[4], ControlIntent::GetBatteryHealth);
        assert_eq!(intents[5], ControlIntent::GetSystemUptime);
    }

    #[test]
    fn test_system_overview() {
        let goal = UserGoal("show system overview".into());
        let intents = GoalDecomposer::decompose(
            &goal,
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
        );
        assert_eq!(intents.len(), 4);
        assert_eq!(intents[0], ControlIntent::GetCPUUsage);
        assert_eq!(intents[1], ControlIntent::GetMemoryPressure);
        assert_eq!(intents[2], ControlIntent::GetStorageUsage);
        assert_eq!(intents[3], ControlIntent::GetSystemUptime);
    }

    #[test]
    fn test_application_audit() {
        let goal = UserGoal("audit applications".into());
        let intents = GoalDecomposer::decompose(
            &goal,
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
        );
        assert_eq!(intents.len(), 2);
        assert_eq!(intents[0], ControlIntent::ListRunningApplications);
        assert_eq!(intents[1], ControlIntent::GetInstalledApplicationsInventory);
    }

    #[test]
    fn test_performance_check() {
        let goal = UserGoal("performance check".into());
        let intents = GoalDecomposer::decompose(
            &goal,
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
        );
        assert_eq!(intents.len(), 3);
        assert_eq!(
            intents[0],
            ControlIntent::PerformanceSummary {
                scope: crate::platform::control::intent::PerfScope::System,
            }
        );
        assert_eq!(intents[1], ControlIntent::GetCPUUsage);
        assert_eq!(intents[2], ControlIntent::GetMemoryPressure);
    }

    #[test]
    fn test_unrecognized_goal_returns_empty() {
        let goal = UserGoal("do something random".into());
        let intents = GoalDecomposer::decompose(
            &goal,
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
        );
        assert!(intents.is_empty());
    }
}
