//! Tool contracts — the execution contract between a capability and a tool.
//!
//! A ToolContract defines:
//! - Which tool to invoke
//! - The input/output schema (as a SchemaRef)
//! - Execution mode (sync vs async)
//! - Determinism class (pure vs side-effecting)

/// Execution mode for a tool.
#[derive(Debug, Clone, PartialEq)]
pub enum ExecutionMode {
    /// Synchronous — tool completes before returning.
    Sync,
    /// Asynchronous — tool may return a pending result.
    Async,
}

/// Determinism classification for a tool.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeterminismClass {
    /// Tool is a pure function — same input always produces same output.
    /// No side effects, no I/O, no system interaction.
    Pure,
    /// Tool may produce different outputs for the same input
    /// due to system state (file contents, process info, etc.).
    /// Still deterministic in the sense that the same system state
    /// produces the same output.
    SideEffecting,
}

/// A reference to an input or output schema.
#[derive(Debug, Clone)]
pub struct SchemaRef {
    /// Unique schema identifier, e.g. "file_read_input".
    pub id: String,
    /// JSON Schema representation of the expected data shape.
    pub schema_json: String,
}

impl SchemaRef {
    pub fn new(id: impl Into<String>, schema_json: impl Into<String>) -> Self {
        SchemaRef {
            id: id.into(),
            schema_json: schema_json.into(),
        }
    }
}

/// Execution contract binding a capability to a tool.
///
/// Defines WHAT tool to call, WHAT data to pass, WHAT to expect back,
/// and HOW the execution behaves.
#[derive(Debug, Clone)]
pub struct ToolContract {
    /// Name of the tool to invoke via ToolExecutor.
    pub tool_name: String,
    /// Expected input schema.
    pub input_schema: SchemaRef,
    /// Expected output schema.
    pub output_schema: SchemaRef,
    /// Whether execution is sync or async.
    pub execution_mode: ExecutionMode,
    /// Whether the tool is pure or side-effecting.
    pub determinism_class: DeterminismClass,
}
