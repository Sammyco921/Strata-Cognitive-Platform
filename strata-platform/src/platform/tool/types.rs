use serde::{Deserialize, Serialize};

/// Read-only context forwarded to every tool invocation.
/// Carries identifying metadata but NO platform state access.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolContext {
    pub session_id: Option<String>,
    pub trace_id: Option<String>,
}

/// Input to a tool invocation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolInput {
    pub args: serde_json::Value,
    pub context: ToolContext,
}

/// Result of a tool invocation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResult {
    pub success: bool,
    pub output: serde_json::Value,
    pub error: Option<String>,
}

/// Schema describing a tool's interface — used for discovery and validation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolSchema {
    pub name: String,
    pub description: String,
    pub input_schema: serde_json::Value,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tool_context_serialization() {
        let ctx = ToolContext {
            session_id: Some("s1".to_string()),
            trace_id: Some("t1".to_string()),
        };
        let json = serde_json::to_string(&ctx).unwrap();
        let _: ToolContext = serde_json::from_str(&json).unwrap();
    }

    #[test]
    fn test_tool_input_serialization() {
        let input = ToolInput {
            args: serde_json::json!({"key": "value"}),
            context: ToolContext {
                session_id: None,
                trace_id: None,
            },
        };
        let json = serde_json::to_string(&input).unwrap();
        let _: ToolInput = serde_json::from_str(&json).unwrap();
    }

    #[test]
    fn test_tool_result_serialization() {
        let result = ToolResult {
            success: true,
            output: serde_json::json!({"result": "ok"}),
            error: None,
        };
        let json = serde_json::to_string(&result).unwrap();
        let _: ToolResult = serde_json::from_str(&json).unwrap();
    }

    #[test]
    fn test_tool_schema_serialization() {
        let schema = ToolSchema {
            name: "test_tool".to_string(),
            description: "A test tool".to_string(),
            input_schema: serde_json::json!({"type": "object"}),
        };
        let json = serde_json::to_string(&schema).unwrap();
        let _: ToolSchema = serde_json::from_str(&json).unwrap();
    }

    #[test]
    fn test_tool_result_deterministic_serialization() {
        let result = ToolResult {
            success: true,
            output: serde_json::json!({"a": 1, "b": 2}),
            error: None,
        };
        let json = serde_json::to_string(&result).unwrap();
        for _ in 0..100 {
            assert_eq!(serde_json::to_string(&result).unwrap(), json);
        }
    }

    #[test]
    fn test_tool_context_none_values() {
        let ctx = ToolContext {
            session_id: None,
            trace_id: None,
        };
        let json = serde_json::to_string(&ctx).unwrap();
        let restored: ToolContext = serde_json::from_str(&json).unwrap();
        assert!(restored.session_id.is_none());
        assert!(restored.trace_id.is_none());
    }
}
