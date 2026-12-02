use super::registry::ToolRegistry;
use super::types::{ToolInput, ToolResult};

/// Executes tools from the registry by ID.
///
/// ToolExecutor provides a single `execute(tool_id, input)` entry point.
/// It does NOT own or mutate state — the registry is read-only after creation.
pub struct ToolExecutor {
    registry: ToolRegistry,
}

impl ToolExecutor {
    pub fn new(registry: ToolRegistry) -> Self {
        ToolExecutor { registry }
    }

    /// Execute a tool by ID. Returns Ok(ToolResult) on success,
    /// or Err(message) if the tool is not found.
    pub fn execute(&self, tool_id: &str, input: ToolInput) -> Result<ToolResult, String> {
        match self.registry.get(tool_id) {
            Some(entry) => Ok(entry.tool.execute(input)),
            None => Err(format!("Tool not found: {}", tool_id)),
        }
    }

    pub fn registry(&self) -> &ToolRegistry {
        &self.registry
    }

    pub fn into_registry(self) -> ToolRegistry {
        self.registry
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::tool::r#trait::Tool;
    use crate::platform::tool::types::ToolContext;
    use crate::platform::tool::ToolSchema;
    use std::sync::Arc;

    #[derive(Debug)]
    struct GreetTool;

    impl Tool for GreetTool {
        fn execute(&self, input: ToolInput) -> ToolResult {
            let name = input.args.get("name").and_then(|v| v.as_str()).unwrap_or("world");
            ToolResult {
                success: true,
                output: serde_json::json!({"greeting": format!("Hello, {}!", name)}),
                error: None,
            }
        }
    }

    fn setup_registry() -> ToolRegistry {
        let mut registry = ToolRegistry::new();
        registry.register(
            "greet".to_string(),
            Arc::new(GreetTool),
            ToolSchema {
                name: "greet".to_string(),
                description: "Greets a person".to_string(),
                input_schema: serde_json::json!({"type": "object", "properties": {"name": {"type": "string"}}}),
            },
        );
        registry
    }

    #[test]
    fn test_executor_execute_found() {
        let executor = ToolExecutor::new(setup_registry());
        let result = executor.execute(
            "greet",
            ToolInput {
                args: serde_json::json!({"name": "Alice"}),
                context: ToolContext {
                    session_id: None,
                    trace_id: None,
                },
            },
        );
        assert!(result.is_ok());
        let res = result.unwrap();
        assert!(res.success);
        assert_eq!(res.output, serde_json::json!({"greeting": "Hello, Alice!"}));
    }

    #[test]
    fn test_executor_execute_not_found() {
        let executor = ToolExecutor::new(setup_registry());
        let result = executor.execute(
            "nonexistent",
            ToolInput {
                args: serde_json::json!({}),
                context: ToolContext {
                    session_id: None,
                    trace_id: None,
                },
            },
        );
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "Tool not found: nonexistent");
    }

    #[test]
    fn test_executor_registry_access() {
        let executor = ToolExecutor::new(setup_registry());
        assert_eq!(executor.registry().len(), 1);
        assert!(!executor.registry().is_empty());
    }

    #[test]
    fn test_executor_default_args() {
        let executor = ToolExecutor::new(setup_registry());
        let result = executor.execute(
            "greet",
            ToolInput {
                args: serde_json::json!({}),
                context: ToolContext {
                    session_id: None,
                    trace_id: None,
                },
            },
        ).unwrap();
        assert_eq!(result.output, serde_json::json!({"greeting": "Hello, world!"}));
    }
}
