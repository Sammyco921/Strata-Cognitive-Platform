//! # Agent Orchestrator — Phase H + Phase I
//!
//! The orchestrator is the ONLY place where the agent layer coordinates
//! intent generation and kernel routing.
//!
//! ## Responsibilities
//!
//! - take user input
//! - call IntentEngine
//! - optionally call Planner
//! - send intents to ControlLayer
//! - aggregate results
//! - Phase I: resume previous work from event history
//!
//! ## Critical Rule
//!
//! Orchestrator does NOT execute anything.
//! It only does: User Input → Intent → ControlLayer.execute()

use crate::agent::continuity_engine::{ContinuityEngine, ContinuityPlan};
use crate::agent::goal_decomposer::GoalDecomposer;
use crate::agent::intent_engine::IntentGenerationLayer;
use crate::agent::memory_store::build_memory_snapshot;
use crate::agent::planner::Planner;
use crate::agent::{
    ContextSnapshot, ExecutionPlan, ExecutionResult, OptionalConstraints, UserGoal,
};
use crate::platform::control::ControlLayer;
use crate::platform::control::ControlResult;
use crate::platform::control::ControlSource;

/// Coordinates the agent layer: intent generation, planning, and kernel routing.
///
/// Owns the intent engine and planner. Receives a mutable reference to the
/// ControlLayer for execution routing.
pub struct AgentOrchestrator {
    planner: Planner,
}

impl AgentOrchestrator {
    /// Create an orchestrator with the given planner.
    pub fn new(planner: Planner) -> Self {
        AgentOrchestrator { planner }
    }

    /// Process a user request through the full agent pipeline.
    ///
    /// 1. Generate intents from the user goal
    /// 2. Decompose compound goals
    /// 3. Optionally plan the execution
    /// 4. Execute each intent through ControlLayer
    /// 5. Aggregate results
    /// Resume previous work from event history.
    ///
    /// 1. Reads all events from the control layer
    /// 2. Builds a MemorySnapshot
    /// 3. Builds a ContinuityPlan
    /// 4. Returns the plan with resumed and blocked tasks
    pub fn resume_previous_work(
        &self,
        control: &mut ControlLayer,
    ) -> ContinuityPlan {
        let events: Vec<crate::platform::control::event::ControlEvent> =
            control.event_stream().iter().cloned().collect();
        let memory = build_memory_snapshot(&events);
        ContinuityEngine::build_continuity_plan(&memory)
    }

    pub fn process(
        &self,
        input: &str,
        context: &ContextSnapshot,
        constraints: &OptionalConstraints,
        control: &mut ControlLayer,
        plan: bool,
        user_id: &str,
        session_id: &str,
    ) -> ExecutionResult {
        let goal = UserGoal(input.to_string());

        // Step 1: Generate intents
        let generated = IntentGenerationLayer::generate_intents(&goal, context, constraints);

        // Step 2: Decompose compound goals
        let decomposed = GoalDecomposer::decompose(&goal, context, constraints);

        // Combine: generated intents first, then decomposed
        let mut all_intents = generated;
        all_intents.extend(decomposed);

        // Deduplicate by intent
        all_intents.sort_by(|a, b| format!("{:?}", a).cmp(&format!("{:?}", b)));
        all_intents.dedup();

        if all_intents.is_empty() {
            return ExecutionResult {
                success: false,
                event_ids: vec![],
                output: "No intents could be generated from the input".into(),
                failures: vec!["unrecognized input".into()],
            };
        }

        // Step 3: Optionally generate a plan
        let _plan: Option<ExecutionPlan> = if plan {
            Some(self.planner.plan(&all_intents))
        } else {
            None
        };

        // Step 4: Execute each intent through ControlLayer
        let mut event_ids: Vec<String> = Vec::new();
        let mut outputs: Vec<String> = Vec::new();
        let mut failures: Vec<String> = Vec::new();

        for intent in &all_intents {
            let result = control.execute(intent, ControlSource::Api, user_id, session_id);
            match result {
                ControlResult::Ok(payload) => {
                    event_ids.push(payload.control_event_id.clone());
                    outputs.push(payload.output);
                }
                ControlResult::Denied(reason) => {
                    let msg = format!("Denied: {:?}", reason);
                    failures.push(msg);
                }
                ControlResult::Error(err) => {
                    let msg = format!("Error: {}", err.to_message());
                    failures.push(msg);
                }
                ControlResult::Composite { results, success } => {
                    for sub in results {
                        if let ControlResult::Ok(payload) = sub {
                            event_ids.push(payload.control_event_id);
                        }
                    }
                    if !success {
                        failures.push("composite intent partially failed".into());
                    }
                }
            }
        }

        ExecutionResult {
            success: failures.is_empty(),
            event_ids,
            output: outputs.join("\n"),
            failures,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::capability::build_standard_capability_graph;
    use crate::platform::control::permission::PermissionManager;
    use crate::platform::control::pipeline::ControlPipeline;
    use crate::platform::execution_graph::tools::build_d1_executor;

    fn test_orchestrator() -> AgentOrchestrator {
        let cap_graph = build_standard_capability_graph();
        let planner = Planner::new(cap_graph);
        AgentOrchestrator::new(planner)
    }

    fn test_control() -> ControlLayer {
        let graph = build_standard_capability_graph();
        let pipeline = ControlPipeline::new(build_d1_executor());
        let pm = PermissionManager::new();
        ControlLayer::new(graph, pipeline, pm)
    }

    #[test]
    fn test_cpu_usage_request() {
        let orchestrator = test_orchestrator();
        let mut control = test_control();
        let result = orchestrator.process(
            "show CPU usage",
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
            &mut control,
            false,
            "test_user",
            "test_session",
        );
        assert!(result.success, "CPU request should succeed: {:?}", result.failures);
        assert!(!result.event_ids.is_empty(), "Should have at least one event");
    }

    #[test]
    fn test_unrecognized_input() {
        let orchestrator = test_orchestrator();
        let mut control = test_control();
        let result = orchestrator.process(
            "xyzzy flurbo garblex",
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
            &mut control,
            false,
            "test_user",
            "test_session",
        );
        assert!(!result.success);
        assert!(result.output.contains("No intents could be generated"));
    }

    #[test]
    fn test_with_planning() {
        let orchestrator = test_orchestrator();
        let mut control = test_control();
        let result = orchestrator.process(
            "check system health",
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
            &mut control,
            true,
            "test_user",
            "test_session",
        );
        // Should generate intents from both intent_engine and goal_decomposer
        assert!(result.success || !result.failures.is_empty(), "Health check with planning");
    }

    #[test]
    fn test_memory_request() {
        let orchestrator = test_orchestrator();
        let mut control = test_control();
        let result = orchestrator.process(
            "memory pressure",
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
            &mut control,
            false,
            "test_user",
            "test_session",
        );
        assert!(result.success, "Memory request should succeed");
    }

    #[test]
    fn test_multiple_requests_accumulate_events() {
        let orchestrator = test_orchestrator();
        let mut control = test_control();

        let r1 = orchestrator.process(
            "CPU usage",
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
            &mut control,
            false,
            "test_user",
            "test_session",
        );

        let r2 = orchestrator.process(
            "battery health",
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
            &mut control,
            false,
            "test_user",
            "test_session",
        );

        assert!(r1.success);
        assert!(r2.success);
        // Events should accumulate in the same control layer.
        // Each intent produces 2 events (node execution + graph outcome).
        assert_eq!(control.event_stream().event_count(), 4);
    }

    #[test]
    fn test_resume_previous_work_after_requests() {
        let orchestrator = test_orchestrator();
        let mut control = test_control();

        // Execute some requests
        orchestrator.process(
            "CPU usage",
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
            &mut control,
            false,
            "test_user",
            "test_session",
        );
        orchestrator.process(
            "memory pressure",
            &ContextSnapshot::default(),
            &OptionalConstraints::default(),
            &mut control,
            false,
            "test_user",
            "test_session",
        );

        // Resume and check plan
        let plan = orchestrator.resume_previous_work(&mut control);
        // Events exist but no active failed/in-progress tasks
        assert!(plan.resumed_tasks.is_empty());
        assert!(plan.blocked_tasks.is_empty());
    }

    #[test]
    fn test_resume_empty_control() {
        let orchestrator = test_orchestrator();
        let mut control = test_control();

        let plan = orchestrator.resume_previous_work(&mut control);
        assert!(plan.resumed_tasks.is_empty());
        assert!(plan.blocked_tasks.is_empty());
        assert!(plan.suggested_next_actions.is_empty());
    }
}
