pub mod session;
pub mod runtime;
pub mod interface;
pub mod format;
pub mod workflow;
pub mod persistence;
pub mod api;
pub mod observability;
pub mod external_api;
pub mod command;
pub mod model;
pub mod audit;
pub mod service;
pub mod ui;
pub mod tool;
pub mod execution_loop;
pub mod executor;

// Public API surface — what external consumers should use.
// ExternalApi answers questions (read-only, snapshot queries).
// CommandApi performs actions (write-only, mutations).
// PlatformApi is the internal mutation layer (not for external use).
// ModelEngine is the deterministic language translation layer.
// UiApp is the minimal rendering layer.
pub use api::public::{PlatformApi, PlatformCheckpoint};
pub use command::{CommandApi, CommandRequest, CommandResult};
pub use execution_loop::{ExecutionLoop, ExecutionState};
pub use external_api::ExternalApi;
pub use interface::cli::CliCommand;
pub use model::{
    ModelEngine, ModelIntent, ModelResponse, QueryType, ReferencedSnapshot, ResponseType,
    TargetScope,
};
pub use model::outlet::{
    CanonicalModelResponse, ExecutionContext, ModelMetadata, ModelOutletError, ModelRequest,
    ModelStructuredOutput, SessionMetadata,
};
pub use executor::{
    ExecutionOrchestrator, ExecutionSession, ExecutionTraceSnapshot, OrchestratorLoop,
    TerminationReason, ToolCallRecord, ToolResultRecord,
};
pub use tool::{
    Tool, ToolContext, ToolExecutor, ToolInput, ToolRegistry, ToolResult, ToolSchema,
};
pub use observability::{
    ExecutionSnapshot, SessionSnapshot, SnapshotEngine, SystemSnapshot, TraceSnapshot,
};
pub use session::types::Session;
pub use ui::UiApp;
