// Strata Platform — Tool System
//
// Deterministic, stateless tool execution layer.
// Tools are registered declaratively and invoked via ToolExecutor.
// Tool system MUST NOT access PlatformApi — all context comes via ToolContext.

pub mod executor;
pub mod registry;
pub mod r#trait;
pub mod types;

pub use executor::ToolExecutor;
pub use r#trait::Tool;
pub use registry::ToolRegistry;
pub use types::{ToolContext, ToolInput, ToolResult, ToolSchema};
