//! Workflow Control Surface (D3).
//!
//! Handles multi-step tasks, chained tool execution,
//! and structured task graphs.
//!
//! Workflow intents decompose into sub-intents that are individually
//! resolved, permitted, and executed by the pipeline.

use crate::platform::control::intent::ControlIntent;
use crate::platform::control::surface::ControlSurface;

#[derive(Debug)]
pub struct WorkflowControlSurface;

impl ControlSurface for WorkflowControlSurface {
    fn name(&self) -> &'static str {
        "workflow"
    }

    fn supports(&self, intent: &ControlIntent) -> bool {
        matches!(
            intent,
            ControlIntent::MultiStepTask { .. }
                | ControlIntent::ChainedToolExecution { .. }
                | ControlIntent::StructuredTaskGraph { .. }
        )
    }

    fn supported_intents(&self) -> Vec<&'static str> {
        vec![
            "multi_step_task",
            "chained_tool_execution",
            "structured_task_graph",
        ]
    }
}
