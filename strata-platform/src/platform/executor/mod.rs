// Strata Platform — Execution Orchestrator Layer
//
// Deterministic execution loop for tool-calling workflows.
// Converts ToolCall output into controlled execution with ModelEngine re-entry,
// explicit session tracking, and safe termination.
//
// ## Architecture
// ```
// Input → ExecutionOrchestrator::execute()
//          ├── extract ToolCall from CanonicalModelResponse
//          ├── execute via ToolExecutor
//          ├── call ModelEngine for text synthesis
//          └── return ExecutionSession
//
// OrchestratorLoop::run() wraps execute() in termination-checked loop
// ```
//
// ## Contract
// - No kernel, registry, or provider state mutation
// - Fully deterministic: same input → same ExecutionSession
// - Tool failures are captured, never corrupt system state
// - Bounded by max_iterations hard cap

pub mod orchestrator;
pub mod r#loop;
pub mod state;

pub use orchestrator::ExecutionOrchestrator;
pub use r#loop::OrchestratorLoop;
pub use state::{
    ExecutionSession, ExecutionTraceSnapshot, TerminationReason, ToolCallRecord, ToolResultRecord,
};
