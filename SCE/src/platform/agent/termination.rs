use crate::platform::execution_graph::runtime::ExecutionGraphResult;

/// Deterministic termination reasons for the cognitive loop.
///
/// Each variant represents a clearly defined stopping condition.
/// No randomness, no external state — purely structural evaluation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminationReason {
    MaxIterationsReached,
    NoToolCallsRemaining,
    ExecutionCompleted,
    EmptyResponse,
    StopSignal,
}

/// Evaluate termination conditions deterministically.
///
/// Rules (checked in order):
/// 1. MaxIterationsReached — iteration_count >= max_iterations
/// 2. ExecutionCompleted — final output starts with "FINAL:" or contains "<final>"
/// 3. StopSignal — output contains "<stop>" or "STOP_SIGNAL"
/// 4. EmptyResponse — no final_output or output is empty
/// 5. NoToolCallsRemaining — no ToolPlanNode in the plan AND iteration > 0
/// 6. Otherwise — not terminated (returns None)
pub fn evaluate_termination(
    result: &ExecutionGraphResult,
    iteration_count: u32,
    max_iterations: u32,
) -> Option<TerminationReason> {
    if iteration_count >= max_iterations {
        return Some(TerminationReason::MaxIterationsReached);
    }

    if let Some(ref output) = result.final_output {
        if output.starts_with("FINAL:") || output.contains("<final>") {
            return Some(TerminationReason::ExecutionCompleted);
        }

        if output.contains("<stop>") || output.contains("STOP_SIGNAL") {
            return Some(TerminationReason::StopSignal);
        }

        if output.is_empty() {
            return Some(TerminationReason::EmptyResponse);
        }
    } else {
        return Some(TerminationReason::EmptyResponse);
    }

    let has_tool_nodes = result
        .plan_snapshot
        .as_ref()
        .map(|snap| {
            snap.nodes
                .iter()
                .any(|n| n.node_type == crate::platform::planner::plan::PlanNodeType::ToolPlanNode)
        })
        .unwrap_or(false);

    if !has_tool_nodes && iteration_count > 0 {
        let non_tool_output = result
            .final_output
            .as_ref()
            .map(|o| !o.starts_with("TOOL_CALL:"))
            .unwrap_or(true);
        if non_tool_output {
            return Some(TerminationReason::NoToolCallsRemaining);
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::execution_graph::snapshot::ExecutionGraphSnapshot;
    use crate::platform::planner::snapshot::PlanGraphSnapshot;
    use crate::platform::planner::plan::{
        IntentPlanPayload, PlanNode, PlanNodeType, PlanPayload,
    };
    use crate::platform::model::capability::tier::CapabilityTier;

    fn make_result(
        final_output: Option<&str>,
        has_tool_nodes: bool,
        iterations: u32,
    ) -> ExecutionGraphResult {
        let mut nodes = Vec::new();
        if has_tool_nodes {
            nodes.push(PlanNode {
                node_id: "plan_tool_0".into(),
                node_type: PlanNodeType::ToolPlanNode,
                parent_node_id: None,
                dependencies: vec![],
                payload: PlanPayload::Intent(IntentPlanPayload {
                    query: "test".into(),
                    reasoning_depth: 3,
                    tool_support: true,
                }),
                estimated_cost: CapabilityTier::Light,
            });
        }
        ExecutionGraphResult {
            graph_snapshot: ExecutionGraphSnapshot {
                root_node_id: "intent_0".into(),
                current_node_id: None,
                nodes: vec![],
                edges: vec![],
                node_count: 0,
                edge_count: 0,
                iteration_count: iterations,
            },
            plan_snapshot: Some(PlanGraphSnapshot {
                root_node_id: "plan_intent_0".into(),
                nodes,
                edges: vec![],
                execution_order: vec![],
                node_count: if has_tool_nodes { 1 } else { 0 },
                edge_count: 0,
                validation_status: "valid".into(),
            }),
            final_output: final_output.map(|s| s.to_string()),
            iterations,
        }
    }

    #[test]
    fn test_max_iterations() {
        let result = make_result(Some("output"), false, 1);
        assert_eq!(
            evaluate_termination(&result, 5, 5),
            Some(TerminationReason::MaxIterationsReached)
        );
    }

    #[test]
    fn test_execution_completed() {
        let result = make_result(Some("FINAL:done"), false, 1);
        assert_eq!(
            evaluate_termination(&result, 1, 10),
            Some(TerminationReason::ExecutionCompleted)
        );
    }

    #[test]
    fn test_execution_completed_final_tag() {
        let result = make_result(Some("result <final> here"), false, 1);
        assert_eq!(
            evaluate_termination(&result, 1, 10),
            Some(TerminationReason::ExecutionCompleted)
        );
    }

    #[test]
    fn test_empty_response() {
        let result = make_result(Some(""), false, 1);
        assert_eq!(
            evaluate_termination(&result, 1, 10),
            Some(TerminationReason::EmptyResponse)
        );
    }

    #[test]
    fn test_no_final_output() {
        let result = make_result(None, false, 1);
        assert_eq!(
            evaluate_termination(&result, 1, 10),
            Some(TerminationReason::EmptyResponse)
        );
    }

    #[test]
    fn test_stop_signal() {
        let result = make_result(Some("result <stop> now"), false, 1);
        assert_eq!(
            evaluate_termination(&result, 1, 10),
            Some(TerminationReason::StopSignal)
        );
    }

    #[test]
    fn test_no_tool_calls_remaining() {
        let result = make_result(Some("intermediate result"), false, 2);
        assert_eq!(
            evaluate_termination(&result, 2, 10),
            Some(TerminationReason::NoToolCallsRemaining)
        );
    }

    #[test]
    fn test_not_terminated() {
        let result = make_result(Some("intermediate result"), true, 1);
        assert_eq!(evaluate_termination(&result, 1, 10), None);
    }

    #[test]
    fn test_100_run_determinism() {
        let result = make_result(Some("FINAL:done"), true, 1);
        let first = evaluate_termination(&result, 1, 10);
        for _ in 0..100 {
            assert_eq!(evaluate_termination(&result, 1, 10), first);
        }
    }

    #[test]
    fn test_deterministic_identical_inputs() {
        let a = make_result(Some("test"), true, 1);
        let b = make_result(Some("test"), true, 1);
        assert_eq!(
            evaluate_termination(&a, 1, 10),
            evaluate_termination(&b, 1, 10)
        );
    }
}
