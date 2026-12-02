// Strata Platform — Execution Loop Foundation
//
// Lightweight, deterministic execution loop for multi-step tool-calling
// workflows. Foundation only — full iteration logic is deferred.
//
// ## Flow (future)
// User Input → ModelEngine → ModelOutlet → CanonicalModelResponse
//   → ToolCall → ToolExecutor → result → ModelEngine →
//   → loop until max_iterations or natural termination
//
// ## Contract
// - No decisions, planning, or AI logic — just iteration control
// - Stateless between invocations (state is ExecutionState only)
// - Deterministic: same sequence → same outcome

pub mod r#loop;
pub mod state;

pub use r#loop::ExecutionLoop;
pub use state::ExecutionState;
