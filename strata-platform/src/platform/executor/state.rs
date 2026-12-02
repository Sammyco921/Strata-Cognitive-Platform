use serde::Serialize;
use std::hash::{Hash, Hasher};

use crate::platform::tool::types::ToolResult;

/// Why the execution loop stopped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum TerminationReason {
    /// Response had no ToolCall — nothing to execute.
    NoToolCall,
    /// Reached max_iterations without natural termination.
    MaxIterations,
    /// Tool result contained an explicit STOP signal.
    StopSignal,
    /// ModelEngine returned an Empty response.
    EmptyResponse,
    /// Tool execution failed and was marked non-recoverable.
    NonRecoverableError,
    /// Execution completed successfully with a tool call.
    Completed,
}

/// Record of a single tool invocation within an execution session.
#[derive(Debug, Clone, Serialize)]
pub struct ToolCallRecord {
    pub tool_id: String,
    pub arguments: serde_json::Value,
    pub call_index: u64,
}

/// Record of a single tool result within an execution session.
#[derive(Debug, Clone, Serialize)]
pub struct ToolResultRecord {
    pub tool_id: String,
    pub call_index: u64,
    pub result: ToolResult,
}

/// Full state of one execution run.
///
/// Captures the complete lifecycle: input → tool calls → results → output.
/// Fully serializable, no platform state mutation, deterministic replayable.
#[derive(Debug, Clone, Serialize)]
pub struct ExecutionSession {
    pub session_id: String,
    pub input: String,
    pub tool_calls: Vec<ToolCallRecord>,
    pub tool_results: Vec<ToolResultRecord>,
    pub iteration_count: u64,
    pub termination_reason: Option<TerminationReason>,
    pub final_output: Option<String>,
}

impl ExecutionSession {
    pub fn new(session_id: &str, input: &str) -> Self {
        ExecutionSession {
            session_id: session_id.to_string(),
            input: input.to_string(),
            tool_calls: Vec::new(),
            tool_results: Vec::new(),
            iteration_count: 0,
            termination_reason: None,
            final_output: None,
        }
    }

    pub fn total_tool_calls(&self) -> usize {
        self.tool_calls.len()
    }

    pub fn last_result(&self) -> Option<&ToolResultRecord> {
        self.tool_results.last()
    }

    pub fn last_tool_call(&self) -> Option<&ToolCallRecord> {
        self.tool_calls.last()
    }

    pub fn is_complete(&self) -> bool {
        self.termination_reason.is_some()
    }
}

/// Lightweight observable snapshot derived from ExecutionSession.
///
/// Used for audit reconstruction, deterministic trace comparison, and
/// external consumption without exposing the full session.
#[derive(Debug, Clone, Serialize)]
pub struct ExecutionTraceSnapshot {
    pub session_id: String,
    pub input: String,
    pub tool_call_count: usize,
    pub iteration_count: u64,
    pub termination_reason: Option<TerminationReason>,
    pub final_output: Option<String>,
}

impl From<&ExecutionSession> for ExecutionTraceSnapshot {
    fn from(session: &ExecutionSession) -> Self {
        ExecutionTraceSnapshot {
            session_id: session.session_id.clone(),
            input: session.input.clone(),
            tool_call_count: session.tool_calls.len(),
            iteration_count: session.iteration_count,
            termination_reason: session.termination_reason.clone(),
            final_output: session.final_output.clone(),
        }
    }
}

/// Deterministic session ID derived from input string.
pub fn generate_session_id(input: &str) -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    input.hash(&mut hasher);
    format!("exec_{:x}", hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::tool::types::ToolResult;

    fn make_tool_result(success: bool) -> ToolResult {
        ToolResult {
            success,
            output: serde_json::json!({"result": "ok"}),
            error: if success { None } else { Some("failed".to_string()) },
        }
    }

    #[test]
    fn test_session_new() {
        let s = ExecutionSession::new("test_id", "hello");
        assert_eq!(s.session_id, "test_id");
        assert_eq!(s.input, "hello");
        assert!(s.tool_calls.is_empty());
        assert!(s.tool_results.is_empty());
        assert_eq!(s.iteration_count, 0);
        assert!(s.termination_reason.is_none());
        assert!(s.final_output.is_none());
    }

    #[test]
    fn test_session_total_tool_calls() {
        let mut s = ExecutionSession::new("id", "input");
        assert_eq!(s.total_tool_calls(), 0);
        s.tool_calls.push(ToolCallRecord {
            tool_id: "t1".to_string(),
            arguments: serde_json::json!({}),
            call_index: 0,
        });
        assert_eq!(s.total_tool_calls(), 1);
    }

    #[test]
    fn test_session_last_result() {
        let mut s = ExecutionSession::new("id", "input");
        assert!(s.last_result().is_none());
        s.tool_results.push(ToolResultRecord {
            tool_id: "t1".to_string(),
            call_index: 0,
            result: make_tool_result(true),
        });
        assert!(s.last_result().is_some());
        assert_eq!(s.last_result().unwrap().tool_id, "t1");
    }

    #[test]
    fn test_session_is_complete() {
        let mut s = ExecutionSession::new("id", "input");
        assert!(!s.is_complete());
        s.termination_reason = Some(TerminationReason::Completed);
        assert!(s.is_complete());
    }

    #[test]
    fn test_session_serialization_deterministic() {
        let s = ExecutionSession {
            session_id: "test".to_string(),
            input: "hello".to_string(),
            tool_calls: vec![ToolCallRecord {
                tool_id: "search".to_string(),
                arguments: serde_json::json!({"q": "test"}),
                call_index: 0,
            }],
            tool_results: vec![ToolResultRecord {
                tool_id: "search".to_string(),
                call_index: 0,
                result: make_tool_result(true),
            }],
            iteration_count: 1,
            termination_reason: Some(TerminationReason::Completed),
            final_output: Some("done".to_string()),
        };
        let json = serde_json::to_string(&s).unwrap();
        for _ in 0..100 {
            assert_eq!(serde_json::to_string(&s).unwrap(), json);
        }
    }

    #[test]
    fn test_trace_snapshot_from_session() {
        let s = ExecutionSession {
            session_id: "sid".to_string(),
            input: "input".to_string(),
            tool_calls: vec![ToolCallRecord {
                tool_id: "t1".to_string(),
                arguments: serde_json::json!({}),
                call_index: 0,
            }],
            tool_results: vec![],
            iteration_count: 1,
            termination_reason: Some(TerminationReason::NoToolCall),
            final_output: Some("out".to_string()),
        };
        let trace: ExecutionTraceSnapshot = ExecutionTraceSnapshot::from(&s);
        assert_eq!(trace.session_id, "sid");
        assert_eq!(trace.tool_call_count, 1);
        assert_eq!(trace.iteration_count, 1);
        assert_eq!(trace.termination_reason, Some(TerminationReason::NoToolCall));
        assert_eq!(trace.final_output, Some("out".to_string()));
    }

    #[test]
    fn test_trace_snapshot_serialization_deterministic() {
        let s = ExecutionSession {
            session_id: "sid".to_string(),
            input: "in".to_string(),
            tool_calls: vec![],
            tool_results: vec![],
            iteration_count: 0,
            termination_reason: None,
            final_output: None,
        };
        let trace: ExecutionTraceSnapshot = ExecutionTraceSnapshot::from(&s);
        let json = serde_json::to_string(&trace).unwrap();
        for _ in 0..100 {
            assert_eq!(serde_json::to_string(&trace).unwrap(), json);
        }
    }

    #[test]
    fn test_generate_session_id_deterministic() {
        let id1 = generate_session_id("test input");
        let id2 = generate_session_id("test input");
        assert_eq!(id1, id2);
    }

    #[test]
    fn test_generate_session_id_different_inputs() {
        let id1 = generate_session_id("input a");
        let id2 = generate_session_id("input b");
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_termination_reason_variants() {
        let reasons = vec![
            TerminationReason::NoToolCall,
            TerminationReason::MaxIterations,
            TerminationReason::StopSignal,
            TerminationReason::EmptyResponse,
            TerminationReason::NonRecoverableError,
            TerminationReason::Completed,
        ];
        assert_eq!(reasons.len(), 6);
        // Verify all are distinct
        for i in 0..reasons.len() {
            for j in (i + 1)..reasons.len() {
                assert_ne!(reasons[i], reasons[j]);
            }
        }
    }

    #[test]
    fn test_session_clear_state() {
        let mut s = ExecutionSession::new("id", "input");
        s.tool_calls.push(ToolCallRecord {
            tool_id: "t1".to_string(),
            arguments: serde_json::json!({}),
            call_index: 0,
        });
        s.tool_results.push(ToolResultRecord {
            tool_id: "t1".to_string(),
            call_index: 0,
            result: make_tool_result(true),
        });
        s.iteration_count = 1;
        s.termination_reason = Some(TerminationReason::Completed);
        s.final_output = Some("done".to_string());

        assert_eq!(s.total_tool_calls(), 1);
        assert!(s.last_result().is_some());
        assert!(s.is_complete());
    }
}
