//! Control pipeline — the core execution flow.
//!
//! ## Updated Flow (v0.27 + J3 Safety Layer)
//!
//! ```text
//! ControlIntent
//!   → CapabilityGraph.match_intent()  [deterministic lookup]
//!   → ControlLayer.validate_permissions()
//!   → ControlPipeline.dispatch_tool()  → ExecutionGuard → ToolExecutor → FailureZone capture
//!   → ControlLayer.emit_control_event()
//! ```
//!
//! The pipeline NO LONGER resolves intents directly.
//! Intent→tool mapping is owned by CapabilityGraph.
//! The pipeline is a stateless dispatcher with safety wrapping.

use crate::platform::control::event::ControlEventStream;
use crate::platform::control::intent::ControlIntent;
use crate::platform::control::permission::PermissionState;
use crate::platform::control::safety::execution_guard::{execute_with_guard, ExecutionGuard, GuardedResult};
use crate::platform::control::is_control_layer_active;
use crate::platform::execution_graph::graph::ToolResultPayload;
use crate::platform::execution_graph::tools::ToolExecutor;

/// Result of pipeline execution.
#[derive(Debug, Clone)]
pub struct PipelineResult {
    pub output: String,
    pub tool_results: Vec<String>,
    pub success: bool,
}

/// The control pipeline.
///
/// NOW: stateless dispatcher with safety wrapping.
/// Tool selection is handled by CapabilityGraph.
/// Permission validation is handled by PermissionManager.
/// Execution safety is enforced by ExecutionGuard.
///
/// RECEIVES ToolExecutor via constructor. NEVER constructs tools.
#[derive(Debug)]
pub struct ControlPipeline {
    tool_executor: ToolExecutor,
    safety_guard: ExecutionGuard,
}

impl ControlPipeline {
    pub fn new(tool_executor: ToolExecutor) -> Self {
        ControlPipeline {
            tool_executor,
            safety_guard: ExecutionGuard::default(),
        }
    }

    /// Replace the safety guard with a custom configuration.
    pub fn with_guard(mut self, guard: ExecutionGuard) -> Self {
        self.safety_guard = guard;
        self
    }

    /// Execute a single tool dispatch through the safety guard.
    ///
    /// Flow: Safety guard → Tool execution → Failure zone capture
    /// No resolution, no permission checks, no branching.
    pub fn dispatch(
        &self,
        tool_name: &str,
        tool_args: &str,
    ) -> crate::platform::execution_graph::graph::ToolResultPayload {
        #[cfg(debug_assertions)]
        assert!(
            is_control_layer_active(),
            "Tool dispatch bypass detected: ControlPipeline::dispatch() called outside ControlLayer::execute(). \
             All tool execution must route through ControlLayer."
        );

        // Execute through the safety guard
        let guarded: GuardedResult = execute_with_guard(
            &self.safety_guard,
            tool_name,
            tool_args,
            |name: &str, args: &str| {
                let call = crate::platform::execution_graph::graph::ToolCallPayload {
                    tool_name: name.to_string(),
                    args: args.to_string(),
                };
                self.tool_executor.execute(&call)
            },
        );

        // Convert guarded result back to ToolResultPayload
        // The guard may have blocked execution, in which case we return a clean failure
        ToolResultPayload {
            tool_name: tool_name.to_string(),
            result: if guarded.guard_triggered {
                guarded.guard_reason.unwrap_or_else(|| "Execution blocked by safety guard".into())
            } else {
                guarded.result
            },
            success: guarded.success && !guarded.guard_triggered,
        }
    }

    /// Execute a resolved/intent pair through tool dispatch.
    pub fn execute(
        &self,
        intent: &ControlIntent,
        tool_name: &str,
        tool_args: &str,
        _permission_state: &PermissionState,
        _event_stream: &mut ControlEventStream,
    ) -> PipelineResult {
        match intent {
            ControlIntent::MultiStepTask { steps } => {
                self.execute_multi_step(steps)
            }
            ControlIntent::ChainedToolExecution { chain } => {
                self.execute_chain(chain)
            }
            _ => {
                let result = self.dispatch(tool_name, tool_args);
                PipelineResult {
                    output: result.result.clone(),
                    tool_results: vec![result.result],
                    success: result.success,
                }
            }
        }
    }

    fn execute_multi_step(
        &self,
        steps: &[ControlIntent],
    ) -> PipelineResult {
        let mut all_results = Vec::new();
        let mut all_success = true;
        for step in steps {
            // Multi-step uses the step's own tools via CapabilityGraph,
            // but here we use a generic dispatcher for simplicity.
            let tag = crate::platform::capability::IntentTag::from_intent(step);
            let result = self.dispatch(&tag.0, &format!("{:?}", step));
            all_success = all_success && result.success;
            all_results.push(result.result.clone());
        }
        PipelineResult {
            output: all_results.join("\n"),
            tool_results: all_results,
            success: all_success,
        }
    }

    fn execute_chain(
        &self,
        chain: &[crate::platform::control::intent::ToolSpec],
    ) -> PipelineResult {
        let mut all_results = Vec::new();
        let mut all_success = true;
        let mut context = String::new();
        for spec in chain {
            let args = if context.is_empty() {
                spec.args.clone()
            } else {
                format!("{} | context: {}", spec.args, context)
            };
            let result = self.dispatch(&spec.tool_name, &args);
            all_success = all_success && result.success;
            context = result.result.clone();
            all_results.push(result.result);
        }
        PipelineResult {
            output: all_results.join("\n"),
            tool_results: all_results,
            success: all_success,
        }
    }
}
