//! Deterministic capability matching algorithm.
//!
//! ## Algorithm
//!
//! Given a ControlIntent:
//! 1. Derive IntentTag via pure enum discriminant mapping
//! 2. BTreeMap::get(tag) — O(log n) deterministic lookup
//! 3. Return CapabilityNode (or None)
//!
//! NO heuristics, NO scoring, NO probabilistic selection.
//! This is a pure lookup — nothing more.

use crate::platform::capability::CapabilityGraph;
use crate::platform::control::intent::ControlIntent;

/// A resolved capability match result.
#[derive(Debug, Clone)]
pub struct CapabilityMatch {
    pub capability_id: String,
    pub tool_name: String,
    pub required_permission: crate::platform::control::permission::PermissionTier,
    pub determinism_class: crate::platform::capability::contract::DeterminismClass,
    pub execution_mode: crate::platform::capability::contract::ExecutionMode,
}

/// Deterministically match a ControlIntent to a capability.
///
/// This is the ONLY matching function in the system.
/// It is a pure function — same inputs always produce the same result.
pub fn match_intent(
    graph: &CapabilityGraph,
    intent: &ControlIntent,
) -> Option<CapabilityMatch> {
    let node = graph.match_intent(intent)?;
    Some(CapabilityMatch {
        capability_id: node.id.clone(),
        tool_name: node.tool_contract.tool_name.clone(),
        required_permission: node.required_permission.clone(),
        determinism_class: node.tool_contract.determinism_class.clone(),
        execution_mode: node.tool_contract.execution_mode.clone(),
    })
}

/// Verify that two capability graphs produce identical matches.
///
/// Determinism check: same intent + graph A + graph B → same match.
/// Returns None if all matches are identical, Some(description) if divergence found.
#[allow(dead_code)]
pub fn verify_deterministic_matching(
    graph_a: &CapabilityGraph,
    graph_b: &CapabilityGraph,
    intents: &[ControlIntent],
) -> Option<String> {
    for intent in intents {
        let match_a = match_intent(graph_a, intent);
        let match_b = match_intent(graph_b, intent);
        match (&match_a, &match_b) {
            (Some(a), Some(b)) => {
                if a.tool_name != b.tool_name {
                    return Some(format!(
                        "Intent {:?}: tool mismatch ({} vs {})",
                        intent, a.tool_name, b.tool_name
                    ));
                }
            }
            (Some(_), None) => {
                return Some(format!(
                    "Intent {:?}: matched in A but not in B",
                    intent
                ));
            }
            (None, Some(_)) => {
                return Some(format!(
                    "Intent {:?}: matched in B but not in A",
                    intent
                ));
            }
            (None, None) => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::capability::build_standard_capability_graph;

    #[test]
    fn test_match_file_read() {
        let graph = build_standard_capability_graph();
        let intent = ControlIntent::FileRead {
            path: "/tmp/test.txt".into(),
        };
        let result = match_intent(&graph, &intent).expect("file_read should match");
        assert_eq!(result.tool_name, "read_file");
        assert_eq!(
            result.required_permission,
            crate::platform::control::permission::PermissionTier::ReadOnly
        );
    }

    #[test]
    fn test_match_file_write() {
        let graph = build_standard_capability_graph();
        let intent = ControlIntent::FileWrite {
            path: "/tmp/test.txt".into(),
            content: "hello".into(),
        };
        let result = match_intent(&graph, &intent).expect("file_write should match");
        assert_eq!(result.tool_name, "write_file");
        assert_eq!(
            result.required_permission,
            crate::platform::control::permission::PermissionTier::UserConfirmed
        );
    }

    #[test]
    fn test_match_get_cpu_usage() {
        let graph = build_standard_capability_graph();
        let intent = ControlIntent::GetCPUUsage;
        let result = match_intent(&graph, &intent).expect("get_cpu_usage should match");
        assert_eq!(result.tool_name, "get_cpu_usage");
        assert_eq!(
            result.required_permission,
            crate::platform::control::permission::PermissionTier::ReadOnly
        );
    }

    #[test]
    fn test_match_unknown_intent_returns_none() {
        // Create a graph that doesn't include all intents
        let graph = CapabilityGraph::new(vec![]);
        let intent = ControlIntent::FileRead {
            path: "/tmp/test.txt".into(),
        };
        assert!(match_intent(&graph, &intent).is_none());
    }

    #[test]
    fn test_deterministic_matching_identical_graphs() {
        let intents = vec![
            ControlIntent::FileRead { path: "a".into() },
            ControlIntent::FileWrite {
                path: "b".into(),
                content: "c".into(),
            },
            ControlIntent::GetCPUUsage,
        ];

        let graph = build_standard_capability_graph();

        // Same intent + same graph → same match (verified 100 times)
        for _ in 0..100 {
            for intent in &intents {
                let first = match_intent(&graph, intent);
                let second = match_intent(&graph, intent);
                assert_eq!(
                    first.as_ref().map(|m| m.tool_name.clone()),
                    second.as_ref().map(|m| m.tool_name.clone())
                );
            }
        }
    }

    #[test]
    fn test_100_run_identical_matches() {
        let graph = build_standard_capability_graph();
        let intent = ControlIntent::FileRead {
            path: "/tmp/test.txt".into(),
        };
        let baseline = match_intent(&graph, &intent);

        for _ in 0..100 {
            let result = match_intent(&graph, &intent);
            assert_eq!(
                result.map(|m| m.tool_name),
                baseline.as_ref().map(|m| m.tool_name.clone())
            );
        }
    }

    // ── D1 Capability Registration Tests ─────────────────────────

    #[test]
    fn test_d1_match_file_list_directory() {
        let graph = build_standard_capability_graph();
        let intent = ControlIntent::FileListDirectory {
            path: "/tmp".into(),
        };
        let result = match_intent(&graph, &intent).expect("file_list_directory should match");
        assert_eq!(result.tool_name, "list_directory");
        assert_eq!(
            result.required_permission,
            crate::platform::control::permission::PermissionTier::ReadOnly
        );
    }

    #[test]
    fn test_d1_match_file_create_directory() {
        let graph = build_standard_capability_graph();
        let intent = ControlIntent::FileCreateDirectory {
            path: "/tmp/test_dir".into(),
        };
        let result = match_intent(&graph, &intent).expect("file_create_directory should match");
        assert_eq!(result.tool_name, "create_directory");
        assert_eq!(
            result.required_permission,
            crate::platform::control::permission::PermissionTier::UserConfirmed
        );
    }

    #[test]
    fn test_d1_match_file_delete() {
        let graph = build_standard_capability_graph();
        let intent = ControlIntent::FileDelete {
            path: "/tmp/test.txt".into(),
        };
        let result = match_intent(&graph, &intent).expect("file_delete should match");
        assert_eq!(result.tool_name, "delete_file");
        assert_eq!(
            result.required_permission,
            crate::platform::control::permission::PermissionTier::UserConfirmed
        );
    }

    #[test]
    fn test_d1_all_six_capabilities_discoverable() {
        let graph = build_standard_capability_graph();
        let caps = graph.list_capabilities();
        for needed in &[
            "file_read",
            "file_write",
            "file_list_directory",
            "file_create_directory",
            "file_move",
            "file_delete",
        ] {
            assert!(
                caps.iter().any(|c| c == needed),
                "capability {} not found in graph",
                needed
            );
        }
    }

    // ── D3 Capability Registration Tests ─────────────────────────

    #[test]
    fn test_d3_all_seven_capabilities_discoverable() {
        let graph = build_standard_capability_graph();
        let caps = graph.list_capabilities();
        for needed in &[
            "get_cpu_usage",
            "get_memory_pressure",
            "get_battery_health",
            "get_storage_usage",
            "get_system_uptime",
            "get_installed_applications_inventory",
            "get_disk_health",
        ] {
            assert!(
                caps.iter().any(|c| c == needed),
                "capability {} not found in graph",
                needed
            );
        }
    }

    #[test]
    fn test_d3_match_get_cpu_usage() {
        let graph = build_standard_capability_graph();
        let intent = ControlIntent::GetCPUUsage;
        let result = match_intent(&graph, &intent).expect("get_cpu_usage should match");
        assert_eq!(result.tool_name, "get_cpu_usage");
        assert_eq!(
            result.required_permission,
            crate::platform::control::permission::PermissionTier::ReadOnly
        );
    }

    #[test]
    fn test_d3_match_get_memory_pressure() {
        let graph = build_standard_capability_graph();
        let intent = ControlIntent::GetMemoryPressure;
        let result = match_intent(&graph, &intent).expect("get_memory_pressure should match");
        assert_eq!(result.tool_name, "get_memory_pressure");
        assert_eq!(
            result.required_permission,
            crate::platform::control::permission::PermissionTier::ReadOnly
        );
    }

    #[test]
    fn test_d3_match_get_battery_health() {
        let graph = build_standard_capability_graph();
        let intent = ControlIntent::GetBatteryHealth;
        let result = match_intent(&graph, &intent).expect("get_battery_health should match");
        assert_eq!(result.tool_name, "get_battery_health");
        assert_eq!(
            result.required_permission,
            crate::platform::control::permission::PermissionTier::ReadOnly
        );
    }

    #[test]
    fn test_d3_match_get_storage_usage() {
        let graph = build_standard_capability_graph();
        let intent = ControlIntent::GetStorageUsage;
        let result = match_intent(&graph, &intent).expect("get_storage_usage should match");
        assert_eq!(result.tool_name, "get_storage_usage");
        assert_eq!(
            result.required_permission,
            crate::platform::control::permission::PermissionTier::ReadOnly
        );
    }

    #[test]
    fn test_d3_match_get_system_uptime() {
        let graph = build_standard_capability_graph();
        let intent = ControlIntent::GetSystemUptime;
        let result = match_intent(&graph, &intent).expect("get_system_uptime should match");
        assert_eq!(result.tool_name, "get_system_uptime");
        assert_eq!(
            result.required_permission,
            crate::platform::control::permission::PermissionTier::ReadOnly
        );
    }

    #[test]
    fn test_d3_match_get_installed_apps() {
        let graph = build_standard_capability_graph();
        let intent = ControlIntent::GetInstalledApplicationsInventory;
        let result = match_intent(&graph, &intent).expect("get_installed_applications_inventory should match");
        assert_eq!(result.tool_name, "get_installed_applications_inventory");
        assert_eq!(
            result.required_permission,
            crate::platform::control::permission::PermissionTier::ReadOnly
        );
    }

    #[test]
    fn test_d3_match_get_disk_health() {
        let graph = build_standard_capability_graph();
        let intent = ControlIntent::GetDiskHealth;
        let result = match_intent(&graph, &intent).expect("get_disk_health should match");
        assert_eq!(result.tool_name, "get_disk_health");
        assert_eq!(
            result.required_permission,
            crate::platform::control::permission::PermissionTier::ReadOnly
        );
    }

    #[test]
    fn test_d3_deterministic_matching_all_seven_100_runs() {
        let graph = build_standard_capability_graph();
        let intents: Vec<ControlIntent> = vec![
            ControlIntent::GetCPUUsage,
            ControlIntent::GetMemoryPressure,
            ControlIntent::GetBatteryHealth,
            ControlIntent::GetStorageUsage,
            ControlIntent::GetSystemUptime,
            ControlIntent::GetInstalledApplicationsInventory,
            ControlIntent::GetDiskHealth,
        ];

        for _ in 0..100 {
            for intent in &intents {
                let first = match_intent(&graph, intent);
                let second = match_intent(&graph, intent);
                assert_eq!(
                    first.as_ref().map(|m| m.tool_name.clone()),
                    second.as_ref().map(|m| m.tool_name.clone())
                );
            }
        }
    }

    #[test]
    fn test_d1_deterministic_matching_all_six_100_runs() {
        let graph = build_standard_capability_graph();
        let intents: Vec<ControlIntent> = vec![
            ControlIntent::FileRead { path: "a".into() },
            ControlIntent::FileWrite { path: "b".into(), content: "c".into() },
            ControlIntent::FileListDirectory { path: "/tmp".into() },
            ControlIntent::FileCreateDirectory { path: "/tmp/new".into() },
            ControlIntent::FileMove { source: "s".into(), destination: "d".into() },
            ControlIntent::FileDelete { path: "f".into() },
        ];

        for _ in 0..100 {
            for intent in &intents {
                let first = match_intent(&graph, intent);
                let second = match_intent(&graph, intent);
                assert_eq!(
                    first.as_ref().map(|m| m.tool_name.clone()),
                    second.as_ref().map(|m| m.tool_name.clone())
                );
            }
        }
    }
}
