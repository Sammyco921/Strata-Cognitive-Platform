use super::types::{ToolInput, ToolResult};

/// A single executable tool in the Strata platform tool system.
///
/// Tools are deterministic, stateless, and MUST NOT access PlatformApi.
/// All invocation context is provided via ToolInput.
pub trait Tool: std::fmt::Debug + Send + Sync {
    fn execute(&self, input: ToolInput) -> ToolResult;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::tool::types::ToolContext;

    #[derive(Debug)]
    struct TestTool;

    impl Tool for TestTool {
        fn execute(&self, input: ToolInput) -> ToolResult {
            ToolResult {
                success: true,
                output: input.args,
                error: None,
            }
        }
    }

    #[test]
    fn test_tool_trait_basic_execution() {
        let tool = TestTool;
        let input = ToolInput {
            args: serde_json::json!({"key": "value"}),
            context: ToolContext {
                session_id: None,
                trace_id: None,
            },
        };
        let result = tool.execute(input);
        assert!(result.success);
        assert_eq!(result.output, serde_json::json!({"key": "value"}));
        assert!(result.error.is_none());
    }

    #[test]
    fn test_tool_trait_send_sync() {
        fn assert_send_sync<T: Send + Sync + Tool>() {}
        assert_send_sync::<TestTool>();
    }
}
