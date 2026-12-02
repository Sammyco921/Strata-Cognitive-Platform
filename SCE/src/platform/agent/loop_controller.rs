use crate::platform::agent::session::CognitionSession;
use crate::platform::agent::termination::{evaluate_termination, TerminationReason};
use crate::platform::execution_graph::api::ExternalApi;
use crate::platform::execution_graph::engine::ModelEngine;
use crate::platform::execution_graph::runtime::ExecutionGraphResult;
use crate::platform::planner::plan::ModelIntent;

/// AgentLoopController orchestrates the deterministic cognitive loop.
///
/// Responsibility:
/// - Execute iterative cognition cycles
/// - Coordinate PlannerEngine, ExecutionGraphRuntime, MemoryEngine
/// - Enforce termination rules
/// - Maintain deterministic loop state
///
/// Ownership: loop state only. All other components are accessed
/// through ExternalApi.
#[derive(Debug)]
pub struct AgentLoopController {
    model_engine: ModelEngine,
    session_counter: u64,
}

impl AgentLoopController {
    pub fn new() -> Self {
        AgentLoopController {
            model_engine: ModelEngine::new(),
            session_counter: 0,
        }
    }

    /// Run the deterministic cognitive loop.
    ///
    /// Flow:
    /// 1. Intent generation via ModelEngine
    /// 2. Memory injection via ExecutionGraphRuntime (internal)
    /// 3. Plan generation via PlannerEngine (internal to runtime)
    /// 4. Execution via ExecutionGraphRuntime
    /// 5. Memory ingestion via ExecutionGraphRuntime (internal)
    /// 6. Termination evaluation
    /// 7. Loop or exit
    ///
    /// Returns a CognitionSession capturing the full cycle.
    pub fn run_loop(
        &mut self,
        initial_input: &str,
        external: &mut ExternalApi,
        max_iterations: u32,
    ) -> CognitionSession {
        let session_id = format!("session_{}", self.session_counter);
        self.session_counter += 1;

        let cmd_api = external.command_api();
        let mut current_input = initial_input.to_string();
        let mut last_execution_result: Option<ExecutionGraphResult> = None;
        let mut current_intent: Option<ModelIntent> = None;
        let mut iteration_count: u32 = 0;
        let mut termination_reason: Option<TerminationReason> = None;

        while iteration_count < max_iterations {
            // Step 1: Intent generation
            let intent = self
                .model_engine
                .parse_intent(&current_input);
            current_intent = Some(intent.clone());

            // Steps 2-5: Execute (runtime handles memory injection,
            // plan generation, execution, and memory ingestion internally)
            let result = cmd_api.execute_graph(&current_input).clone();
            last_execution_result = Some(result.clone());

            iteration_count += 1;

            // Step 6: Termination evaluation
            termination_reason = evaluate_termination(&result, iteration_count, max_iterations);

            if termination_reason.is_some() {
                break;
            }

            // Step 7: If not terminated, update input from last execution result.
            // For tool-based agents, this feeds tool results back as new queries.
            // For non-tool agents (current mock), NoToolCallsRemaining always
            // terminates on iteration 1, making this path a no-op until v0.24.
            match result.final_output {
                Some(ref output) if !output.is_empty() => {
                    current_input = output.clone();
                }
                _ => {
                    termination_reason = Some(TerminationReason::EmptyResponse);
                    break;
                }
            }
        }

        // If we exited the loop without a termination reason (e.g., max iterations),
        // ensure termination_reason is set
        let reason = termination_reason.unwrap_or(TerminationReason::MaxIterationsReached);

        // Build CognitionSession from final accumulated state
        let active_intent = current_intent.unwrap_or_else(|| {
            self.model_engine.parse_intent(&current_input)
        });
        let plan_graph = cmd_api
            .plan_graph()
            .map(|pg| crate::platform::planner::snapshot::PlanGraphSnapshot::from_graph(pg))
            .unwrap_or_default();
        let execution_graph_state = last_execution_result
            .as_ref()
            .map(|r| r.graph_snapshot.clone())
            .unwrap_or_else(|| {
                crate::platform::execution_graph::snapshot::ExecutionGraphSnapshot {
                    root_node_id: String::new(),
                    current_node_id: None,
                    nodes: vec![],
                    edges: vec![],
                    node_count: 0,
                    edge_count: 0,
                    iteration_count: 0,
                }
            });
        let memory_context = cmd_api.get_memory();

        CognitionSession {
            session_id,
            active_intent,
            plan_graph,
            execution_graph_state,
            memory_context,
            iteration_count,
            termination_reason: Some(reason),
            last_execution_result,
        }
    }
}

impl Default for AgentLoopController {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::capability::build_standard_capability_graph;
    use crate::platform::control::permission::PermissionManager;
    use crate::platform::control::pipeline::ControlPipeline;
    use crate::platform::control::ControlLayer;
    use crate::platform::model::providers::{
        ProviderCapabilities, ProviderManager, ProviderSummary,
    };
    use std::sync::Arc;

    fn make_control_layer() -> ControlLayer {
        let graph = build_standard_capability_graph();
        let tools = crate::platform::execution_graph::tools::ToolExecutor::new();
        let pipeline = ControlPipeline::new(tools);
        let pm = PermissionManager::new();
        ControlLayer::new(graph, pipeline, pm)
    }

    fn make_external() -> ExternalApi {
        let mut mgr = ProviderManager::new();
        mgr.register(
            ProviderSummary::new("ollama", "Ollama", ProviderCapabilities::light()),
            10,
        );
        let mgr = Arc::new(mgr);
        ExternalApi::new(mgr, make_control_layer())
    }

    #[test]
    fn test_run_loop_basic() {
        let mut controller = AgentLoopController::new();
        let mut external = make_external();
        let session = controller.run_loop("hello", &mut external, 3);
        assert!(session.iteration_count > 0);
        assert!(session.is_terminated());
    }

    #[test]
    fn test_run_loop_creates_session() {
        let mut controller = AgentLoopController::new();
        let mut external = make_external();
        let session = controller.run_loop("test query", &mut external, 5);
        assert!(session.session_id.starts_with("session_"));
        assert!(!session.active_intent.query.is_empty());
    }

    #[test]
    fn test_run_loop_includes_plan_graph() {
        let mut controller = AgentLoopController::new();
        let mut external = make_external();
        let session = controller.run_loop("plan test", &mut external, 3);
        assert!(session.plan_graph.node_count > 0);
    }

    #[test]
    fn test_run_loop_includes_memory() {
        let mut controller = AgentLoopController::new();
        let mut external = make_external();
        let session = controller.run_loop("memory test", &mut external, 3);
        assert!(session.memory_context.node_count > 0);
    }

    #[test]
    fn test_run_loop_includes_execution_graph() {
        let mut controller = AgentLoopController::new();
        let mut external = make_external();
        let session = controller.run_loop("exec test", &mut external, 3);
        assert!(session.execution_graph_state.node_count > 0);
    }

    #[test]
    fn test_run_loop_max_iterations_respected() {
        let mut controller = AgentLoopController::new();
        let mut external = make_external();
        let session = controller.run_loop("loop test", &mut external, 2);
        assert!(session.iteration_count <= 2);
    }

    #[test]
    fn test_run_loop_termination_reason_set() {
        let mut controller = AgentLoopController::new();
        let mut external = make_external();
        let session = controller.run_loop("terminate test", &mut external, 5);
        assert!(session.termination_reason.is_some());
    }

    #[test]
    fn test_100_run_loop_determinism() {
        let first = {
            let mut controller = AgentLoopController::new();
            let mut external = make_external();
            controller.run_loop("deterministic test", &mut external, 3)
        };

        for _ in 0..100 {
            let mut controller = AgentLoopController::new();
            let mut external = make_external();
            let session = controller.run_loop("deterministic test", &mut external, 3);
            assert_eq!(
                session.iteration_count,
                first.iteration_count,
                "iteration count mismatch"
            );
            assert_eq!(
                session.termination_reason,
                first.termination_reason,
                "termination reason mismatch"
            );
            assert_eq!(
                session.plan_graph.node_count,
                first.plan_graph.node_count,
                "plan graph node count mismatch"
            );
            assert_eq!(
                session.memory_context.node_count,
                first.memory_context.node_count,
                "memory node count mismatch"
            );
            assert_eq!(
                session.execution_graph_state.node_count,
                first.execution_graph_state.node_count,
                "execution graph node count mismatch"
            );
        }
    }

    #[test]
    fn test_100_run_loop_identical_sessions() {
        let mut controller = AgentLoopController::new();
        let mut external = make_external();
        let first = controller.run_loop("identity test", &mut external, 3);

        for _ in 0..100 {
            let mut controller = AgentLoopController::new();
            let mut external = make_external();
            let session = controller.run_loop("identity test", &mut external, 3);
            assert_eq!(session.iteration_count, first.iteration_count);
            assert_eq!(session.termination_reason, first.termination_reason);
        }
    }

    #[test]
    fn test_100_run_loop_termination_determinism() {
        let mut controller = AgentLoopController::new();
        let mut external = make_external();
        let first = controller.run_loop("term test", &mut external, 2);

        for _ in 0..100 {
            let mut controller = AgentLoopController::new();
            let mut external = make_external();
            let session = controller.run_loop("term test", &mut external, 2);
            assert_eq!(
                session.termination_reason,
                first.termination_reason,
                "termination reason should be deterministic"
            );
        }
    }

    #[test]
    fn test_100_run_loop_execution_consistency() {
        let mut controller = AgentLoopController::new();
        let mut external = make_external();
        let first = controller.run_loop("exec consistency", &mut external, 3);

        for _ in 0..100 {
            let mut controller = AgentLoopController::new();
            let mut external = make_external();
            let session = controller.run_loop("exec consistency", &mut external, 3);
            assert_eq!(
                session.execution_graph_state.node_count,
                first.execution_graph_state.node_count
            );
        }
    }
}
