use crate::platform::execution_graph::graph::{
    ModelIntentPayload, NodePayload,
};
use crate::platform::planner::plan::ModelIntent;

/// ModelEngine creates ModelIntentNode payloads from input.
///
/// It has NO execution logic — it only constructs the payload
/// that will be processed by the ExecutionGraphRuntime.
#[derive(Debug)]
pub struct ModelEngine;

impl ModelEngine {
    pub fn new() -> Self {
        ModelEngine
    }

    /// Parse an input string into a ModelIntent payload.
    ///
    /// Determines reasoning_depth and tool_support deterministically
    /// from the input content (no LLM, no randomness).
    pub fn create_intent(&self, input: &str, reasoning_depth: u8, tool_support: bool) -> NodePayload {
        NodePayload::ModelIntent(ModelIntentPayload {
            query: input.to_string(),
            reasoning_depth,
            tool_support,
        })
    }

    /// Parse raw input into a ModelIntent with default parameters.
    ///
    /// This is the high-level interface used by the Agent Loop Controller.
    /// Uses sensible defaults: reasoning_depth=3, tool_support=false.
    pub fn parse_intent(&self, input: &str) -> ModelIntent {
        self.create_plan_intent(input, 3, false)
    }

    /// Create a ModelIntent for the PlannerEngine.
    ///
    /// This is the new output flow: ModelIntent → PlannerEngine input.
    pub fn create_plan_intent(&self, input: &str, reasoning_depth: u8, tool_support: bool) -> ModelIntent {
        ModelIntent {
            query: input.to_string(),
            reasoning_depth,
            tool_support,
        }
    }

    /// Determine if a provider response contains a tool call request.
    ///
    /// Looks for deterministic markers: "TOOL_CALL:" prefix.
    /// This is a mock/structural check — real tool detection
    /// would come from LLM response parsing.
    pub fn contains_tool_call(&self, content: &str) -> bool {
        content.starts_with("TOOL_CALL:")
    }

    /// Extract tool name from a tool call response.
    pub fn extract_tool_name(&self, content: &str) -> Option<String> {
        if let Some(rest) = content.strip_prefix("TOOL_CALL:") {
            rest.split(':').next().map(|s| s.to_string())
        } else {
            None
        }
    }

    /// Extract tool args from a tool call response.
    pub fn extract_tool_args(&self, content: &str) -> String {
        if let Some(rest) = content.strip_prefix("TOOL_CALL:") {
            let parts: Vec<&str> = rest.splitn(2, ':').collect();
            if parts.len() > 1 {
                parts[1].to_string()
            } else {
                String::new()
            }
        } else {
            String::new()
        }
    }

    /// Determine if the response indicates termination.
    pub fn is_termination(&self, content: &str) -> bool {
        content.starts_with("FINAL:")
    }

    /// Extract final answer from a termination response.
    pub fn extract_final_answer(&self, content: &str) -> Option<String> {
        content.strip_prefix("FINAL:").map(|s| s.to_string())
    }
}

impl Default for ModelEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_intent() {
        let engine = ModelEngine::new();
        let payload = engine.create_intent("hello", 3, false);
        match payload {
            NodePayload::ModelIntent(p) => {
                assert_eq!(p.query, "hello");
                assert_eq!(p.reasoning_depth, 3);
                assert!(!p.tool_support);
            }
            _ => panic!("wrong payload type"),
        }
    }

    #[test]
    fn test_contains_tool_call() {
        let engine = ModelEngine::new();
        assert!(engine.contains_tool_call("TOOL_CALL:search:query"));
        assert!(!engine.contains_tool_call("FINAL:done"));
        assert!(!engine.contains_tool_call("hello"));
    }

    #[test]
    fn test_extract_tool_name() {
        let engine = ModelEngine::new();
        assert_eq!(
            engine.extract_tool_name("TOOL_CALL:search:query"),
            Some("search".to_string())
        );
        assert_eq!(engine.extract_tool_name("hello"), None);
    }

    #[test]
    fn test_extract_tool_args() {
        let engine = ModelEngine::new();
        assert_eq!(
            engine.extract_tool_args("TOOL_CALL:search:my query"),
            "my query"
        );
        assert_eq!(engine.extract_tool_args("hello"), "");
    }

    #[test]
    fn test_is_termination() {
        let engine = ModelEngine::new();
        assert!(engine.is_termination("FINAL:answer is 42"));
        assert!(!engine.is_termination("TOOL_CALL:search:q"));
    }

    #[test]
    fn test_extract_final_answer() {
        let engine = ModelEngine::new();
        assert_eq!(
            engine.extract_final_answer("FINAL:answer is 42"),
            Some("answer is 42".to_string())
        );
        assert_eq!(engine.extract_final_answer("hello"), None);
    }

    #[test]
    fn test_deterministic_100_runs() {
        let engine = ModelEngine::new();
        for _ in 0..100 {
            let payload = engine.create_intent("test", 5, true);
            match payload {
                NodePayload::ModelIntent(p) => {
                    assert_eq!(p.query, "test");
                    assert_eq!(p.reasoning_depth, 5);
                    assert!(p.tool_support);
                }
                _ => panic!("wrong payload"),
            }
            assert!(engine.contains_tool_call("TOOL_CALL:search:q"));
            assert!(!engine.contains_tool_call("hello"));
        }
    }

    #[test]
    fn test_create_plan_intent() {
        let engine = ModelEngine::new();
        let intent = engine.create_plan_intent("hello", 5, true);
        assert_eq!(intent.query, "hello");
        assert_eq!(intent.reasoning_depth, 5);
        assert!(intent.tool_support);
    }

    #[test]
    fn test_create_plan_intent_deterministic() {
        let engine = ModelEngine::new();
        let first = engine.create_plan_intent("test", 5, true);
        for _ in 0..100 {
            let intent = engine.create_plan_intent("test", 5, true);
            assert_eq!(intent.query, first.query);
            assert_eq!(intent.reasoning_depth, first.reasoning_depth);
            assert_eq!(intent.tool_support, first.tool_support);
        }
    }
}
