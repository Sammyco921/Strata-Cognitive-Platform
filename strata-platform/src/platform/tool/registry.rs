use std::collections::BTreeMap;
use std::sync::Arc;

use super::r#trait::Tool;
use super::types::ToolSchema;

/// A registered tool with its schema metadata.
pub struct ToolEntry {
    pub tool: Arc<dyn Tool>,
    pub schema: ToolSchema,
}

/// Deterministic registry of available tools.
///
/// Tools are stored in a BTreeMap keyed by tool ID for stable ordering.
/// Registration is additive only — no removal after registration.
pub struct ToolRegistry {
    tools: BTreeMap<String, ToolEntry>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        ToolRegistry {
            tools: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, id: String, tool: Arc<dyn Tool>, schema: ToolSchema) {
        self.tools.insert(id, ToolEntry { tool, schema });
    }

    pub fn get(&self, id: &str) -> Option<&ToolEntry> {
        self.tools.get(id)
    }

    pub fn list(&self) -> Vec<&str> {
        self.tools.keys().map(|k| k.as_str()).collect()
    }

    pub fn len(&self) -> usize {
        self.tools.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }
}

impl Default for ToolRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::tool::r#trait::Tool;
    use crate::platform::tool::types::{ToolContext, ToolInput, ToolResult};

    #[derive(Debug)]
    struct EchoTool;

    impl Tool for EchoTool {
        fn execute(&self, input: ToolInput) -> ToolResult {
            ToolResult {
                success: true,
                output: input.args,
                error: None,
            }
        }
    }

    fn make_echo_schema(name: &str) -> ToolSchema {
        ToolSchema {
            name: name.to_string(),
            description: "Echoes input".to_string(),
            input_schema: serde_json::json!({"type": "object"}),
        }
    }

    #[test]
    fn test_registry_empty() {
        let registry = ToolRegistry::new();
        assert!(registry.is_empty());
        assert_eq!(registry.len(), 0);
    }

    #[test]
    fn test_registry_register_and_get() {
        let mut registry = ToolRegistry::new();
        registry.register(
            "echo".to_string(),
            Arc::new(EchoTool),
            make_echo_schema("echo"),
        );
        assert_eq!(registry.len(), 1);
        let entry = registry.get("echo");
        assert!(entry.is_some());
        assert_eq!(entry.unwrap().schema.name, "echo");
    }

    #[test]
    fn test_registry_get_nonexistent() {
        let registry = ToolRegistry::new();
        assert!(registry.get("nonexistent").is_none());
    }

    #[test]
    fn test_registry_list_stable_ordering() {
        let mut registry = ToolRegistry::new();
        registry.register(
            "z_tool".to_string(),
            Arc::new(EchoTool),
            make_echo_schema("z_tool"),
        );
        registry.register(
            "a_tool".to_string(),
            Arc::new(EchoTool),
            make_echo_schema("a_tool"),
        );
        let list = registry.list();
        assert_eq!(list, vec!["a_tool", "z_tool"]);
    }

    #[test]
    fn test_registry_execute_through_entry() {
        let mut registry = ToolRegistry::new();
        registry.register(
            "echo".to_string(),
            Arc::new(EchoTool),
            make_echo_schema("echo"),
        );
        let entry = registry.get("echo").unwrap();
        let result = entry.tool.execute(ToolInput {
            args: serde_json::json!({"msg": "hello"}),
            context: ToolContext {
                session_id: None,
                trace_id: None,
            },
        });
        assert!(result.success);
        assert_eq!(result.output, serde_json::json!({"msg": "hello"}));
    }
}
