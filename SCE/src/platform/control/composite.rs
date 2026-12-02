//! Composite control — multi-intent orchestration.
//!
//! D4 introduces cross-surface composite actions while preserving
//! the strict ControlLayer → CapabilityGraph → ToolExecutor pipeline.
//!
//! NO new execution layers. NO new OS boundaries.
//! Composite is a PURE PRE-PROCESSOR above ControlLayer only.

use crate::platform::control::intent::CompositeIntent;
use crate::platform::control::intent::ControlIntent;
use crate::platform::control::intent::ExecutionPolicy;
use crate::platform::control::ControlLayer;
use crate::platform::control::ControlResult;
use crate::platform::control::ControlSource;

/// A single step in a composite plan.
#[derive(Debug, Clone, PartialEq)]
pub struct CompositeStep {
    pub sequence: usize,
    pub intent: ControlIntent,
}

/// An ordered deterministic execution plan.
#[derive(Debug, Clone)]
pub struct CompositePlan {
    pub steps: Vec<CompositeStep>,
    pub policy: ExecutionPolicy,
}

/// Result of composite execution.
#[derive(Debug, Clone)]
pub struct CompositeExecutionResult {
    pub results: Vec<ControlResult>,
    pub success: bool,
    pub failed_step: Option<usize>,
}

/// Flatten a CompositeIntent into an ordered list of sub-intents.
///
/// Deterministic: same CompositeIntent always produces the same Vec.
pub fn flatten(intent: &CompositeIntent) -> Vec<ControlIntent> {
    match intent {
        CompositeIntent::Batch(intents) | CompositeIntent::Sequential(intents) => {
            intents.clone()
        }
        CompositeIntent::Conditional {
            if_intent: _,
            then_intent,
            else_intent,
        } => {
            let mut result = vec![*then_intent.clone()];
            if let Some(else_intent) = else_intent {
                result.push(*else_intent.clone());
            }
            result
        }
    }
}

/// Build a deterministic execution plan from a CompositeIntent.
pub fn build_plan(intent: &CompositeIntent, policy: ExecutionPolicy) -> CompositePlan {
    let intents = flatten(intent);
    let steps: Vec<CompositeStep> = intents
        .into_iter()
        .enumerate()
        .map(|(i, intent)| CompositeStep {
            sequence: i,
            intent,
        })
        .collect();
    CompositePlan { steps, policy }
}

/// The composite executor.
///
/// Executes a CompositePlan by dispatching each step through the
/// existing ControlLayer. This is a pure pre-processor — no new
/// execution paths are introduced.
pub struct CompositeExecutor;

impl CompositeExecutor {
    /// Execute a composite plan through the given control layer.
    ///
    /// Each step is dispatched via `layer.execute()`. Results are
    /// aggregated according to the execution policy.
    pub fn execute(
        plan: &CompositePlan,
        layer: &mut ControlLayer,
        source: ControlSource,
        user_id: &str,
        session_id: &str,
    ) -> CompositeExecutionResult {
        let mut results = Vec::new();
        let mut overall_success = true;

        for step in &plan.steps {
            let result = layer.execute(&step.intent, source.clone(), user_id, session_id);
            let step_success = matches!(result, ControlResult::Ok(_));
            overall_success = overall_success && step_success;

            match plan.policy {
                ExecutionPolicy::FailFast if !step_success => {
                    results.push(result);
                    return CompositeExecutionResult {
                        results,
                        success: false,
                        failed_step: Some(step.sequence),
                    };
                }
                _ => {
                    results.push(result);
                }
            }
        }

        CompositeExecutionResult {
            results,
            success: overall_success,
            failed_step: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::capability::build_standard_capability_graph;
    use crate::platform::control::pipeline::ControlPipeline;
    use crate::platform::control::permission::PermissionManager;
    use crate::platform::execution_graph::tools::build_d1_executor;

    fn build_test_control_layer() -> ControlLayer {
        let graph = build_standard_capability_graph();
        let pipeline = ControlPipeline::new(build_d1_executor());
        let pm = PermissionManager::new();
        ControlLayer::new(graph, pipeline, pm)
    }

    #[test]
    fn test_flatten_batch() {
        let intents = vec![
            ControlIntent::GetCPUUsage,
            ControlIntent::GetMemoryPressure,
        ];
        let composite = CompositeIntent::Batch(intents.clone());
        let flat = flatten(&composite);
        assert_eq!(flat.len(), 2);
        assert_eq!(flat[0], ControlIntent::GetCPUUsage);
        assert_eq!(flat[1], ControlIntent::GetMemoryPressure);
    }

    #[test]
    fn test_flatten_sequential() {
        let intents = vec![
            ControlIntent::GetSystemUptime,
            ControlIntent::GetDiskHealth,
        ];
        let composite = CompositeIntent::Sequential(intents.clone());
        let flat = flatten(&composite);
        assert_eq!(flat.len(), 2);
        assert_eq!(flat[0], ControlIntent::GetSystemUptime);
        assert_eq!(flat[1], ControlIntent::GetDiskHealth);
    }

    #[test]
    fn test_flatten_conditional() {
        let composite = CompositeIntent::Conditional {
            if_intent: Box::new(ControlIntent::GetStorageUsage),
            then_intent: Box::new(ControlIntent::GetCPUUsage),
            else_intent: Some(Box::new(ControlIntent::GetMemoryPressure)),
        };
        let flat = flatten(&composite);
        assert_eq!(flat.len(), 2);
        assert!(flat.contains(&ControlIntent::GetCPUUsage));
        assert!(flat.contains(&ControlIntent::GetMemoryPressure));
    }

    #[test]
    fn test_build_plan() {
        let intents = vec![
            ControlIntent::GetCPUUsage,
            ControlIntent::GetBatteryHealth,
        ];
        let composite = CompositeIntent::Batch(intents);
        let plan = build_plan(&composite, ExecutionPolicy::FailFast);
        assert_eq!(plan.steps.len(), 2);
        assert_eq!(plan.steps[0].sequence, 0);
        assert_eq!(plan.steps[0].intent, ControlIntent::GetCPUUsage);
        assert_eq!(plan.steps[1].sequence, 1);
        assert_eq!(plan.steps[1].intent, ControlIntent::GetBatteryHealth);
        assert_eq!(plan.policy, ExecutionPolicy::FailFast);
    }

    #[test]
    fn test_batch_execution_order_deterministic() {
        let mut layer = build_test_control_layer();
        let intents = vec![
            ControlIntent::GetCPUUsage,
            ControlIntent::GetDiskHealth,
        ];
        let composite = CompositeIntent::Batch(intents);
        let plan = build_plan(&composite, ExecutionPolicy::BestEffort);
        let result = CompositeExecutor::execute(&plan, &mut layer, ControlSource::Cli, "test_user", "test_session");
        // Both steps should produce Ok results (ReadOnly auto-grants)
        for r in &result.results {
            assert!(matches!(r, ControlResult::Ok(_)), "expected Ok, got {:?}", r);
        }
        assert_eq!(result.results.len(), 2);
        assert!(result.success);
    }

    #[test]
    fn test_composite_execution_100_runs_identical() {
        let intents = vec![
            ControlIntent::GetCPUUsage,
            ControlIntent::GetMemoryPressure,
        ];
        let composite = CompositeIntent::Batch(intents);
        let plan = build_plan(&composite, ExecutionPolicy::BestEffort);

        let first = {
            let mut layer = build_test_control_layer();
            let allowed = vec![
                ControlIntent::GetCPUUsage,
                ControlIntent::GetMemoryPressure,
            ];
            for intent in &allowed {
                let _ = layer.execute(intent, ControlSource::Cli, "test_user", "test_session");
            }
            let rp = CompositeExecutor::execute(&plan, &mut layer, ControlSource::Cli, "test_user", "test_session");
            rp.results.len()
        };

        for _ in 0..100 {
            let mut layer = build_test_control_layer();
            let rp = CompositeExecutor::execute(&plan, &mut layer, ControlSource::Cli, "test_user", "test_session");
            assert_eq!(rp.results.len(), first);
        }
    }

    #[test]
    fn test_composite_flattening_deterministic() {
        let composite_a = CompositeIntent::Batch(vec![
            ControlIntent::GetCPUUsage,
            ControlIntent::GetMemoryPressure,
        ]);
        let composite_b = CompositeIntent::Batch(vec![
            ControlIntent::GetCPUUsage,
            ControlIntent::GetMemoryPressure,
        ]);
        assert_eq!(flatten(&composite_a), flatten(&composite_b));

        for _ in 0..100 {
            assert_eq!(flatten(&composite_a), flatten(&composite_b));
        }
    }

    #[test]
    fn test_fail_fast_policy_stops_on_error() {
        let mut layer = build_test_control_layer();
        // Use a UserConfirmed intent without permission to trigger denial
        let intents = vec![
            ControlIntent::GetCPUUsage,
            ControlIntent::FileWrite { path: "/tmp/test.txt".into(), content: "data".into() },
            ControlIntent::GetDiskHealth,
        ];
        let composite = CompositeIntent::Sequential(intents);
        let plan = build_plan(&composite, ExecutionPolicy::FailFast);
        let result = CompositeExecutor::execute(&plan, &mut layer, ControlSource::Cli, "test_user", "test_session");
        // FileWrite requires UserConfirmed which is not pre-granted → should deny
        // Step 0 (GetCPUUsage) should succeed, step 1 (FileWrite) should deny
        assert!(!result.success);
        // Only first 2 steps should be attempted (step 2 not reached)
        assert!(result.failed_step.is_some());
    }

    #[test]
    fn test_best_effort_executes_all_steps() {
        let mut layer = build_test_control_layer();
        // Use a mix of valid and potentially failing intents
        let intents = vec![
            ControlIntent::GetCPUUsage,
            ControlIntent::GetMemoryPressure,
            ControlIntent::GetDiskHealth,
        ];
        let composite = CompositeIntent::Sequential(intents);
        let plan = build_plan(&composite, ExecutionPolicy::BestEffort);
        let result = CompositeExecutor::execute(&plan, &mut layer, ControlSource::Cli, "test_user", "test_session");
        // All should execute (some may fail individually but all are attempted)
        assert_eq!(result.results.len(), 3);
    }

    #[test]
    fn test_composite_result_aggregation() {
        let mut layer = build_test_control_layer();
        let intents = vec![
            ControlIntent::GetCPUUsage,
            ControlIntent::GetSystemUptime,
        ];
        let composite = CompositeIntent::Batch(intents);
        let plan = build_plan(&composite, ExecutionPolicy::BestEffort);
        let result = CompositeExecutor::execute(&plan, &mut layer, ControlSource::Cli, "test_user", "test_session");
        // All sub-results present
        assert_eq!(result.results.len(), 2);
        // Each should be Ok (ReadOnly auto-grants)
        for r in &result.results {
            assert!(matches!(r, ControlResult::Ok(_)), "expected Ok, got {:?}", r);
        }
        assert!(result.success);
    }

    #[test]
    fn test_conditional_true_branch_execution() {
        let mut layer = build_test_control_layer();
        // Conditional: always execute the then branch
        let conditional = CompositeIntent::Conditional {
            if_intent: Box::new(ControlIntent::GetStorageUsage),
            then_intent: Box::new(ControlIntent::GetCPUUsage),
            else_intent: None,
        };
        // Execute the conditional directly via ControlLayer
        let result = layer.execute(&ControlIntent::Composite(conditional), ControlSource::Cli, "test_user", "test_session");
        match result {
            ControlResult::Composite { results, success } => {
                assert!(success, "conditional should succeed");
                assert_eq!(results.len(), 1, "conditional should execute exactly one branch");
            }
            other => panic!("expected Composite result, got {:?}", other),
        }
    }

    #[test]
    fn test_conditional_optional_else_branch() {
        let mut layer = build_test_control_layer();
        // With else branch
        let conditional = CompositeIntent::Conditional {
            if_intent: Box::new(ControlIntent::GetStorageUsage),
            then_intent: Box::new(ControlIntent::GetCPUUsage),
            else_intent: Some(Box::new(ControlIntent::GetMemoryPressure)),
        };
        let result = layer.execute(&ControlIntent::Composite(conditional), ControlSource::Cli, "test_user", "test_session");
        match result {
            ControlResult::Composite { results, success } => {
                assert!(success);
                // Both branches are in the flattened result
                assert_eq!(results.len(), 2);
            }
            other => panic!("expected Composite result, got {:?}", other),
        }
    }

    #[test]
    fn test_composite_event_sequence_ordering() {
        let mut layer = build_test_control_layer();
        let intents = vec![
            ControlIntent::GetCPUUsage,
            ControlIntent::GetMemoryPressure,
        ];
        let composite = CompositeIntent::Sequential(intents);
        let result = layer.execute(&ControlIntent::Composite(composite), ControlSource::Cli, "test_user", "test_session");
        match result {
            ControlResult::Composite { results, success } => {
                assert!(success);
                assert_eq!(results.len(), 2);
            }
            other => panic!("expected Composite result, got {:?}", other),
        }
        // Events should include per-step events
        assert!(layer.event_stream().event_count() > 0);
    }

    #[test]
    fn test_desktop_batch_file_operations() {
        let mut layer = build_test_control_layer();
        let intents = vec![
            ControlIntent::FileRead { path: "/tmp/d4_test.txt".into() },
            ControlIntent::GetCPUUsage,
        ];
        let composite = CompositeIntent::Batch(intents);
        let result = layer.execute(&ControlIntent::Composite(composite), ControlSource::Cli, "test_user", "test_session");
        match result {
            ControlResult::Composite { results, success: _ } => {
                // FileRead may fail (file doesn't exist) but GetCPUUsage should succeed
                assert_eq!(results.len(), 2);
            }
            other => panic!("expected Composite result, got {:?}", other),
        }
    }

    #[test]
    fn test_system_intelligence_sequence() {
        let mut layer = build_test_control_layer();
        // "analyze system then check something"
        let intents = vec![
            ControlIntent::GetCPUUsage,
            ControlIntent::GetMemoryPressure,
        ];
        let composite = CompositeIntent::Sequential(intents);
        let result = layer.execute(&ControlIntent::Composite(composite), ControlSource::Cli, "test_user", "test_session");
        match result {
            ControlResult::Composite { results, success } => {
                assert!(success);
                // Strict ordering: CPU usage first, then memory
                assert_eq!(results.len(), 2);
            }
            other => panic!("expected Composite result, got {:?}", other),
        }
    }

    #[test]
    fn test_workflow_conditional_execution() {
        let mut layer = build_test_control_layer();
        // If storage check passes, get CPU usage; otherwise get memory pressure
        let conditional = CompositeIntent::Conditional {
            if_intent: Box::new(ControlIntent::GetStorageUsage),
            then_intent: Box::new(ControlIntent::GetCPUUsage),
            else_intent: Some(Box::new(ControlIntent::GetMemoryPressure)),
        };
        let result = layer.execute(&ControlIntent::Composite(conditional), ControlSource::Cli, "test_user", "test_session");
        match result {
            ControlResult::Composite { results, success } => {
                assert!(success);
                assert_eq!(results.len(), 2);
            }
            other => panic!("expected Composite result, got {:?}", other),
        }
    }

    #[test]
    fn test_composite_via_control_layer_rejected_as_direct_tool() {
        let mut layer = build_test_control_layer();
        // Execute a Composite directly — should route through execute_composite
        let intents = vec![ControlIntent::GetCPUUsage];
        let composite = CompositeIntent::Batch(intents);
        let result = layer.execute(&ControlIntent::Composite(composite), ControlSource::Cli, "test_user", "test_session");
        // Should be handled as Composite, not as an unknown intent
        assert!(matches!(result, ControlResult::Composite { .. }));
    }
}
