//! # Planner — Phase H
//!
//! READ-ONLY: Explains what will happen before it happens.
//!
//! ## Strict Rules
//!
//! - MUST be derived from CapabilityGraph only
//! - MUST NOT assume hidden tools
//! - MUST NOT hallucinate capabilities
//! - MUST reflect real ToolExecutor registry
//!
//! ## Output
//!
//! ExecutionPlan with structured steps, estimated graph depth, risk flags.

use crate::agent::{ExecutionPlan, PlannedIntent, RiskFlag};
use crate::platform::capability::CapabilityGraph;
use crate::platform::control::intent::ControlIntent;

/// The Planner predicts execution structure using ONLY the CapabilityGraph.
///
/// It takes a list of intents and produces a plan describing what WOULD
/// happen if those intents were executed. No execution state is accessed.
pub struct Planner {
    capability_graph: CapabilityGraph,
}

impl Planner {
    /// Create a planner with a reference to the capability graph.
    pub fn new(capability_graph: CapabilityGraph) -> Self {
        Planner { capability_graph }
    }

    /// Plan the execution of a set of intents.
    ///
    /// For each intent, looks up the capability and produces a PlannedIntent.
    /// Intents without matching capabilities are flagged as MissingCapability.
    pub fn plan(&self, intents: &[ControlIntent]) -> ExecutionPlan {
        let mut steps: Vec<PlannedIntent> = Vec::new();
        let mut risk_flags: Vec<RiskFlag> = Vec::new();

        for intent in intents {
            let planned = self.plan_intent(intent);
            steps.push(planned);
        }

        // Collect risk flags across all steps
        for step in &steps {
            self.collect_risks(step, &mut risk_flags);
        }

        // Deduplicate risk flags
        risk_flags.sort_by(|a, b| a.description().cmp(&b.description()));
        risk_flags.dedup();

        let estimated_graph_depth = if steps.len() <= 1 {
            steps.len() as u32
        } else {
            // Estimate depth as log2(number of steps) + 1 minimum
            let min_depth = (steps.len() as f64).log2().ceil() as u32 + 1;
            std::cmp::max(min_depth, 2)
        };

        ExecutionPlan {
            steps,
            estimated_graph_depth,
            risk_flags,
        }
    }

    /// Plan a single intent — look up its capability and produce a step.
    fn plan_intent(&self, intent: &ControlIntent) -> PlannedIntent {
        let tag = crate::platform::capability::IntentTag::from_intent(intent);
        match self.capability_graph.match_intent(intent) {
            Some(node) => {
                let desc = format!("{} via {}", tag.0, node.tool_contract.tool_name);
                PlannedIntent {
                    intent: intent.clone(),
                    capability_id: node.id.clone(),
                    required_permission: node.required_permission.label().to_string(),
                    description: desc,
                }
            }
            None => PlannedIntent {
                intent: intent.clone(),
                capability_id: "unknown".into(),
                required_permission: "unknown".into(),
                description: format!("{} (no matching capability)", tag.0),
            },
        }
    }

    /// Collect risk flags for a planned intent.
    fn collect_risks(&self, step: &PlannedIntent, flags: &mut Vec<RiskFlag>) {
        if step.capability_id == "unknown" {
            flags.push(RiskFlag::MissingCapability(
                step.intent_tag_name(),
            ));
            return;
        }

        match step.intent {
            ControlIntent::FileWrite { .. }
            | ControlIntent::FileCreateDirectory { .. }
            | ControlIntent::FileMove { .. }
            | ControlIntent::FileDelete { .. } => {
                flags.push(RiskFlag::FilesystemModification);
            }
            ControlIntent::LaunchApplication { .. } => {
                flags.push(RiskFlag::ApplicationLaunch);
            }
            ControlIntent::GetCPUUsage
            | ControlIntent::GetMemoryPressure
            | ControlIntent::GetBatteryHealth
            | ControlIntent::GetStorageUsage
            | ControlIntent::GetSystemUptime
            | ControlIntent::GetInstalledApplicationsInventory
            | ControlIntent::GetDiskHealth
            | ControlIntent::SystemDiagnostics { .. } => {
                flags.push(RiskFlag::SystemIntrospection);
            }
            ControlIntent::MultiStepTask { .. }
            | ControlIntent::ChainedToolExecution { .. }
            | ControlIntent::StructuredTaskGraph { .. } => {
                flags.push(RiskFlag::MultiStepDependency);
            }
            _ => {}
        }
    }
}

/// Helper to extract a human-readable tag name from a planned intent.
trait IntentTagName {
    fn intent_tag_name(&self) -> String;
}

impl IntentTagName for PlannedIntent {
    fn intent_tag_name(&self) -> String {
        let tag = crate::platform::capability::IntentTag::from_intent(&self.intent);
        tag.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::capability::build_standard_capability_graph;

    fn test_planner() -> Planner {
        Planner::new(build_standard_capability_graph())
    }

    #[test]
    fn test_plan_single_intent() {
        let planner = test_planner();
        let intents = vec![ControlIntent::GetCPUUsage];
        let plan = planner.plan(&intents);
        assert_eq!(plan.steps.len(), 1);
        assert_eq!(plan.steps[0].capability_id, "cap_get_cpu_usage");
        assert_eq!(plan.steps[0].required_permission, "read_only");
    }

    #[test]
    fn test_plan_multiple_intents() {
        let planner = test_planner();
        let intents = vec![
            ControlIntent::GetCPUUsage,
            ControlIntent::GetMemoryPressure,
            ControlIntent::GetStorageUsage,
        ];
        let plan = planner.plan(&intents);
        assert_eq!(plan.steps.len(), 3);
        assert!(plan.estimated_graph_depth >= 1);
    }

    #[test]
    fn test_plan_unknown_intent_flagged() {
        let planner = test_planner();
        let intents = vec![ControlIntent::SystemDiagnostics {
            category: crate::platform::control::intent::DiagCategory::All,
        }];
        let plan = planner.plan(&intents);
        assert_eq!(plan.steps.len(), 1);
        assert_eq!(plan.steps[0].capability_id, "unknown");
    }

    #[test]
    fn test_risk_flags_filesystem() {
        let planner = test_planner();
        let intents = vec![ControlIntent::FileWrite {
            path: "/tmp/test.txt".into(),
            content: "data".into(),
        }];
        let plan = planner.plan(&intents);
        assert!(plan.risk_flags.contains(&RiskFlag::FilesystemModification));
    }

    #[test]
    fn test_risk_flags_introspection() {
        let planner = test_planner();
        let intents = vec![ControlIntent::GetCPUUsage];
        let plan = planner.plan(&intents);
        assert!(plan.risk_flags.contains(&RiskFlag::SystemIntrospection));
    }

    #[test]
    fn test_risk_flags_missing_capability() {
        let planner = test_planner();
        let intents = vec![ControlIntent::SystemDiagnostics {
            category: crate::platform::control::intent::DiagCategory::All,
        }];
        let plan = planner.plan(&intents);
        assert!(plan
            .risk_flags
            .iter()
            .any(|f| matches!(f, RiskFlag::MissingCapability(_))));
    }

    #[test]
    fn test_deterministic_planning() {
        let planner = test_planner();
        let intents = vec![
            ControlIntent::GetCPUUsage,
            ControlIntent::GetMemoryPressure,
        ];
        let first = planner.plan(&intents);
        for _ in 0..100 {
            let result = planner.plan(&intents);
            assert_eq!(result.steps.len(), first.steps.len());
            for (a, b) in result.steps.iter().zip(first.steps.iter()) {
                assert_eq!(a.capability_id, b.capability_id);
                assert_eq!(a.required_permission, b.required_permission);
            }
        }
    }
}
